use laravel::db;
use laravel::str::Uuid;
use laravel::time::Timestamp;

use crate::auth::{AuthUser, PERM_APPROVE, PERM_RESPONSES};
use crate::dto::pages::{AddNoteRequest, SubmissionNoteDto};
use crate::services::workspace_settings;
use crate::support::AppError;

#[derive(db::FromRow)]
struct AssetScopeRow {
    project_id: Option<Uuid>,
}

#[derive(db::FromRow)]
struct NoteRow {
    id: Uuid,
    submission_id: Uuid,
    author_id: Option<Uuid>,
    author_name: Option<String>,
    note: String,
    audience: String,
    created_at: Timestamp,
}

fn note_dto(row: NoteRow) -> SubmissionNoteDto {
    let author_name = row
        .author_name
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "Petugas".to_owned());
    SubmissionNoteDto {
        id: row.id,
        submission_id: row.submission_id,
        author_id: row.author_id,
        author_name,
        note: row.note,
        audience: if row.audience.trim().is_empty() {
            "internal".to_owned()
        } else {
            row.audience
        },
        created_at: row.created_at,
    }
}

async fn ensure_submission_scope(auth: &AuthUser, asset_id: Uuid, submission_id: Uuid) -> Result<(), AppError> {
    if !workspace_settings::is_feature_enabled(auth.workspace_id, "pages").await? {
        return Err(AppError::Forbidden);
    }
    let workspace_id = auth.workspace_id;
    let asset: Option<AssetScopeRow> = db::query!(
        "SELECT project_id FROM assets
         WHERE id = {asset_id} AND workspace_id = {workspace_id} AND type = 'page' AND deleted_at IS NULL"
    )
    .select_one_as::<AssetScopeRow>()
    .await?;
    let Some(asset) = asset else {
        return Err(AppError::AssetNotFound);
    };
    if let Some(project_id) = asset.project_id
        && !auth.can_access_project(project_id)
    {
        return Err(AppError::Forbidden);
    }
    let exists: Option<bool> = db::query!(
        "SELECT EXISTS(
            SELECT 1 FROM submissions
            WHERE id = {submission_id} AND asset_id = {asset_id} AND workspace_id = {workspace_id}
         ) AS exists"
    )
    .select_one_as::<bool>()
    .await?;
    if !exists.unwrap_or(false) {
        return Err(AppError::SubmissionNotFound);
    }
    Ok(())
}

async fn load_author_name(user_id: Uuid) -> String {
    let name: Option<String> = db::query!("SELECT name FROM users WHERE id = {user_id}")
        .select_one_as::<String>()
        .await
        .ok()
        .flatten();
    name.map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "Petugas".to_owned())
}

pub async fn add_note(
    auth: &AuthUser,
    asset_id: Uuid,
    submission_id: Uuid,
    input: AddNoteRequest,
) -> Result<SubmissionNoteDto, AppError> {
    if !(auth.has_permission(PERM_RESPONSES) && auth.has_permission(PERM_APPROVE)) {
        return Err(AppError::Forbidden);
    }
    ensure_submission_scope(auth, asset_id, submission_id).await?;
    let note = input.note.unwrap_or_default().trim().to_owned();
    if note.is_empty() {
        return Err(AppError::AddNoteFailed);
    }
    let id = laravel::str::uuid7();
    let workspace_id = auth.workspace_id;
    let author_id = auth.id;
    let now = laravel::now().timestamp();
    let inserted = db::query!(
        "INSERT INTO submission_notes
         (id, workspace_id, asset_id, submission_id, author_id, audience, note, created_at)
         VALUES ({id}, {workspace_id}, {asset_id}, {submission_id}, {author_id}, 'internal', {note}, {now})"
    )
    .insert()
    .await;
    if let Err(error) = inserted {
        tracing::warn!(%error, "submission note could not be saved");
        return Err(AppError::AddNoteFailed);
    }
    let author_name = load_author_name(author_id).await;
    Ok(SubmissionNoteDto {
        id,
        submission_id,
        author_id: Some(author_id),
        author_name,
        note,
        audience: "internal".to_owned(),
        created_at: now,
    })
}

/// Returns private staff notes oldest first. Callers must enforce authorization.
pub async fn list_notes(
    workspace_id: Uuid,
    asset_id: Uuid,
    submission_id: Uuid,
) -> Result<Vec<SubmissionNoteDto>, AppError> {
    let rows: Vec<NoteRow> = db::query!(
        "SELECT n.id, n.submission_id, n.author_id, u.name AS author_name, n.note, n.audience, n.created_at
         FROM submission_notes n
         LEFT JOIN users u ON u.id = n.author_id
         WHERE n.workspace_id = {workspace_id} AND n.asset_id = {asset_id} AND n.submission_id = {submission_id}
         ORDER BY n.created_at ASC, n.id ASC"
    )
    .select_as::<NoteRow>()
    .await?;
    Ok(rows.into_iter().map(note_dto).collect())
}
