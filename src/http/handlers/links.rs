use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::ValidRequest;

use crate::auth::Principal;
use crate::dto::projects::ListProjectsInput;
use crate::dto::shortlinks::{AssetDetailDto, AssetQuery, CreateAssetRequest, QrQuery, UpdateDraftRequest};
use crate::http::handlers::shortlink_support;
use crate::services::{projects as project_service, shortlinks as shortlink_service};
use crate::support::errors::web_validation;
use crate::support::parse_uuid;

pub async fn index(
    Authenticated(principal): Authenticated<Principal>,
    Query(query): Query<AssetQuery>,
) -> laravel::Result<Page> {
    let auth = principal.auth_user();
    let list = shortlink_service::list_assets(&auth, query).await?;
    let projects = project_service::list(&auth, ListProjectsInput { include_archived: true }).await?;
    let abilities = shortlink_service::abilities(&auth);

    Ok(inertia::render(
        "Links/Index",
        props! {
            links => list.assets,
            selected => Option::<AssetDetailDto>::None,
            projects => projects.projects,
            abilities,
        },
    ))
}

pub async fn show(
    Authenticated(principal): Authenticated<Principal>,
    Params(link): Params<String>,
) -> laravel::Result<Page> {
    let link_id = parse_uuid(&link)?;
    let auth = principal.auth_user();
    let detail = shortlink_service::get_asset(&auth, link_id).await?;
    let list = shortlink_service::list_assets(
        &auth,
        AssetQuery {
            asset_type: None,
            project_id: None,
            status: None,
        },
    )
    .await?;
    let projects = project_service::list(&auth, ListProjectsInput { include_archived: true }).await?;
    let abilities = shortlink_service::abilities(&auth);

    Ok(inertia::render(
        "Links/Index",
        props! {
            links => list.assets,
            selected => detail,
            projects => projects.projects,
            abilities,
        },
    ))
}

pub async fn store(
    Authenticated(principal): Authenticated<Principal>,
    Valid(request): Valid<CreateAssetRequest>,
) -> laravel::Result<Redirect> {
    let auth = principal.auth_user();
    let detail = shortlink_service::create_asset(&auth, request)
        .await
        .map_err(web_validation)?;
    let link_id = detail.asset.id.to_string();

    inertia::flash("toast", "Link created.")?;

    Ok(redirect!(show, link_id))
}

pub async fn update_draft(
    Authenticated(principal): Authenticated<Principal>,
    Params(link): Params<String>,
    input: ValidRequest<UpdateDraftRequest>,
) -> laravel::Result<Redirect> {
    let link_id = parse_uuid(&link)?;
    let auth = principal.auth_user();
    let (mut request, raw_request) = input.into_parts();
    shortlink_support::apply_explicit_clears(&raw_request, &mut request);
    shortlink_service::update_draft(&auth, link_id, request)
        .await
        .map_err(web_validation)?;

    inertia::flash("toast", "Draft saved.")?;

    Ok(redirect!(show, link_id.to_string()))
}

pub async fn publish(
    Authenticated(principal): Authenticated<Principal>,
    Params(link): Params<String>,
) -> laravel::Result<Redirect> {
    let link_id = parse_uuid(&link)?;
    let auth = principal.auth_user();
    shortlink_service::publish_asset(&auth, link_id)
        .await
        .map_err(web_validation)?;

    inertia::flash("toast", "Link published.")?;

    Ok(redirect!(show, link_id.to_string()))
}

pub async fn deactivate(
    Authenticated(principal): Authenticated<Principal>,
    Params(link): Params<String>,
) -> laravel::Result<Redirect> {
    let link_id = parse_uuid(&link)?;
    let auth = principal.auth_user();
    shortlink_service::deactivate_asset(&auth, link_id)
        .await
        .map_err(web_validation)?;

    inertia::flash("toast", "Link deactivated.")?;

    Ok(redirect!(show, link_id.to_string()))
}

pub async fn qr(
    Authenticated(principal): Authenticated<Principal>,
    Params(link): Params<String>,
    Query(query): Query<QrQuery>,
    request: Request,
) -> laravel::Result<Response> {
    let link_id = parse_uuid(&link)?;
    let auth = principal.auth_user();
    let detail = shortlink_service::get_asset(&auth, link_id).await?;
    let (host, tls) = shortlink_support::request_host_and_tls(&request);
    let base = laravel::config().app.url.clone();
    let url = shortlink_service::resolve_public_url(Some(&base), &host, tls, &detail.asset.slug);
    let title = if detail.asset.title.trim().is_empty() {
        detail.asset.slug.as_str()
    } else {
        detail.asset.title.as_str()
    };
    Ok(shortlink_support::render_qr_response(
        &url,
        title,
        &detail.asset.slug,
        &query,
    )?)
}
