pub mod auth;
pub mod crews;
pub mod events;
pub mod health;
pub mod jobs;
pub mod properties;
pub mod public_portal;
pub mod requests;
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
    components(schemas(crate::events::SseDispatchPayload)),
    tags(
        (name = "Health", description = "Liveness and readiness probes"),
        (name = "Public", description = "Tenant-scoped public endpoints for branding, requests, and customer live status"),
        (name = "Auth", description = "Argon2id login, HttpOnly session cookies, mobile Bearer tokens, and TOTP MFA"),
        (name = "Tenant", description = "Shop settings, trade presets, work hours, and branding"),
        (name = "Users", description = "Tenant team management with RBAC and seat-limit enforcement"),
        (name = "Crews", description = "Crews and time-off scheduling blocks"),
        (name = "Properties", description = "Address-first customer directory and CSV bulk import"),
        (name = "Jobs", description = "Work orders, dispatch board moves, checklists, field notes, and auto-assignment"),
        (name = "Requests", description = "Office inbox for incoming customer service requests"),
        (name = "Events", description = "Real-time tenant-scoped Server-Sent Events dispatch stream")
    )
)]
pub struct ApiDoc;

pub fn openapi_router() -> OpenApiRouter<AppState> {
    OpenApiRouter::with_openapi(ApiDoc::openapi())
        .routes(routes!(health::healthz))
        .routes(routes!(health::readyz))
        .routes(routes!(tenants::get_public_tenant_config))
        .routes(routes!(tenants::update_tenant_settings))
        .routes(routes!(auth::login))
        .routes(routes!(auth::logout))
        .routes(routes!(auth::me))
        .routes(routes!(auth::mfa_setup))
        .routes(routes!(auth::mfa_verify))
        .routes(routes!(users::list_users, users::create_user))
        .routes(routes!(crews::list_crews, crews::create_crew))
        .routes(routes!(crews::update_crew))
        .routes(routes!(crews::list_time_off, crews::create_time_off))
        .routes(routes!(crews::delete_time_off))
        .routes(routes!(properties::list_properties, properties::create_property))
        .routes(routes!(properties::get_property, properties::update_property))
        .routes(routes!(properties::import_customers_csv))
        .routes(routes!(jobs::list_jobs, jobs::create_job))
        .routes(routes!(jobs::auto_assign_jobs))
        .routes(routes!(jobs::get_job, jobs::update_job))
        .routes(routes!(jobs::move_job))
        .routes(routes!(jobs::update_job_status))
        .routes(routes!(jobs::toggle_checklist_item))
        .routes(routes!(jobs::create_field_note))
        .routes(routes!(requests::list_requests))
        .routes(routes!(requests::update_request))
        .routes(routes!(requests::schedule_request))
        .routes(routes!(public_portal::submit_public_request))
        .routes(routes!(public_portal::get_public_status))
        .routes(routes!(events::stream_events))
}

/// Builds the OpenAPI 3.1 document without needing a live database connection.
pub fn build_openapi_doc() -> utoipa::openapi::OpenApi {
    let (_, api) = openapi_router().split_for_parts();
    api
}
