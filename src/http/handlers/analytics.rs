use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::auth::{AuthUser, Principal};
use crate::dto::response_insights::{
    AnalyticsPageSummaryDto, AnalyticsProjectDto, AnalyticsQuery, OverviewFiltersDto, ResponseOverviewDto,
};
use crate::services::response_insights;
use crate::support::AppError;

fn render_index(
    overview: ResponseOverviewDto,
    projects: Vec<AnalyticsProjectDto>,
    filters: OverviewFiltersDto,
    page_summaries: Vec<AnalyticsPageSummaryDto>,
    error: Option<String>,
) -> Page {
    inertia::render(
        "Analytics/Index",
        props! {
            overview,
            projects,
            filters,
            page_summaries,
            error,
        },
    )
}

async fn load_projects(auth: &AuthUser) -> Vec<AnalyticsProjectDto> {
    match response_insights::analytics_projects(auth).await {
        Ok(projects) => projects,
        Err(error) => {
            tracing::warn!(%error, "analytics projects could not be loaded");
            Vec::new()
        }
    }
}

pub async fn index(
    Authenticated(principal): Authenticated<Principal>,
    Query(query): Query<AnalyticsQuery>,
) -> laravel::Result<Page> {
    let auth = principal.auth_user();
    let project_id = query.project_id.as_deref();
    let days = query.days.as_deref();
    let timezone = query.timezone.as_deref();

    match response_insights::overview(&auth, project_id, days, timezone).await {
        Ok(overview) => {
            let projects = load_projects(&auth).await;
            let page_summaries = match response_insights::page_summaries(auth.workspace_id, &overview).await {
                Ok(summaries) => summaries,
                Err(error) => {
                    tracing::warn!(%error, "analytics page summaries could not be loaded");
                    Vec::new()
                }
            };
            let filters = response_insights::resolve_filters(project_id, days, timezone)?;
            Ok(render_index(overview, projects, filters, page_summaries, None))
        }
        Err(AppError::Forbidden) => Err(AppError::Forbidden.into()),
        Err(error @ (AppError::InvalidProject | AppError::OverviewUnavailable)) => {
            let keep_project = matches!(error, AppError::OverviewUnavailable);
            let projects = load_projects(&auth).await;
            let (overview, filters) = response_insights::fallback_snapshot(project_id, days, timezone, keep_project);
            Ok(render_index(
                overview,
                projects,
                filters,
                Vec::new(),
                Some(error.to_string()),
            ))
        }
        Err(error) => Err(error.into()),
    }
}
