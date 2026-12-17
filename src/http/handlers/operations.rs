use laravel::auth::Authenticated;
use laravel::axum::body::Bytes;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::InvalidInput;

use crate::auth::Principal;
use crate::dto::job_center::{JobListQuery, JobPageDto, OperationsQuery};
use crate::http::handlers::job_center_support;
use crate::services::job_center;
use crate::support::AppError;

pub async fn index(
    Authenticated(principal): Authenticated<Principal>,
    Query(query): Query<OperationsQuery>,
) -> laravel::Result<Page> {
    let auth = principal.auth_user();
    let filters = job_center::filters_from_query(&query);
    let error;
    let jobs = match job_center::list(&auth, JobListQuery::from(query)).await {
        Ok(page) => {
            error = None;
            page
        }
        Err(AppError::InvalidInput(message)) => {
            error = Some(message);
            JobPageDto {
                items: Vec::new(),
                next_cursor: None,
                sheets_jobs_available: false,
            }
        }
        Err(other) => return Err(other.into()),
    };

    Ok(inertia::render(
        "Operations/Index",
        props! {
            jobs,
            filters,
            error,
        },
    ))
}

pub async fn action(
    Authenticated(principal): Authenticated<Principal>,
    Params((kind, id, action)): Params<(String, String, String)>,
    body: Bytes,
) -> laravel::Result<Redirect> {
    let auth = principal.auth_user();
    let job_id = job_center::parse_job_id(&id).map_err(web_job_error)?;
    let request = job_center_support::decode_action_request(body.as_ref()).map_err(web_job_error)?;
    job_center::change(&auth, &kind, job_id, &action, request)
        .await
        .map_err(web_job_error)?;

    let toast = match action.trim().to_ascii_lowercase().as_str() {
        "retry" => "Job dijadwalkan ulang.",
        "cancel" => "Job dibatalkan.",
        _ => "Tindakan job berhasil dijalankan.",
    };
    inertia::flash("toast", toast)?;

    Ok(Redirect::to("/operations"))
}

fn web_job_error(error: AppError) -> laravel::Error {
    let message = match &error {
        AppError::JobConflict => "Job berubah. Muat ulang halaman lalu coba lagi.".to_owned(),
        AppError::Forbidden => "Anda tidak dapat menjalankan tindakan ini.".to_owned(),
        AppError::JobNotFound | AppError::ExportJobNotFound => "Job tidak ditemukan.".to_owned(),
        AppError::RateLimited => "Terlalu banyak aksi. Coba lagi sebentar.".to_owned(),
        AppError::DuplicateDeliveryRisk => {
            "Status pengiriman belum pasti. Centang konfirmasi kemungkinan pengiriman ganda untuk mencoba lagi."
                .to_owned()
        }
        AppError::InvalidInput(message) => message.clone(),
        _ => "Tindakan job gagal.".to_owned(),
    };

    InvalidInput::new().with("general", message).into()
}
