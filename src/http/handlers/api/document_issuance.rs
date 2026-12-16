use laravel::auth::Authenticated;
use laravel::axum::body::Bytes;
use laravel::http::IntoResponse;
use laravel::prelude::*;

use crate::auth::Principal;
use crate::dto::document_issuance::{IssueDocumentRequest, SubmissionDocumentsViewDto};
use crate::http::handlers::document_support;
use crate::services::document_issuance;
use crate::support::parse_uuid;

pub async fn index(
    Authenticated(principal): Authenticated<Principal>,
    Params((asset, submission)): Params<(String, String)>,
) -> laravel::Result<Json<SubmissionDocumentsViewDto>> {
    let asset_id = parse_uuid(&asset)?;
    let submission_id = parse_uuid(&submission)?;
    let auth = principal.auth_user();
    Ok(Json(
        document_issuance::get_submission_documents(&auth, asset_id, submission_id).await?,
    ))
}

pub async fn store(
    Authenticated(principal): Authenticated<Principal>,
    Params((asset, submission)): Params<(String, String)>,
    body: Bytes,
) -> laravel::Result<Response> {
    let asset_id = parse_uuid(&asset)?;
    let submission_id = parse_uuid(&submission)?;
    let auth = principal.auth_user();
    let request: IssueDocumentRequest = document_support::decode_issue_request(body.as_ref())?;
    if document_support::is_docx_format(&request) {
        let download =
            document_issuance::issue_submission_document_docx(&auth, asset_id, submission_id, request).await?;
        return Ok(document_support::docx_file_response(
            &download.file_name,
            download.bytes,
            download.record_id,
        ));
    }
    let response = document_issuance::issue_submission_document(&auth, asset_id, submission_id, request).await?;
    Ok(Json(response).into_response())
}
