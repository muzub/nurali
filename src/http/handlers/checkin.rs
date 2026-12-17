use laravel::auth::Authenticated;
use laravel::axum::body::Bytes;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::validation::InvalidInput;

use crate::auth::{PERM_CHECKIN, Principal};
use crate::dto::checkin::{CheckinIndexQuery, WebCheckInRequest};
use crate::http::handlers::master_data_support::decode_json;
use crate::services::checkin as checkin_service;
use crate::support::errors::web_validation;
use crate::support::{AppError, ClientIp, parse_uuid};

pub async fn index(
    Authenticated(principal): Authenticated<Principal>,
    Query(query): Query<CheckinIndexQuery>,
) -> laravel::Result<Page> {
    let auth = principal.auth_user();
    let initial_asset_id = match query.asset.as_deref().map(str::trim).filter(|value| !value.is_empty()) {
        Some(raw) => Some(parse_uuid(raw)?),
        None => None,
    };
    let events = checkin_service::list_checkin_events(&auth).await?;
    let can_checkin = auth.has_permission(PERM_CHECKIN);

    Ok(inertia::render(
        "CheckIn/Index",
        props! {
            events,
            can_checkin,
            initial_asset_id,
        },
    ))
}

pub async fn store(
    Authenticated(principal): Authenticated<Principal>,
    ClientIp(ip): ClientIp,
    body: Bytes,
) -> laravel::Result<Redirect> {
    let auth = principal.auth_user();
    let request: WebCheckInRequest = decode_json(body.as_ref()).map_err(web_validation)?;
    let asset_raw = request.asset_id.as_deref().unwrap_or_default().trim();
    if asset_raw.is_empty() {
        return Err(InvalidInput::new().with("asset_id", "Event is required.").into());
    }
    let asset_id = parse_uuid(asset_raw)
        .map_err(|_| -> laravel::Error { InvalidInput::new().with("asset_id", "Invalid identifier.").into() })?;
    let reference = request.reference.as_deref().unwrap_or_default().trim();
    if reference.is_empty() {
        return Err(InvalidInput::new()
            .with("reference", "A submission UUID or ticket token is required")
            .into());
    }
    let (submission_id, token) = match Uuid::parse_str(reference) {
        Ok(id) => (Some(id), None),
        Err(_) => (None, Some(reference.to_owned())),
    };
    let pin = request.pin.unwrap_or_default();
    checkin_service::check_in(&auth, asset_id, submission_id, token.as_deref(), &pin, &ip.to_string())
        .await
        .map_err(web_checkin_error)?;

    inertia::flash("toast", "Check-in berhasil.")?;

    Ok(Redirect::to("/check-in"))
}

pub async fn revoke_ticket(
    Authenticated(principal): Authenticated<Principal>,
    Params((asset, submission)): Params<(String, String)>,
) -> laravel::Result<Redirect> {
    let asset_id = parse_uuid(&asset).map_err(web_revoke_error)?;
    let submission_id = parse_uuid(&submission).map_err(web_revoke_error)?;
    let auth = principal.auth_user();
    checkin_service::revoke_ticket(&auth, asset_id, submission_id)
        .await
        .map_err(web_revoke_error)?;

    inertia::flash("toast", "Tiket berhasil dicabut.")?;

    Ok(Redirect::to(format!(
        "/responses?asset={asset_id}&submission={submission_id}"
    )))
}

fn web_checkin_error(error: AppError) -> laravel::Error {
    match error {
        AppError::Validation { field, message } => InvalidInput::new().with(field, message).into(),
        AppError::ValidationFailed { field, message } => InvalidInput::new().with(field, message).into(),
        AppError::CheckinPinInvalid => InvalidInput::new()
            .with("general", "PIN petugas tidak valid atau kedaluwarsa.")
            .into(),
        AppError::NotApproved => InvalidInput::new()
            .with("general", "Peserta belum memenuhi syarat check-in.")
            .into(),
        AppError::AlreadyCheckedIn => InvalidInput::new().with("general", "Peserta sudah check-in.").into(),
        AppError::TicketEventMismatch { .. } => InvalidInput::new().with("general", "Tiket milik event lain.").into(),
        AppError::TicketRevoked | AppError::TicketAlreadyRevoked => {
            InvalidInput::new().with("general", "Tiket sudah dicabut.").into()
        }
        AppError::TicketNotFound | AppError::CheckinSubmissionNotFound | AppError::SubmissionNotFound => {
            InvalidInput::new()
                .with("general", "Tiket atau pengajuan tidak ditemukan.")
                .into()
        }
        AppError::CheckinDisabled => InvalidInput::new()
            .with("general", "Check-in tidak tersedia untuk event ini.")
            .into(),
        AppError::RateLimited | AppError::RateLimitUnavailable => InvalidInput::new()
            .with("general", "Terlalu banyak percobaan check-in. Coba lagi sebentar.")
            .into(),
        AppError::TicketPolicyUnavailable => InvalidInput::new()
            .with(
                "general",
                "Kebijakan tiket pada versi formulir asli tidak tersedia. Minta administrator meninjau pengajuan.",
            )
            .into(),
        AppError::InvalidTicket => InvalidInput::new()
            .with("general", "A submission UUID or ticket token is required")
            .into(),
        AppError::Forbidden => AppError::Forbidden.into(),
        AppError::Unauthorized => AppError::Unauthorized.into(),
        _ => InvalidInput::new()
            .with("general", "Check-in gagal. Silakan coba lagi.")
            .into(),
    }
}

fn web_revoke_error(error: AppError) -> laravel::Error {
    match error {
        AppError::Forbidden => AppError::Forbidden.into(),
        AppError::Unauthorized => AppError::Unauthorized.into(),
        AppError::InvalidId => InvalidInput::new().with("general", "Invalid identifier.").into(),
        AppError::AssetNotFound => InvalidInput::new().with("general", "Aset tidak ditemukan.").into(),
        AppError::TicketNotFound => InvalidInput::new().with("general", "Tiket tidak ditemukan.").into(),
        AppError::TicketAlreadyRevoked => InvalidInput::new().with("general", "Tiket sudah dicabut.").into(),
        AppError::TicketRevokeFailed => InvalidInput::new()
            .with("general", "Gagal mencabut tiket. Silakan coba lagi.")
            .into(),
        other => web_validation(other),
    }
}
