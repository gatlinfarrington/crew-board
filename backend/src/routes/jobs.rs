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
        crypto::generate_status_token,
        session::{AuthSession, RequireOffice},
    },
    db::tenant_tx::TenantTx,
    error::AppError,
    events,
    routes::{
        crews::hours_to_minutes,
        properties::{PropertyDto, PropertyRow},
    },
};

const VALID_BILLING_STATUSES: &[&str] = &["unbilled", "ready", "ready_to_bill", "invoiced", "paid"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum JobStatus {
    Scheduled,
    EnRoute,
    InProgress,
    Done,
    Completed,
    NeedsAttention,
    Cancelled,
}

impl JobStatus {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Scheduled => "scheduled",
            Self::EnRoute => "en_route",
            Self::InProgress => "in_progress",
            Self::Done => "done",
            Self::Completed => "completed",
            Self::NeedsAttention => "needs_attention",
            Self::Cancelled => "cancelled",
        }
    }

    pub fn parse_db(raw: &str) -> Option<Self> {
        match raw {
            "scheduled" => Some(Self::Scheduled),
            "en_route" => Some(Self::EnRoute),
            "in_progress" => Some(Self::InProgress),
            "done" => Some(Self::Done),
            "completed" => Some(Self::Completed),
            "needs_attention" => Some(Self::NeedsAttention),
            "cancelled" => Some(Self::Cancelled),
            _ => None,
        }
    }

    pub const fn is_completed(self) -> bool {
        matches!(self, Self::Completed | Self::Done)
    }
}

/// Full office work-order representation including financial and billing metadata.
/// Only returned to authenticated `owner` and `dispatcher` roles.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct JobOfficeDto {
    pub id: Uuid,
    pub job_number: String,
    pub title: String,
    pub trade_tag: String,
    pub property_id: Uuid,
    pub crew_id: Option<Uuid>,
    pub scheduled_date: NaiveDate,
    pub start_hour: f64,
    pub duration_hours: f64,
    pub start_minute: i16,
    pub duration_minutes: i16,
    pub status: JobStatus,
    pub estimated_cents: i64,
    pub billing_status: String,
    pub invoice_number: String,
    pub billed_at: Option<DateTime<Utc>>,
    pub paid_at: Option<DateTime<Utc>>,
    pub office_notes: String,
    pub crew_notes: String,
    pub status_token: String,
    pub version: i32,
    pub started_at: Option<DateTime<Utc>>,
    pub completed_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Field crew work-order representation. Strictly omits all financial, billing,
/// invoice, and office-only fields at the Rust type level.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct JobCrewDto {
    pub id: Uuid,
    pub job_number: String,
    pub title: String,
    pub trade_tag: String,
    pub property_id: Uuid,
    pub crew_id: Option<Uuid>,
    pub scheduled_date: NaiveDate,
    pub start_hour: f64,
    pub duration_hours: f64,
    pub start_minute: i16,
    pub duration_minutes: i16,
    pub status: JobStatus,
    pub crew_notes: String,
    pub version: i32,
    pub started_at: Option<DateTime<Utc>>,
    pub completed_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(untagged)]
pub enum JobResponse {
    Office(JobOfficeDto),
    Crew(JobCrewDto),
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ChecklistItemDto {
    pub id: Uuid,
    pub job_id: Uuid,
    pub position: i16,
    pub label: String,
    pub done: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct FieldNoteDto {
    pub id: Uuid,
    pub job_id: Uuid,
    pub author_user_id: Option<Uuid>,
    pub author_name: String,
    pub body: String,
    pub customer_visible: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct JobDetailOfficeDto {
    #[serde(flatten)]
    pub job: JobOfficeDto,
    pub property: PropertyDto,
    pub checklist_items: Vec<ChecklistItemDto>,
    pub field_notes: Vec<FieldNoteDto>,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct JobDetailCrewDto {
    #[serde(flatten)]
    pub job: JobCrewDto,
    pub property: PropertyDto,
    pub checklist_items: Vec<ChecklistItemDto>,
    pub field_notes: Vec<FieldNoteDto>,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(untagged)]
pub enum JobDetailResponse {
    Office(JobDetailOfficeDto),
    Crew(JobDetailCrewDto),
}

#[derive(Debug, Deserialize, IntoParams)]
#[serde(rename_all = "camelCase")]
pub struct ListJobsQuery {
    pub date: Option<NaiveDate>,
    pub from: Option<NaiveDate>,
    pub to: Option<NaiveDate>,
    pub crew_id: Option<Uuid>,
    pub status: Option<JobStatus>,
    pub unassigned: Option<bool>,
    pub q: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreateJobRequest {
    pub title: String,
    #[serde(default)]
    pub trade_tag: String,
    pub property_id: Uuid,
    pub crew_id: Option<Uuid>,
    pub scheduled_date: NaiveDate,
    pub start_hour: f64,
    pub duration_hours: f64,
    pub estimated_cents: Option<i64>,
    #[serde(default)]
    pub office_notes: String,
    #[serde(default)]
    pub crew_notes: String,
    #[serde(default)]
    pub checklist_items: Vec<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateJobRequest {
    /// Optional optimistic concurrency version check (returns 409 Conflict on mismatch).
    pub version: Option<i32>,
    pub title: Option<String>,
    pub trade_tag: Option<String>,
    pub property_id: Option<Uuid>,
    pub crew_id: Option<Uuid>,
    /// Set to `true` to clear `crewId` (move to Unassigned).
    #[serde(default)]
    pub unassign_crew: bool,
    pub scheduled_date: Option<NaiveDate>,
    pub start_hour: Option<f64>,
    pub duration_hours: Option<f64>,
    pub status: Option<JobStatus>,
    pub estimated_cents: Option<i64>,
    pub billing_status: Option<String>,
    pub invoice_number: Option<String>,
    pub office_notes: Option<String>,
    pub crew_notes: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct MoveJobRequest {
    pub crew_id: Option<Uuid>,
    pub scheduled_date: NaiveDate,
    pub start_hour: f64,
    pub duration_hours: Option<f64>,
    pub expected_version: i32,
    #[serde(default)]
    pub override_time_off: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateJobStatusRequest {
    pub status: JobStatus,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ToggleChecklistRequest {
    pub done: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreateFieldNoteRequest {
    pub body: String,
    #[serde(default)]
    pub customer_visible: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AutoAssignRequest {
    pub date: NaiveDate,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AutoAssignedJobDto {
    pub job_id: Uuid,
    pub job_number: String,
    pub crew_id: Uuid,
    pub crew_name: String,
    pub start_hour: f64,
    pub duration_hours: f64,
    pub version: i32,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AutoAssignSkippedDto {
    pub job_id: Uuid,
    pub job_number: String,
    pub reason: String,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AutoAssignResponse {
    pub date: NaiveDate,
    pub assigned: Vec<AutoAssignedJobDto>,
    pub skipped: Vec<AutoAssignSkippedDto>,
}

#[derive(sqlx::FromRow)]
pub struct JobRow {
    pub id: Uuid,
    pub job_number: String,
    pub title: String,
    pub trade_tag: String,
    pub property_id: Uuid,
    pub crew_id: Option<Uuid>,
    pub scheduled_date: NaiveDate,
    pub start_minute: i16,
    pub duration_minutes: i16,
    pub status: String,
    pub billing_status: String,
    pub amount_cents: i64,
    pub invoice_number: String,
    pub billed_at: Option<DateTime<Utc>>,
    pub paid_at: Option<DateTime<Utc>>,
    pub office_notes: String,
    pub crew_notes: String,
    pub status_token: String,
    pub version: i32,
    pub started_at: Option<DateTime<Utc>>,
    pub completed_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl JobRow {
    pub fn into_office_dto(self) -> Result<JobOfficeDto, AppError> {
        let status = JobStatus::parse_db(&self.status)
            .ok_or_else(|| AppError::Internal("unknown job status in database".into()))?;
        Ok(JobOfficeDto {
            id: self.id,
            job_number: self.job_number,
            title: self.title,
            trade_tag: self.trade_tag,
            property_id: self.property_id,
            crew_id: self.crew_id,
            scheduled_date: self.scheduled_date,
            start_hour: f64::from(self.start_minute) / 60.0,
            duration_hours: f64::from(self.duration_minutes) / 60.0,
            start_minute: self.start_minute,
            duration_minutes: self.duration_minutes,
            status,
            estimated_cents: self.amount_cents,
            billing_status: self.billing_status,
            invoice_number: self.invoice_number,
            billed_at: self.billed_at,
            paid_at: self.paid_at,
            office_notes: self.office_notes,
            crew_notes: self.crew_notes,
            status_token: self.status_token,
            version: self.version,
            started_at: self.started_at,
            completed_at: self.completed_at,
            created_at: self.created_at,
            updated_at: self.updated_at,
        })
    }

    pub fn into_crew_dto(self) -> Result<JobCrewDto, AppError> {
        let status = JobStatus::parse_db(&self.status)
            .ok_or_else(|| AppError::Internal("unknown job status in database".into()))?;
        Ok(JobCrewDto {
            id: self.id,
            job_number: self.job_number,
            title: self.title,
            trade_tag: self.trade_tag,
            property_id: self.property_id,
            crew_id: self.crew_id,
            scheduled_date: self.scheduled_date,
            start_hour: f64::from(self.start_minute) / 60.0,
            duration_hours: f64::from(self.duration_minutes) / 60.0,
            start_minute: self.start_minute,
            duration_minutes: self.duration_minutes,
            status,
            crew_notes: self.crew_notes,
            version: self.version,
            started_at: self.started_at,
            completed_at: self.completed_at,
            created_at: self.created_at,
            updated_at: self.updated_at,
        })
    }

    pub fn into_role_response(self, is_office: bool) -> Result<JobResponse, AppError> {
        if is_office {
            Ok(JobResponse::Office(self.into_office_dto()?))
        } else {
            Ok(JobResponse::Crew(self.into_crew_dto()?))
        }
    }
}

#[derive(sqlx::FromRow)]
struct ChecklistRow {
    id: Uuid,
    job_id: Uuid,
    position: i16,
    label: String,
    done: bool,
    created_at: DateTime<Utc>,
}

impl From<ChecklistRow> for ChecklistItemDto {
    fn from(r: ChecklistRow) -> Self {
        Self {
            id: r.id,
            job_id: r.job_id,
            position: r.position,
            label: r.label,
            done: r.done,
            created_at: r.created_at,
        }
    }
}

#[derive(sqlx::FromRow)]
struct FieldNoteRow {
    id: Uuid,
    job_id: Uuid,
    author_user_id: Option<Uuid>,
    author_name: String,
    body: String,
    customer_visible: bool,
    created_at: DateTime<Utc>,
}

impl From<FieldNoteRow> for FieldNoteDto {
    fn from(r: FieldNoteRow) -> Self {
        Self {
            id: r.id,
            job_id: r.job_id,
            author_user_id: r.author_user_id,
            author_name: r.author_name,
            body: r.body,
            customer_visible: r.customer_visible,
            created_at: r.created_at,
        }
    }
}

#[derive(sqlx::FromRow)]
struct TimeOffConflictRow {
    crew_id: Uuid,
    scheduled_date: NaiveDate,
    date_end: NaiveDate,
    start_minute: i16,
    duration_minutes: i16,
}

fn time_off_overlaps(
    block: &TimeOffConflictRow,
    job_date: NaiveDate,
    job_start: i16,
    job_duration: i16,
) -> bool {
    if job_date < block.scheduled_date || job_date > block.date_end {
        return false;
    }
    let job_end = i32::from(job_start) + i32::from(job_duration);
    let block_start = i32::from(block.start_minute);
    let block_end = (block_start + i32::from(block.duration_minutes)).min(1440);

    if block.scheduled_date == block.date_end {
        i32::from(job_start) < block_end && job_end > block_start
    } else if job_date == block.scheduled_date {
        job_end > block_start
    } else if job_date == block.date_end {
        i32::from(job_start) < block_end
    } else {
        true
    }
}

async fn has_crew_time_off_conflict(
    tx: &mut TenantTx<'_>,
    crew_id: Uuid,
    date: NaiveDate,
    start_minute: i16,
    duration_minutes: i16,
) -> Result<bool, AppError> {
    let blocks = sqlx::query_as::<_, TimeOffConflictRow>(
        "SELECT crew_id, scheduled_date, date_end, start_minute, duration_minutes
         FROM time_off_blocks
         WHERE crew_id = $1
           AND member_name IS NULL
           AND scheduled_date <= $2
           AND date_end >= $2",
    )
    .bind(crew_id)
    .bind(date)
    .fetch_all(&mut **tx)
    .await?;

    Ok(blocks
        .iter()
        .any(|b| time_off_overlaps(b, date, start_minute, duration_minutes)))
}

fn ensure_crew_access(session: &AuthSession, job_crew_id: Option<Uuid>) -> Result<(), AppError> {
    if session.role.is_office_staff() {
        return Ok(());
    }
    if let Some(assigned_crew) = session.crew_id
        && job_crew_id != Some(assigned_crew)
    {
        return Err(AppError::Forbidden(
            "You can only access work orders assigned to your crew.".into(),
        ));
    }
    Ok(())
}

pub async fn allocate_job_number(tx: &mut TenantTx<'_>) -> Result<String, AppError> {
    let next_num: i32 = sqlx::query_scalar(
        "UPDATE tenants
         SET next_job_number = next_job_number + 1
         WHERE id = $1
         RETURNING next_job_number - 1",
    )
    .bind(tx.tenant_id())
    .fetch_one(&mut **tx)
    .await?;
    Ok(format!("WO-{next_num}"))
}

#[utoipa::path(
    get,
    path = "/api/v1/jobs",
    tag = "Jobs",
    params(ListJobsQuery),
    responses(
        (status = 200, description = "Role-filtered work orders matching query", body = [JobResponse]),
        (status = 400, description = "Invalid date range", body = crate::error::ProblemDetails),
        (status = 401, description = "Not authenticated", body = crate::error::ProblemDetails)
    )
)]
pub async fn list_jobs(
    State(state): State<AppState>,
    session: AuthSession,
    Query(query): Query<ListJobsQuery>,
) -> Result<Json<Vec<JobResponse>>, AppError> {
    if let (Some(from), Some(to)) = (query.from, query.to)
        && to < from
    {
        return Err(AppError::BadRequest(
            "`to` date must be on or after `from` date.".into(),
        ));
    }

    let is_office = session.role.is_office_staff();
    let effective_crew_id = if !is_office && session.crew_id.is_some() {
        session.crew_id
    } else {
        query.crew_id
    };
    let effective_unassigned = if !is_office && session.crew_id.is_some() {
        Some(false)
    } else {
        query.unassigned
    };

    let status_str = query.status.map(JobStatus::as_str);
    let pattern = query
        .q
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("%{s}%"));

    let mut tx = TenantTx::begin(&state.pool, session.tenant.id).await?;
    let rows = sqlx::query_as::<_, JobRow>(
        "SELECT j.id, j.job_number, j.title, j.trade_tag, j.property_id, j.crew_id,
                j.scheduled_date, j.start_minute, j.duration_minutes, j.status,
                j.billing_status, j.amount_cents, j.invoice_number, j.billed_at, j.paid_at,
                j.office_notes, j.crew_notes, j.status_token, j.version,
                j.started_at, j.completed_at, j.created_at, j.updated_at
         FROM jobs j
         INNER JOIN properties p ON p.id = j.property_id
         WHERE ($1::date IS NULL OR j.scheduled_date = $1)
           AND ($2::date IS NULL OR j.scheduled_date >= $2)
           AND ($3::date IS NULL OR j.scheduled_date <= $3)
           AND ($4::uuid IS NULL OR j.crew_id = $4)
           AND ($5::text IS NULL OR j.status = $5)
           AND ($6::boolean IS NULL
                OR ($6 = true AND j.crew_id IS NULL)
                OR ($6 = false AND j.crew_id IS NOT NULL))
           AND ($7::text IS NULL
                OR j.job_number ILIKE $7
                OR j.title ILIKE $7
                OR j.trade_tag ILIKE $7
                OR p.street ILIKE $7
                OR p.customer_name ILIKE $7
                OR p.customer_phone ILIKE $7)
         ORDER BY j.scheduled_date ASC, j.start_minute ASC, j.created_at ASC",
    )
    .bind(query.date)
    .bind(query.from)
    .bind(query.to)
    .bind(effective_crew_id)
    .bind(status_str)
    .bind(effective_unassigned)
    .bind(&pattern)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let out = rows
        .into_iter()
        .map(|r| r.into_role_response(is_office))
        .collect::<Result<Vec<_>, _>>()?;

    Ok(Json(out))
}

#[utoipa::path(
    post,
    path = "/api/v1/jobs",
    tag = "Jobs",
    request_body = CreateJobRequest,
    responses(
        (status = 201, description = "Work order created with checklist items and status token", body = JobDetailOfficeDto),
        (status = 400, description = "Validation error", body = crate::error::ProblemDetails),
        (status = 403, description = "Office role required", body = crate::error::ProblemDetails),
        (status = 404, description = "Property or crew not found", body = crate::error::ProblemDetails)
    )
)]
pub async fn create_job(
    State(state): State<AppState>,
    RequireOffice(session): RequireOffice,
    Json(payload): Json<CreateJobRequest>,
) -> Result<(StatusCode, Json<JobDetailOfficeDto>), AppError> {
    let title = payload.title.trim().to_string();
    if title.is_empty() {
        return Err(AppError::BadRequest("Job title is required.".into()));
    }
    let start_minute = hours_to_minutes(payload.start_hour, true, "startHour")?;
    let duration_minutes = hours_to_minutes(payload.duration_hours, false, "durationHours")?;
    let estimated_cents = payload.estimated_cents.unwrap_or(0);
    if estimated_cents < 0 {
        return Err(AppError::BadRequest(
            "estimatedCents cannot be negative.".into(),
        ));
    }

    let status_token = generate_status_token()?;
    let mut tx = TenantTx::begin(&state.pool, session.tenant.id).await?;

    let property = sqlx::query_as::<_, PropertyRow>(
        "SELECT id, street, city, state, zip, customer_name, customer_phone, customer_email,
                property_type, gate_code, access_notes, lat, lng, created_at, updated_at
         FROM properties
         WHERE id = $1",
    )
    .bind(payload.property_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::NotFound("Property not found in this workspace.".into()))?;

    if let Some(cid) = payload.crew_id {
        let crew_exists: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM crews WHERE id = $1)")
                .bind(cid)
                .fetch_one(&mut *tx)
                .await?;
        if !crew_exists {
            tx.rollback().await?;
            return Err(AppError::NotFound("Crew not found in this workspace.".into()));
        }
    }

    let job_number = allocate_job_number(&mut tx).await?;
    let inserted = sqlx::query_as::<_, JobRow>(
        "INSERT INTO jobs (
             tenant_id, job_number, title, trade_tag, property_id, crew_id,
             scheduled_date, start_minute, duration_minutes, amount_cents,
             office_notes, crew_notes, status_token
         )
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)
         RETURNING id, job_number, title, trade_tag, property_id, crew_id,
                   scheduled_date, start_minute, duration_minutes, status,
                   billing_status, amount_cents, invoice_number, billed_at, paid_at,
                   office_notes, crew_notes, status_token, version,
                   started_at, completed_at, created_at, updated_at",
    )
    .bind(session.tenant.id)
    .bind(&job_number)
    .bind(&title)
    .bind(payload.trade_tag.trim())
    .bind(payload.property_id)
    .bind(payload.crew_id)
    .bind(payload.scheduled_date)
    .bind(start_minute)
    .bind(duration_minutes)
    .bind(estimated_cents)
    .bind(payload.office_notes.trim())
    .bind(payload.crew_notes.trim())
    .bind(&status_token)
    .fetch_one(&mut *tx)
    .await?;

    let mut checklist_items = Vec::new();
    for (idx, raw_label) in payload.checklist_items.into_iter().enumerate() {
        let label = raw_label.trim().to_string();
        if label.is_empty() {
            continue;
        }
        let pos = i16::try_from(idx).unwrap_or(i16::MAX);
        let item = sqlx::query_as::<_, ChecklistRow>(
            "INSERT INTO job_checklist_items (tenant_id, job_id, position, label)
             VALUES ($1, $2, $3, $4)
             RETURNING id, job_id, position, label, done, created_at",
        )
        .bind(session.tenant.id)
        .bind(inserted.id)
        .bind(pos)
        .bind(&label)
        .fetch_one(&mut *tx)
        .await?;
        checklist_items.push(item.into());
    }

    audit::record(
        &mut tx,
        Some(session.user_id),
        "job.created",
        "job",
        Some(inserted.id),
        json!({
            "jobNumber": &inserted.job_number,
            "scheduledDate": inserted.scheduled_date,
            "crewId": inserted.crew_id,
        }),
    )
    .await?;
    events::notify(&mut tx, "job.created", inserted.id).await?;
    tx.commit().await?;

    Ok((
        StatusCode::CREATED,
        Json(JobDetailOfficeDto {
            job: inserted.into_office_dto()?,
            property: property.into(),
            checklist_items,
            field_notes: Vec::new(),
        }),
    ))
}

#[utoipa::path(
    get,
    path = "/api/v1/jobs/{id}",
    tag = "Jobs",
    params(
        ("id" = Uuid, Path, description = "Job UUID")
    ),
    responses(
        (status = 200, description = "Role-filtered work order detail with checklist and notes", body = JobDetailResponse),
        (status = 401, description = "Not authenticated", body = crate::error::ProblemDetails),
        (status = 403, description = "Crew not assigned to this work order", body = crate::error::ProblemDetails),
        (status = 404, description = "Work order not found", body = crate::error::ProblemDetails)
    )
)]
pub async fn get_job(
    State(state): State<AppState>,
    session: AuthSession,
    Path(id): Path<Uuid>,
) -> Result<Json<JobDetailResponse>, AppError> {
    let mut tx = TenantTx::begin(&state.pool, session.tenant.id).await?;
    let job = sqlx::query_as::<_, JobRow>(
        "SELECT id, job_number, title, trade_tag, property_id, crew_id,
                scheduled_date, start_minute, duration_minutes, status,
                billing_status, amount_cents, invoice_number, billed_at, paid_at,
                office_notes, crew_notes, status_token, version,
                started_at, completed_at, created_at, updated_at
         FROM jobs
         WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::NotFound("Work order not found.".into()))?;

    ensure_crew_access(&session, job.crew_id)?;

    let property = sqlx::query_as::<_, PropertyRow>(
        "SELECT id, street, city, state, zip, customer_name, customer_phone, customer_email,
                property_type, gate_code, access_notes, lat, lng, created_at, updated_at
         FROM properties
         WHERE id = $1",
    )
    .bind(job.property_id)
    .fetch_one(&mut *tx)
    .await?;

    let checklist_rows = sqlx::query_as::<_, ChecklistRow>(
        "SELECT id, job_id, position, label, done, created_at
         FROM job_checklist_items
         WHERE job_id = $1
         ORDER BY position ASC, created_at ASC",
    )
    .bind(id)
    .fetch_all(&mut *tx)
    .await?;

    let note_rows = sqlx::query_as::<_, FieldNoteRow>(
        "SELECT id, job_id, author_user_id, author_name, body, customer_visible, created_at
         FROM job_field_notes
         WHERE job_id = $1
         ORDER BY created_at ASC",
    )
    .bind(id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let checklist_items: Vec<ChecklistItemDto> =
        checklist_rows.into_iter().map(Into::into).collect();
    let field_notes: Vec<FieldNoteDto> = note_rows.into_iter().map(Into::into).collect();

    if session.role.is_office_staff() {
        Ok(Json(JobDetailResponse::Office(JobDetailOfficeDto {
            job: job.into_office_dto()?,
            property: property.into(),
            checklist_items,
            field_notes,
        })))
    } else {
        Ok(Json(JobDetailResponse::Crew(JobDetailCrewDto {
            job: job.into_crew_dto()?,
            property: property.into(),
            checklist_items,
            field_notes,
        })))
    }
}

#[utoipa::path(
    patch,
    path = "/api/v1/jobs/{id}",
    tag = "Jobs",
    params(
        ("id" = Uuid, Path, description = "Job UUID")
    ),
    request_body = UpdateJobRequest,
    responses(
        (status = 200, description = "Work order updated", body = JobOfficeDto),
        (status = 400, description = "Validation error", body = crate::error::ProblemDetails),
        (status = 403, description = "Office role required", body = crate::error::ProblemDetails),
        (status = 404, description = "Work order not found", body = crate::error::ProblemDetails),
        (status = 409, description = "Optimistic concurrency version conflict", body = crate::error::ProblemDetails)
    )
)]
pub async fn update_job(
    State(state): State<AppState>,
    RequireOffice(session): RequireOffice,
    Path(id): Path<Uuid>,
    Json(payload): Json<UpdateJobRequest>,
) -> Result<Json<JobOfficeDto>, AppError> {
    let mut tx = TenantTx::begin(&state.pool, session.tenant.id).await?;
    let existing = sqlx::query_as::<_, JobRow>(
        "SELECT id, job_number, title, trade_tag, property_id, crew_id,
                scheduled_date, start_minute, duration_minutes, status,
                billing_status, amount_cents, invoice_number, billed_at, paid_at,
                office_notes, crew_notes, status_token, version,
                started_at, completed_at, created_at, updated_at
         FROM jobs
         WHERE id = $1
         FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::NotFound("Work order not found.".into()))?;

    if let Some(expected_version) = payload.version
        && existing.version != expected_version
    {
        tx.rollback().await?;
        return Err(AppError::Conflict(format!(
            "Work order version conflict (expected {expected_version}, current {}). Refresh and retry.",
            existing.version
        )));
    }

    let title = match payload.title {
        Some(v) => {
            let trimmed = v.trim().to_string();
            if trimmed.is_empty() {
                return Err(AppError::BadRequest("Job title cannot be empty.".into()));
            }
            trimmed
        }
        None => existing.title,
    };
    let trade_tag = payload
        .trade_tag
        .map_or(existing.trade_tag, |v| v.trim().to_string());

    let property_id = match payload.property_id {
        Some(pid) => {
            let ok: bool =
                sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM properties WHERE id = $1)")
                    .bind(pid)
                    .fetch_one(&mut *tx)
                    .await?;
            if !ok {
                tx.rollback().await?;
                return Err(AppError::NotFound("Property not found.".into()));
            }
            pid
        }
        None => existing.property_id,
    };

    let crew_id = if payload.unassign_crew {
        None
    } else if let Some(cid) = payload.crew_id {
        let ok: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM crews WHERE id = $1)")
            .bind(cid)
            .fetch_one(&mut *tx)
            .await?;
        if !ok {
            tx.rollback().await?;
            return Err(AppError::NotFound("Crew not found.".into()));
        }
        Some(cid)
    } else {
        existing.crew_id
    };

    let scheduled_date = payload.scheduled_date.unwrap_or(existing.scheduled_date);
    let start_minute = match payload.start_hour {
        Some(h) => hours_to_minutes(h, true, "startHour")?,
        None => existing.start_minute,
    };
    let duration_minutes = match payload.duration_hours {
        Some(h) => hours_to_minutes(h, false, "durationHours")?,
        None => existing.duration_minutes,
    };

    let next_status_enum = match payload.status {
        Some(s) => s,
        None => JobStatus::parse_db(&existing.status)
            .ok_or_else(|| AppError::Internal("unknown job status in database".into()))?,
    };
    let now = Utc::now();
    let started_at = if matches!(next_status_enum, JobStatus::InProgress)
        || next_status_enum.is_completed()
    {
        existing.started_at.or(Some(now))
    } else {
        existing.started_at
    };
    let completed_at = if next_status_enum.is_completed() {
        existing.completed_at.or(Some(now))
    } else {
        existing.completed_at
    };

    let amount_cents = match payload.estimated_cents {
        Some(c) if c < 0 => {
            return Err(AppError::BadRequest(
                "estimatedCents cannot be negative.".into(),
            ));
        }
        Some(c) => c,
        None => existing.amount_cents,
    };

    let billing_status = match payload.billing_status {
        Some(ref s) => {
            let trimmed = s.trim();
            if !VALID_BILLING_STATUSES.contains(&trimmed) {
                return Err(AppError::BadRequest(
                    "Invalid billingStatus value.".into(),
                ));
            }
            trimmed.to_string()
        }
        None => existing.billing_status,
    };
    let billed_at = if billing_status == "invoiced" || billing_status == "paid" {
        existing.billed_at.or(Some(now))
    } else {
        existing.billed_at
    };
    let paid_at = if billing_status == "paid" {
        existing.paid_at.or(Some(now))
    } else {
        existing.paid_at
    };

    let invoice_number = payload
        .invoice_number
        .map_or(existing.invoice_number, |v| v.trim().to_string());
    let office_notes = payload
        .office_notes
        .map_or(existing.office_notes, |v| v.trim().to_string());
    let crew_notes = payload
        .crew_notes
        .map_or(existing.crew_notes, |v| v.trim().to_string());

    let updated = sqlx::query_as::<_, JobRow>(
        "UPDATE jobs
         SET title = $1,
             trade_tag = $2,
             property_id = $3,
             crew_id = $4,
             scheduled_date = $5,
             start_minute = $6,
             duration_minutes = $7,
             status = $8,
             amount_cents = $9,
             billing_status = $10,
             invoice_number = $11,
             billed_at = $12,
             paid_at = $13,
             office_notes = $14,
             crew_notes = $15,
             started_at = $16,
             completed_at = $17,
             version = version + 1
         WHERE id = $18 AND version = $19
         RETURNING id, job_number, title, trade_tag, property_id, crew_id,
                   scheduled_date, start_minute, duration_minutes, status,
                   billing_status, amount_cents, invoice_number, billed_at, paid_at,
                   office_notes, crew_notes, status_token, version,
                   started_at, completed_at, created_at, updated_at",
    )
    .bind(&title)
    .bind(&trade_tag)
    .bind(property_id)
    .bind(crew_id)
    .bind(scheduled_date)
    .bind(start_minute)
    .bind(duration_minutes)
    .bind(next_status_enum.as_str())
    .bind(amount_cents)
    .bind(&billing_status)
    .bind(&invoice_number)
    .bind(billed_at)
    .bind(paid_at)
    .bind(&office_notes)
    .bind(&crew_notes)
    .bind(started_at)
    .bind(completed_at)
    .bind(id)
    .bind(existing.version)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| {
        AppError::Conflict("Work order was modified concurrently. Refresh and retry.".into())
    })?;

    audit::record(
        &mut tx,
        Some(session.user_id),
        "job.updated",
        "job",
        Some(updated.id),
        json!({ "version": updated.version, "status": &updated.status }),
    )
    .await?;
    events::notify(&mut tx, "job.updated", updated.id).await?;
    tx.commit().await?;

    Ok(Json(updated.into_office_dto()?))
}

#[utoipa::path(
    patch,
    path = "/api/v1/jobs/{id}/move",
    tag = "Jobs",
    params(
        ("id" = Uuid, Path, description = "Job UUID")
    ),
    request_body = MoveJobRequest,
    responses(
        (status = 200, description = "Work order moved on dispatch board", body = JobOfficeDto),
        (status = 400, description = "Validation error", body = crate::error::ProblemDetails),
        (status = 403, description = "Office role required", body = crate::error::ProblemDetails),
        (status = 404, description = "Work order or crew not found", body = crate::error::ProblemDetails),
        (status = 409, description = "Version conflict or crew time-off conflict", body = crate::error::ProblemDetails)
    )
)]
pub async fn move_job(
    State(state): State<AppState>,
    RequireOffice(session): RequireOffice,
    Path(id): Path<Uuid>,
    Json(payload): Json<MoveJobRequest>,
) -> Result<Json<JobOfficeDto>, AppError> {
    let start_minute = hours_to_minutes(payload.start_hour, true, "startHour")?;

    let mut tx = TenantTx::begin(&state.pool, session.tenant.id).await?;
    let existing = sqlx::query_as::<_, JobRow>(
        "SELECT id, job_number, title, trade_tag, property_id, crew_id,
                scheduled_date, start_minute, duration_minutes, status,
                billing_status, amount_cents, invoice_number, billed_at, paid_at,
                office_notes, crew_notes, status_token, version,
                started_at, completed_at, created_at, updated_at
         FROM jobs
         WHERE id = $1
         FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::NotFound("Work order not found.".into()))?;

    if existing.version != payload.expected_version {
        tx.rollback().await?;
        return Err(AppError::Conflict(format!(
            "Work order was updated elsewhere (expected version {}, current {}). Refresh and try again.",
            payload.expected_version, existing.version
        )));
    }

    let duration_minutes = match payload.duration_hours {
        Some(h) => hours_to_minutes(h, false, "durationHours")?,
        None => existing.duration_minutes,
    };

    if let Some(cid) = payload.crew_id {
        let crew_exists: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM crews WHERE id = $1)")
                .bind(cid)
                .fetch_one(&mut *tx)
                .await?;
        if !crew_exists {
            tx.rollback().await?;
            return Err(AppError::NotFound("Crew not found.".into()));
        }

        if !payload.override_time_off
            && has_crew_time_off_conflict(
                &mut tx,
                cid,
                payload.scheduled_date,
                start_minute,
                duration_minutes,
            )
            .await?
        {
            tx.rollback().await?;
            return Err(AppError::Conflict(
                "Crew has a scheduled time-off block during this window. Pass overrideTimeOff=true to force."
                    .into(),
            ));
        }
    }

    let moved = sqlx::query_as::<_, JobRow>(
        "UPDATE jobs
         SET crew_id = $1,
             scheduled_date = $2,
             start_minute = $3,
             duration_minutes = $4,
             version = version + 1
         WHERE id = $5 AND version = $6
         RETURNING id, job_number, title, trade_tag, property_id, crew_id,
                   scheduled_date, start_minute, duration_minutes, status,
                   billing_status, amount_cents, invoice_number, billed_at, paid_at,
                   office_notes, crew_notes, status_token, version,
                   started_at, completed_at, created_at, updated_at",
    )
    .bind(payload.crew_id)
    .bind(payload.scheduled_date)
    .bind(start_minute)
    .bind(duration_minutes)
    .bind(id)
    .bind(payload.expected_version)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| {
        AppError::Conflict("Work order was modified concurrently. Refresh and retry.".into())
    })?;

    audit::record(
        &mut tx,
        Some(session.user_id),
        "job.moved",
        "job",
        Some(moved.id),
        json!({
            "crewId": moved.crew_id,
            "scheduledDate": moved.scheduled_date,
            "startMinute": moved.start_minute,
            "durationMinutes": moved.duration_minutes,
            "overrideTimeOff": payload.override_time_off,
            "version": moved.version,
        }),
    )
    .await?;
    events::notify(&mut tx, "job.moved", moved.id).await?;
    tx.commit().await?;

    Ok(Json(moved.into_office_dto()?))
}

#[utoipa::path(
    post,
    path = "/api/v1/jobs/{id}/status",
    tag = "Jobs",
    params(
        ("id" = Uuid, Path, description = "Job UUID")
    ),
    request_body = UpdateJobStatusRequest,
    responses(
        (status = 200, description = "Work order status updated (role-filtered)", body = JobResponse),
        (status = 401, description = "Not authenticated", body = crate::error::ProblemDetails),
        (status = 403, description = "Crew not assigned to this work order", body = crate::error::ProblemDetails),
        (status = 404, description = "Work order not found", body = crate::error::ProblemDetails)
    )
)]
pub async fn update_job_status(
    State(state): State<AppState>,
    session: AuthSession,
    Path(id): Path<Uuid>,
    Json(payload): Json<UpdateJobStatusRequest>,
) -> Result<Json<JobResponse>, AppError> {
    let mut tx = TenantTx::begin(&state.pool, session.tenant.id).await?;
    let existing = sqlx::query_as::<_, JobRow>(
        "SELECT id, job_number, title, trade_tag, property_id, crew_id,
                scheduled_date, start_minute, duration_minutes, status,
                billing_status, amount_cents, invoice_number, billed_at, paid_at,
                office_notes, crew_notes, status_token, version,
                started_at, completed_at, created_at, updated_at
         FROM jobs
         WHERE id = $1
         FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::NotFound("Work order not found.".into()))?;

    ensure_crew_access(&session, existing.crew_id)?;

    let now = Utc::now();
    let started_at = if matches!(payload.status, JobStatus::InProgress)
        || payload.status.is_completed()
    {
        existing.started_at.or(Some(now))
    } else {
        existing.started_at
    };
    let completed_at = if payload.status.is_completed() {
        existing.completed_at.or(Some(now))
    } else {
        existing.completed_at
    };

    let updated = sqlx::query_as::<_, JobRow>(
        "UPDATE jobs
         SET status = $1,
             started_at = $2,
             completed_at = $3,
             version = version + 1
         WHERE id = $4
         RETURNING id, job_number, title, trade_tag, property_id, crew_id,
                   scheduled_date, start_minute, duration_minutes, status,
                   billing_status, amount_cents, invoice_number, billed_at, paid_at,
                   office_notes, crew_notes, status_token, version,
                   started_at, completed_at, created_at, updated_at",
    )
    .bind(payload.status.as_str())
    .bind(started_at)
    .bind(completed_at)
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;

    audit::record(
        &mut tx,
        Some(session.user_id),
        "job.status_changed",
        "job",
        Some(updated.id),
        json!({ "from": &existing.status, "to": payload.status.as_str() }),
    )
    .await?;
    events::notify(&mut tx, "job.status", updated.id).await?;
    tx.commit().await?;

    Ok(Json(updated.into_role_response(session.role.is_office_staff())?))
}

#[utoipa::path(
    patch,
    path = "/api/v1/jobs/{id}/checklist/{item_id}",
    tag = "Jobs",
    params(
        ("id" = Uuid, Path, description = "Job UUID"),
        ("item_id" = Uuid, Path, description = "Checklist item UUID")
    ),
    request_body = ToggleChecklistRequest,
    responses(
        (status = 200, description = "Checklist item updated", body = ChecklistItemDto),
        (status = 401, description = "Not authenticated", body = crate::error::ProblemDetails),
        (status = 403, description = "Crew not assigned to this work order", body = crate::error::ProblemDetails),
        (status = 404, description = "Work order or checklist item not found", body = crate::error::ProblemDetails)
    )
)]
pub async fn toggle_checklist_item(
    State(state): State<AppState>,
    session: AuthSession,
    Path((job_id, item_id)): Path<(Uuid, Uuid)>,
    Json(payload): Json<ToggleChecklistRequest>,
) -> Result<Json<ChecklistItemDto>, AppError> {
    let mut tx = TenantTx::begin(&state.pool, session.tenant.id).await?;
    let job_crew: Option<Option<Uuid>> =
        sqlx::query_scalar("SELECT crew_id FROM jobs WHERE id = $1")
            .bind(job_id)
            .fetch_optional(&mut *tx)
            .await?;
    let Some(job_crew_id) = job_crew else {
        tx.rollback().await?;
        return Err(AppError::NotFound("Work order not found.".into()));
    };
    ensure_crew_access(&session, job_crew_id)?;

    let updated = sqlx::query_as::<_, ChecklistRow>(
        "UPDATE job_checklist_items
         SET done = $1
         WHERE id = $2 AND job_id = $3
         RETURNING id, job_id, position, label, done, created_at",
    )
    .bind(payload.done)
    .bind(item_id)
    .bind(job_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::NotFound("Checklist item not found.".into()))?;

    audit::record(
        &mut tx,
        Some(session.user_id),
        "job.checklist_updated",
        "job",
        Some(job_id),
        json!({ "itemId": item_id, "done": payload.done }),
    )
    .await?;
    events::notify(&mut tx, "job.updated", job_id).await?;
    tx.commit().await?;

    Ok(Json(updated.into()))
}

#[utoipa::path(
    post,
    path = "/api/v1/jobs/{id}/notes",
    tag = "Jobs",
    params(
        ("id" = Uuid, Path, description = "Job UUID")
    ),
    request_body = CreateFieldNoteRequest,
    responses(
        (status = 201, description = "Immutable field note appended", body = FieldNoteDto),
        (status = 400, description = "Note body is empty", body = crate::error::ProblemDetails),
        (status = 401, description = "Not authenticated", body = crate::error::ProblemDetails),
        (status = 403, description = "Crew not assigned to this work order", body = crate::error::ProblemDetails),
        (status = 404, description = "Work order not found", body = crate::error::ProblemDetails)
    )
)]
pub async fn create_field_note(
    State(state): State<AppState>,
    session: AuthSession,
    Path(job_id): Path<Uuid>,
    Json(payload): Json<CreateFieldNoteRequest>,
) -> Result<(StatusCode, Json<FieldNoteDto>), AppError> {
    let body = payload.body.trim().to_string();
    if body.is_empty() {
        return Err(AppError::BadRequest("Field note body cannot be empty.".into()));
    }

    let mut tx = TenantTx::begin(&state.pool, session.tenant.id).await?;
    let job_crew: Option<Option<Uuid>> =
        sqlx::query_scalar("SELECT crew_id FROM jobs WHERE id = $1")
            .bind(job_id)
            .fetch_optional(&mut *tx)
            .await?;
    let Some(job_crew_id) = job_crew else {
        tx.rollback().await?;
        return Err(AppError::NotFound("Work order not found.".into()));
    };
    ensure_crew_access(&session, job_crew_id)?;

    let inserted = sqlx::query_as::<_, FieldNoteRow>(
        "INSERT INTO job_field_notes (
             tenant_id, job_id, author_user_id, author_name, body, customer_visible
         )
         VALUES ($1, $2, $3, $4, $5, $6)
         RETURNING id, job_id, author_user_id, author_name, body, customer_visible, created_at",
    )
    .bind(session.tenant.id)
    .bind(job_id)
    .bind(session.user_id)
    .bind(&session.full_name)
    .bind(&body)
    .bind(payload.customer_visible)
    .fetch_one(&mut *tx)
    .await?;

    audit::record(
        &mut tx,
        Some(session.user_id),
        "job.note_added",
        "job",
        Some(job_id),
        json!({ "noteId": inserted.id, "customerVisible": inserted.customer_visible }),
    )
    .await?;
    events::notify(&mut tx, "job.updated", job_id).await?;
    tx.commit().await?;

    Ok((StatusCode::CREATED, Json(inserted.into())))
}

#[derive(sqlx::FromRow)]
struct AutoAssignCrewRow {
    id: Uuid,
    name: String,
    specialty: String,
    skills: Vec<String>,
}

#[derive(sqlx::FromRow)]
struct AutoAssignJobRow {
    id: Uuid,
    job_number: String,
    title: String,
    trade_tag: String,
    crew_id: Option<Uuid>,
    start_minute: i16,
    duration_minutes: i16,
    lat: Option<f64>,
    lng: Option<f64>,
}

#[derive(Clone)]
struct ScheduledSlot {
    crew_id: Uuid,
    start_minute: i16,
    duration_minutes: i16,
    lat: Option<f64>,
    lng: Option<f64>,
}

fn crew_matches_job_skills(crew: &AutoAssignCrewRow, trade_tag: &str, title: &str) -> bool {
    let haystack = format!("{} {}", trade_tag, title).to_ascii_lowercase();
    if haystack.trim().is_empty() {
        return false;
    }
    if crew
        .skills
        .iter()
        .any(|s| !s.trim().is_empty() && haystack.contains(&s.trim().to_ascii_lowercase()))
    {
        return true;
    }
    let spec = crew.specialty.trim().to_ascii_lowercase();
    if spec.is_empty() {
        return false;
    }
    spec.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|tok| tok.len() >= 4)
        .any(|tok| haystack.contains(tok))
}

fn haversine_km(lat1: f64, lng1: f64, lat2: f64, lng2: f64) -> f64 {
    const EARTH_RADIUS_KM: f64 = 6371.0;
    let d_lat = (lat2 - lat1).to_radians();
    let d_lng = (lng2 - lng1).to_radians();
    let a = (d_lat / 2.0).sin().powi(2)
        + lat1.to_radians().cos() * lat2.to_radians().cos() * (d_lng / 2.0).sin().powi(2);
    let c = 2.0 * a.sqrt().atan2((1.0 - a).sqrt());
    EARTH_RADIUS_KM * c
}

fn crew_anchor_distance(
    crew_id: Uuid,
    candidate_start: i16,
    job_coords: Option<(f64, f64)>,
    hq_coords: Option<(f64, f64)>,
    slots: &[ScheduledSlot],
) -> f64 {
    let Some((jlat, jlng)) = job_coords else {
        return 0.0;
    };

    // Find the closest preceding stop on this crew's day; otherwise fall back to shop HQ.
    let prev = slots
        .iter()
        .filter(|s| s.crew_id == crew_id && s.start_minute <= candidate_start)
        .max_by_key(|s| s.start_minute)
        .and_then(|s| s.lat.zip(s.lng))
        .or(hq_coords);

    match prev {
        Some((plat, plng)) => haversine_km(plat, plng, jlat, jlng),
        None => 0.0,
    }
}

#[utoipa::path(
    post,
    path = "/api/v1/jobs/auto-assign",
    tag = "Jobs",
    request_body = AutoAssignRequest,
    responses(
        (status = 200, description = "Greedy skill- and distance-aware auto-assignment results", body = AutoAssignResponse),
        (status = 403, description = "Office role required", body = crate::error::ProblemDetails)
    )
)]
pub async fn auto_assign_jobs(
    State(state): State<AppState>,
    RequireOffice(session): RequireOffice,
    Json(payload): Json<AutoAssignRequest>,
) -> Result<Json<AutoAssignResponse>, AppError> {
    let work_start_min = i32::from(session.tenant.work_start_hour) * 60;
    let work_end_min = i32::from(session.tenant.work_end_hour) * 60;
    let hq_coords = session.tenant.hq_lat.zip(session.tenant.hq_lng);

    let mut tx = TenantTx::begin(&state.pool, session.tenant.id).await?;

    let crews = sqlx::query_as::<_, AutoAssignCrewRow>(
        "SELECT id, name, specialty, skills
         FROM crews
         WHERE active = true
         ORDER BY sort_order ASC, name ASC",
    )
    .fetch_all(&mut *tx)
    .await?;

    let all_jobs = sqlx::query_as::<_, AutoAssignJobRow>(
        "SELECT j.id, j.job_number, j.title, j.trade_tag, j.crew_id,
                j.start_minute, j.duration_minutes, p.lat, p.lng
         FROM jobs j
         INNER JOIN properties p ON p.id = j.property_id
         WHERE j.scheduled_date = $1
           AND j.status <> 'cancelled'
         ORDER BY j.start_minute ASC, j.created_at ASC
         FOR UPDATE OF j",
    )
    .bind(payload.date)
    .fetch_all(&mut *tx)
    .await?;

    let time_off = sqlx::query_as::<_, TimeOffConflictRow>(
        "SELECT crew_id, scheduled_date, date_end, start_minute, duration_minutes
         FROM time_off_blocks
         WHERE member_name IS NULL
           AND scheduled_date <= $1
           AND date_end >= $1",
    )
    .bind(payload.date)
    .fetch_all(&mut *tx)
    .await?;

    let mut occupied: Vec<ScheduledSlot> = all_jobs
        .iter()
        .filter_map(|j| {
            j.crew_id.map(|cid| ScheduledSlot {
                crew_id: cid,
                start_minute: j.start_minute,
                duration_minutes: j.duration_minutes,
                lat: j.lat,
                lng: j.lng,
            })
        })
        .collect();

    let unassigned: Vec<&AutoAssignJobRow> =
        all_jobs.iter().filter(|j| j.crew_id.is_none()).collect();

    let mut assigned = Vec::new();
    let mut skipped = Vec::new();

    if crews.is_empty() {
        for job in unassigned {
            skipped.push(AutoAssignSkippedDto {
                job_id: job.id,
                job_number: job.job_number.clone(),
                reason: "No active crews available.".into(),
            });
        }
        tx.commit().await?;
        return Ok(Json(AutoAssignResponse {
            date: payload.date,
            assigned,
            skipped,
        }));
    }

    for job in unassigned {
        let mut candidate_starts = Vec::new();
        let pref = i32::from(job.start_minute);
        let dur = i32::from(job.duration_minutes);
        if pref >= work_start_min && pref + dur <= work_end_min {
            candidate_starts.push(job.start_minute);
        }
        let mut m = work_start_min;
        while m + dur <= work_end_min {
            #[allow(clippy::cast_possible_truncation)]
            let slot_min = m as i16;
            if slot_min != job.start_minute {
                candidate_starts.push(slot_min);
            }
            m += 60;
        }

        let job_coords = job.lat.zip(job.lng);

        // Find best (skill_penalty, distance_km, slot_rank, crew_idx) tuple
        let mut best_choice: Option<(u8, f64, usize, usize, i16)> = None;

        for (crew_idx, crew) in crews.iter().enumerate() {
            let skill_penalty: u8 =
                if crew_matches_job_skills(crew, &job.trade_tag, &job.title) {
                    0
                } else {
                    1
                };

            for (slot_rank, &cand_start) in candidate_starts.iter().enumerate() {
                let cand_end = i32::from(cand_start) + dur;
                let job_overlap = occupied.iter().any(|s| {
                    if s.crew_id != crew.id {
                        return false;
                    }
                    let s_start = i32::from(s.start_minute);
                    let s_end = s_start + i32::from(s.duration_minutes);
                    i32::from(cand_start) < s_end && cand_end > s_start
                });
                if job_overlap {
                    continue;
                }

                let off_overlap = time_off.iter().any(|b| {
                    b.crew_id == crew.id
                        && time_off_overlaps(b, payload.date, cand_start, job.duration_minutes)
                });
                if off_overlap {
                    continue;
                }

                let dist =
                    crew_anchor_distance(crew.id, cand_start, job_coords, hq_coords, &occupied);
                let candidate = (skill_penalty, dist, slot_rank, crew_idx, cand_start);
                let is_better = match best_choice {
                    None => true,
                    Some(prev) => {
                        (candidate.0, candidate.1.to_bits(), candidate.2, candidate.3)
                            < (prev.0, prev.1.to_bits(), prev.2, prev.3)
                    }
                };
                if is_better {
                    best_choice = Some(candidate);
                }
                // First open slot for this crew is earliest; no need to check later hours for same crew
                break;
            }
        }

        if let Some((_, _, _, crew_idx, chosen_start)) = best_choice
            && let Some(crew) = crews.get(crew_idx)
        {
            let new_version: i32 = sqlx::query_scalar(
                "UPDATE jobs
                 SET crew_id = $1, start_minute = $2, version = version + 1
                 WHERE id = $3
                 RETURNING version",
            )
            .bind(crew.id)
            .bind(chosen_start)
            .bind(job.id)
            .fetch_one(&mut *tx)
            .await?;

            occupied.push(ScheduledSlot {
                crew_id: crew.id,
                start_minute: chosen_start,
                duration_minutes: job.duration_minutes,
                lat: job.lat,
                lng: job.lng,
            });

            audit::record(
                &mut tx,
                Some(session.user_id),
                "job.auto_assigned",
                "job",
                Some(job.id),
                json!({
                    "crewId": crew.id,
                    "scheduledDate": payload.date,
                    "startMinute": chosen_start,
                }),
            )
            .await?;
            events::notify(&mut tx, "job.moved", job.id).await?;

            assigned.push(AutoAssignedJobDto {
                job_id: job.id,
                job_number: job.job_number.clone(),
                crew_id: crew.id,
                crew_name: crew.name.clone(),
                start_hour: f64::from(chosen_start) / 60.0,
                duration_hours: f64::from(job.duration_minutes) / 60.0,
                version: new_version,
            });
        } else {
            skipped.push(AutoAssignSkippedDto {
                job_id: job.id,
                job_number: job.job_number.clone(),
                reason: "No conflict-free crew window available within shop hours.".into(),
            });
        }
    }

    tx.commit().await?;

    Ok(Json(AutoAssignResponse {
        date: payload.date,
        assigned,
        skipped,
    }))
}
