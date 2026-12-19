use laravel::auth::Authenticated;
use laravel::axum::body::Bytes;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::InvalidInput;

use crate::auth::Principal;
use crate::dto::recycle_bin::{RecycleBinFiltersDto, RecycleBinPageDto, RecycleBinQuery};
use crate::http::handlers::recycle_bin_support;
use crate::services::recycle_bin;
use crate::support::AppError;
use crate::support::errors::web_validation;

fn web_general(message: &str) -> laravel::Error {
    InvalidInput::new().with("general", message.to_owned()).into()
}

fn filter_value(raw: Option<&str>) -> Option<String> {
    raw.map(str::trim).filter(|value| !value.is_empty()).map(str::to_owned)
}

pub async fn index(
    Authenticated(principal): Authenticated<Principal>,
    Query(query): Query<RecycleBinQuery>,
) -> laravel::Result<Page> {
    let auth = principal.auth_user();
    let filters = RecycleBinFiltersDto {
        module: filter_value(query.module.as_deref()),
        project_id: filter_value(query.project_id.as_deref()),
    };
    let error;
    let page = match recycle_bin::list_recycle_bin(
        &auth,
        query.module.as_deref(),
        query.project_id.as_deref(),
        query.cursor.as_deref(),
    )
    .await
    {
        Ok(page) => {
            error = None;
            page
        }
        Err(AppError::InvalidInput(message)) => {
            error = Some(message);
            RecycleBinPageDto {
                items: Vec::new(),
                next_cursor: None,
                policy: recycle_bin::load_policy(auth.workspace_id).await?,
                can_manage_policy: recycle_bin::can_manage_policy(&auth),
                total_count: 0,
            }
        }
        Err(other) => return Err(other.into()),
    };
    let projects = recycle_bin::accessible_projects(&auth).await.unwrap_or_default();
    let RecycleBinPageDto {
        items,
        next_cursor,
        policy,
        can_manage_policy,
        total_count,
    } = page;

    Ok(inertia::render(
        "Trash/Index",
        props! {
            items,
            next_cursor,
            policy,
            can_manage_policy,
            total_count,
            filters,
            projects,
            error,
        },
    ))
}

pub async fn restore(
    Authenticated(principal): Authenticated<Principal>,
    Params((module, id)): Params<(String, String)>,
) -> laravel::Result<Redirect> {
    let auth = principal.auth_user();
    let item_id = recycle_bin_support::parse_uuid_input(&id).map_err(|_| web_general("Permintaan tidak valid."))?;
    recycle_bin::governance_restore(&auth, &module, item_id)
        .await
        .map_err(map_restore_error)?;

    inertia::flash("toast", "Item berhasil dipulihkan.")?;

    Ok(Redirect::to("/recycle-bin"))
}

pub async fn purge(
    Authenticated(principal): Authenticated<Principal>,
    Params((module, id)): Params<(String, String)>,
    body: Bytes,
) -> laravel::Result<Redirect> {
    let auth = principal.auth_user();
    let item_id = recycle_bin_support::parse_uuid_input(&id).map_err(|_| web_general("Permintaan tidak valid."))?;
    let phrase = recycle_bin_support::decode_governance_purge(body.as_ref())
        .map_err(|_| web_general("Konfirmasi tidak valid."))?;
    recycle_bin::governance_purge(&auth, &module, item_id, &phrase)
        .await
        .map_err(map_purge_error)?;

    inertia::flash("toast", "Item dihapus permanen.")?;

    Ok(Redirect::to("/recycle-bin"))
}

pub async fn update_policy(
    Authenticated(principal): Authenticated<Principal>,
    body: Bytes,
) -> laravel::Result<Redirect> {
    let auth = principal.auth_user();
    let input = recycle_bin_support::decode_trash_policy(body.as_ref()).map_err(map_policy_error)?;
    recycle_bin::set_trash_policy(&auth, input)
        .await
        .map_err(map_policy_error)?;

    inertia::flash("toast", "Kebijakan retensi disimpan.")?;

    Ok(Redirect::to("/recycle-bin"))
}

pub async fn delete_page(
    Authenticated(principal): Authenticated<Principal>,
    Params(page): Params<String>,
    body: Bytes,
) -> laravel::Result<Redirect> {
    let auth = principal.auth_user();
    let page_id = crate::support::parse_uuid(&page).map_err(web_validation)?;
    let input =
        recycle_bin_support::decode_delete_asset(body.as_ref()).map_err(|_| web_general("Permintaan tidak valid."))?;
    recycle_bin::soft_delete_asset(&auth, page_id, input.expected_revision)
        .await
        .map_err(map_delete_page_error)?;

    inertia::flash("toast", "Halaman dipindahkan ke recycle bin.")?;

    Ok(Redirect::to("/pages"))
}

fn map_restore_error(error: AppError) -> laravel::Error {
    let message = match &error {
        AppError::Forbidden => "Anda tidak dapat memulihkan item ini.".to_owned(),
        AppError::AssetNotFound | AppError::DatasetNotFound | AppError::PageNotFound => {
            "Item tidak ditemukan.".to_owned()
        }
        AppError::InvalidInput(message) => message.clone(),
        _ => "Gagal memulihkan item.".to_owned(),
    };
    web_general(&message)
}

fn map_purge_error(error: AppError) -> laravel::Error {
    let message = match &error {
        AppError::Forbidden => "Hanya Super Admin yang dapat menghapus permanen.".to_owned(),
        AppError::PhraseMismatch => "Frasa konfirmasi tidak sesuai.".to_owned(),
        AppError::AssetNotFound | AppError::DatasetNotFound | AppError::PageNotFound => {
            "Item tidak ditemukan.".to_owned()
        }
        AppError::InvalidInput(message) => message.clone(),
        _ => "Gagal menghapus item.".to_owned(),
    };
    web_general(&message)
}

fn map_policy_error(error: AppError) -> laravel::Error {
    let message = match &error {
        AppError::Forbidden => "Hanya Super Admin yang dapat mengubah kebijakan.".to_owned(),
        AppError::InvalidInput(message) => message.clone(),
        _ => "Gagal menyimpan kebijakan.".to_owned(),
    };
    web_general(&message)
}

fn map_delete_page_error(error: AppError) -> laravel::Error {
    let message = match &error {
        AppError::RevisionConflict => "Halaman berubah. Muat ulang lalu coba lagi.".to_owned(),
        AppError::Forbidden => "Anda tidak dapat menghapus halaman ini.".to_owned(),
        AppError::AssetNotFound | AppError::PageNotFound => "Halaman tidak ditemukan.".to_owned(),
        AppError::InvalidInput(message) => message.clone(),
        _ => "Gagal menghapus halaman.".to_owned(),
    };
    web_general(&message)
}
