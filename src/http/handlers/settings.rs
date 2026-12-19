use laravel::auth::{Auth, Authenticated};
use laravel::axum::body::Bytes;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};

use crate::auth::{PERM_SETTINGS, PERM_USERS, Principal};
use crate::dto::auth_security::ChangePasswordRequest;
use crate::dto::notifications::{
    NotificationSettingsDto, TestNotificationChannelRequest, UpdateNotificationSettingsRequest,
};
use crate::dto::sample_data::SampleDataStatusDto;
use crate::dto::ticket_sla::ServiceCalendarDto;
use crate::dto::workspace_settings::{
    SetFeatureInput, UpdateFeatureRequest, UpdateWorkspaceSettingsInput, UpdateWorkspaceSettingsRequest,
};
use crate::http::handlers::api_tokens_support::decode_create_request;
use crate::http::handlers::master_data_support::decode_json;
use crate::http::handlers::message_templates_support::decode_save_request;
use crate::http::handlers::{document_support, operations_support, sample_data_support};
use crate::services::{
    api_tokens as api_token_service, audit, auth_security, documents, message_templates, notifications, operations,
    roles as role_service, sample_data, ticket_sla, workspace_settings,
};
use crate::support::errors::web_validation;
use crate::support::{AppError, parse_uuid};

pub async fn index(Authenticated(principal): Authenticated<Principal>) -> laravel::Result<Page> {
    render_settings(principal, "general").await
}

pub async fn tab(
    Authenticated(principal): Authenticated<Principal>,
    Params(tab): Params<String>,
) -> laravel::Result<Page> {
    match tab.as_str() {
        "general" | "features" => render_settings(principal, &tab).await,
        "templates" | "message-templates" => render_settings(principal, "templates").await,
        "documents" | "document-studio" => render_settings(principal, "documents").await,
        "audit" => render_settings(principal, "audit").await,
        "api-tokens" | "api_tokens" => render_settings(principal, "api-tokens").await,
        "security" => render_settings(principal, "security").await,
        "email" => render_settings(principal, "email").await,
        "sample-data" | "sample_data" => render_settings(principal, "sample-data").await,
        "backup" => render_settings(principal, "backup").await,
        "health" => render_settings(principal, "health").await,
        "maintenance" => render_settings(principal, "maintenance").await,
        _ => Err(laravel::abort(404)),
    }
}

pub async fn sample_data_tab(Authenticated(principal): Authenticated<Principal>) -> laravel::Result<Page> {
    render_settings(principal, "sample-data").await
}

pub async fn message_templates_tab(Authenticated(principal): Authenticated<Principal>) -> laravel::Result<Page> {
    render_settings(principal, "templates").await
}

pub async fn documents_tab(Authenticated(principal): Authenticated<Principal>) -> laravel::Result<Page> {
    render_settings(principal, "documents").await
}

pub async fn api_tokens_tab(Authenticated(principal): Authenticated<Principal>) -> laravel::Result<Page> {
    render_settings(principal, "api-tokens").await
}

pub async fn create_api_token(
    Authenticated(principal): Authenticated<Principal>,
    body: Bytes,
) -> laravel::Result<Redirect> {
    let auth = principal.auth_user();
    let request = decode_create_request(body.as_ref()).map_err(web_validation)?;
    let response = api_token_service::create_api_token(&auth, request)
        .await
        .map_err(web_validation)?;

    inertia::flash("toast", "API token created.")?;
    inertia::flash("api_token_raw", response.raw_token)?;

    Ok(Redirect::to("/settings/api-tokens"))
}

pub async fn change_password(
    Authenticated(principal): Authenticated<Principal>,
    auth: Auth<Principal>,
    Valid(request): Valid<ChangePasswordRequest>,
) -> laravel::Result<Redirect> {
    auth_security::validate_new_password(request.new_password.as_str()).map_err(web_validation)?;

    let auth_user = principal.auth_user();
    let key = format!("change-password:{}", auth_user.id);
    match rate_limit::attempt(&key, Limit::per_minute(5)).await {
        Ok(Ok(_)) => {}
        Ok(Err(_)) | Err(_) => return Err(AppError::RateLimited.into()),
    }

    if !auth.check_password(&request.old_password).await? {
        return Err(web_validation(AppError::InvalidCredentials));
    }

    auth.update_password(&request.new_password).await?;
    auth_security::record_password_changed(&auth_user).await;

    inertia::flash("toast", "Password updated. Sesi lain telah dikeluarkan.")?;

    Ok(Redirect::to("/settings/security"))
}

pub async fn revoke_sessions(
    Authenticated(principal): Authenticated<Principal>,
    session: Session,
) -> laravel::Result<Redirect> {
    let auth = principal.auth_user();
    let current_session_id = session.id();
    auth_security::revoke_other_sessions(&auth, Some(&current_session_id))
        .await
        .map_err(web_validation)?;

    inertia::flash("toast", "Sesi lain telah dikeluarkan.")?;

    Ok(Redirect::to("/settings/security"))
}

pub async fn revoke_api_token(
    Authenticated(principal): Authenticated<Principal>,
    Params(id): Params<String>,
) -> laravel::Result<Redirect> {
    let token_id = parse_uuid(&id).map_err(web_validation)?;
    let auth = principal.auth_user();
    api_token_service::revoke_api_token(&auth, token_id)
        .await
        .map_err(web_validation)?;

    inertia::flash("toast", "API token revoked.")?;

    Ok(Redirect::to("/settings/api-tokens"))
}

pub async fn update(
    Authenticated(principal): Authenticated<Principal>,
    Valid(request): Valid<UpdateWorkspaceSettingsRequest>,
) -> laravel::Result<Redirect> {
    let auth = principal.auth_user();
    workspace_settings::update(&auth, UpdateWorkspaceSettingsInput::from(request))
        .await
        .map_err(web_validation)?;

    inertia::flash("toast", "Settings saved.")?;

    Ok(redirect!(index))
}

pub async fn update_feature(
    Authenticated(principal): Authenticated<Principal>,
    Params(key): Params<String>,
    Valid(request): Valid<UpdateFeatureRequest>,
) -> laravel::Result<Redirect> {
    let auth = principal.auth_user();
    workspace_settings::set_feature(&auth, &key, SetFeatureInput::from(request))
        .await
        .map_err(web_validation)?;

    inertia::flash("toast", "Feature updated.")?;

    Ok(redirect!(index))
}

pub async fn update_message_templates(
    Authenticated(principal): Authenticated<Principal>,
    body: Bytes,
) -> laravel::Result<Redirect> {
    let auth = principal.auth_user();
    message_templates::ensure_save_permission(&auth).map_err(web_validation)?;
    let request = decode_save_request(body.as_ref()).map_err(web_validation)?;
    message_templates::save(&auth, request).await.map_err(web_validation)?;

    inertia::flash("toast", "Message templates saved.")?;

    Ok(Redirect::to("/settings/templates"))
}

pub async fn update_document_settings(
    Authenticated(principal): Authenticated<Principal>,
    body: Bytes,
) -> laravel::Result<Redirect> {
    let auth = principal.auth_user();
    let request = document_support::decode_update_settings_request(body.as_ref()).map_err(web_validation)?;
    documents::update_document_settings(&auth, request)
        .await
        .map_err(web_validation)?;

    inertia::flash("toast", "Document settings saved.")?;

    Ok(Redirect::to("/settings/documents"))
}

pub async fn generate_sample_data(
    Authenticated(principal): Authenticated<Principal>,
    body: Bytes,
) -> laravel::Result<Redirect> {
    let auth = principal.auth_user();
    sample_data_support::ensure_empty_or_json(body.as_ref()).map_err(web_validation)?;
    sample_data::generate(&auth).await.map_err(web_validation)?;

    inertia::flash("toast", "Data contoh berhasil dibuat.")?;

    Ok(Redirect::to("/settings/sample-data"))
}

pub async fn delete_sample_data(
    Authenticated(principal): Authenticated<Principal>,
    body: Bytes,
) -> laravel::Result<Redirect> {
    let auth = principal.auth_user();
    let acknowledge = sample_data_support::decode_web_acknowledge(body.as_ref()).map_err(web_validation)?;
    if !acknowledge {
        return Err(web_validation(AppError::ConfirmationRequired));
    }
    sample_data::delete(&auth).await.map_err(web_validation)?;

    inertia::flash(
        "toast",
        "Data contoh berhasil dihapus. Data asli workspace tidak tersentuh.",
    )?;

    Ok(Redirect::to("/settings/sample-data"))
}

pub async fn enter_maintenance(
    Authenticated(principal): Authenticated<Principal>,
    body: Bytes,
) -> laravel::Result<Redirect> {
    let auth = principal.auth_user();
    let request = operations_support::decode_enter_request(body.as_ref()).map_err(web_validation)?;
    operations::enter_maintenance(
        &auth,
        &request.scope,
        request.message.as_deref(),
        request.acknowledge_write_pause,
        request.expected_revision,
    )
    .await
    .map_err(web_validation)?;

    inertia::flash("toast", "Mode maintenance diaktifkan.")?;

    Ok(Redirect::to("/settings/maintenance"))
}

pub async fn exit_maintenance(
    Authenticated(principal): Authenticated<Principal>,
    body: Bytes,
) -> laravel::Result<Redirect> {
    let auth = principal.auth_user();
    let request = operations_support::decode_exit_request(body.as_ref()).map_err(web_validation)?;
    operations::exit_maintenance(&auth, &request.scope, request.expected_revision)
        .await
        .map_err(web_validation)?;

    inertia::flash("toast", "Mode maintenance dinonaktifkan.")?;

    Ok(Redirect::to("/settings/maintenance"))
}

pub async fn send_test_email(Authenticated(principal): Authenticated<Principal>) -> laravel::Result<Redirect> {
    let auth = principal.auth_user();
    let key = format!("email-test:{}", auth.id);
    match rate_limit::attempt(&key, Limit::per_minute(2)).await {
        Ok(Ok(_)) => {}
        Ok(Err(_)) | Err(_) => return Err(AppError::RateLimited.into()),
    }

    notifications::send_test_email(&auth).await.map_err(web_validation)?;

    inertia::flash("toast", "Email tes telah diantrekan.")?;

    Ok(Redirect::to("/settings/email"))
}

pub async fn update_ticket_sla_calendar(
    Authenticated(principal): Authenticated<Principal>,
    body: Bytes,
) -> laravel::Result<Redirect> {
    let auth = principal.auth_user();
    ticket_sla::set_service_calendar(&auth, body.as_ref())
        .await
        .map_err(web_validation)?;

    inertia::flash("toast", "Kalender SLA disimpan.")?;

    Ok(Redirect::to("/settings"))
}

pub async fn update_notification_settings(
    Authenticated(principal): Authenticated<Principal>,
    body: Bytes,
) -> laravel::Result<Redirect> {
    let auth = principal.auth_user();
    let request: UpdateNotificationSettingsRequest = decode_json(body.as_ref()).map_err(web_validation)?;
    notifications::update_settings(&auth, request.into())
        .await
        .map_err(web_validation)?;

    inertia::flash("toast", "Pengaturan notifikasi disimpan.")?;

    Ok(Redirect::to("/settings/email"))
}

pub async fn test_notification_channel(
    Authenticated(principal): Authenticated<Principal>,
    body: Bytes,
) -> laravel::Result<Redirect> {
    let auth = principal.auth_user();
    let request: TestNotificationChannelRequest = decode_json(body.as_ref()).map_err(web_validation)?;
    let message = notifications::send_test_channel(&auth, &request.channel)
        .await
        .map_err(web_validation)?;

    inertia::flash("toast", message)?;

    Ok(Redirect::to("/settings/email"))
}

async fn render_settings(principal: Principal, tab: &str) -> laravel::Result<Page> {
    let auth = principal.auth_user();
    let settings = workspace_settings::get(&auth).await?;
    let feature_list = workspace_settings::list_features(&auth).await?;
    let templates = message_templates::load(&auth).await?;
    let document_settings = match documents::get_document_settings(&auth).await {
        Ok(settings) => settings,
        Err(AppError::Forbidden | AppError::FeatureDisabled) => documents::default_settings(),
        Err(error) => return Err(error.into()),
    };
    let roles = if auth.has_permission(PERM_USERS) {
        role_service::list(&auth).await?.roles
    } else {
        Vec::new()
    };
    let abilities = workspace_settings::abilities(&auth);
    let audit_events = match audit::list_events(&auth, Some("100"), Some("0")).await {
        Ok(response) => response.events,
        Err(AppError::Forbidden) => Vec::new(),
        Err(error) => return Err(error.into()),
    };
    let api_tokens = api_token_service::list_api_tokens(&auth)
        .await
        .unwrap_or_default()
        .tokens;
    let sample_data = if auth.has_permission(PERM_SETTINGS) {
        sample_data::status(&auth).await.unwrap_or_default()
    } else {
        SampleDataStatusDto::default()
    };
    let email_settings = notifications::mail_settings().await;
    let service_calendar = if auth.has_permission(PERM_SETTINGS) {
        match ticket_sla::get_service_calendar(&auth).await {
            Ok(calendar) => calendar,
            Err(error) => {
                if !matches!(error, AppError::Forbidden) {
                    tracing::warn!(%error, "ticket SLA calendar could not be loaded for settings");
                }
                ServiceCalendarDto::default_for_timezone(&settings.timezone)
            }
        }
    } else {
        ServiceCalendarDto::default_for_timezone(&settings.timezone)
    };
    let notification_settings = if auth.has_permission(PERM_SETTINGS) {
        match notifications::get_settings(&auth).await {
            Ok(settings) => settings,
            Err(error) => {
                if !matches!(error, AppError::Forbidden) {
                    tracing::warn!(%error, "notification settings could not be loaded for settings");
                }
                NotificationSettingsDto::default()
            }
        }
    } else {
        NotificationSettingsDto::default()
    };
    let email_outbox = if auth.has_permission(PERM_SETTINGS) {
        notifications::list_outbox(&auth, Some(50))
            .await
            .map(|list| list.items)
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    let (system_health, maintenance) = if auth.has_permission(PERM_SETTINGS) {
        let system_health = operations::system_health(&auth).await.unwrap_or_else(|error| {
            if !matches!(error, AppError::Forbidden) {
                tracing::warn!(%error, "system health could not be loaded for settings");
            }
            operations::unavailable_system_health()
        });
        let maintenance = operations::maintenance_snapshot(&auth).await.unwrap_or_else(|error| {
            if !matches!(error, AppError::Forbidden) {
                tracing::warn!(%error, "maintenance snapshot could not be loaded for settings");
            }
            operations::default_maintenance_snapshot(&auth)
        });
        (system_health, maintenance)
    } else {
        (
            operations::unavailable_system_health(),
            operations::default_maintenance_snapshot(&auth),
        )
    };

    Ok(inertia::render(
        "Settings/Index",
        props! {
            settings,
            features => feature_list.features,
            message_templates => templates,
            document_settings,
            roles,
            abilities,
            sample_data,
            email_settings,
            service_calendar,
            notification_settings,
            email_outbox,
            audit_events,
            api_tokens,
            system_health,
            maintenance,
            tab => tab.to_owned(),
        },
    ))
}
