use laravel::errors::Status;
use laravel::http::{IntoResponse, Request, Response, StatusCode};
use laravel::prelude::*;
use laravel::validation::InvalidInput;

#[derive(Debug, thiserror::Error, Status)]
pub enum AppError {
    #[error("{message}")]
    #[status(422)]
    Validation { field: &'static str, message: String },
    #[error("Invalid identifier.")]
    #[status(400)]
    InvalidId,
    #[error("Unauthorized.")]
    #[status(401)]
    Unauthorized,
    #[error("You are not allowed to perform this action.")]
    #[status(403)]
    Forbidden,
    #[error("Project not found.")]
    #[status(404)]
    ProjectNotFound,
    #[error("Role not found.")]
    #[status(404)]
    RoleNotFound,
    #[error("Workspace user not found.")]
    #[status(404)]
    WorkspaceUserNotFound,
    #[error("Workspace not found.")]
    #[status(404)]
    WorkspaceNotFound,
    #[error("Internal server error.")]
    #[status(500)]
    Internal(String),
}

impl AppError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Validation { .. } => "VALIDATION_ERROR",
            Self::InvalidId => "INVALID_ID",
            Self::Unauthorized => "UNAUTHORIZED",
            Self::Forbidden => "FORBIDDEN",
            Self::ProjectNotFound => "PROJECT_NOT_FOUND",
            Self::RoleNotFound => "ROLE_NOT_FOUND",
            Self::WorkspaceUserNotFound => "WORKSPACE_USER_NOT_FOUND",
            Self::WorkspaceNotFound => "WORKSPACE_NOT_FOUND",
            Self::Internal(_) => "INTERNAL_ERROR",
        }
    }
}

impl From<laravel::Error> for AppError {
    fn from(error: laravel::Error) -> Self {
        tracing::error!(error = %error, "service operation failed");
        Self::Internal(error.to_string())
    }
}

/// Turns a service validation failure into a framework validation error so web forms
/// redirect back with their errors and old input instead of rendering a 422 page.
pub fn web_validation(error: AppError) -> laravel::Error {
    match error {
        AppError::Validation { field, message } => InvalidInput::new().with(field, message).into(),
        error => error.into(),
    }
}

pub fn render_invalid_input(error: &InvalidInput, request: &Request, status: StatusCode) -> Option<Response> {
    if !request.expects_json() {
        return None;
    }

    let mut field_errors = serde_json::Map::new();
    for (field, messages) in error.errors() {
        if let Some(first) = messages.first() {
            field_errors.insert(field.clone(), serde_json::Value::String(first.clone()));
        }
    }

    let body = serde_json::json!({
        "code": "VALIDATION_ERROR",
        "message": error.to_string(),
        "request_id": request_id(request),
        "field_errors": field_errors,
    });

    Some((status, Json(body)).into_response())
}

pub fn respond_unauthenticated(response: Response, error: &laravel::Error, request: &Request) -> Response {
    if request.expects_json() && error.status() == StatusCode::UNAUTHORIZED {
        let body = serde_json::json!({
            "code": "UNAUTHORIZED",
            "message": "Unauthenticated.",
            "request_id": request_id(request),
        });

        return (StatusCode::UNAUTHORIZED, Json(body)).into_response();
    }

    response
}

pub fn render_app_error(error: &AppError, request: &Request, status: StatusCode) -> Option<Response> {
    if !request.expects_json() {
        return None;
    }

    let mut body = serde_json::json!({
        "code": error.code(),
        "message": error.to_string(),
        "request_id": request_id(request),
    });

    if let AppError::Validation { field, message } = error {
        body["field_errors"] = serde_json::json!({ *field: message });
    }

    Some((status, Json(body)).into_response())
}

fn request_id(request: &Request) -> String {
    request
        .header("x-request-id")
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| laravel::str::uuid7().to_string())
}
