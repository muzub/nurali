use std::collections::{HashMap, HashSet};

use laravel::db;
use laravel::str::Uuid;

use crate::auth::{AuthUser, PERM_RESPONSES, ROLE_ADMIN, ROLE_SUPER_ADMIN};
use crate::dto::discussion::{AccessActorDto, AccessCapabilitiesDto, AccessListDto, AccessListQuery};
use crate::services::pages::StoredPageSettings;
use crate::services::{job_center, workspace_settings};
use crate::support::AppError;

const DEFAULT_LIMIT: i64 = 100;
const MAX_LIMIT: i64 = 200;
const FALLBACK_ROLE_LABEL: &str = "Petugas Eksternal";
const FALLBACK_OFFICER_LABEL: &str = "Petugas";

#[derive(db::FromRow)]
struct AccessPageRow {
    id: Uuid,
    project_id: Option<Uuid>,
    draft_settings: Option<String>,
}

#[derive(Debug, Clone)]
struct AccessPage {
    id: Uuid,
    project_id: Option<Uuid>,
    settings: StoredPageSettings,
}

#[derive(db::FromRow, Clone)]
struct AccessMember {
    user_id: Uuid,
    name: String,
    role_id: String,
    role_name: Option<String>,
}

#[derive(db::FromRow)]
struct AccessRolePermissionRow {
    role_id: String,
    permission: String,
}

#[derive(db::FromRow)]
struct AccessProjectMembershipRow {
    user_id: Uuid,
    project_id: Uuid,
}

#[derive(db::FromRow)]
struct AccessLiveTokenRow {
    asset_id: Uuid,
    submission_id: Uuid,
    page_officer_id: String,
    officer_email: String,
}

#[derive(db::FromRow)]
struct AccessSubmissionRow {
    version: i32,
}

#[derive(db::FromRow)]
struct AccessPublishedSettingsRow {
    settings_snapshot: String,
}

#[derive(db::FromRow)]
struct AccessProjectRow {
    is_archived: bool,
}

struct ActorBuildInput<'a> {
    workspace_id: Uuid,
    pages: &'a [AccessPage],
    project_filter: Option<&'a HashSet<Uuid>>,
    status_gate: bool,
    response_submission_id: Option<Uuid>,
}

struct ExternalGroup {
    display_name: String,
    role_label: String,
    email_key: String,
    officer_ids: HashSet<String>,
    entries: i64,
}

struct AccessQueryParams {
    q: Option<String>,
    kind: Option<String>,
    capability: Option<String>,
    limit: i64,
    after: Option<usize>,
}

fn is_admin_role(role_id: &str) -> bool {
    matches!(role_id, ROLE_ADMIN | ROLE_SUPER_ADMIN)
}

fn invalid_cursor() -> AppError {
    AppError::ValidationFailed {
        field: "after".to_owned(),
        message: "Invalid cursor.".to_owned(),
    }
}

fn parse_query_params(query: &AccessListQuery) -> Result<AccessQueryParams, AppError> {
    let q = query
        .q
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_ascii_lowercase);
    let kind = query
        .kind
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned);
    let capability = query
        .capability
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_ascii_lowercase)
        .filter(|value| matches!(value.as_str(), "view" | "chat" | "status"));
    let limit = query
        .limit
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .and_then(|value| value.parse::<i64>().ok())
        .filter(|value| *value > 0)
        .map(|value| value.min(MAX_LIMIT))
        .unwrap_or(DEFAULT_LIMIT);
    let after = match query.after.as_deref().map(str::trim).filter(|value| !value.is_empty()) {
        Some(raw) => {
            let bytes = job_center::base64_url_decode(raw).ok_or_else(invalid_cursor)?;
            let text = String::from_utf8(bytes).map_err(|_| invalid_cursor())?;
            if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
                return Err(invalid_cursor());
            }
            Some(text.parse::<usize>().map_err(|_| invalid_cursor())?)
        }
        None => None,
    };
    Ok(AccessQueryParams {
        q,
        kind,
        capability,
        limit,
        after,
    })
}

fn build_access_list(
    scope: &str,
    mut actors: Vec<AccessActorDto>,
    query: &AccessListQuery,
) -> Result<AccessListDto, AppError> {
    let params = parse_query_params(query)?;
    if let Some(q) = params.q.as_deref() {
        actors.retain(|actor| {
            actor.display_name.to_lowercase().contains(q) || actor.role_label.to_lowercase().contains(q)
        });
    }
    if let Some(kind) = params.kind.as_deref() {
        actors.retain(|actor| actor.kind == kind);
    }
    if let Some(capability) = params.capability.as_deref() {
        actors.retain(|actor| match capability {
            "view" => actor.capabilities.view_answers,
            "chat" => actor.capabilities.send_message,
            "status" => actor.capabilities.change_status,
            _ => true,
        });
    }

    actors.sort_by(|left, right| {
        let left_rank = if left.kind == "internal" { 0 } else { 1 };
        let right_rank = if right.kind == "internal" { 0 } else { 1 };
        left_rank
            .cmp(&right_rank)
            .then_with(|| left.display_name.to_lowercase().cmp(&right.display_name.to_lowercase()))
            .then_with(|| left.role_label.cmp(&right.role_label))
    });

    let total = actors.len() as i64;
    let total_usize = actors.len();
    let offset = params.after.unwrap_or(0).min(total_usize);
    let limit = params.limit.max(1) as usize;
    let next_offset = offset.saturating_add(limit);
    let next_cursor = if next_offset < total_usize {
        Some(job_center::base64_url_encode(next_offset.to_string().as_bytes()))
    } else {
        None
    };
    let page: Vec<AccessActorDto> = actors.into_iter().skip(offset).take(limit).collect();
    Ok(AccessListDto {
        scope: scope.to_owned(),
        total,
        actors: page,
        next_cursor,
    })
}

fn page_from_row(row: AccessPageRow) -> Result<AccessPage, AppError> {
    let settings = match row.draft_settings.as_deref() {
        Some(raw) if !raw.trim().is_empty() => {
            serde_json::from_str::<StoredPageSettings>(raw).map_err(|_| AppError::DiscussionUnavailable)?
        }
        _ => StoredPageSettings::default(),
    };
    Ok(AccessPage {
        id: row.id,
        project_id: row.project_id,
        settings,
    })
}

async fn load_workspace_pages(workspace_id: Uuid, project_ids: Vec<Uuid>) -> Result<Vec<AccessPage>, AppError> {
    if project_ids.is_empty() {
        return Ok(Vec::new());
    }
    let rows: Vec<AccessPageRow> = db::query!(
        "SELECT a.id, a.project_id, d.settings::text AS draft_settings
         FROM assets a
         LEFT JOIN asset_drafts d ON d.asset_id = a.id
         WHERE a.workspace_id = {workspace_id} AND a.type = 'page' AND a.deleted_at IS NULL
           AND a.project_id IN ({...project_ids})
         ORDER BY a.title ASC, a.id ASC"
    )
    .select_as::<AccessPageRow>()
    .await
    .map_err(|_| AppError::DiscussionUnavailable)?;
    rows.into_iter().map(page_from_row).collect()
}

async fn load_single_page(workspace_id: Uuid, asset_id: Uuid) -> Result<AccessPage, AppError> {
    let row: Option<AccessPageRow> = db::query!(
        "SELECT a.id, a.project_id, d.settings::text AS draft_settings
         FROM assets a
         LEFT JOIN asset_drafts d ON d.asset_id = a.id
         WHERE a.id = {asset_id} AND a.workspace_id = {workspace_id} AND a.type = 'page'
           AND a.deleted_at IS NULL"
    )
    .select_one_as::<AccessPageRow>()
    .await
    .map_err(|_| AppError::DiscussionUnavailable)?;
    let row = row.ok_or(AppError::AssetNotFound)?;
    page_from_row(row)
}

async fn load_submission_version(workspace_id: Uuid, asset_id: Uuid, submission_id: Uuid) -> Result<i32, AppError> {
    let row: Option<AccessSubmissionRow> = db::query!(
        "SELECT version FROM submissions
         WHERE id = {submission_id} AND asset_id = {asset_id} AND workspace_id = {workspace_id}"
    )
    .select_one_as::<AccessSubmissionRow>()
    .await
    .map_err(|_| AppError::DiscussionUnavailable)?;
    Ok(row.ok_or(AppError::SubmissionNotFound)?.version)
}

async fn load_published_approval(asset_id: Uuid, version: i32) -> Result<bool, AppError> {
    let row: Option<AccessPublishedSettingsRow> = db::query!(
        "SELECT settings_snapshot::text AS settings_snapshot
         FROM asset_published_versions
         WHERE asset_id = {asset_id} AND version = {version}
         LIMIT 1"
    )
    .select_one_as::<AccessPublishedSettingsRow>()
    .await
    .map_err(|_| AppError::DiscussionUnavailable)?;
    let Some(row) = row else {
        return Ok(false);
    };
    let settings = serde_json::from_str::<StoredPageSettings>(&row.settings_snapshot)
        .map_err(|_| AppError::DiscussionUnavailable)?;
    Ok(settings.approval)
}

pub(crate) async fn pinned_approval_for_submission(asset_id: Uuid, submission_id: Uuid) -> Result<bool, AppError> {
    let row: Option<AccessSubmissionRow> =
        db::query!("SELECT version FROM submissions WHERE id = {submission_id} AND asset_id = {asset_id} LIMIT 1")
            .select_one_as::<AccessSubmissionRow>()
            .await
            .map_err(|_| AppError::DiscussionUnavailable)?;
    let Some(row) = row else {
        return Ok(false);
    };
    load_published_approval(asset_id, row.version).await
}

async fn load_members(workspace_id: Uuid) -> Result<(Vec<AccessMember>, HashMap<Uuid, usize>), AppError> {
    let members: Vec<AccessMember> = db::query!(
        "SELECT u.id AS user_id, u.name, m.role_id, r.name AS role_name
         FROM memberships m
         JOIN users u ON u.id = m.user_id
         LEFT JOIN roles r ON r.id = m.role_id
         WHERE m.workspace_id = {workspace_id} AND m.is_active = true AND u.is_active = true
         ORDER BY lower(u.name) ASC, u.id ASC"
    )
    .select_as::<AccessMember>()
    .await
    .map_err(|_| AppError::DiscussionUnavailable)?;
    let mut index = HashMap::with_capacity(members.len());
    for (position, member) in members.iter().enumerate() {
        index.insert(member.user_id, position);
    }
    Ok((members, index))
}

async fn load_grants() -> Result<HashMap<String, HashSet<String>>, AppError> {
    let rows: Vec<AccessRolePermissionRow> = db::query!(
        "SELECT role_id, permission FROM role_permissions
         WHERE lower(permission) IN ('responses', 'approve')"
    )
    .select_as::<AccessRolePermissionRow>()
    .await
    .map_err(|_| AppError::DiscussionUnavailable)?;
    let mut grants: HashMap<String, HashSet<String>> = HashMap::new();
    for row in rows {
        grants
            .entry(row.role_id)
            .or_default()
            .insert(row.permission.to_ascii_lowercase());
    }
    Ok(grants)
}

async fn load_project_members(workspace_id: Uuid) -> Result<HashMap<Uuid, HashSet<Uuid>>, AppError> {
    let rows: Vec<AccessProjectMembershipRow> =
        db::query!("SELECT user_id, project_id FROM project_memberships WHERE workspace_id = {workspace_id}")
            .select_as::<AccessProjectMembershipRow>()
            .await
            .map_err(|_| AppError::DiscussionUnavailable)?;
    let mut map: HashMap<Uuid, HashSet<Uuid>> = HashMap::new();
    for row in rows {
        map.entry(row.user_id).or_default().insert(row.project_id);
    }
    Ok(map)
}

async fn load_live_tokens(workspace_id: Uuid) -> Result<Vec<AccessLiveTokenRow>, AppError> {
    let now = laravel::now().timestamp();
    db::query!(
        "SELECT asset_id, submission_id, page_officer_id, officer_email
         FROM submission_discussion_tokens
         WHERE workspace_id = {workspace_id} AND revoked_at IS NULL AND expires_at > {now}"
    )
    .select_as::<AccessLiveTokenRow>()
    .await
    .map_err(|_| AppError::DiscussionUnavailable)
}

fn member_has_permission(grants: &HashMap<String, HashSet<String>>, role_id: &str, permission: &str) -> bool {
    grants
        .get(role_id)
        .is_some_and(|permissions| permissions.contains(permission))
}

fn member_role_label(member: &AccessMember) -> String {
    member
        .role_name
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| member.role_id.clone())
}

fn member_display_name(member: &AccessMember) -> String {
    let name = member.name.trim();
    if name.is_empty() {
        "Tanpa nama".to_owned()
    } else {
        name.to_owned()
    }
}

async fn build_actors(input: ActorBuildInput<'_>) -> Result<Vec<AccessActorDto>, AppError> {
    let (members, member_index) = load_members(input.workspace_id).await?;
    let grants = load_grants().await?;
    let project_members = load_project_members(input.workspace_id).await?;
    let live_tokens = load_live_tokens(input.workspace_id).await?;
    let mut actors = Vec::new();

    // Workspace members with the responses permission in the selected projects.
    for member in &members {
        if is_admin_role(&member.role_id) || !member_has_permission(&grants, &member.role_id, "responses") {
            continue;
        }
        if let Some(filter) = input.project_filter {
            let in_scope = project_members
                .get(&member.user_id)
                .is_some_and(|projects| projects.iter().any(|project_id| filter.contains(project_id)));
            if !in_scope {
                continue;
            }
        }
        let can_approve = member_has_permission(&grants, &member.role_id, "approve");
        actors.push(AccessActorDto {
            display_name: member_display_name(member),
            role_label: member_role_label(member),
            kind: "internal".to_owned(),
            source: "workspace".to_owned(),
            access_state: "active".to_owned(),
            capabilities: AccessCapabilitiesDto {
                view_answers: true,
                send_message: can_approve,
                change_status: can_approve && input.status_gate,
            },
            page_count: None,
        });
    }

    // Active user-linked page officers whose linked member has the responses permission.
    let mut seen_linked_users = HashSet::new();
    for page in input.pages {
        for officer in page.settings.officers.iter().filter(|officer| officer.active) {
            let Some(user_id) = officer
                .user_id
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .and_then(|value| Uuid::parse_str(value).ok())
            else {
                continue;
            };
            if !seen_linked_users.insert(user_id) {
                continue;
            }
            let Some(member) = member_index.get(&user_id).and_then(|position| members.get(*position)) else {
                continue;
            };
            if is_admin_role(&member.role_id) || !member_has_permission(&grants, &member.role_id, "responses") {
                continue;
            }
            let can_approve = member_has_permission(&grants, &member.role_id, "approve");
            let project_membership = match page.project_id {
                Some(project_id) => project_members
                    .get(&user_id)
                    .is_some_and(|projects| projects.contains(&project_id)),
                None => true,
            };
            let display_name = {
                let member_name = member.name.trim();
                if !member_name.is_empty() {
                    member_name.to_owned()
                } else {
                    let officer_name = officer.name.as_deref().map(str::trim).unwrap_or("");
                    if !officer_name.is_empty() {
                        officer_name.to_owned()
                    } else {
                        FALLBACK_OFFICER_LABEL.to_owned()
                    }
                }
            };
            actors.push(AccessActorDto {
                display_name,
                role_label: FALLBACK_OFFICER_LABEL.to_owned(),
                kind: "internal".to_owned(),
                source: "page".to_owned(),
                access_state: "active".to_owned(),
                capabilities: AccessCapabilitiesDto {
                    view_answers: true,
                    send_message: true,
                    change_status: can_approve && project_membership && input.status_gate,
                },
                page_count: None,
            });
        }
    }

    // Active unlinked page officers grouped by lowercased email, else officer ID.
    let mut groups: Vec<ExternalGroup> = Vec::new();
    let mut group_index: HashMap<String, usize> = HashMap::new();
    for page in input.pages {
        for officer in page.settings.officers.iter().filter(|officer| officer.active) {
            let linked = officer
                .user_id
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .and_then(|value| Uuid::parse_str(value).ok())
                .is_some();
            if linked {
                continue;
            }
            let email_key = officer.email.trim().to_ascii_lowercase();
            let officer_id = officer.id.trim();
            let key = if !email_key.is_empty() {
                format!("email:{email_key}")
            } else if !officer_id.is_empty() {
                format!("officer:{officer_id}")
            } else {
                continue;
            };
            let name = officer.name.as_deref().map(str::trim).unwrap_or("");
            let role = officer.role.as_deref().map(str::trim).unwrap_or("");
            let fallback_name = if !name.is_empty() {
                name.to_owned()
            } else if !officer_id.is_empty() {
                officer_id.to_owned()
            } else {
                FALLBACK_ROLE_LABEL.to_owned()
            };
            let fallback_role = if !role.is_empty() {
                role.to_owned()
            } else {
                FALLBACK_ROLE_LABEL.to_owned()
            };
            if let Some(position) = group_index.get(&key).copied() {
                let group = &mut groups[position];
                group.entries += 1;
                if !officer_id.is_empty() {
                    group.officer_ids.insert(officer_id.to_owned());
                }
                if group.display_name == FALLBACK_ROLE_LABEL && !name.is_empty() {
                    group.display_name = name.to_owned();
                }
                if group.role_label == FALLBACK_ROLE_LABEL && !role.is_empty() {
                    group.role_label = role.to_owned();
                }
            } else {
                let position = groups.len();
                group_index.insert(key, position);
                let mut officer_ids = HashSet::new();
                if !officer_id.is_empty() {
                    officer_ids.insert(officer_id.to_owned());
                }
                groups.push(ExternalGroup {
                    display_name: fallback_name,
                    role_label: fallback_role,
                    email_key,
                    officer_ids,
                    entries: 1,
                });
            }
        }
    }

    let scoped_asset_ids: HashSet<Uuid> = input.pages.iter().map(|page| page.id).collect();
    let relevant_tokens: Vec<&AccessLiveTokenRow> = live_tokens
        .iter()
        .filter(|token| match input.response_submission_id {
            Some(submission_id) => token.submission_id == submission_id && scoped_asset_ids.contains(&token.asset_id),
            None => scoped_asset_ids.contains(&token.asset_id),
        })
        .collect();
    for group in groups {
        let live = relevant_tokens.iter().any(|token| {
            let token_officer_id = token.page_officer_id.trim();
            if !token_officer_id.is_empty() && group.officer_ids.contains(token_officer_id) {
                return true;
            }
            !group.email_key.is_empty() && token.officer_email.trim().to_ascii_lowercase() == group.email_key
        });
        if input.response_submission_id.is_some() && !live {
            continue;
        }
        let access_state = if input.response_submission_id.is_some() {
            "link_required"
        } else if live {
            "active"
        } else {
            "link_required"
        };
        actors.push(AccessActorDto {
            display_name: group.display_name,
            role_label: group.role_label,
            kind: "external".to_owned(),
            source: "link".to_owned(),
            access_state: access_state.to_owned(),
            capabilities: AccessCapabilitiesDto {
                view_answers: true,
                send_message: true,
                change_status: false,
            },
            page_count: Some(group.entries),
        });
    }

    Ok(actors)
}

fn viewer_is_active_roster_officer(auth: &AuthUser, page: &AccessPage) -> bool {
    let viewer_id = auth.id.to_string();
    page.settings.officers.iter().any(|officer| {
        officer.active
            && officer
                .user_id
                .as_deref()
                .map(str::trim)
                .is_some_and(|value| value == viewer_id)
    })
}

fn authorize_viewer(auth: &AuthUser, page: &AccessPage) -> Result<(), AppError> {
    if viewer_is_active_roster_officer(auth, page) {
        return Ok(());
    }
    if let Some(project_id) = page.project_id
        && !auth.can_access_project(project_id)
    {
        return Err(AppError::Forbidden);
    }
    Ok(())
}

fn require_access(auth: &AuthUser) -> Result<(), AppError> {
    if !auth.has_permission(PERM_RESPONSES) {
        return Err(AppError::Forbidden);
    }
    Ok(())
}

async fn approval_feature_enabled(workspace_id: Uuid) -> bool {
    workspace_settings::is_feature_enabled(workspace_id, "approval")
        .await
        .unwrap_or(false)
}

async fn build_response_actors(
    workspace_id: Uuid,
    page: &AccessPage,
    submission_id: Uuid,
    submission_version: i32,
) -> Result<Vec<AccessActorDto>, AppError> {
    let pinned_approval = load_published_approval(page.id, submission_version).await?;
    let status_gate = approval_feature_enabled(workspace_id).await && page.settings.approval && pinned_approval;
    let project_filter = page.project_id.map(|project_id| HashSet::from([project_id]));
    let pages = vec![page.clone()];
    build_actors(ActorBuildInput {
        workspace_id,
        pages: &pages,
        project_filter: project_filter.as_ref(),
        status_gate,
        response_submission_id: Some(submission_id),
    })
    .await
}

pub async fn workspace_access_list(auth: &AuthUser, query: AccessListQuery) -> Result<AccessListDto, AppError> {
    workspace_settings::require_feature(auth.workspace_id, "pages").await?;
    require_access(auth)?;
    let workspace_id = auth.workspace_id;
    let requested_project = match query
        .project_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        Some(raw) => Some(Uuid::parse_str(raw).map_err(|_| AppError::InvalidId)?),
        None => None,
    };

    let project_ids: Vec<Uuid> = if let Some(project_id) = requested_project {
        if !auth.has_all_projects() && !auth.can_access_project(project_id) {
            return Err(AppError::Forbidden);
        }
        let row: Option<AccessProjectRow> =
            db::query!("SELECT is_archived FROM projects WHERE id = {project_id} AND workspace_id = {workspace_id}")
                .select_one_as::<AccessProjectRow>()
                .await
                .map_err(|_| AppError::DiscussionUnavailable)?;
        match row {
            Some(row) if !row.is_archived => vec![project_id],
            Some(_) => return Err(AppError::Forbidden),
            None if auth.has_all_projects() => return Err(AppError::AssetNotFound),
            None => return Err(AppError::Forbidden),
        }
    } else if auth.has_all_projects() {
        db::query!(
            "SELECT id FROM projects
             WHERE workspace_id = {workspace_id} AND is_archived = false
             ORDER BY id ASC"
        )
        .select_as::<Uuid>()
        .await
        .map_err(|_| AppError::DiscussionUnavailable)?
    } else {
        let mut assigned = auth.assigned_project_ids.clone();
        assigned.sort();
        assigned.dedup();
        if assigned.is_empty() {
            Vec::new()
        } else {
            db::query!(
                "SELECT id FROM projects
                 WHERE workspace_id = {workspace_id} AND is_archived = false AND id IN ({...assigned})
                 ORDER BY id ASC"
            )
            .select_as::<Uuid>()
            .await
            .map_err(|_| AppError::DiscussionUnavailable)?
        }
    };

    if project_ids.is_empty() {
        return build_access_list("workspace", Vec::new(), &query);
    }
    let pages = load_workspace_pages(workspace_id, project_ids.clone()).await?;
    let project_filter: HashSet<Uuid> = project_ids.into_iter().collect();
    let actors = build_actors(ActorBuildInput {
        workspace_id,
        pages: &pages,
        project_filter: Some(&project_filter),
        status_gate: false,
        response_submission_id: None,
    })
    .await?;
    build_access_list("workspace", actors, &query)
}

pub async fn page_access_list(
    auth: &AuthUser,
    asset_id: Uuid,
    query: AccessListQuery,
) -> Result<AccessListDto, AppError> {
    workspace_settings::require_feature(auth.workspace_id, "pages").await?;
    require_access(auth)?;
    let page = load_single_page(auth.workspace_id, asset_id).await?;
    authorize_viewer(auth, &page)?;
    let status_gate = approval_feature_enabled(auth.workspace_id).await && page.settings.approval;
    let project_filter = page.project_id.map(|project_id| HashSet::from([project_id]));
    let pages = vec![page];
    let actors = build_actors(ActorBuildInput {
        workspace_id: auth.workspace_id,
        pages: &pages,
        project_filter: project_filter.as_ref(),
        status_gate,
        response_submission_id: None,
    })
    .await?;
    build_access_list("page", actors, &query)
}

pub async fn response_access_list(
    auth: &AuthUser,
    asset_id: Uuid,
    submission_id: Uuid,
    query: AccessListQuery,
) -> Result<AccessListDto, AppError> {
    workspace_settings::require_feature(auth.workspace_id, "pages").await?;
    require_access(auth)?;
    let page = load_single_page(auth.workspace_id, asset_id).await?;
    let submission_version = load_submission_version(auth.workspace_id, asset_id, submission_id).await?;
    authorize_viewer(auth, &page)?;
    let actors = build_response_actors(auth.workspace_id, &page, submission_id, submission_version).await?;
    build_access_list("response", actors, &query)
}

pub async fn public_response_access_list(
    workspace_id: Uuid,
    asset_id: Uuid,
    submission_id: Uuid,
) -> Result<AccessListDto, AppError> {
    let page = match load_single_page(workspace_id, asset_id).await {
        Ok(page) => page,
        Err(AppError::AssetNotFound) => return Err(AppError::LinkInvalid),
        Err(error) => return Err(error),
    };
    let submission_version = match load_submission_version(workspace_id, asset_id, submission_id).await {
        Ok(version) => version,
        Err(AppError::SubmissionNotFound) => return Err(AppError::LinkInvalid),
        Err(error) => return Err(error),
    };
    let actors = build_response_actors(workspace_id, &page, submission_id, submission_version).await?;
    build_access_list("response", actors, &AccessListQuery::default())
}
