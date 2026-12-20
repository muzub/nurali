use laravel::auth::Authenticated;
use laravel::axum::body::Bytes;
use laravel::http::Created;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::Valid;

use crate::auth::{PERM_APPROVE, PERM_RESPONSES, Principal};
use crate::dto::clarifications::{ReviewStateDto, StaffClarificationDto};
use crate::dto::discussion::{
    AccessListDto, AccessListQuery, DiscussionActionRequest, DiscussionAttachmentDto, DiscussionMentionDto,
    DiscussionThreadDto, IssueDiscussionLinkRequest, WhatsAppIntentRequest,
};
use crate::dto::pages::{
    AddNoteRequest, ResponseAbilitiesDto, ResponsesPageQuery, ReviewActionRequest, SubmissionDto, SubmissionListDto,
    SubmissionListQuery, SubmissionNoteDto,
};
use crate::http::handlers::api::discussion::DiscussionUploadForm;
use crate::http::handlers::clarification_support::clarification_file_response;
use crate::http::handlers::discussion_support::discussion_file_response;
use crate::http::handlers::master_data_support::decode_json;
use crate::services::clarifications as clarification_service;
use crate::services::discussion as discussion_service;
use crate::services::discussion_access as discussion_access_service;
use crate::services::discussion_links as discussion_links_service;
use crate::services::pages as page_service;
use crate::services::submission_notes;
use crate::services::tickets as ticket_service;
use crate::support::errors::web_validation;
use crate::support::parse_uuid;

pub async fn index(
    Authenticated(principal): Authenticated<Principal>,
    Query(query): Query<ResponsesPageQuery>,
) -> laravel::Result<Page> {
    let auth = principal.auth_user();
    page_service::ensure_responses_permission(&auth)?;
    let pages = page_service::list_pages(&auth).await?.pages;
    let selected_page_id = match query
        .page
        .as_deref()
        .or(query.asset.as_deref())
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        Some(raw) => Some(parse_uuid(raw)?),
        None => None,
    };

    let (list, selected): (SubmissionListDto, Option<SubmissionDto>) = if let Some(page_id) = selected_page_id {
        let list = page_service::list_submissions(
            &auth,
            page_id,
            SubmissionListQuery {
                page: Some(query.page_no.unwrap_or(1)),
                limit: Some(20),
                status: None,
            },
        )
        .await?;
        let selected = match query
            .submission
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            Some(raw) => Some(page_service::get_submission(&auth, page_id, parse_uuid(raw)?).await?),
            None => None,
        };
        (list, selected)
    } else {
        (
            SubmissionListDto {
                submissions: Vec::new(),
                page: 1,
                limit: 20,
                total: 0,
                total_pages: 1,
            },
            None,
        )
    };

    let pagination = serde_json::json!({
        "page": list.page,
        "limit": list.limit,
        "total": list.total,
        "total_pages": list.total_pages,
    });
    let abilities = ResponseAbilitiesDto {
        review: auth.has_permission(PERM_RESPONSES),
        decide: auth.has_permission(PERM_APPROVE),
    };
    let mut clarifications: Vec<StaffClarificationDto> = Vec::new();
    let mut clarification_stage_tags = Vec::new();
    let mut discussion: Option<DiscussionThreadDto> = None;
    let mut discussion_mentions: Vec<DiscussionMentionDto> = Vec::new();
    let mut notes: Option<Vec<SubmissionNoteDto>> = None;
    let mut review_state: Option<ReviewStateDto> = None;
    if let (Some(page_id), Some(selected_submission)) = (selected_page_id, selected.as_ref()) {
        if abilities.decide {
            match submission_notes::list_notes(auth.workspace_id, page_id, selected_submission.id).await {
                Ok(list) => notes = Some(list),
                Err(error) => tracing::warn!(%error, "submission notes could not be loaded for responses page"),
            }
        }
        match clarification_service::list_clarifications(&auth, page_id, selected_submission.id).await {
            Ok(list) => clarifications = list.clarifications,
            Err(error) => tracing::warn!(%error, "clarifications could not be loaded for responses page"),
        }
        if abilities.review {
            match clarification_service::get_review_state(&auth, page_id, selected_submission.id).await {
                Ok(state) => review_state = Some(state),
                Err(error) => tracing::warn!(%error, "review state could not be loaded for responses page"),
            }
        }
        if let Ok(catalog) = ticket_service::list_stage_tags(&auth, page_id).await {
            clarification_stage_tags = catalog.tags.into_iter().filter(|tag| tag.active).collect();
        }
        match discussion_service::list_thread(&auth, page_id, selected_submission.id, None, None).await {
            Ok(thread) => discussion = Some(thread),
            Err(error) => tracing::warn!(%error, "discussion could not be loaded for responses page"),
        }
        if let Ok(candidates) = discussion_service::mention_candidates(&auth, page_id).await {
            discussion_mentions = candidates;
        }
    }
    let clarification_can_create = auth.has_permission(PERM_RESPONSES) && auth.has_permission(PERM_APPROVE);

    Ok(inertia::render(
        "Responses/Index",
        props! {
            pages,
            selected_page_id,
            submissions => list.submissions,
            pagination,
            selected,
            abilities,
            clarifications,
            clarification_stage_tags,
            clarification_can_create,
            discussion,
            discussion_mentions,
            notes,
            review_state,
        },
    ))
}

pub async fn store_note(
    Authenticated(principal): Authenticated<Principal>,
    Params((asset, submission)): Params<(String, String)>,
    body: Bytes,
) -> laravel::Result<Redirect> {
    let asset_id = parse_uuid(&asset)?;
    let submission_id = parse_uuid(&submission)?;
    let auth = principal.auth_user();
    let request: AddNoteRequest = if body.is_empty() {
        AddNoteRequest::default()
    } else {
        serde_json::from_slice(body.as_ref()).map_err(|_| web_validation(crate::support::AppError::InvalidBody))?
    };
    submission_notes::add_note(&auth, asset_id, submission_id, request)
        .await
        .map_err(web_validation)?;
    inertia::flash("toast", "Catatan ditambahkan.")?;
    Ok(Redirect::to(format!(
        "/responses?page={asset_id}&submission={submission_id}"
    )))
}

pub async fn store_clarification(
    Authenticated(principal): Authenticated<Principal>,
    Params((asset, submission)): Params<(String, String)>,
    body: Bytes,
) -> laravel::Result<Redirect> {
    let asset_id = parse_uuid(&asset)?;
    let submission_id = parse_uuid(&submission)?;
    let auth = principal.auth_user();
    let request = clarification_service::decode_create_clarification_request(body.as_ref()).map_err(web_validation)?;
    let created = clarification_service::create_clarification(&auth, asset_id, submission_id, request)
        .await
        .map_err(web_validation)?;

    inertia::flash("toast", "Permintaan klarifikasi dibuat.")?;
    inertia::flash("clarification_link", created.link)?;
    inertia::flash("clarification_token", created.token)?;

    Ok(Redirect::to(format!(
        "/responses?page={asset_id}&submission={submission_id}"
    )))
}

pub async fn discussion_upload(
    Authenticated(principal): Authenticated<Principal>,
    Params((asset, submission)): Params<(String, String)>,
    Valid(form): Valid<DiscussionUploadForm>,
) -> laravel::Result<Created<DiscussionAttachmentDto>> {
    let asset_id = parse_uuid(&asset)?;
    let submission_id = parse_uuid(&submission)?;
    let Some(file) = form.file else {
        return Err(crate::support::AppError::ClarificationInvalidFile.into());
    };
    let auth = principal.auth_user();
    let created = discussion_service::upload_attachment(&auth, asset_id, submission_id, file).await?;
    Ok(Created(created))
}

pub async fn discussion_attachment(
    Authenticated(principal): Authenticated<Principal>,
    Params((asset, submission, file)): Params<(String, String, String)>,
) -> laravel::Result<Response> {
    let asset_id = parse_uuid(&asset)?;
    let submission_id = parse_uuid(&submission)?;
    let auth = principal.auth_user();
    let (file, bytes) = discussion_service::download_staff_attachment(&auth, asset_id, submission_id, &file).await?;
    Ok(discussion_file_response(&file, bytes))
}

pub async fn discussion_action(
    Authenticated(principal): Authenticated<Principal>,
    Params((asset, submission)): Params<(String, String)>,
    body: Bytes,
) -> laravel::Result<Redirect> {
    let asset_id = parse_uuid(&asset)?;
    let submission_id = parse_uuid(&submission)?;
    let auth = principal.auth_user();
    let request: DiscussionActionRequest =
        serde_json::from_slice(body.as_ref()).map_err(|_| web_validation(crate::support::AppError::InvalidBody))?;
    discussion_service::perform_action(&auth, asset_id, submission_id, request)
        .await
        .map_err(web_validation)?;
    inertia::flash("toast", "Pesan diskusi dikirim.")?;
    Ok(Redirect::to(format!(
        "/responses?page={asset_id}&submission={submission_id}"
    )))
}

pub async fn discussion_read(
    Authenticated(principal): Authenticated<Principal>,
    Params((asset, submission)): Params<(String, String)>,
) -> laravel::Result<Redirect> {
    let asset_id = parse_uuid(&asset)?;
    let submission_id = parse_uuid(&submission)?;
    let auth = principal.auth_user();
    discussion_service::mark_read(&auth, asset_id, submission_id)
        .await
        .map_err(web_validation)?;
    Ok(Redirect::to(format!(
        "/responses?page={asset_id}&submission={submission_id}"
    )))
}

pub async fn discussion_link(
    Authenticated(principal): Authenticated<Principal>,
    Params((asset, submission)): Params<(String, String)>,
    body: Bytes,
) -> laravel::Result<Redirect> {
    let asset_id = parse_uuid(&asset)?;
    let submission_id = parse_uuid(&submission)?;
    let auth = principal.auth_user();
    let request: IssueDiscussionLinkRequest =
        serde_json::from_slice(body.as_ref()).map_err(|_| web_validation(crate::support::AppError::InvalidBody))?;
    let issued = discussion_links_service::issue_link(&auth, asset_id, submission_id, request)
        .await
        .map_err(web_validation)?;
    inertia::flash(
        "toast",
        if issued.reused {
            "Tautan diskusi petugas digunakan ulang."
        } else {
            "Tautan diskusi petugas dibuat."
        },
    )?;
    inertia::flash("discussion_link", issued.link)?;
    Ok(Redirect::to(format!(
        "/responses?page={asset_id}&submission={submission_id}"
    )))
}

pub async fn access_list(
    Authenticated(principal): Authenticated<Principal>,
    Params((asset, submission)): Params<(String, String)>,
    Query(query): Query<AccessListQuery>,
) -> laravel::Result<Json<AccessListDto>> {
    let asset_id = parse_uuid(&asset)?;
    let submission_id = parse_uuid(&submission)?;
    let auth = principal.auth_user();
    Ok(Json(
        discussion_access_service::response_access_list(&auth, asset_id, submission_id, query).await?,
    ))
}

pub async fn whatsapp_intent(
    Authenticated(principal): Authenticated<Principal>,
    Params((asset, submission)): Params<(String, String)>,
    body: Bytes,
) -> laravel::Result<Redirect> {
    let asset_id = parse_uuid(&asset)?;
    let submission_id = parse_uuid(&submission)?;
    let auth = principal.auth_user();
    let request: WhatsAppIntentRequest =
        serde_json::from_slice(body.as_ref()).map_err(|_| web_validation(crate::support::AppError::InvalidBody))?;
    let response = discussion_service::record_whatsapp_intent(&auth, asset_id, submission_id, request)
        .await
        .map_err(web_validation)?;
    inertia::flash("toast", "Tautan WhatsApp disiapkan.")?;
    inertia::flash("discussion_whatsapp_link", response.link)?;
    Ok(Redirect::to(format!(
        "/responses?page={asset_id}&submission={submission_id}"
    )))
}

pub async fn clarification_file(
    Authenticated(principal): Authenticated<Principal>,
    Params((asset, submission, file)): Params<(String, String, String)>,
) -> laravel::Result<Response> {
    let asset_id = parse_uuid(&asset)?;
    let submission_id = parse_uuid(&submission)?;
    let file_id = laravel::str::Uuid::parse_str(file.trim()).map_err(|_| crate::support::AppError::InvalidFileId)?;
    let auth = principal.auth_user();
    let (file, bytes) =
        clarification_service::download_staff_clarification_file(&auth, asset_id, submission_id, file_id).await?;
    Ok(clarification_file_response(&file, bytes))
}

pub async fn update_status(
    Authenticated(principal): Authenticated<Principal>,
    Params(submission): Params<String>,
    body: Bytes,
) -> laravel::Result<Redirect> {
    let submission_id = parse_uuid(&submission)?;
    let auth = principal.auth_user();
    page_service::ensure_responses_permission(&auth)?;
    let request: ReviewActionRequest = decode_json(body.as_ref()).map_err(web_validation)?;
    let updated = page_service::review_submission_by_id(&auth, submission_id, request)
        .await
        .map_err(web_validation)?;

    inertia::flash("toast", "Submission updated.")?;

    Ok(Redirect::to(format!(
        "/responses?page={}&submission={}",
        updated.asset_id, updated.id
    )))
}
