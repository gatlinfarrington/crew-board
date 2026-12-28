use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use crate::{
    AppState,
    auth::{
        audit,
        session::{AuthSession, RequireOffice},
    },
    db::tenant_tx::TenantTx,
    error::AppError,
    events,
};

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CrewDto {
    pub id: Uuid,
    pub name: String,
    pub lead_name: String,
    pub members: Vec<String>,
    pub truck_number: String,
    pub specialty: String,
    pub skills: Vec<String>,
    pub phone: String,
    pub color_hex: String,
    pub sort_order: i16,
    pub active: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[serde(rename_all = "camelCase")]
pub struct ListCrewsQuery {
    /// Include deactivated crews (office staff only; defaults to false).
    pub include_inactive: Option<bool>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreateCrewRequest {
    pub name: String,
    #[serde(default)]
    pub lead_name: String,
    #[serde(default)]
    pub members: Vec<String>,
    #[serde(default)]
    pub truck_number: String,
    #[serde(default)]
    pub specialty: String,
    #[serde(default)]
    pub skills: Vec<String>,
    #[serde(default)]
    pub phone: String,
    pub color_hex: Option<String>,
    pub sort_order: Option<i16>,
    pub active: Option<bool>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCrewRequest {
    pub name: Option<String>,
    pub lead_name: Option<String>,
    pub members: Option<Vec<String>>,
    pub truck_number: Option<String>,
    pub specialty: Option<String>,
    pub skills: Option<Vec<String>>,
    pub phone: Option<String>,
    pub color_hex: Option<String>,
    pub sort_order: Option<i16>,
    pub active: Option<bool>,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TimeOffDto {
    pub id: Uuid,
    pub crew_id: Uuid,
    pub member_name: Option<String>,
    pub date_start: NaiveDate,
    pub date_end: NaiveDate,
    pub start_hour: f64,
    pub duration_hours: f64,
    pub start_minute: i16,
    pub duration_minutes: i16,
    pub reason: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[serde(rename_all = "camelCase")]
pub struct ListTimeOffQuery {
    pub from: Option<NaiveDate>,
    pub to: Option<NaiveDate>,
    pub crew_id: Option<Uuid>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreateTimeOffRequest {
    pub crew_id: Uuid,
    pub member_name: Option<String>,
    pub date_start: NaiveDate,
    /// Optional inclusive end date (defaults to `dateStart`; must be >= `dateStart`).
    pub date_end: Option<NaiveDate>,
    /// Start hour in 24h decimal format (0..24), defaults to 7.0.
    pub start_hour: Option<f64>,
    /// Duration in hours (> 0, <= 24), defaults to 11.0.
    pub duration_hours: Option<f64>,
    #[serde(default)]
    pub reason: String,
}

#[derive(sqlx::FromRow)]
struct CrewRow {
    id: Uuid,
    name: String,
    lead_name: String,
    members: sqlx::types::Json<Vec<String>>,
    truck_number: String,
    specialty: String,
    skills: Vec<String>,
    phone: String,
    color_accent: String,
    sort_order: i16,
    active: bool,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl From<CrewRow> for CrewDto {
    fn from(r: CrewRow) -> Self {
        Self {
            id: r.id,
            name: r.name,
            lead_name: r.lead_name,
            members: r.members.0,
            truck_number: r.truck_number,
            specialty: r.specialty,
            skills: r.skills,
            phone: r.phone,
            color_hex: r.color_accent,
            sort_order: r.sort_order,
            active: r.active,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}

#[derive(sqlx::FromRow)]
struct TimeOffRow {
    id: Uuid,
    crew_id: Uuid,
    member_name: Option<String>,
    scheduled_date: NaiveDate,
    date_end: NaiveDate,
    start_minute: i16,
    duration_minutes: i16,
    reason: String,
    created_at: DateTime<Utc>,
}

impl From<TimeOffRow> for TimeOffDto {
    fn from(r: TimeOffRow) -> Self {
        Self {
            id: r.id,
            crew_id: r.crew_id,
            member_name: r.member_name,
            date_start: r.scheduled_date,
            date_end: r.date_end,
            start_hour: f64::from(r.start_minute) / 60.0,
            duration_hours: f64::from(r.duration_minutes) / 60.0,
            start_minute: r.start_minute,
            duration_minutes: r.duration_minutes,
            reason: r.reason,
            created_at: r.created_at,
        }
    }
}

fn validate_color_hex(raw: &str) -> Result<String, AppError> {
    let trimmed = raw.trim();
    if trimmed.len() == 7
        && trimmed.starts_with('#')
        && trimmed[1..].chars().all(|c| c.is_ascii_hexdigit())
    {
        return Ok(trimmed.to_ascii_uppercase());
    }
    Err(AppError::BadRequest(
        "colorHex must be a 6-digit hex color like #7C1D3A.".into(),
    ))
}

fn clean_tags(items: Vec<String>) -> Vec<String> {
    items
        .into_iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

pub fn hours_to_minutes(hour: f64, allow_zero: bool, field_name: &str) -> Result<i16, AppError> {
    if !hour.is_finite() {
        return Err(AppError::BadRequest(format!(
            "{field_name} must be a finite number."
        )));
    }
    let rounded = (hour * 60.0).round();
    if allow_zero {
        if !(0.0..1440.0).contains(&rounded) {
            return Err(AppError::BadRequest(format!(
                "{field_name} must be between 0 and 23.99 hours."
            )));
        }
    } else if !(1.0..=1440.0).contains(&rounded) {
        return Err(AppError::BadRequest(format!(
            "{field_name} must be greater than 0 and at most 24 hours."
        )));
    }
    #[allow(clippy::cast_possible_truncation)]
    Ok(rounded as i16)
}

#[utoipa::path(
    get,
    path = "/api/v1/crews",
    tag = "Crews",
    params(ListCrewsQuery),
    responses(
        (status = 200, description = "Crews for the active tenant", body = [CrewDto]),
        (status = 401, description = "Not authenticated", body = crate::error::ProblemDetails)
    )
)]
pub async fn list_crews(
    State(state): State<AppState>,
    session: AuthSession,
    Query(query): Query<ListCrewsQuery>,
) -> Result<Json<Vec<CrewDto>>, AppError> {
    let include_inactive =
        session.role.is_office_staff() && query.include_inactive.unwrap_or(false);

    let mut tx = TenantTx::begin(&state.pool, session.tenant.id).await?;
    let rows = sqlx::query_as::<_, CrewRow>(
        "SELECT id, name, lead_name, members, truck_number, specialty, skills, phone,
                color_accent, sort_order, active, created_at, updated_at
         FROM crews
         WHERE ($1 OR active = true)
         ORDER BY sort_order ASC, name ASC",
    )
    .bind(include_inactive)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(Json(rows.into_iter().map(Into::into).collect()))
}

#[utoipa::path(
    post,
    path = "/api/v1/crews",
    tag = "Crews",
    request_body = CreateCrewRequest,
    responses(
        (status = 201, description = "Crew created", body = CrewDto),
        (status = 400, description = "Validation error", body = crate::error::ProblemDetails),
        (status = 403, description = "Office role required", body = crate::error::ProblemDetails),
        (status = 409, description = "Crew name already exists", body = crate::error::ProblemDetails)
    )
)]
pub async fn create_crew(
    State(state): State<AppState>,
    RequireOffice(session): RequireOffice,
    Json(payload): Json<CreateCrewRequest>,
) -> Result<(StatusCode, Json<CrewDto>), AppError> {
    let name = payload.name.trim().to_string();
    if name.is_empty() {
        return Err(AppError::BadRequest("Crew name is required.".into()));
    }
    let color_hex = match payload.color_hex.as_deref() {
        Some(raw) => validate_color_hex(raw)?,
        None => "#7C1D3A".to_string(),
    };
    let members = clean_tags(payload.members);
    let skills = clean_tags(payload.skills);
    let active = payload.active.unwrap_or(true);
    let sort_order = payload.sort_order.unwrap_or(0);

    let mut tx = TenantTx::begin(&state.pool, session.tenant.id).await?;
    let inserted = sqlx::query_as::<_, CrewRow>(
        "INSERT INTO crews (
             tenant_id, name, lead_name, members, truck_number, specialty,
             skills, phone, color_accent, sort_order, active
         )
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
         RETURNING id, name, lead_name, members, truck_number, specialty, skills, phone,
                   color_accent, sort_order, active, created_at, updated_at",
    )
    .bind(session.tenant.id)
    .bind(&name)
    .bind(payload.lead_name.trim())
    .bind(sqlx::types::Json(members))
    .bind(payload.truck_number.trim())
    .bind(payload.specialty.trim())
    .bind(&skills)
    .bind(payload.phone.trim())
    .bind(&color_hex)
    .bind(sort_order)
    .bind(active)
    .fetch_one(&mut *tx)
    .await
    .map_err(|err| {
        if let sqlx::Error::Database(ref db_err) = err
            && db_err.code().as_deref() == Some("23505")
        {
            return AppError::Conflict("A crew with that name already exists.".into());
        }
        AppError::Database(err)
    })?;

    audit::record(
        &mut tx,
        Some(session.user_id),
        "crew.created",
        "crew",
        Some(inserted.id),
        json!({ "name": &inserted.name, "active": inserted.active }),
    )
    .await?;
    events::notify(&mut tx, "crew.changed", inserted.id).await?;
    tx.commit().await?;

    Ok((StatusCode::CREATED, Json(inserted.into())))
}

#[utoipa::path(
    patch,
    path = "/api/v1/crews/{id}",
    tag = "Crews",
    params(
        ("id" = Uuid, Path, description = "Crew UUID")
    ),
    request_body = UpdateCrewRequest,
    responses(
        (status = 200, description = "Crew updated", body = CrewDto),
        (status = 400, description = "Validation error", body = crate::error::ProblemDetails),
        (status = 403, description = "Office role required", body = crate::error::ProblemDetails),
        (status = 404, description = "Crew not found", body = crate::error::ProblemDetails),
        (status = 409, description = "Crew name conflict", body = crate::error::ProblemDetails)
    )
)]
pub async fn update_crew(
    State(state): State<AppState>,
    RequireOffice(session): RequireOffice,
    Path(id): Path<Uuid>,
    Json(payload): Json<UpdateCrewRequest>,
) -> Result<Json<CrewDto>, AppError> {
    let mut tx = TenantTx::begin(&state.pool, session.tenant.id).await?;
    let existing = sqlx::query_as::<_, CrewRow>(
        "SELECT id, name, lead_name, members, truck_number, specialty, skills, phone,
                color_accent, sort_order, active, created_at, updated_at
         FROM crews
         WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::NotFound("Crew not found.".into()))?;

    let name = match payload.name {
        Some(raw) => {
            let trimmed = raw.trim().to_string();
            if trimmed.is_empty() {
                return Err(AppError::BadRequest("Crew name cannot be empty.".into()));
            }
            trimmed
        }
        None => existing.name,
    };
    let lead_name = payload
        .lead_name
        .map_or(existing.lead_name, |v| v.trim().to_string());
    let members = payload.members.map_or(existing.members.0, clean_tags);
    let truck_number = payload
        .truck_number
        .map_or(existing.truck_number, |v| v.trim().to_string());
    let specialty = payload
        .specialty
        .map_or(existing.specialty, |v| v.trim().to_string());
    let skills = payload.skills.map_or(existing.skills, clean_tags);
    let phone = payload
        .phone
        .map_or(existing.phone, |v| v.trim().to_string());
    let color_hex = match payload.color_hex.as_deref() {
        Some(raw) => validate_color_hex(raw)?,
        None => existing.color_accent,
    };
    let sort_order = payload.sort_order.unwrap_or(existing.sort_order);
    let active = payload.active.unwrap_or(existing.active);

    let updated = sqlx::query_as::<_, CrewRow>(
        "UPDATE crews
         SET name = $1,
             lead_name = $2,
             members = $3,
             truck_number = $4,
             specialty = $5,
             skills = $6,
             phone = $7,
             color_accent = $8,
             sort_order = $9,
             active = $10
         WHERE id = $11
         RETURNING id, name, lead_name, members, truck_number, specialty, skills, phone,
                   color_accent, sort_order, active, created_at, updated_at",
    )
    .bind(&name)
    .bind(&lead_name)
    .bind(sqlx::types::Json(members))
    .bind(&truck_number)
    .bind(&specialty)
    .bind(&skills)
    .bind(&phone)
    .bind(&color_hex)
    .bind(sort_order)
    .bind(active)
    .bind(id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|err| {
        if let sqlx::Error::Database(ref db_err) = err
            && db_err.code().as_deref() == Some("23505")
        {
            return AppError::Conflict("A crew with that name already exists.".into());
        }
        AppError::Database(err)
    })?;

    audit::record(
        &mut tx,
        Some(session.user_id),
        "crew.updated",
        "crew",
        Some(updated.id),
        json!({ "name": &updated.name, "active": updated.active }),
    )
    .await?;
    events::notify(&mut tx, "crew.changed", updated.id).await?;
    tx.commit().await?;

    Ok(Json(updated.into()))
}

#[utoipa::path(
    get,
    path = "/api/v1/time-off",
    tag = "Crews",
    params(ListTimeOffQuery),
    responses(
        (status = 200, description = "Time-off blocks matching filter", body = [TimeOffDto]),
        (status = 401, description = "Not authenticated", body = crate::error::ProblemDetails)
    )
)]
pub async fn list_time_off(
    State(state): State<AppState>,
    session: AuthSession,
    Query(query): Query<ListTimeOffQuery>,
) -> Result<Json<Vec<TimeOffDto>>, AppError> {
    if let (Some(from), Some(to)) = (query.from, query.to)
        && to < from
    {
        return Err(AppError::BadRequest(
            "`to` date must be on or after `from` date.".into(),
        ));
    }

    let mut tx = TenantTx::begin(&state.pool, session.tenant.id).await?;
    let rows = sqlx::query_as::<_, TimeOffRow>(
        "SELECT id, crew_id, member_name, scheduled_date, date_end,
                start_minute, duration_minutes, reason, created_at
         FROM time_off_blocks
         WHERE ($1::date IS NULL OR date_end >= $1)
           AND ($2::date IS NULL OR scheduled_date <= $2)
           AND ($3::uuid IS NULL OR crew_id = $3)
         ORDER BY scheduled_date ASC, start_minute ASC",
    )
    .bind(query.from)
    .bind(query.to)
    .bind(query.crew_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(Json(rows.into_iter().map(Into::into).collect()))
}

#[utoipa::path(
    post,
    path = "/api/v1/time-off",
    tag = "Crews",
    request_body = CreateTimeOffRequest,
    responses(
        (status = 201, description = "Time-off block created", body = TimeOffDto),
        (status = 400, description = "Validation error", body = crate::error::ProblemDetails),
        (status = 403, description = "Office role required", body = crate::error::ProblemDetails),
        (status = 404, description = "Crew not found", body = crate::error::ProblemDetails)
    )
)]
pub async fn create_time_off(
    State(state): State<AppState>,
    RequireOffice(session): RequireOffice,
    Json(payload): Json<CreateTimeOffRequest>,
) -> Result<(StatusCode, Json<TimeOffDto>), AppError> {
    let date_end = payload.date_end.unwrap_or(payload.date_start);
    if date_end < payload.date_start {
        return Err(AppError::BadRequest(
            "dateEnd must be on or after dateStart.".into(),
        ));
    }

    let start_minute =
        hours_to_minutes(payload.start_hour.unwrap_or(7.0), true, "startHour")?;
    let duration_minutes =
        hours_to_minutes(payload.duration_hours.unwrap_or(11.0), false, "durationHours")?;

    let member_name = payload
        .member_name
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let reason = payload.reason.trim().to_string();

    let mut tx = TenantTx::begin(&state.pool, session.tenant.id).await?;
    let crew_exists: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM crews WHERE id = $1)")
            .bind(payload.crew_id)
            .fetch_one(&mut *tx)
            .await?;
    if !crew_exists {
        tx.rollback().await?;
        return Err(AppError::NotFound("Crew not found in this workspace.".into()));
    }

    let inserted = sqlx::query_as::<_, TimeOffRow>(
        "INSERT INTO time_off_blocks (
             tenant_id, crew_id, member_name, scheduled_date, date_end,
             start_minute, duration_minutes, reason
         )
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
         RETURNING id, crew_id, member_name, scheduled_date, date_end,
                   start_minute, duration_minutes, reason, created_at",
    )
    .bind(session.tenant.id)
    .bind(payload.crew_id)
    .bind(&member_name)
    .bind(payload.date_start)
    .bind(date_end)
    .bind(start_minute)
    .bind(duration_minutes)
    .bind(&reason)
    .fetch_one(&mut *tx)
    .await?;

    audit::record(
        &mut tx,
        Some(session.user_id),
        "time_off.created",
        "time_off_block",
        Some(inserted.id),
        json!({
            "crewId": inserted.crew_id,
            "dateStart": inserted.scheduled_date,
            "dateEnd": inserted.date_end,
        }),
    )
    .await?;
    events::notify(&mut tx, "time_off.changed", inserted.id).await?;
    tx.commit().await?;

    Ok((StatusCode::CREATED, Json(inserted.into())))
}

#[utoipa::path(
    delete,
    path = "/api/v1/time-off/{id}",
    tag = "Crews",
    params(
        ("id" = Uuid, Path, description = "Time-off block UUID")
    ),
    responses(
        (status = 204, description = "Time-off block deleted"),
        (status = 403, description = "Office role required", body = crate::error::ProblemDetails),
        (status = 404, description = "Time-off block not found", body = crate::error::ProblemDetails)
    )
)]
pub async fn delete_time_off(
    State(state): State<AppState>,
    RequireOffice(session): RequireOffice,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    let mut tx = TenantTx::begin(&state.pool, session.tenant.id).await?;
    let res = sqlx::query("DELETE FROM time_off_blocks WHERE id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    if res.rows_affected() == 0 {
        tx.rollback().await?;
        return Err(AppError::NotFound("Time-off block not found.".into()));
    }

    audit::record(
        &mut tx,
        Some(session.user_id),
        "time_off.deleted",
        "time_off_block",
        Some(id),
        json!({}),
    )
    .await?;
    events::notify(&mut tx, "time_off.changed", id).await?;
    tx.commit().await?;

    Ok(StatusCode::NO_CONTENT)
}
