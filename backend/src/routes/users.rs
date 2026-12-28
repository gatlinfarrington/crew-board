use axum::{Json, extract::State, http::StatusCode};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    AppState,
    auth::{
        audit,
        crypto::hash_password,
        rbac::Role,
        session::{RequireOffice, RequireOwner},
    },
    db::tenant_tx::TenantTx,
    error::AppError,
};

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UserDto {
    pub id: Uuid,
    pub email: String,
    pub full_name: String,
    pub phone: String,
    pub role: Role,
    pub crew_id: Option<Uuid>,
    pub mfa_enabled: bool,
    pub active: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreateUserRequest {
    pub email: String,
    pub full_name: String,
    #[serde(default)]
    pub phone: String,
    pub role: Role,
    pub crew_id: Option<Uuid>,
    pub password: String,
}

#[derive(sqlx::FromRow)]
struct UserRow {
    id: Uuid,
    email: String,
    full_name: String,
    phone: String,
    role: String,
    crew_id: Option<Uuid>,
    mfa_enabled: bool,
    active: bool,
    created_at: DateTime<Utc>,
}

impl TryFrom<UserRow> for UserDto {
    type Error = AppError;

    fn try_from(r: UserRow) -> Result<Self, Self::Error> {
        let role = Role::parse_db(&r.role)
            .ok_or_else(|| AppError::Internal("unknown user role in database".into()))?;
        Ok(Self {
            id: r.id,
            email: r.email,
            full_name: r.full_name,
            phone: r.phone,
            role,
            crew_id: r.crew_id,
            mfa_enabled: r.mfa_enabled,
            active: r.active,
            created_at: r.created_at,
        })
    }
}

#[utoipa::path(
    get,
    path = "/api/v1/users",
    tag = "Users",
    responses(
        (status = 200, description = "Active team members for this shop", body = [UserDto]),
        (status = 401, description = "Not authenticated", body = crate::error::ProblemDetails),
        (status = 403, description = "Office role required", body = crate::error::ProblemDetails)
    )
)]
pub async fn list_users(
    State(state): State<AppState>,
    RequireOffice(session): RequireOffice,
) -> Result<Json<Vec<UserDto>>, AppError> {
    let mut tx = TenantTx::begin(&state.pool, session.tenant.id).await?;
    let rows = sqlx::query_as::<_, UserRow>(
        "SELECT id, email::text AS email, full_name, phone, role, crew_id, mfa_enabled, active, created_at
         FROM users
         ORDER BY created_at ASC",
    )
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let users = rows
        .into_iter()
        .map(UserDto::try_from)
        .collect::<Result<Vec<_>, _>>()?;

    Ok(Json(users))
}

#[utoipa::path(
    post,
    path = "/api/v1/users",
    tag = "Users",
    request_body = CreateUserRequest,
    responses(
        (status = 201, description = "Team member created within tenant seat limit", body = UserDto),
        (status = 400, description = "Validation error", body = crate::error::ProblemDetails),
        (status = 403, description = "Shop owner access required or seat limit reached", body = crate::error::ProblemDetails),
        (status = 409, description = "Email already exists in this workspace", body = crate::error::ProblemDetails)
    )
)]
pub async fn create_user(
    State(state): State<AppState>,
    RequireOwner(session): RequireOwner,
    Json(payload): Json<CreateUserRequest>,
) -> Result<(StatusCode, Json<UserDto>), AppError> {
    let email = payload.email.trim().to_ascii_lowercase();
    let full_name = payload.full_name.trim().to_string();

    if !email.contains('@') || full_name.is_empty() {
        return Err(AppError::BadRequest(
            "Enter a valid email address and full name.".into(),
        ));
    }
    if payload.password.len() < 10 {
        return Err(AppError::BadRequest(
            "Passwords must be at least 10 characters long.".into(),
        ));
    }

    let password_hash = hash_password(payload.password).await?;

    let mut tx = TenantTx::begin(&state.pool, session.tenant.id).await?;

    let active_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM users WHERE active = true")
            .fetch_one(&mut *tx)
            .await?;

    if active_count >= i64::from(session.tenant.seat_limit) {
        tx.rollback().await?;
        return Err(AppError::Forbidden(format!(
            "Seat limit reached ({} active people). Contact CrewBoard to expand your plan.",
            session.tenant.seat_limit
        )));
    }

    if let Some(cid) = payload.crew_id {
        let exists: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM crews WHERE id = $1)")
            .bind(cid)
            .fetch_one(&mut *tx)
            .await?;
        if !exists {
            tx.rollback().await?;
            return Err(AppError::BadRequest(
                "Selected crew was not found in this workspace.".into(),
            ));
        }
    }

    let inserted = sqlx::query_as::<_, UserRow>(
        "INSERT INTO users (tenant_id, email, full_name, phone, role, crew_id, password_hash)
         VALUES ($1, $2, $3, $4, $5, $6, $7)
         RETURNING id, email::text AS email, full_name, phone, role, crew_id, mfa_enabled, active, created_at",
    )
    .bind(session.tenant.id)
    .bind(&email)
    .bind(&full_name)
    .bind(payload.phone.trim())
    .bind(payload.role.as_str())
    .bind(payload.crew_id)
    .bind(&password_hash)
    .fetch_one(&mut *tx)
    .await
    .map_err(|err| {
        if let sqlx::Error::Database(ref db_err) = err
            && db_err.code().as_deref() == Some("23505")
        {
            return AppError::Conflict("A team member with that email already exists.".into());
        }
        AppError::Database(err)
    })?;

    audit::record(
        &mut tx,
        Some(session.user_id),
        "user.created",
        "user",
        Some(inserted.id),
        json!({ "email": &email, "role": payload.role.as_str() }),
    )
    .await?;

    tx.commit().await?;

    Ok((StatusCode::CREATED, Json(UserDto::try_from(inserted)?)))
}
