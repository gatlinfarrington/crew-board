use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::Serialize;
use thiserror::Error;
use utoipa::ToSchema;

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ProblemDetails {
    /// Machine-readable error code (e.g. `unauthorized`, `mfa_required`, `tenant_not_found`).
    pub code: &'static str,
    /// Human-readable summary suitable for office staff or API consumers.
    pub detail: String,
    /// HTTP status code.
    pub status: u16,
}

#[derive(Debug, Error)]
pub enum AppError {
    #[error("tenant not found")]
    TenantNotFound,

    #[error("unauthorized: {0}")]
    Unauthorized(String),

    #[error("mfa required")]
    MfaRequired,

    #[error("bad request: {0}")]
    BadRequest(String),

    #[error("not found: {0}")]
    NotFound(String),

    #[error("conflict: {0}")]
    Conflict(String),

    #[error("forbidden: {0}")]
    Forbidden(String),

    #[error("too many requests: {0}")]
    TooManyRequests(String),

    #[error("service unavailable: {0}")]
    ServiceUnavailable(String),

    #[error("internal error: {0}")]
    Internal(String),

    #[error("database error")]
    Database(#[from] sqlx::Error),
}

impl AppError {
    fn status_and_code(&self) -> (StatusCode, &'static str, String) {
        match self {
            Self::TenantNotFound => (
                StatusCode::NOT_FOUND,
                "tenant_not_found",
                "No CrewBoard workspace matches this host or tenant slug.".to_string(),
            ),
            Self::Unauthorized(msg) => (StatusCode::UNAUTHORIZED, "unauthorized", msg.clone()),
            Self::MfaRequired => (
                StatusCode::UNAUTHORIZED,
                "mfa_required",
                "Enter your 6-digit authenticator code or a recovery code to finish signing in."
                    .to_string(),
            ),
            Self::BadRequest(msg) => (StatusCode::BAD_REQUEST, "bad_request", msg.clone()),
            Self::NotFound(msg) => (StatusCode::NOT_FOUND, "not_found", msg.clone()),
            Self::Conflict(msg) => (StatusCode::CONFLICT, "conflict", msg.clone()),
            Self::Forbidden(msg) => (StatusCode::FORBIDDEN, "forbidden", msg.clone()),
            Self::TooManyRequests(msg) => (
                StatusCode::TOO_MANY_REQUESTS,
                "too_many_requests",
                msg.clone(),
            ),
            Self::ServiceUnavailable(msg) => (
                StatusCode::SERVICE_UNAVAILABLE,
                "service_unavailable",
                msg.clone(),
            ),
            Self::Internal(_) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal_error",
                "An unexpected internal error occurred.".to_string(),
            ),
            Self::Database(_) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal_error",
                "An unexpected database error occurred.".to_string(),
            ),
        }
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        match self {
            Self::Database(ref err) => tracing::error!(error = %err, "database query failed"),
            Self::Internal(ref msg) => tracing::error!(error = %msg, "internal server error"),
            _ => {}
        }
        let (status, code, detail) = self.status_and_code();
        let body = ProblemDetails {
            code,
            detail,
            status: status.as_u16(),
        };
        (status, Json(body)).into_response()
    }
}
