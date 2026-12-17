use laravel::auth::Authenticated;
use laravel::axum::body::Bytes;
use laravel::prelude::*;

use crate::auth::Principal;
use crate::dto::operations::{MaintenanceSnapshotDto, MaintenanceStateDto, PublicMaintenanceDto, SystemHealthDto};
use crate::http::handlers::operations_support;
use crate::services::operations;

pub async fn health() -> Response {
    let report = operations::public_health().await;
    let status = if report.status == "healthy" {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };
    (status, Json(report)).into_response()
}

pub async fn public_maintenance() -> laravel::Result<Json<PublicMaintenanceDto>> {
    Ok(Json(operations::public_maintenance().await?))
}

pub async fn system_health(
    Authenticated(principal): Authenticated<Principal>,
) -> laravel::Result<Json<SystemHealthDto>> {
    let auth = principal.auth_user();

    Ok(Json(operations::system_health(&auth).await?))
}

pub async fn maintenance(
    Authenticated(principal): Authenticated<Principal>,
) -> laravel::Result<Json<MaintenanceSnapshotDto>> {
    let auth = principal.auth_user();

    Ok(Json(operations::maintenance_snapshot(&auth).await?))
}

pub async fn maintenance_action(
    Authenticated(principal): Authenticated<Principal>,
    Params(action): Params<String>,
    body: Bytes,
) -> laravel::Result<Json<MaintenanceStateDto>> {
    let auth = principal.auth_user();

    match action.as_str() {
        "enter" => {
            let request = operations_support::decode_enter_request(body.as_ref())?;
            let state = operations::enter_maintenance(
                &auth,
                &request.scope,
                request.message.as_deref(),
                request.acknowledge_write_pause,
                request.expected_revision,
            )
            .await?;
            Ok(Json(state))
        }
        "exit" => {
            let request = operations_support::decode_exit_request(body.as_ref())?;
            let state = operations::exit_maintenance(&auth, &request.scope, request.expected_revision).await?;
            Ok(Json(state))
        }
        _ => Err(laravel::abort(404)),
    }
}
