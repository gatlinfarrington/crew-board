pub mod auth;
pub mod health;
pub mod tenants;
pub mod users;

use utoipa::OpenApi;
use utoipa_axum::{router::OpenApiRouter, routes};

use crate::AppState;

#[derive(OpenApi)]
#[openapi(
    info(
        title = "CrewBoard API",
        version = "0.1.0",
        description = "Multi-tenant Field Service Management API (OpenAPI 3.1 single source of truth)."
    ),
    tags(
        (name = "Health", description = "Liveness and readiness probes"),
        (name = "Public", description = "Tenant-scoped public endpoints for branding, requests, and customer live status"),
        (name = "Auth", description = "Argon2id login, HttpOnly session cookies, mobile Bearer tokens, and TOTP MFA"),
        (name = "Users", description = "Tenant team management with RBAC and seat-limit enforcement")
    )
)]
pub struct ApiDoc;

pub fn openapi_router() -> OpenApiRouter<AppState> {
    OpenApiRouter::with_openapi(ApiDoc::openapi())
        .routes(routes!(health::healthz))
        .routes(routes!(health::readyz))
        .routes(routes!(tenants::get_public_tenant_config))
        .routes(routes!(auth::login))
        .routes(routes!(auth::logout))
        .routes(routes!(auth::me))
        .routes(routes!(auth::mfa_setup))
        .routes(routes!(auth::mfa_verify))
        .routes(routes!(users::list_users, users::create_user))
}

/// Builds the OpenAPI 3.1 document without needing a live database connection.
pub fn build_openapi_doc() -> utoipa::openapi::OpenApi {
    let (_, api) = openapi_router().split_for_parts();
    api
}
