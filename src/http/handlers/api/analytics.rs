use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::auth::Principal;
use crate::dto::response_insights::{ResponseOverviewDto, ResponseOverviewQuery};
use crate::services::response_insights;

pub async fn overview(
    Authenticated(principal): Authenticated<Principal>,
    Query(query): Query<ResponseOverviewQuery>,
) -> laravel::Result<Json<ResponseOverviewDto>> {
    let auth = principal.auth_user();
    let overview = response_insights::overview(
        &auth,
        query.project_id.as_deref(),
        query.days.as_deref(),
        query.timezone.as_deref(),
    )
    .await?;
    Ok(Json(overview))
}
