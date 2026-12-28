use axum::{
    Json,
    extract::State,
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::IntoResponse,
};
use chrono::{Duration, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;
use totp_rs::{Builder as TotpBuilder, Secret as TotpSecret};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    AppState,
    auth::{
        audit,
        crypto::{
            decrypt_secret, dummy_verify_password, encrypt_secret, generate_recovery_codes,
            generate_session_token, hash_recovery_code, verify_password,
        },
        rbac::Role,
        session::{AuthSession, build_clear_session_cookie, build_session_cookie},
    },
    db::tenant_tx::TenantTx,
    error::AppError,
    middleware::tenant::ResolvedTenant,
    routes::tenants::PublicTenantConfigDto,
};

#[derive(Debug, Clone, Copy, Default, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ClientKind {
    #[default]
    Web,
    MobileBearer,
}

impl ClientKind {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Web => "web",
            Self::MobileBearer => "mobile_bearer",
        }
    }
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct LoginRequest {
    pub email: String,
    pub password: String,
    /// Optional 6-digit TOTP authenticator code or single-use recovery code (`XXXX-XXXX`).
    pub mfa_code: Option<String>,
    /// Defaults to `web` (HttpOnly cookie). Pass `mobile_bearer` for native mobile clients.
    #[serde(default)]
    pub client_kind: ClientKind,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AuthUserDto {
    pub id: Uuid,
    pub email: String,
    pub full_name: String,
    pub role: Role,
    pub crew_id: Option<Uuid>,
    pub mfa_enabled: bool,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct LoginResponse {
    pub user: AuthUserDto,
    pub tenant: PublicTenantConfigDto,
    /// Populated only when `clientKind == "mobile_bearer"`. Web sessions use HttpOnly cookies.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bearer_token: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AuthMeResponse {
    pub user: AuthUserDto,
    pub tenant: PublicTenantConfigDto,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct MfaSetupResponse {
    pub otpauth_url: String,
    pub secret_base32: String,
    /// Shown once during setup; store securely as backup access codes.
    pub recovery_codes: Vec<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct MfaVerifyRequest {
    pub code: String,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct MfaVerifyResponse {
    pub mfa_enabled: bool,
}

#[derive(sqlx::FromRow)]
struct LoginUserRow {
    id: Uuid,
    email: String,
    full_name: String,
    role: String,
    crew_id: Option<Uuid>,
    password_hash: String,
    mfa_enabled: bool,
    active: bool,
}

#[derive(sqlx::FromRow)]
struct MfaSecretRow {
    secret_encrypted: Vec<u8>,
    recovery_code_hashes: Vec<String>,
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/login",
    tag = "Auth",
    request_body = LoginRequest,
    responses(
        (status = 200, description = "Signed in; sets HttpOnly session cookie for web clients", body = LoginResponse),
        (status = 401, description = "Invalid credentials or MFA code required", body = crate::error::ProblemDetails)
    )
)]
pub async fn login(
    State(state): State<AppState>,
    tenant: ResolvedTenant,
    headers: HeaderMap,
    Json(payload): Json<LoginRequest>,
) -> Result<impl IntoResponse, AppError> {
    let email = payload.email.trim().to_ascii_lowercase();
    if email.is_empty() || payload.password.is_empty() {
        return Err(AppError::BadRequest(
            "Email and password are required.".into(),
        ));
    }

    let mut tx = TenantTx::begin(&state.pool, tenant.id).await?;
    let user_opt = sqlx::query_as::<_, LoginUserRow>(
        "SELECT id, email::text AS email, full_name, role, crew_id, password_hash, mfa_enabled, active
         FROM users
         WHERE email = $1",
    )
    .bind(&email)
    .fetch_optional(&mut *tx)
    .await?;

    let Some(user) = user_opt else {
        dummy_verify_password(payload.password).await;
        audit::record(
            &mut tx,
            None,
            "auth.login_failed",
            "user",
            None,
            json!({ "reason": "unknown_email" }),
        )
        .await?;
        tx.commit().await?;
        return Err(AppError::Unauthorized(
            "Invalid email or password.".into(),
        ));
    };

    if !user.active {
        dummy_verify_password(payload.password).await;
        audit::record(
            &mut tx,
            Some(user.id),
            "auth.login_failed",
            "user",
            Some(user.id),
            json!({ "reason": "inactive_user" }),
        )
        .await?;
        tx.commit().await?;
        return Err(AppError::Unauthorized(
            "Invalid email or password.".into(),
        ));
    }

    let password_ok = verify_password(payload.password, user.password_hash).await?;
    if !password_ok {
        audit::record(
            &mut tx,
            Some(user.id),
            "auth.login_failed",
            "user",
            Some(user.id),
            json!({ "reason": "invalid_password" }),
        )
        .await?;
        tx.commit().await?;
        return Err(AppError::Unauthorized(
            "Invalid email or password.".into(),
        ));
    }

    if user.mfa_enabled {
        let Some(code_raw) = payload.mfa_code.as_deref().map(str::trim) else {
            tx.rollback().await?;
            return Err(AppError::MfaRequired);
        };
        if code_raw.is_empty() {
            tx.rollback().await?;
            return Err(AppError::MfaRequired);
        }

        let mfa_row = sqlx::query_as::<_, MfaSecretRow>(
            "SELECT secret_encrypted, recovery_code_hashes
             FROM user_mfa_totp
             WHERE user_id = $1 AND verified_at IS NOT NULL",
        )
        .bind(user.id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| AppError::Internal("MFA enabled without verified TOTP secret".into()))?;

        let verified = verify_totp_or_recovery(
            &state.config.mfa_encryption_key,
            &user.email,
            &mfa_row,
            code_raw,
            &mut tx,
            user.id,
        )
        .await?;

        if !verified {
            audit::record(
                &mut tx,
                Some(user.id),
                "auth.mfa_failed",
                "user",
                Some(user.id),
                json!({}),
            )
            .await?;
            tx.commit().await?;
            return Err(AppError::Unauthorized(
                "Invalid authenticator or recovery code.".into(),
            ));
        }
    }

    let role = Role::parse_db(&user.role)
        .ok_or_else(|| AppError::Internal("unknown user role in database".into()))?;

    let (raw_token, token_hash) = generate_session_token()?;
    let expires_at = Utc::now() + Duration::hours(state.config.session_ttl_hours);
    let user_agent = headers
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .chars()
        .take(256)
        .collect::<String>();

    let session_id: Uuid = sqlx::query_scalar(
        "INSERT INTO user_sessions (tenant_id, user_id, token_hash, client_kind, user_agent, expires_at)
         VALUES ($1, $2, $3, $4, $5, $6)
         RETURNING id",
    )
    .bind(tenant.id)
    .bind(user.id)
    .bind(token_hash.as_slice())
    .bind(payload.client_kind.as_str())
    .bind(&user_agent)
    .bind(expires_at)
    .fetch_one(&mut *tx)
    .await?;

    audit::record(
        &mut tx,
        Some(user.id),
        "auth.login_succeeded",
        "user_session",
        Some(session_id),
        json!({ "clientKind": payload.client_kind.as_str() }),
    )
    .await?;

    tx.commit().await?;

    let mut out_headers = HeaderMap::new();
    let bearer_token = match payload.client_kind {
        ClientKind::Web => {
            let cookie_str = build_session_cookie(
                &raw_token,
                state.config.cookie_secure,
                state.config.session_ttl_hours,
            );
            let val = HeaderValue::from_str(&cookie_str)
                .map_err(|e| AppError::Internal(format!("invalid Set-Cookie header: {e}")))?;
            out_headers.insert(header::SET_COOKIE, val);
            None
        }
        ClientKind::MobileBearer => Some(raw_token),
    };

    let body = LoginResponse {
        user: AuthUserDto {
            id: user.id,
            email: user.email,
            full_name: user.full_name,
            role,
            crew_id: user.crew_id,
            mfa_enabled: user.mfa_enabled,
        },
        tenant: tenant.into(),
        bearer_token,
    };

    Ok((StatusCode::OK, out_headers, Json(body)))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/logout",
    tag = "Auth",
    responses(
        (status = 204, description = "Session revoked and cookie cleared"),
        (status = 401, description = "Not authenticated", body = crate::error::ProblemDetails)
    )
)]
pub async fn logout(
    State(state): State<AppState>,
    session: AuthSession,
) -> Result<impl IntoResponse, AppError> {
    let mut tx = TenantTx::begin(&state.pool, session.tenant.id).await?;
    sqlx::query("UPDATE user_sessions SET revoked_at = now() WHERE id = $1")
        .bind(session.session_id)
        .execute(&mut *tx)
        .await?;

    audit::record(
        &mut tx,
        Some(session.user_id),
        "auth.logout",
        "user_session",
        Some(session.session_id),
        json!({}),
    )
    .await?;
    tx.commit().await?;

    let mut out_headers = HeaderMap::new();
    let cleared = build_clear_session_cookie(state.config.cookie_secure);
    if let Ok(val) = HeaderValue::from_str(&cleared) {
        out_headers.insert(header::SET_COOKIE, val);
    }

    Ok((StatusCode::NO_CONTENT, out_headers))
}

#[utoipa::path(
    get,
    path = "/api/v1/auth/me",
    tag = "Auth",
    responses(
        (status = 200, description = "Current authenticated user and tenant context", body = AuthMeResponse),
        (status = 401, description = "Not authenticated", body = crate::error::ProblemDetails)
    )
)]
pub async fn me(session: AuthSession) -> Json<AuthMeResponse> {
    Json(AuthMeResponse {
        user: AuthUserDto {
            id: session.user_id,
            email: session.email,
            full_name: session.full_name,
            role: session.role,
            crew_id: session.crew_id,
            mfa_enabled: session.mfa_enabled,
        },
        tenant: session.tenant.into(),
    })
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/mfa/setup",
    tag = "Auth",
    responses(
        (status = 200, description = "TOTP secret and single-use recovery codes generated", body = MfaSetupResponse),
        (status = 401, description = "Not authenticated", body = crate::error::ProblemDetails)
    )
)]
pub async fn mfa_setup(
    State(state): State<AppState>,
    session: AuthSession,
) -> Result<Json<MfaSetupResponse>, AppError> {
    let secret = TotpSecret::generate();
    let secret_base32 = secret.to_base32();
    let secret_bytes = secret.as_bytes().to_vec();

    let totp = TotpBuilder::new()
        .with_secret(secret)
        .with_issuer(Some("CrewBoard"))
        .with_account_name(session.email.as_str())
        .build()
        .map_err(|e| AppError::Internal(format!("failed to build TOTP config: {e}")))?;

    let otpauth_url = totp
        .to_url()
        .map_err(|e| AppError::Internal(format!("failed to format otpauth URL: {e}")))?;

    let encrypted = encrypt_secret(&state.config.mfa_encryption_key, &secret_bytes)?;
    let (recovery_codes, recovery_hashes) = generate_recovery_codes()?;

    let mut tx = TenantTx::begin(&state.pool, session.tenant.id).await?;
    sqlx::query(
        "INSERT INTO user_mfa_totp (user_id, tenant_id, secret_encrypted, recovery_code_hashes, verified_at)
         VALUES ($1, $2, $3, $4, NULL)
         ON CONFLICT (user_id) DO UPDATE
         SET secret_encrypted = EXCLUDED.secret_encrypted,
             recovery_code_hashes = EXCLUDED.recovery_code_hashes,
             verified_at = NULL",
    )
    .bind(session.user_id)
    .bind(session.tenant.id)
    .bind(&encrypted)
    .bind(&recovery_hashes)
    .execute(&mut *tx)
    .await?;

    audit::record(
        &mut tx,
        Some(session.user_id),
        "auth.mfa_setup_started",
        "user",
        Some(session.user_id),
        json!({}),
    )
    .await?;
    tx.commit().await?;

    Ok(Json(MfaSetupResponse {
        otpauth_url,
        secret_base32,
        recovery_codes,
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/mfa/verify",
    tag = "Auth",
    request_body = MfaVerifyRequest,
    responses(
        (status = 200, description = "TOTP MFA verified and activated", body = MfaVerifyResponse),
        (status = 400, description = "Invalid code or MFA setup not started", body = crate::error::ProblemDetails),
        (status = 401, description = "Not authenticated", body = crate::error::ProblemDetails)
    )
)]
pub async fn mfa_verify(
    State(state): State<AppState>,
    session: AuthSession,
    Json(payload): Json<MfaVerifyRequest>,
) -> Result<Json<MfaVerifyResponse>, AppError> {
    let code = payload.code.trim();
    if code.len() != 6 || !code.chars().all(|c| c.is_ascii_digit()) {
        return Err(AppError::BadRequest(
            "Enter the 6-digit code from your authenticator app.".into(),
        ));
    }

    let mut tx = TenantTx::begin(&state.pool, session.tenant.id).await?;
    let encrypted: Option<Vec<u8>> = sqlx::query_scalar(
        "SELECT secret_encrypted FROM user_mfa_totp WHERE user_id = $1",
    )
    .bind(session.user_id)
    .fetch_optional(&mut *tx)
    .await?;

    let Some(encrypted) = encrypted else {
        return Err(AppError::BadRequest(
            "Start MFA setup before verifying a code.".into(),
        ));
    };

    let raw_secret = decrypt_secret(&state.config.mfa_encryption_key, &encrypted)?;
    let secret = TotpSecret::new(raw_secret.into_boxed_slice());
    let totp = TotpBuilder::new()
        .with_secret(secret)
        .with_issuer(Some("CrewBoard"))
        .with_account_name(session.email.as_str())
        .build()
        .map_err(|e| AppError::Internal(format!("failed to rebuild TOTP verifier: {e}")))?;

    if totp.check_current(code).is_none() {
        return Err(AppError::BadRequest(
            "That 6-digit code did not match. Check your phone clock and try again.".into(),
        ));
    }

    sqlx::query("UPDATE user_mfa_totp SET verified_at = now() WHERE user_id = $1")
        .bind(session.user_id)
        .execute(&mut *tx)
        .await?;

    sqlx::query("UPDATE users SET mfa_enabled = true WHERE id = $1")
        .bind(session.user_id)
        .execute(&mut *tx)
        .await?;

    audit::record(
        &mut tx,
        Some(session.user_id),
        "auth.mfa_enabled",
        "user",
        Some(session.user_id),
        json!({}),
    )
    .await?;
    tx.commit().await?;

    Ok(Json(MfaVerifyResponse { mfa_enabled: true }))
}

async fn verify_totp_or_recovery(
    key: &[u8; 32],
    email: &str,
    row: &MfaSecretRow,
    code: &str,
    tx: &mut TenantTx<'_>,
    user_id: Uuid,
) -> Result<bool, AppError> {
    if code.len() == 6 && code.chars().all(|c| c.is_ascii_digit()) {
        let raw_secret = decrypt_secret(key, &row.secret_encrypted)?;
        let totp = TotpBuilder::new()
            .with_secret(TotpSecret::new(raw_secret.into_boxed_slice()))
            .with_issuer(Some("CrewBoard"))
            .with_account_name(email)
            .build()
            .map_err(|e| AppError::Internal(format!("failed to build TOTP verifier: {e}")))?;
        return Ok(totp.check_current(code).is_some());
    }

    let candidate_hash = hash_recovery_code(code);
    if let Some(pos) = row
        .recovery_code_hashes
        .iter()
        .position(|h| h == &candidate_hash)
    {
        let mut remaining = row.recovery_code_hashes.clone();
        remaining.remove(pos);
        sqlx::query("UPDATE user_mfa_totp SET recovery_code_hashes = $1 WHERE user_id = $2")
            .bind(&remaining)
            .bind(user_id)
            .execute(&mut **tx)
            .await?;
        return Ok(true);
    }

    Ok(false)
}
