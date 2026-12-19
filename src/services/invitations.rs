use std::collections::BTreeMap;

use laravel::db;
use laravel::hash;
use laravel::str::Uuid;
use laravel::time::{Dates, Timestamp, ToSpan};
use sha2::{Digest, Sha256};

use crate::auth::{AuthUser, PERM_USERS};
use crate::dto::invitations::{
    AcceptInvitationRequest, AcceptInvitationResponse, CreateInvitationRequest, CreateInvitationResponse,
    InvitationAbilitiesDto, InvitationDto, InvitationListDto, PublicInvitationDto,
};
use crate::dto::message_templates::TemplateDto;
use crate::dto::notifications::EnqueueEmailInput;
use crate::services::workspace_users::{DEFAULT_USER_COLOR, can_assign_role, find_role_permissions};
use crate::services::{audit, message_templates, notifications};
use crate::support::AppError;

pub const DEFAULT_INVITATION_ROLE: &str = "content_editor";
pub const INVITATION_LIFETIME_HOURS: i64 = 24;
pub const PURPOSE_INVITATION: &str = "invitation";

const MAX_PASSWORD_BYTES: usize = 72;

#[derive(db::FromRow)]
struct InvitationRow {
    id: Uuid,
    workspace_id: Uuid,
    workspace_name: String,
    email: String,
    role_id: String,
    role_name: String,
    project_ids: String,
    invited_by: Option<Uuid>,
    invited_by_name: String,
    expires_at: Timestamp,
    accepted_at: Option<Timestamp>,
    created_at: Timestamp,
}

#[derive(db::FromRow)]
struct LockedInvitationRow {
    id: Uuid,
    workspace_id: Uuid,
    workspace_name: String,
    email: String,
    role_id: String,
    project_ids: String,
    status: String,
    expires_at: Timestamp,
}

#[derive(db::FromRow)]
struct ExistingUserRow {
    id: Uuid,
    name: String,
}

#[derive(db::FromRow)]
struct PublicInvitationRow {
    email: String,
    workspace_name: String,
    role_name: String,
    expires_at: Timestamp,
}

enum AcceptOutcome {
    Accepted {
        response: AcceptInvitationResponse,
        invitation_id: Uuid,
    },
    Rejected(AppError),
}

pub fn abilities(auth: &AuthUser) -> InvitationAbilitiesDto {
    InvitationAbilitiesDto {
        create: auth.has_permission(PERM_USERS),
    }
}

pub fn generate_invitation_token() -> String {
    let mut token = String::with_capacity(64);
    for _ in 0..2 {
        token.push_str(&laravel::str::uuid().to_string().replace('-', ""));
    }
    token
}

pub fn hash_invitation_token(token: &str) -> String {
    hex::encode(Sha256::digest(token.trim().as_bytes()))
}

async fn enqueue_invitation_email(auth: &AuthUser, invitation: &InvitationDto, token: &str, resent: bool) {
    let recipient = invitation.email.trim().to_ascii_lowercase();
    if !notifications::validate_email(&recipient) {
        return;
    }
    let workspace_name = invitation.workspace_name.trim();
    let role_name = invitation.role_name.trim();
    let invited_by_name = invitation.invited_by_name.trim();
    let inviter = if invited_by_name.is_empty() {
        "Admin"
    } else {
        invited_by_name
    };
    let activation_url = notifications::absolute_app_url(&format!("/activate/{}", token.trim()));
    let expires_at = invitation.expires_at.format("%Y-%m-%d %H:%M:%S UTC");
    let templates = message_templates::templates_for_workspace(auth.workspace_id).await;
    let template = templates
        .into_iter()
        .find(|template| template.group == "invitation" || template.id == "invitation")
        .or_else(|| {
            message_templates::stock_templates()
                .into_iter()
                .find(|template| template.group == "invitation")
        })
        .unwrap_or(TemplateDto {
            id: "invitation".to_owned(),
            group: "invitation".to_owned(),
            name: "Undangan workspace".to_owned(),
            subject: "Undangan bergabung dengan {{workspace_name}}".to_owned(),
            body: "Halo,\n\n{{inviter_name}} mengundang Anda bergabung dengan workspace {{workspace_name}} sebagai {{role_name}}.\n\nAktifkan akun Anda melalui tautan berikut:\n{{invite_url}}\n\nUndangan berlaku sampai {{expires_at}}.\n\nJika Anda tidak merasa diundang, abaikan email ini.".to_owned(),
        });
    let mut values = BTreeMap::new();
    values.insert("workspace_name".to_owned(), workspace_name.to_owned());
    values.insert("inviter_name".to_owned(), inviter.to_owned());
    values.insert("role_name".to_owned(), role_name.to_owned());
    values.insert("invite_url".to_owned(), activation_url.clone());
    values.insert("expires_at".to_owned(), expires_at.clone());
    let mut rendered_subject = message_templates::render_subject(&template.subject, &values);
    if resent {
        if let Some(rest) = rendered_subject.strip_prefix("Undangan") {
            rendered_subject = format!("Pengingat undangan{rest}");
        } else if !rendered_subject.to_ascii_lowercase().starts_with("pengingat") {
            rendered_subject = format!("Pengingat undangan: {rendered_subject}");
        }
    }
    let subject = notifications::sanitize_subject(&rendered_subject);
    let mut body_text = message_templates::render_body(&template.id, &template.body, &values);
    if body_text.trim().is_empty() {
        body_text = format!(
            "Halo,\n\n{inviter} mengundang Anda bergabung dengan workspace {workspace_name} sebagai {role_name}.\n\nAktifkan akun Anda melalui tautan berikut:\n{activation_url}\n\nUndangan berlaku sampai {expires_at}.\n\nJika Anda tidak merasa diundang, abaikan email ini."
        );
    }
    let input = EnqueueEmailInput {
        recipient,
        subject,
        body_html: message_templates::render_email_html(&body_text),
        body_text: Some(body_text),
        purpose: Some(PURPOSE_INVITATION.to_owned()),
    };
    if let Err(error) = notifications::enqueue_for_workspace(auth.workspace_id, Some(auth.id), input).await {
        tracing::warn!(%error, "invitation email could not be enqueued");
    }
}

pub async fn list_invitations(auth: &AuthUser) -> Result<InvitationListDto, AppError> {
    if !auth.has_permission(PERM_USERS) {
        return Err(AppError::Forbidden);
    }

    let workspace_id = auth.workspace_id;
    let now = laravel::now().timestamp();
    let rows = db::query!(
        "SELECT i.id, i.workspace_id, w.name AS workspace_name, i.email, i.role_id,
                COALESCE(r.name, i.role_id) AS role_name,
                COALESCE(i.project_ids, '[]'::jsonb)::text AS project_ids,
                i.invited_by, COALESCE(u.name, '') AS invited_by_name,
                i.expires_at, i.accepted_at, i.created_at
         FROM workspace_invitations i
         JOIN workspaces w ON w.id = i.workspace_id
         LEFT JOIN roles r ON r.id = i.role_id
         LEFT JOIN users u ON u.id = i.invited_by
         WHERE i.workspace_id = {workspace_id}
           AND i.status = 'pending'
           AND i.expires_at > {now}
         ORDER BY i.created_at DESC, i.id DESC"
    )
    .select_as::<InvitationRow>()
    .await?;

    Ok(InvitationListDto {
        invitations: rows.into_iter().map(InvitationRow::into_dto).collect(),
    })
}

pub async fn create_invitation(
    auth: &AuthUser,
    request: CreateInvitationRequest,
) -> Result<CreateInvitationResponse, AppError> {
    if !auth.has_permission(PERM_USERS) {
        return Err(AppError::Forbidden);
    }

    let email = normalize_invitation_email(request.email.as_deref().unwrap_or_default())?;
    let raw_role_id = request.role_id.as_deref().unwrap_or_default().trim();
    let role_id = if raw_role_id.is_empty() {
        DEFAULT_INVITATION_ROLE.to_owned()
    } else {
        raw_role_id.to_owned()
    };
    let workspace_id = auth.workspace_id;
    let role_permissions = find_role_permissions(workspace_id, &role_id)
        .await?
        .ok_or_else(|| AppError::InvalidInvitation("role not found".to_owned()))?;
    can_assign_role(auth, &role_id, &role_permissions)?;

    let project_ids = validate_project_ids(workspace_id, request.project_ids.as_deref().unwrap_or_default()).await?;

    let is_member: Option<bool> = db::query!(
        "SELECT EXISTS(
            SELECT 1 FROM memberships m
            JOIN users u ON u.id = m.user_id
            WHERE m.workspace_id = {workspace_id} AND lower(u.email) = {email}
         ) AS exists"
    )
    .select_one_as::<bool>()
    .await?;
    if is_member.unwrap_or(false) {
        return Err(AppError::InvalidInvitation(
            "email is already a member of this workspace".to_owned(),
        ));
    }

    let now = laravel::now().timestamp();
    let has_pending: Option<bool> = db::query!(
        "SELECT EXISTS(
            SELECT 1 FROM workspace_invitations
            WHERE workspace_id = {workspace_id}
              AND lower(email) = {email}
              AND status = 'pending'
              AND expires_at > {now}
         ) AS exists"
    )
    .select_one_as::<bool>()
    .await?;
    if has_pending.unwrap_or(false) {
        return Err(AppError::InvalidInvitation(
            "an invitation for this email is already pending".to_owned(),
        ));
    }

    let invitation_id = laravel::str::uuid7();
    let token = generate_invitation_token();
    let token_hash = hash_invitation_token(&token);
    let expires_at = laravel::now().plus(INVITATION_LIFETIME_HOURS.hours()).timestamp();
    let project_ids_json =
        serde_json::to_string(&project_ids).map_err(|error| AppError::Internal(error.to_string()))?;
    let invited_by = auth.id;

    db::query!(
        "INSERT INTO workspace_invitations
         (id, workspace_id, email, role_id, project_ids, token_hash, status, invited_by, expires_at, created_at,
          updated_at)
         VALUES ({invitation_id}, {workspace_id}, {email}, {role_id}, {project_ids_json}::jsonb, {token_hash},
                 'pending', {invited_by}, {expires_at}, clock_timestamp(), clock_timestamp())"
    )
    .insert()
    .await?;

    let invitation = load_invitation(workspace_id, invitation_id)
        .await?
        .ok_or(AppError::InvitationNotFound)?;
    let _ = audit::record_for(
        auth,
        "invitation_created",
        "invitation",
        &invitation.id.to_string(),
        serde_json::json!({ "email": email, "role_id": role_id }),
    )
    .await;
    enqueue_invitation_email(auth, &invitation, &token, false).await;

    Ok(CreateInvitationResponse { invitation, token })
}

pub async fn resend_invitation(auth: &AuthUser, invitation_id: Uuid) -> Result<CreateInvitationResponse, AppError> {
    if !auth.has_permission(PERM_USERS) {
        return Err(AppError::Forbidden);
    }

    let workspace_id = auth.workspace_id;
    let status: Option<String> = db::query!(
        "SELECT status FROM workspace_invitations
         WHERE id = {invitation_id} AND workspace_id = {workspace_id}"
    )
    .select_one_as()
    .await?;
    let Some(status) = status else {
        return Err(AppError::InvitationNotFound);
    };
    if status != "pending" {
        return Err(AppError::InvitationNotPending);
    }

    let token = generate_invitation_token();
    let token_hash = hash_invitation_token(&token);
    let expires_at = laravel::now().plus(INVITATION_LIFETIME_HOURS.hours()).timestamp();
    let updated: Option<Uuid> = db::query!(
        "UPDATE workspace_invitations
         SET token_hash = {token_hash}, expires_at = {expires_at}, updated_at = clock_timestamp()
         WHERE id = {invitation_id} AND workspace_id = {workspace_id} AND status = 'pending'
         RETURNING id"
    )
    .update_returning_as::<Uuid>()
    .await?;
    if updated.is_none() {
        return Err(AppError::InvitationNotPending);
    }

    let invitation = load_invitation(workspace_id, invitation_id)
        .await?
        .ok_or(AppError::InvitationNotFound)?;
    let _ = audit::record_for(
        auth,
        "invitation_resent",
        "invitation",
        &invitation.id.to_string(),
        serde_json::json!({}),
    )
    .await;
    enqueue_invitation_email(auth, &invitation, &token, true).await;

    Ok(CreateInvitationResponse { invitation, token })
}

pub async fn revoke_invitation(auth: &AuthUser, invitation_id: Uuid) -> Result<(), AppError> {
    if !auth.has_permission(PERM_USERS) {
        return Err(AppError::Forbidden);
    }

    let workspace_id = auth.workspace_id;
    let status: Option<String> = db::query!(
        "SELECT status FROM workspace_invitations
         WHERE id = {invitation_id} AND workspace_id = {workspace_id}"
    )
    .select_one_as()
    .await?;
    let Some(status) = status else {
        return Err(AppError::InvitationNotFound);
    };
    if status != "pending" {
        return Err(AppError::InvitationNotPending);
    }

    let updated: Option<Uuid> = db::query!(
        "UPDATE workspace_invitations
         SET status = 'revoked', updated_at = clock_timestamp()
         WHERE id = {invitation_id} AND workspace_id = {workspace_id} AND status = 'pending'
         RETURNING id"
    )
    .update_returning_as::<Uuid>()
    .await?;
    if updated.is_none() {
        return Err(AppError::InvitationNotPending);
    }

    let _ = audit::record_for(
        auth,
        "invitation_revoked",
        "invitation",
        &invitation_id.to_string(),
        serde_json::json!({}),
    )
    .await;

    Ok(())
}

pub async fn get_public_invitation(token: &str) -> Result<PublicInvitationDto, AppError> {
    let token = token.trim();
    if token.is_empty() {
        return Err(AppError::InvitationTokenRequired);
    }

    let token_hash = hash_invitation_token(token);
    let now = laravel::now().timestamp();
    let row: Option<PublicInvitationRow> = db::query!(
        "SELECT i.email, w.name AS workspace_name, COALESCE(r.name, i.role_id) AS role_name, i.expires_at
         FROM workspace_invitations i
         JOIN workspaces w ON w.id = i.workspace_id
         LEFT JOIN roles r ON r.id = i.role_id
         WHERE i.token_hash = {token_hash}
           AND i.status = 'pending'
           AND i.expires_at > {now}"
    )
    .select_one_as::<PublicInvitationRow>()
    .await?;
    let Some(row) = row else {
        return Err(AppError::InvitationNotFound);
    };

    let email = row.email.trim().to_lowercase();
    let existing_account: Option<bool> =
        db::query!("SELECT EXISTS(SELECT 1 FROM users WHERE lower(email) = {email}) AS exists")
            .select_one_as::<bool>()
            .await?;

    Ok(PublicInvitationDto {
        existing_account: existing_account.unwrap_or(false),
        valid: true,
        email,
        workspace_name: row.workspace_name,
        role_name: row.role_name,
        expires_at: row.expires_at,
    })
}

pub async fn accept_invitation(
    token: &str,
    request: AcceptInvitationRequest,
) -> Result<AcceptInvitationResponse, AppError> {
    let token = token.trim();
    if token.is_empty() {
        return Err(AppError::InvitationTokenRequired);
    }

    let token_hash = hash_invitation_token(token);
    let AcceptInvitationRequest { name, password } = request;
    let password = password.unwrap_or_default();

    let outcome = db::transaction(async |_| {
        let locked: Option<LockedInvitationRow> = db::query!(
            "SELECT i.id, i.workspace_id, w.name AS workspace_name, i.email, i.role_id,
                    COALESCE(i.project_ids, '[]'::jsonb)::text AS project_ids, i.status, i.expires_at
             FROM workspace_invitations i
             JOIN workspaces w ON w.id = i.workspace_id
             WHERE i.token_hash = {token_hash}
             FOR UPDATE OF i"
        )
        .select_one_as::<LockedInvitationRow>()
        .await?;
        let Some(invitation) = locked else {
            return Ok(AcceptOutcome::Rejected(AppError::InvitationNotFound));
        };

        match invitation.status.as_str() {
            "accepted" => {
                return Ok(AcceptOutcome::Rejected(AppError::AcceptFailed(
                    "invitation has already been accepted".to_owned(),
                )));
            }
            "revoked" => {
                return Ok(AcceptOutcome::Rejected(AppError::AcceptFailed(
                    "invitation has been revoked".to_owned(),
                )));
            }
            "pending" => {}
            _ => {
                return Ok(AcceptOutcome::Rejected(AppError::AcceptFailed(
                    "invitation is no longer valid".to_owned(),
                )));
            }
        }

        if invitation.expires_at <= laravel::now().timestamp() {
            return Ok(AcceptOutcome::Rejected(AppError::AcceptFailed(
                "invitation has expired".to_owned(),
            )));
        }

        if password.is_empty() {
            return Ok(AcceptOutcome::Rejected(AppError::AcceptFailed(
                "password is required".to_owned(),
            )));
        }
        if password.len() < 8 {
            return Ok(AcceptOutcome::Rejected(AppError::AcceptFailed(
                "password must be at least 8 characters long".to_owned(),
            )));
        }
        if password.len() > MAX_PASSWORD_BYTES {
            return Ok(AcceptOutcome::Rejected(AppError::AcceptFailed(
                "password may not be greater than 72 bytes".to_owned(),
            )));
        }

        let workspace_id = invitation.workspace_id;
        let invitation_id = invitation.id;
        let email = invitation.email.trim().to_lowercase();
        let existing_user: Option<ExistingUserRow> = db::query!(
            "SELECT id, name FROM users
             WHERE lower(email) = {email}
             ORDER BY created_at ASC, id ASC
             LIMIT 1"
        )
        .select_one_as::<ExistingUserRow>()
        .await?;

        let (user_id, user_name) = if let Some(existing) = existing_user {
            let user_id = existing.id;
            let stored_hash: Option<String> =
                db::query!("SELECT password_hash FROM password_credentials WHERE user_id = {user_id}")
                    .select_one_as()
                    .await?;
            let Some(stored_hash) = stored_hash.filter(|value| !value.trim().is_empty()) else {
                return Ok(AcceptOutcome::Rejected(AppError::InvitationAuthRequired));
            };
            if !hash::check(&password, stored_hash.as_str()).await {
                return Ok(AcceptOutcome::Rejected(AppError::InvitationAuthRequired));
            }

            let already_member: Option<bool> = db::query!(
                "SELECT EXISTS(
                    SELECT 1 FROM memberships WHERE workspace_id = {workspace_id} AND user_id = {user_id}
                 ) AS exists"
            )
            .select_one_as::<bool>()
            .await?;
            if already_member.unwrap_or(false) {
                return Ok(AcceptOutcome::Rejected(AppError::AcceptFailed(
                    "user is already a member of this workspace".to_owned(),
                )));
            }

            let role_id = invitation.role_id.as_str();
            db::query!(
                "INSERT INTO memberships (workspace_id, user_id, role_id, is_active, joined_at)
                 VALUES ({workspace_id}, {user_id}, {role_id}, true, now())"
            )
            .insert()
            .await?;

            (user_id, existing.name)
        } else {
            let name = name.unwrap_or_default().trim().to_owned();
            if name.is_empty() {
                return Ok(AcceptOutcome::Rejected(AppError::AcceptFailed(
                    "name is required".to_owned(),
                )));
            }
            if name.chars().count() > 255 {
                return Ok(AcceptOutcome::Rejected(AppError::AcceptFailed(
                    "name may not be greater than 255 characters".to_owned(),
                )));
            }

            let user_id = laravel::str::uuid7();
            let password_hash = hash::make(&password).await?.into_string();
            let color = DEFAULT_USER_COLOR;
            let role_id = invitation.role_id.as_str();
            db::query!(
                "INSERT INTO users (id, email, name, phone, color, is_active, created_at, updated_at)
                 VALUES ({user_id}, {email}, {name}, '', {color}, true, now(), now())"
            )
            .insert()
            .await?;
            db::query!(
                "INSERT INTO password_credentials (user_id, password_hash, updated_at)
                 VALUES ({user_id}, {password_hash}, now())"
            )
            .insert()
            .await?;
            db::query!(
                "INSERT INTO memberships (workspace_id, user_id, role_id, is_active, joined_at)
                 VALUES ({workspace_id}, {user_id}, {role_id}, true, now())"
            )
            .insert()
            .await?;

            (user_id, name)
        };

        let project_ids = parse_project_ids(&invitation.project_ids);
        assign_projects(workspace_id, user_id, &project_ids).await?;

        db::query!(
            "UPDATE workspace_invitations
             SET status = 'accepted', accepted_at = now(), accepted_user_id = {user_id},
                 updated_at = clock_timestamp()
             WHERE id = {invitation_id} AND status = 'pending'"
        )
        .update()
        .await?;

        Ok(AcceptOutcome::Accepted {
            response: AcceptInvitationResponse {
                accepted: true,
                user_id,
                workspace_id,
                email,
                name: user_name,
                role_id: invitation.role_id,
                workspace_name: invitation.workspace_name,
            },
            invitation_id,
        })
    })
    .await?;

    match outcome {
        AcceptOutcome::Accepted {
            response,
            invitation_id,
        } => {
            let _ = audit::record_event(
                response.workspace_id,
                Some(response.user_id),
                "invitation_accepted",
                "invitation",
                &invitation_id.to_string(),
                serde_json::json!({ "email": &response.email, "role_id": &response.role_id }),
            )
            .await;
            Ok(response)
        }
        AcceptOutcome::Rejected(error) => Err(error),
    }
}

async fn load_invitation(workspace_id: Uuid, invitation_id: Uuid) -> Result<Option<InvitationDto>, AppError> {
    let row: Option<InvitationRow> = db::query!(
        "SELECT i.id, i.workspace_id, w.name AS workspace_name, i.email, i.role_id,
                COALESCE(r.name, i.role_id) AS role_name,
                COALESCE(i.project_ids, '[]'::jsonb)::text AS project_ids,
                i.invited_by, COALESCE(u.name, '') AS invited_by_name,
                i.expires_at, i.accepted_at, i.created_at
         FROM workspace_invitations i
         JOIN workspaces w ON w.id = i.workspace_id
         LEFT JOIN roles r ON r.id = i.role_id
         LEFT JOIN users u ON u.id = i.invited_by
         WHERE i.id = {invitation_id} AND i.workspace_id = {workspace_id}"
    )
    .select_one_as::<InvitationRow>()
    .await?;

    Ok(row.map(InvitationRow::into_dto))
}

impl InvitationRow {
    fn into_dto(self) -> InvitationDto {
        InvitationDto {
            id: self.id,
            workspace_id: self.workspace_id,
            workspace_name: self.workspace_name,
            email: self.email,
            role_id: self.role_id,
            role_name: self.role_name,
            project_ids: parse_project_ids(&self.project_ids),
            invited_by: self.invited_by,
            invited_by_name: self.invited_by_name,
            expires_at: self.expires_at,
            accepted_at: self.accepted_at,
            created_at: self.created_at,
        }
    }
}

fn parse_project_ids(raw: &str) -> Vec<Uuid> {
    serde_json::from_str::<Vec<Uuid>>(raw).unwrap_or_default()
}

async fn validate_project_ids(workspace_id: Uuid, raw: &[Uuid]) -> Result<Vec<Uuid>, AppError> {
    let mut project_ids = Vec::new();
    for project_id in raw {
        if !project_ids.contains(project_id) {
            project_ids.push(*project_id);
        }
    }

    for project_id in &project_ids {
        let project_id = *project_id;
        let found: Option<Uuid> =
            db::query!("SELECT id FROM projects WHERE id = {project_id} AND workspace_id = {workspace_id}")
                .select_one_as()
                .await?;
        if found.is_none() {
            return Err(AppError::InvalidInvitation("project not found".to_owned()));
        }
    }

    Ok(project_ids)
}

async fn assign_projects(workspace_id: Uuid, user_id: Uuid, project_ids: &[Uuid]) -> laravel::Result<()> {
    for project_id in project_ids {
        let project_id = *project_id;
        let exists: Option<Uuid> =
            db::query!("SELECT id FROM projects WHERE id = {project_id} AND workspace_id = {workspace_id}")
                .select_one_as()
                .await?;
        if exists.is_none() {
            continue;
        }

        db::query!(
            "INSERT INTO project_memberships (project_id, user_id, workspace_id, assigned_at)
             VALUES ({project_id}, {user_id}, {workspace_id}, now())
             ON CONFLICT (project_id, user_id) DO NOTHING"
        )
        .insert()
        .await?;
    }

    Ok(())
}

fn normalize_invitation_email(raw: &str) -> Result<String, AppError> {
    let email = raw.trim().to_lowercase();
    let valid = email.len() <= 255
        && !email.chars().any(char::is_whitespace)
        && match email.split_once('@') {
            Some((local, domain)) => {
                !local.is_empty()
                    && !local.contains('@')
                    && !domain.is_empty()
                    && !domain.contains('@')
                    && domain.contains('.')
                    && !domain.starts_with('.')
                    && !domain.ends_with('.')
            }
            None => false,
        };

    if !valid {
        return Err(AppError::InvalidInvitation(
            "a valid email address is required".to_owned(),
        ));
    }

    Ok(email)
}
