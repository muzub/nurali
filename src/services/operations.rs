use std::path::Path;
use std::sync::OnceLock;
use std::time::Instant;

use laravel::db;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde_json::json;

use crate::auth::{AuthUser, PERM_SETTINGS, ROLE_ADMIN, ROLE_SUPER_ADMIN};
use crate::dto::operations::{
    HealthComponentDto, HealthQueuesDto, MaintenanceSnapshotDto, MaintenanceStateDto, PublicHealthChecksDto,
    PublicHealthDto, PublicMaintenanceDto, SystemHealthDto,
};
use crate::services::audit;
use crate::support::AppError;

pub const SCOPE_WORKSPACE: &str = "workspace";
pub const SCOPE_SERVER: &str = "server";
pub const DEFAULT_MAINTENANCE_MESSAGE: &str = "Scheduled maintenance. Please try again later.";
const STATUS_OFF: &str = "off";
const STATUS_ACTIVE: &str = "active";
const MAX_MESSAGE_BYTES: usize = 240;
const SERVER_KEY: &str = "server";
const UPLOADS_DIR: &str = "uploads";
const MAINTENANCE_LOGGED_MAILER_MESSAGE: &str = "Email hanya ditulis ke log (MAIL_MAILER=log)";

#[derive(db::FromRow)]
struct MaintenanceStateRow {
    scope: String,
    status: String,
    message: String,
    revision: i64,
    updated_at: Timestamp,
    updated_by: Option<Uuid>,
}

impl MaintenanceStateRow {
    fn into_dto(self) -> MaintenanceStateDto {
        MaintenanceStateDto {
            scope: self.scope,
            active: self.status == STATUS_ACTIVE,
            status: self.status,
            message: self.message,
            revision: self.revision,
            updated_at: Some(self.updated_at),
            updated_by: self.updated_by,
        }
    }
}

enum ExitOutcome {
    Unchanged(MaintenanceStateDto),
    Exited(MaintenanceStateDto),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReadinessStatus {
    pub maintenance_active: bool,
    pub database_ok: bool,
    pub storage_ok: bool,
}

impl ReadinessStatus {
    pub fn ready(&self) -> bool {
        !self.maintenance_active && self.database_ok && self.storage_ok
    }
}

fn is_super_admin(auth: &AuthUser) -> bool {
    auth.role_id == ROLE_SUPER_ADMIN
}

/// Workspace maintenance is available to admins as well as super admins; server-wide maintenance
/// is restricted to super admins. These flags mirror the scope checks in `enter_maintenance` and
/// `exit_maintenance`.
fn can_manage_workspace(auth: &AuthUser) -> bool {
    matches!(auth.role_id.as_str(), ROLE_SUPER_ADMIN | ROLE_ADMIN)
}

fn can_manage_server(auth: &AuthUser) -> bool {
    is_super_admin(auth)
}

fn parse_scope(scope: &str) -> Result<&str, AppError> {
    match scope.trim() {
        SCOPE_WORKSPACE => Ok(SCOPE_WORKSPACE),
        SCOPE_SERVER => Ok(SCOPE_SERVER),
        _ => Err(AppError::Validation {
            field: "scope",
            message: "scope must be workspace or server".to_owned(),
        }),
    }
}

fn ensure_scope_allowed(auth: &AuthUser, scope: &str) -> Result<(), AppError> {
    let allowed = match scope {
        SCOPE_SERVER => can_manage_server(auth),
        SCOPE_WORKSPACE => can_manage_workspace(auth),
        _ => false,
    };
    if allowed { Ok(()) } else { Err(AppError::Forbidden) }
}

fn scope_workspace_id(auth: &AuthUser, scope: &str) -> Option<Uuid> {
    match scope {
        SCOPE_SERVER => None,
        _ => Some(auth.workspace_id),
    }
}

fn scope_key(scope: &str, workspace_id: Uuid) -> String {
    match scope {
        SCOPE_SERVER => SERVER_KEY.to_owned(),
        _ => format!("workspace:{workspace_id}"),
    }
}

fn normalize_message(message: Option<&str>) -> Result<String, AppError> {
    let raw = message.unwrap_or("");
    if raw.chars().any(char::is_control) {
        return Err(AppError::Validation {
            field: "message",
            message: "message must not contain control characters".to_owned(),
        });
    }
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(DEFAULT_MAINTENANCE_MESSAGE.to_owned());
    }
    if trimmed.len() > MAX_MESSAGE_BYTES {
        return Err(AppError::Validation {
            field: "message",
            message: "message may not be greater than 240 bytes".to_owned(),
        });
    }
    if trimmed.contains('<') || trimmed.contains('>') {
        return Err(AppError::Validation {
            field: "message",
            message: "message must not contain angle brackets".to_owned(),
        });
    }
    Ok(trimmed.to_owned())
}

async fn load_state(key: &str, scope: &str) -> Result<MaintenanceStateDto, AppError> {
    let row = db::query!(
        "SELECT scope, status, message, revision, updated_at, updated_by
         FROM maintenance_states
         WHERE key = {key}"
    )
    .select_one_as::<MaintenanceStateRow>()
    .await?;

    Ok(row.map_or_else(|| MaintenanceStateDto::off(scope), MaintenanceStateRow::into_dto))
}

/// Snapshot for settings screens. Workspace scope is limited to the caller's workspace and server
/// scope is the singleton `server` row.
pub async fn maintenance_snapshot(auth: &AuthUser) -> Result<MaintenanceSnapshotDto, AppError> {
    if !auth.has_permission(PERM_SETTINGS) {
        return Err(AppError::Forbidden);
    }

    let workspace_key = scope_key(SCOPE_WORKSPACE, auth.workspace_id);
    let workspace = load_state(&workspace_key, SCOPE_WORKSPACE).await?;
    let server = load_state(SERVER_KEY, SCOPE_SERVER).await?;

    Ok(MaintenanceSnapshotDto {
        workspace,
        server,
        can_manage_server: can_manage_server(auth),
        can_manage_workspace: can_manage_workspace(auth),
    })
}

/// Fallback snapshot used by settings rendering when the live snapshot cannot be loaded.
pub fn default_maintenance_snapshot(auth: &AuthUser) -> MaintenanceSnapshotDto {
    MaintenanceSnapshotDto {
        workspace: MaintenanceStateDto::off(SCOPE_WORKSPACE),
        server: MaintenanceStateDto::off(SCOPE_SERVER),
        can_manage_server: can_manage_server(auth),
        can_manage_workspace: can_manage_workspace(auth),
    }
}

pub async fn enter_maintenance(
    auth: &AuthUser,
    scope: &str,
    message: Option<&str>,
    acknowledged: bool,
    expected_revision: Option<i64>,
) -> Result<MaintenanceStateDto, AppError> {
    let scope = parse_scope(scope)?;
    ensure_scope_allowed(auth, scope)?;
    if !acknowledged {
        return Err(AppError::Validation {
            field: "acknowledge_write_pause",
            message: "acknowledge the write pause before enabling maintenance".to_owned(),
        });
    }
    let message = normalize_message(message)?;

    let key = scope_key(scope, auth.workspace_id);
    let workspace_id = scope_workspace_id(auth, scope);
    let updated_by = auth.id;

    let state: MaintenanceStateDto = db::transaction(async |_| {
        let current = db::query!(
            "SELECT scope, status, message, revision, updated_at, updated_by
             FROM maintenance_states
             WHERE key = {key}
             FOR UPDATE"
        )
        .select_one_as::<MaintenanceStateRow>()
        .await?;
        let current_revision = current.map(|row| row.revision).unwrap_or(0);
        if expected_revision.is_some_and(|expected| expected != current_revision) {
            return Ok(Err(AppError::MaintenanceConflict));
        }

        let next_revision = current_revision + 1;
        let saved = db::query!(
            "INSERT INTO maintenance_states
                (key, scope, workspace_id, status, message, revision, updated_by, updated_at)
             VALUES ({key}, {scope}, {workspace_id}, 'active', {message}, {next_revision}, {updated_by},
                     clock_timestamp())
             ON CONFLICT (key) DO UPDATE SET
                scope = EXCLUDED.scope,
                workspace_id = EXCLUDED.workspace_id,
                status = EXCLUDED.status,
                message = EXCLUDED.message,
                revision = EXCLUDED.revision,
                updated_by = EXCLUDED.updated_by,
                updated_at = EXCLUDED.updated_at
             RETURNING scope, status, message, revision, updated_at, updated_by"
        )
        .insert_returning_as::<MaintenanceStateRow>()
        .await?;
        let Some(saved) = saved else {
            return Ok(Err(AppError::InternalError));
        };

        Ok(Ok(saved.into_dto()))
    })
    .await??;

    let _ = audit::record_for(
        auth,
        "maintenance_entered",
        "maintenance",
        &key,
        json!({ "scope": scope, "message": state.message, "revision": state.revision }),
    )
    .await;

    Ok(state)
}

pub async fn exit_maintenance(
    auth: &AuthUser,
    scope: &str,
    expected_revision: Option<i64>,
) -> Result<MaintenanceStateDto, AppError> {
    let scope = parse_scope(scope)?;
    ensure_scope_allowed(auth, scope)?;

    let key = scope_key(scope, auth.workspace_id);
    let workspace_id = scope_workspace_id(auth, scope);
    let updated_by = auth.id;

    let outcome: ExitOutcome = db::transaction(async |_| {
        let current = db::query!(
            "SELECT scope, status, message, revision, updated_at, updated_by
             FROM maintenance_states
             WHERE key = {key}
             FOR UPDATE"
        )
        .select_one_as::<MaintenanceStateRow>()
        .await?;
        let current_revision = current.as_ref().map(|row| row.revision).unwrap_or(0);
        if expected_revision.is_some_and(|expected| expected != current_revision) {
            return Ok(Err(AppError::MaintenanceConflict));
        }
        let Some(current) = current else {
            return Ok(Ok(ExitOutcome::Unchanged(MaintenanceStateDto::off(scope))));
        };
        let current = current.into_dto();
        if !current.active {
            return Ok(Ok(ExitOutcome::Unchanged(current)));
        }

        let next_revision = current.revision + 1;
        let message = "";
        let saved = db::query!(
            "INSERT INTO maintenance_states
                (key, scope, workspace_id, status, message, revision, updated_by, updated_at)
             VALUES ({key}, {scope}, {workspace_id}, 'off', {message}, {next_revision}, {updated_by},
                     clock_timestamp())
             ON CONFLICT (key) DO UPDATE SET
                scope = EXCLUDED.scope,
                workspace_id = EXCLUDED.workspace_id,
                status = EXCLUDED.status,
                message = EXCLUDED.message,
                revision = EXCLUDED.revision,
                updated_by = EXCLUDED.updated_by,
                updated_at = EXCLUDED.updated_at
             RETURNING scope, status, message, revision, updated_at, updated_by"
        )
        .insert_returning_as::<MaintenanceStateRow>()
        .await?;
        let Some(saved) = saved else {
            return Ok(Err(AppError::InternalError));
        };

        Ok(Ok(ExitOutcome::Exited(saved.into_dto())))
    })
    .await??;

    match outcome {
        ExitOutcome::Unchanged(state) => Ok(state),
        ExitOutcome::Exited(state) => {
            let _ = audit::record_for(
                auth,
                "maintenance_exited",
                "maintenance",
                &key,
                json!({ "scope": scope, "revision": state.revision }),
            )
            .await;

            Ok(state)
        }
    }
}

pub async fn is_maintenance_active() -> Result<bool, AppError> {
    let count: Option<i64> = db::query!("SELECT count(*) AS count FROM maintenance_states WHERE status = 'active'")
        .scalar::<i64>()
        .await?;

    Ok(count.unwrap_or(0) > 0)
}

/// Global public status: server-wide maintenance takes precedence, otherwise the most recently
/// updated active workspace maintenance is reported.
pub async fn public_maintenance() -> Result<PublicMaintenanceDto, AppError> {
    let row = db::query!(
        "SELECT scope, status, message, revision, updated_at, updated_by
         FROM maintenance_states
         WHERE status = 'active'
         ORDER BY (scope = 'server') DESC, updated_at DESC, key ASC
         LIMIT 1"
    )
    .select_one_as::<MaintenanceStateRow>()
    .await
    .map_err(|error| {
        tracing::error!(%error, "maintenance status query failed");
        AppError::MaintenanceUnavailable
    })?;

    Ok(match row {
        Some(row) => PublicMaintenanceDto {
            blocked: true,
            status: STATUS_ACTIVE.to_owned(),
            message: Some(if row.message.trim().is_empty() {
                DEFAULT_MAINTENANCE_MESSAGE.to_owned()
            } else {
                row.message
            }),
        },
        None => PublicMaintenanceDto {
            blocked: false,
            status: STATUS_OFF.to_owned(),
            message: None,
        },
    })
}

pub async fn database_ok() -> bool {
    match db::query!("SELECT 1::bigint AS ok").scalar::<i64>().await {
        Ok(Some(1)) => true,
        Ok(_) => false,
        Err(error) => {
            tracing::warn!(%error, "database health probe failed");
            false
        }
    }
}

pub fn probe_storage() -> bool {
    let directory = Path::new(UPLOADS_DIR);
    if let Err(error) = std::fs::create_dir_all(directory) {
        tracing::warn!(%error, "storage health probe could not create uploads directory");
        return false;
    }

    let path = directory.join(format!(".health-probe-{}", laravel::str::uuid7()));
    let payload = b"ok";
    let result = (|| -> std::io::Result<bool> {
        std::fs::write(&path, payload)?;
        let read = std::fs::read(&path)?;
        Ok(read == payload)
    })();
    let removed = std::fs::remove_file(&path);

    match (result, removed) {
        (Ok(true), Ok(())) => true,
        (Ok(true), Err(error)) => {
            tracing::warn!(%error, "storage health probe could not remove its probe file");
            false
        }
        (Ok(false), _) => {
            tracing::warn!("storage health probe read back unexpected bytes");
            false
        }
        (Err(error), _) => {
            tracing::warn!(%error, "storage health probe failed");
            false
        }
    }
}

pub async fn readiness() -> Result<ReadinessStatus, AppError> {
    let maintenance_active = is_maintenance_active().await.unwrap_or(false);
    let database_ok = database_ok().await;
    let storage_ok = probe_storage();

    Ok(ReadinessStatus {
        maintenance_active,
        database_ok,
        storage_ok,
    })
}

pub async fn public_health() -> PublicHealthDto {
    let database_ok = database_ok().await;
    let storage_ok = probe_storage();

    PublicHealthDto {
        status: if database_ok && storage_ok {
            "healthy".to_owned()
        } else {
            "degraded".to_owned()
        },
        timestamp: laravel::now().into(),
        version: laravel::VERSION.to_owned(),
        uptime_seconds: uptime_seconds(),
        checks: PublicHealthChecksDto {
            database: check_status(database_ok).to_owned(),
            storage: check_status(storage_ok).to_owned(),
        },
    }
}

/// Fallback health payload used by settings rendering when the probe cannot run.
pub fn unavailable_system_health() -> SystemHealthDto {
    SystemHealthDto {
        status: "degraded".to_owned(),
        observed_at: laravel::now().into(),
        version: laravel::VERSION.to_owned(),
        uptime_seconds: uptime_seconds(),
        components: vec![
            HealthComponentDto {
                id: "database".to_owned(),
                label: "Database".to_owned(),
                status: "unavailable".to_owned(),
                message: "Status kesehatan belum dapat dimuat".to_owned(),
            },
            HealthComponentDto {
                id: "storage".to_owned(),
                label: "Penyimpanan".to_owned(),
                status: "unavailable".to_owned(),
                message: "Status kesehatan belum dapat dimuat".to_owned(),
            },
            HealthComponentDto {
                id: "mail".to_owned(),
                label: "Email".to_owned(),
                status: "not_configured".to_owned(),
                message: "Konfigurasi email belum dapat dimuat".to_owned(),
            },
            HealthComponentDto {
                id: "maintenance".to_owned(),
                label: "Mode Maintenance".to_owned(),
                status: "ok".to_owned(),
                message: "Tidak ada maintenance".to_owned(),
            },
        ],
        queues: HealthQueuesDto::default(),
        maintenance: PublicMaintenanceDto {
            blocked: false,
            status: STATUS_OFF.to_owned(),
            message: None,
        },
    }
}

pub async fn system_health(auth: &AuthUser) -> Result<SystemHealthDto, AppError> {
    if !auth.has_permission(PERM_SETTINGS) {
        return Err(AppError::Forbidden);
    }

    let database_ok = database_ok().await;
    let storage_ok = probe_storage();
    let maintenance = public_maintenance().await.unwrap_or_else(|error| {
        tracing::warn!(%error, "maintenance status unavailable for system health");
        PublicMaintenanceDto {
            blocked: false,
            status: STATUS_OFF.to_owned(),
            message: None,
        }
    });

    let mailer = std::env::var("MAIL_MAILER")
        .ok()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "log".to_owned());
    let mail = if mailer.eq_ignore_ascii_case("log") {
        HealthComponentDto {
            id: "mail".to_owned(),
            label: "Email".to_owned(),
            status: "not_configured".to_owned(),
            message: MAINTENANCE_LOGGED_MAILER_MESSAGE.to_owned(),
        }
    } else {
        HealthComponentDto {
            id: "mail".to_owned(),
            label: "Email".to_owned(),
            status: "ok".to_owned(),
            message: format!("Mailer: {mailer}"),
        }
    };

    let components = vec![
        HealthComponentDto {
            id: "database".to_owned(),
            label: "Database".to_owned(),
            status: check_status(database_ok).to_owned(),
            message: if database_ok {
                "Database terhubung".to_owned()
            } else {
                "Database tidak dapat dihubungi".to_owned()
            },
        },
        HealthComponentDto {
            id: "storage".to_owned(),
            label: "Penyimpanan".to_owned(),
            status: check_status(storage_ok).to_owned(),
            message: if storage_ok {
                "Penyimpanan uploads dapat ditulis".to_owned()
            } else {
                "Penyimpanan uploads tidak dapat ditulis".to_owned()
            },
        },
        mail,
        HealthComponentDto {
            id: "maintenance".to_owned(),
            label: "Mode Maintenance".to_owned(),
            status: if maintenance.blocked { "degraded" } else { "ok" }.to_owned(),
            message: if maintenance.blocked {
                "Maintenance aktif".to_owned()
            } else {
                "Tidak ada maintenance".to_owned()
            },
        },
    ];

    let degraded = components
        .iter()
        .any(|component| matches!(component.status.as_str(), "unavailable" | "degraded"));

    Ok(SystemHealthDto {
        status: if degraded { "degraded" } else { "healthy" }.to_owned(),
        observed_at: laravel::now().into(),
        version: laravel::VERSION.to_owned(),
        uptime_seconds: uptime_seconds(),
        components,
        queues: health_queues(auth.workspace_id).await,
        maintenance,
    })
}

async fn health_queues(workspace_id: Uuid) -> HealthQueuesDto {
    let email_pending = count_result(
        db::query!(
            "SELECT count(*) AS count FROM email_outbox
             WHERE workspace_id = {workspace_id} AND status = 'pending'"
        )
        .scalar::<i64>()
        .await,
    );
    let email_failed = count_result(
        db::query!(
            "SELECT count(*) AS count FROM email_outbox
             WHERE workspace_id = {workspace_id} AND status = 'failed'"
        )
        .scalar::<i64>()
        .await,
    );
    let jobs_pending = count_result(db::query!("SELECT count(*) AS count FROM jobs").scalar::<i64>().await);
    let jobs_failed = count_result(
        db::query!("SELECT count(*) AS count FROM failed_jobs")
            .scalar::<i64>()
            .await,
    );

    HealthQueuesDto {
        email_pending,
        email_failed,
        jobs_pending,
        jobs_failed,
    }
}

pub async fn metrics_text() -> String {
    let maintenance_active = is_maintenance_active().await.unwrap_or(false);
    let email_pending = count_result(
        db::query!("SELECT count(*) AS count FROM email_outbox WHERE status = 'pending'")
            .scalar::<i64>()
            .await,
    );
    let email_failed = count_result(
        db::query!("SELECT count(*) AS count FROM email_outbox WHERE status = 'failed'")
            .scalar::<i64>()
            .await,
    );
    let email_sent = count_result(
        db::query!("SELECT count(*) AS count FROM email_outbox WHERE status = 'sent'")
            .scalar::<i64>()
            .await,
    );
    let jobs_pending = count_result(db::query!("SELECT count(*) AS count FROM jobs").scalar::<i64>().await);
    let jobs_failed = count_result(
        db::query!("SELECT count(*) AS count FROM failed_jobs")
            .scalar::<i64>()
            .await,
    );

    let version = laravel::VERSION;
    let uptime = uptime_seconds();
    let maintenance_gauge = if maintenance_active { 1 } else { 0 };

    format!(
        "# HELP nuralink_build_info Build information for the running Nuralink application.\n\
         # TYPE nuralink_build_info gauge\n\
         nuralink_build_info{{laravel=\"{version}\"}} 1\n\
         # HELP nuralink_uptime_seconds Process uptime in seconds.\n\
         # TYPE nuralink_uptime_seconds gauge\n\
         nuralink_uptime_seconds {uptime}\n\
         # HELP nuralink_maintenance_active Whether maintenance mode is active (1) or not (0).\n\
         # TYPE nuralink_maintenance_active gauge\n\
         nuralink_maintenance_active {maintenance_gauge}\n\
         # HELP nuralink_email_outbox Email outbox rows by status.\n\
         # TYPE nuralink_email_outbox gauge\n\
         nuralink_email_outbox{{status=\"pending\"}} {email_pending}\n\
         nuralink_email_outbox{{status=\"failed\"}} {email_failed}\n\
         nuralink_email_outbox{{status=\"sent\"}} {email_sent}\n\
         # HELP nuralink_jobs_pending Pending database queue jobs.\n\
         # TYPE nuralink_jobs_pending gauge\n\
         nuralink_jobs_pending {jobs_pending}\n\
         # HELP nuralink_jobs_failed Failed database queue jobs.\n\
         # TYPE nuralink_jobs_failed gauge\n\
         nuralink_jobs_failed {jobs_failed}\n"
    )
}

/// Metrics are always protected when a token is configured. Without a configured token they are
/// only readable outside production so local probes and tests keep working.
pub fn metrics_authorized(configured_token: Option<&str>, auth_header: Option<&str>, is_production: bool) -> bool {
    let expected = configured_token.map(str::trim).filter(|token| !token.is_empty());
    match expected {
        Some(expected) => {
            let Some(presented) = bearer_token(auth_header) else {
                return false;
            };
            constant_time_eq(expected.as_bytes(), presented.as_bytes())
        }
        None => !is_production,
    }
}

fn bearer_token(auth_header: Option<&str>) -> Option<&str> {
    let (scheme, token) = auth_header?.split_once(' ')?;
    let token = token.trim();
    (scheme.eq_ignore_ascii_case("bearer") && !token.is_empty()).then_some(token)
}

fn constant_time_eq(expected: &[u8], presented: &[u8]) -> bool {
    if expected.len() != presented.len() {
        return false;
    }
    let mut difference = 0_u8;
    for (left, right) in expected.iter().zip(presented) {
        difference |= left ^ right;
    }
    difference == 0
}

pub fn uptime_seconds() -> i64 {
    static START: OnceLock<Instant> = OnceLock::new();
    let start = START.get_or_init(Instant::now);
    i64::try_from(start.elapsed().as_secs()).unwrap_or(i64::MAX)
}

fn check_status(ok: bool) -> &'static str {
    if ok { "ok" } else { "unavailable" }
}

fn count_result(result: laravel::Result<Option<i64>>) -> i64 {
    match result {
        Ok(Some(count)) => count,
        Ok(None) => 0,
        Err(error) => {
            tracing::debug!(%error, "operations metric query failed");
            0
        }
    }
}
