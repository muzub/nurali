use laravel::auth::Authenticated;
use laravel::axum::body::Bytes;
use laravel::http::{HeaderValue, IntoResponse, Response, StatusCode, header};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::InvalidInput;

use crate::auth::{AuthUser, Principal, ROLE_ADMIN, ROLE_SUPER_ADMIN};
use crate::dto::governance::{SnapshotDownload, SnapshotStatusDto, StagingPreviewRequest, StagingReportDto};
use crate::dto::projects::ListProjectsInput;
use crate::services::{governance as governance_service, projects as project_service};
use crate::support::{AppError, parse_uuid};

fn attachment_response(download: SnapshotDownload) -> Response {
    let content_length = download.bytes.len().to_string();
    let disposition = format!("attachment; filename=\"{}\"", download.filename.replace('"', ""));
    let content_type = HeaderValue::from_str(download.content_type)
        .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream"));
    let mut response = download.bytes.into_response();
    response.headers_mut().insert(header::CONTENT_TYPE, content_type);
    response
        .with_status(StatusCode::OK)
        .with_header("content-disposition", disposition)
        .with_header("x-content-type-options", "nosniff")
        .with_header("cache-control", "private, no-store")
        .with_header("content-length", content_length)
}

fn can_view_snapshots(auth: &AuthUser) -> bool {
    matches!(auth.role_id.as_str(), ROLE_ADMIN | ROLE_SUPER_ADMIN)
}

fn web_governance_error(error: AppError) -> laravel::Error {
    if matches!(error, AppError::Forbidden) {
        return error.into();
    }
    let (field, message) = match &error {
        AppError::PhraseMismatch => ("phrase", "Frasa konfirmasi tidak cocok.".to_owned()),
        AppError::InvalidPassword | AppError::InvalidCredentials => ("password", "Password tidak sesuai.".to_owned()),
        AppError::InvalidEntity => ("entity", "Entitas impor tidak dikenal.".to_owned()),
        AppError::InvalidForm => ("general", "Form tidak valid.".to_owned()),
        AppError::FileRequired => ("file", "File CSV wajib dipilih.".to_owned()),
        AppError::FileReadError => ("file", "File CSV tidak dapat dibaca.".to_owned()),
        AppError::ParseError => (
            "raw_csv",
            "CSV tidak dapat diparse. Periksa tanda kutip dan pemisah.".to_owned(),
        ),
        AppError::DataRequired => ("raw_csv", "Tempel CSV atau unggah file terlebih dahulu.".to_owned()),
        AppError::ImportValidationFailed => ("general", "Struktur data impor tidak valid.".to_owned()),
        AppError::CommitFailed => (
            "general",
            "Impor gagal. Periksa data, peran, proyek, dan pastikan email belum terdaftar.".to_owned(),
        ),
        AppError::InvalidJson | AppError::InvalidBody => ("general", "Permintaan tidak valid.".to_owned()),
        AppError::SnapshotAccessDenied | AppError::SnapshotUnavailable => {
            ("general", "Snapshot tidak tersedia.".to_owned())
        }
        AppError::SnapshotFailed => ("general", "Snapshot gagal dibuat.".to_owned()),
        AppError::ExportFailed => ("general", "Ekspor workspace gagal dibuat.".to_owned()),
        AppError::ResetFailed => ("general", "Reset pabrik gagal dijalankan.".to_owned()),
        _ => ("general", "Terjadi kesalahan. Coba lagi.".to_owned()),
    };
    InvalidInput::new().with(field, message).into()
}

pub async fn index(Authenticated(principal): Authenticated<Principal>) -> laravel::Result<Page> {
    let auth = principal.auth_user();
    let can_import = governance_service::can_preview_import(&auth);
    let can_manage_snapshots = auth.role_id == ROLE_SUPER_ADMIN;
    let allows_snapshots = can_view_snapshots(&auth);
    if !can_import && !allows_snapshots {
        return Err(AppError::Forbidden.into());
    }
    let snapshot_status: Option<SnapshotStatusDto> = if allows_snapshots {
        match governance_service::snapshot_status(&auth).await {
            Ok(status) => Some(status),
            Err(AppError::Forbidden) => None,
            Err(error) => return Err(error.into()),
        }
    } else {
        None
    };
    let can_view_snapshots = snapshot_status.is_some();
    let projects = if can_import {
        project_service::list(
            &auth,
            ListProjectsInput {
                include_archived: false,
            },
        )
        .await
        .map(|page| page.projects)
        .unwrap_or_default()
    } else {
        Vec::new()
    };
    let can_factory_reset = can_manage_snapshots;
    Ok(inertia::render(
        "Governance/Index",
        props! {
            can_import,
            can_view_snapshots,
            can_manage_snapshots,
            can_factory_reset,
            snapshot_status,
            projects,
        },
    ))
}

pub async fn sample_csv(
    Authenticated(principal): Authenticated<Principal>,
    Params(entity): Params<String>,
) -> laravel::Result<Response> {
    let auth = principal.auth_user();
    if !governance_service::can_preview_import(&auth) {
        return Err(AppError::Forbidden.into());
    }
    let (filename, content) = governance_service::sample_csv(&entity)?;
    let disposition = format!("attachment; filename=\"{filename}\"");
    Ok(content
        .as_bytes()
        .to_vec()
        .into_response()
        .with_status(StatusCode::OK)
        .with_header("content-type", "text/csv; charset=utf-8")
        .with_header("content-disposition", disposition)
        .with_header("cache-control", "private, no-store")
        .with_header("x-content-type-options", "nosniff"))
}

pub async fn staging_preview(
    Authenticated(principal): Authenticated<Principal>,
    body: Bytes,
) -> laravel::Result<Response> {
    let auth = principal.auth_user();
    let request: StagingPreviewRequest = serde_json::from_slice(body.as_ref()).map_err(|_| AppError::InvalidJson)?;
    let report: StagingReportDto = governance_service::preview_staging_from_json(&auth, request)
        .await
        .map_err(web_governance_error)?;
    Ok(Json(report)
        .into_response()
        .with_header("cache-control", "private, no-store"))
}

pub async fn staging_commit(
    Authenticated(principal): Authenticated<Principal>,
    body: Bytes,
) -> laravel::Result<Redirect> {
    let auth = principal.auth_user();
    let result = governance_service::commit_staging(&auth, body.as_ref())
        .await
        .map_err(web_governance_error)?;
    let toast = if result.entity == "masters" {
        format!(
            "Impor master data selesai: {} baris diimpor ke 1 dataset.",
            result.imported
        )
    } else {
        format!("Impor pengguna selesai: {} akun dibuat.", result.created)
    };
    inertia::flash("toast", toast)?;
    Ok(Redirect::to("/governance"))
}

pub async fn trigger_snapshot(
    Authenticated(principal): Authenticated<Principal>,
    body: Bytes,
) -> laravel::Result<Redirect> {
    let auth = principal.auth_user();
    let meta = governance_service::trigger_snapshot(&auth, body.as_ref())
        .await
        .map_err(web_governance_error)?;
    inertia::flash("toast", format!("Snapshot {} berhasil dibuat.", meta.filename))?;
    Ok(Redirect::to("/governance"))
}

pub async fn download_snapshot(
    Authenticated(principal): Authenticated<Principal>,
    Params(id): Params<String>,
) -> laravel::Result<Response> {
    let snapshot_id = parse_uuid(&id)?;
    let auth = principal.auth_user();
    let download = governance_service::download_snapshot(&auth, snapshot_id).await?;
    Ok(attachment_response(download))
}

pub async fn export_sql(Authenticated(principal): Authenticated<Principal>) -> laravel::Result<Response> {
    let auth = principal.auth_user();
    let download = governance_service::export_sql(&auth).await?;
    Ok(attachment_response(download))
}

pub async fn export_json(Authenticated(principal): Authenticated<Principal>) -> laravel::Result<Response> {
    let auth = principal.auth_user();
    let download = governance_service::export_json(&auth).await?;
    Ok(attachment_response(download))
}

pub async fn factory_reset(
    Authenticated(principal): Authenticated<Principal>,
    body: Bytes,
) -> laravel::Result<Redirect> {
    let auth = principal.auth_user();
    governance_service::factory_reset(&auth, body.as_ref())
        .await
        .map_err(web_governance_error)?;
    Ok(Redirect::to("/login"))
}
