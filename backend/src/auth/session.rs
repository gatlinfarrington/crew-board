use axum::{
    extract::FromRequestParts,
    http::{Method, header, request::Parts},
};
use cookie::{Cookie, SameSite};
use uuid::Uuid;

use crate::{
    AppState,
    auth::{crypto::hash_session_token, rbac::Role},
    db::tenant_tx::TenantTx,
    error::AppError,
    middleware::tenant::ResolvedTenant,
};

pub const SESSION_COOKIE_NAME: &str = "cb_session";

#[derive(Debug, Clone)]
pub struct AuthSession {
    pub session_id: Uuid,
    pub user_id: Uuid,
    pub email: String,
    pub full_name: String,
    pub role: Role,
    pub crew_id: Option<Uuid>,
    pub mfa_enabled: bool,
    pub tenant: ResolvedTenant,
}

/// Extractor requiring office-level access (`owner` or `dispatcher`).
#[derive(Debug, Clone)]
pub struct RequireOffice(pub AuthSession);

/// Extractor requiring shop owner access (`owner`).
#[derive(Debug, Clone)]
pub struct RequireOwner(pub AuthSession);

pub fn build_session_cookie(token: &str, secure: bool, ttl_hours: i64) -> String {
    Cookie::build((SESSION_COOKIE_NAME, token.to_owned()))
        .path("/")
        .http_only(true)
        .same_site(SameSite::Lax)
        .secure(secure)
        .max_age(cookie::time::Duration::hours(ttl_hours))
        .build()
        .to_string()
}

pub fn build_clear_session_cookie(secure: bool) -> String {
    Cookie::build((SESSION_COOKIE_NAME, ""))
        .path("/")
        .http_only(true)
        .same_site(SameSite::Lax)
        .secure(secure)
        .max_age(cookie::time::Duration::ZERO)
        .build()
        .to_string()
}

enum AuthTransport {
    Cookie(String),
    Bearer(String),
}

fn extract_transport(parts: &Parts) -> Option<AuthTransport> {
    if let Some(auth_val) = parts
        .headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        && let Some(token) = auth_val.strip_prefix("Bearer ").map(str::trim)
        && !token.is_empty()
    {
        return Some(AuthTransport::Bearer(token.to_owned()));
    }

    for cookie_header in parts.headers.get_all(header::COOKIE) {
        if let Ok(raw) = cookie_header.to_str() {
            for item in Cookie::split_parse(raw).flatten() {
                if item.name() == SESSION_COOKIE_NAME && !item.value().is_empty() {
                    return Some(AuthTransport::Cookie(item.value().to_owned()));
                }
            }
        }
    }

    None
}

fn verify_csrf_origin(parts: &Parts, allowed_origins: &[String]) -> Result<(), AppError> {
    if matches!(parts.method, Method::GET | Method::HEAD | Method::OPTIONS) {
        return Ok(());
    }

    let Some(origin) = parts
        .headers
        .get(header::ORIGIN)
        .and_then(|v| v.to_str().ok())
    else {
        return Ok(());
    };

    if allowed_origins.iter().any(|o| o.eq_ignore_ascii_case(origin)) {
        return Ok(());
    }

    // Allow same-host origin (e.g. `https://sonoranridge.crewboard.com`)
    if let Some(host) = parts
        .headers
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
    {
        let origin_host = origin
            .strip_prefix("https://")
            .or_else(|| origin.strip_prefix("http://"))
            .unwrap_or("");
        if origin_host.eq_ignore_ascii_case(host) {
            return Ok(());
        }
    }

    Err(AppError::Forbidden("Cross-origin request rejected.".into()))
}

#[derive(sqlx::FromRow)]
struct SessionUserRow {
    session_id: Uuid,
    user_id: Uuid,
    email: String,
    full_name: String,
    role: String,
    crew_id: Option<Uuid>,
    mfa_enabled: bool,
}

impl FromRequestParts<AppState> for AuthSession {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let tenant = ResolvedTenant::from_request_parts(parts, state).await?;

        let transport = extract_transport(parts)
            .ok_or_else(|| AppError::Unauthorized("Authentication required.".into()))?;

        let (raw_token, expected_kind) = match transport {
            AuthTransport::Cookie(token) => {
                verify_csrf_origin(parts, &state.config.cors_origins)?;
                (token, "web")
            }
            AuthTransport::Bearer(token) => (token, "mobile_bearer"),
        };

        let token_hash = hash_session_token(&raw_token);

        // RLS-scoped lookup: guarantees a session created in Tenant A can NEVER resolve in Tenant B
        let mut tx = TenantTx::begin(&state.pool, tenant.id).await?;
        let row = sqlx::query_as::<_, SessionUserRow>(
            "SELECT s.id AS session_id,
                    u.id AS user_id,
                    u.email::text AS email,
                    u.full_name,
                    u.role,
                    u.crew_id,
                    u.mfa_enabled
             FROM user_sessions s
             INNER JOIN users u ON u.id = s.user_id
             WHERE s.token_hash = $1
               AND s.client_kind = $2
               AND s.revoked_at IS NULL
               AND s.expires_at > now()
               AND u.active = true",
        )
        .bind(token_hash.as_slice())
        .bind(expected_kind)
        .fetch_optional(&mut *tx)
        .await?;
        tx.commit().await?;

        let row = row.ok_or_else(|| {
            AppError::Unauthorized("Your session has expired. Please sign in again.".into())
        })?;

        let role = Role::parse_db(&row.role)
            .ok_or_else(|| AppError::Internal("unknown user role in database".into()))?;

        Ok(Self {
            session_id: row.session_id,
            user_id: row.user_id,
            email: row.email,
            full_name: row.full_name,
            role,
            crew_id: row.crew_id,
            mfa_enabled: row.mfa_enabled,
            tenant,
        })
    }
}

impl FromRequestParts<AppState> for RequireOffice {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let session = AuthSession::from_request_parts(parts, state).await?;
        if !session.role.is_office_staff() {
            return Err(AppError::Forbidden(
                "Office staff access (owner or dispatcher) is required.".into(),
            ));
        }
        Ok(Self(session))
    }
}

impl FromRequestParts<AppState> for RequireOwner {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let session = AuthSession::from_request_parts(parts, state).await?;
        if !session.role.can_manage_users() {
            return Err(AppError::Forbidden(
                "Shop owner access is required for this action.".into(),
            ));
        }
        Ok(Self(session))
    }
}
