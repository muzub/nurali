use laravel::auth::Authenticated;
use laravel::axum::body::Bytes;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::auth::{PERM_APPROVE, PERM_RESPONSES, Principal, ROLE_ADMIN, ROLE_SUPER_ADMIN};
use crate::dto::officers::{BulkReassignRequest, OfficersKpiQuery};
use crate::services::officers as officer_service;
use crate::support::errors::web_validation;
use crate::support::parse_uuid;

pub async fn index(
    Authenticated(principal): Authenticated<Principal>,
    Query(query): Query<OfficersKpiQuery>,
) -> laravel::Result<Page> {
    let auth = principal.auth_user();
    let filters = query.clone();
    let report = officer_service::officers_kpi(&auth, query).await?;
    let can_reassign = matches!(auth.role_id.as_str(), ROLE_ADMIN | ROLE_SUPER_ADMIN)
        && auth.has_permission(PERM_RESPONSES)
        && auth.has_permission(PERM_APPROVE);
    let assignees = if can_reassign {
        officer_service::list_eligible_assignees(&auth, None)
            .await
            .map(|dto| dto.assignees)
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    Ok(inertia::render(
        "Officers/Index",
        props! {
            report,
            filters,
            assignees,
            can_reassign,
        },
    ))
}

pub async fn reassign(Authenticated(principal): Authenticated<Principal>, body: Bytes) -> laravel::Result<Redirect> {
    let auth = principal.auth_user();
    let request: BulkReassignRequest =
        serde_json::from_slice(body.as_ref()).map_err(|_| web_validation(crate::support::AppError::InvalidBody))?;
    let result = officer_service::bulk_reassign(&auth, request)
        .await
        .map_err(web_validation)?;
    inertia::flash(
        "toast",
        format!(
            "Penugasan ulang selesai: {} dipindahkan, {} dilewati.",
            result.reassigned_count, result.skipped_count
        ),
    )?;
    Ok(Redirect::to("/officers"))
}

pub async fn claim(
    Authenticated(principal): Authenticated<Principal>,
    Params((asset, submission)): Params<(String, String)>,
) -> laravel::Result<Redirect> {
    let asset_id = parse_uuid(&asset)?;
    let submission_id = parse_uuid(&submission)?;
    let auth = principal.auth_user();
    let result = officer_service::claim_submission(&auth, asset_id, submission_id)
        .await
        .map_err(web_validation)?;
    inertia::flash("toast", format!("Tugas diklaim oleh {}.", result.assigned_officer_name))?;
    Ok(Redirect::to(format!(
        "/responses?page={asset_id}&submission={submission_id}"
    )))
}
