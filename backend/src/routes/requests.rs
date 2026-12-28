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
    auth::{audit, session::RequireOffice},
    db::tenant_tx::TenantTx,
    error::AppError,
    events,
    routes::{
        crews::hours_to_minutes,
        jobs::{JobOfficeDto, JobRow, allocate_job_number},
        properties::{PropertyDto, PropertyRow, normalize_address},
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum RequestStatus {
    New,
    Scheduled,
    OnBoard,
    Archived,
}

impl RequestStatus {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::New => "new",
            Self::Scheduled => "scheduled",
            Self::OnBoard => "on_board",
            Self::Archived => "archived",
        }
    }

    pub fn parse_db(raw: &str) -> Option<Self> {
        match raw {
            "new" => Some(Self::New),
            "scheduled" => Some(Self::Scheduled),
            "on_board" => Some(Self::OnBoard),
            "archived" => Some(Self::Archived),
            _ => None,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CustomerRequestDto {
    pub id: Uuid,
    pub customer_name: String,
    pub customer_phone: String,
    pub customer_email: String,
    pub street: String,
    pub city: String,
    pub zip: String,
    pub service_type: String,
    pub preferred_window: String,
    pub description: String,
    pub access_notes: String,
    pub status: RequestStatus,
    pub scheduled_job_id: Option<Uuid>,
    pub status_token: String,
    pub received_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[serde(rename_all = "camelCase")]
pub struct ListRequestsQuery {
    pub status: Option<RequestStatus>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCustomerRequestPayload {
    pub status: RequestStatus,
}

#[derive(Debug, Default, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ScheduleRequestPayload {
    pub title: Option<String>,
    pub crew_id: Option<Uuid>,
    pub scheduled_date: Option<NaiveDate>,
    pub start_hour: Option<f64>,
    pub duration_hours: Option<f64>,
    pub estimated_cents: Option<i64>,
    pub office_notes: Option<String>,
    pub crew_notes: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ScheduleRequestResponse {
    pub request: CustomerRequestDto,
    pub job: JobOfficeDto,
    pub property: PropertyDto,
}

#[derive(sqlx::FromRow)]
struct RequestRow {
    id: Uuid,
    customer_name: String,
    customer_phone: String,
    customer_email: String,
    street: String,
    city: String,
    zip: String,
    service_type: String,
    preferred_window: String,
    description: String,
    access_notes: String,
    status: String,
    linked_job_id: Option<Uuid>,
    status_token: String,
    received_at: DateTime<Utc>,
}

impl TryFrom<RequestRow> for CustomerRequestDto {
    type Error = AppError;

    fn try_from(r: RequestRow) -> Result<Self, Self::Error> {
        let status = RequestStatus::parse_db(&r.status)
            .ok_or_else(|| AppError::Internal("unknown request status in database".into()))?;
        Ok(Self {
            id: r.id,
            customer_name: r.customer_name,
            customer_phone: r.customer_phone,
            customer_email: r.customer_email,
            street: r.street,
            city: r.city,
            zip: r.zip,
            service_type: r.service_type,
            preferred_window: r.preferred_window,
            description: r.description,
            access_notes: r.access_notes,
            status,
            scheduled_job_id: r.linked_job_id,
            status_token: r.status_token,
            received_at: r.received_at,
        })
    }
}

#[utoipa::path(
    get,
    path = "/api/v1/requests",
    tag = "Requests",
    params(ListRequestsQuery),
    responses(
        (status = 200, description = "Incoming customer requests for this shop", body = [CustomerRequestDto]),
        (status = 403, description = "Office role required", body = crate::error::ProblemDetails)
    )
)]
pub async fn list_requests(
    State(state): State<AppState>,
    RequireOffice(session): RequireOffice,
    Query(query): Query<ListRequestsQuery>,
) -> Result<Json<Vec<CustomerRequestDto>>, AppError> {
    let status_str = query.status.map(RequestStatus::as_str);

    let mut tx = TenantTx::begin(&state.pool, session.tenant.id).await?;
    let rows = sqlx::query_as::<_, RequestRow>(
        "SELECT id, customer_name, customer_phone, customer_email, street, city, zip,
                service_type, preferred_window, description, access_notes,
                status, linked_job_id, status_token, received_at
         FROM customer_requests
         WHERE ($1::text IS NULL OR status = $1)
         ORDER BY received_at DESC",
    )
    .bind(status_str)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let items = rows
        .into_iter()
        .map(CustomerRequestDto::try_from)
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Json(items))
}

#[utoipa::path(
    patch,
    path = "/api/v1/requests/{id}",
    tag = "Requests",
    params(
        ("id" = Uuid, Path, description = "Customer request UUID")
    ),
    request_body = UpdateCustomerRequestPayload,
    responses(
        (status = 200, description = "Customer request updated", body = CustomerRequestDto),
        (status = 403, description = "Office role required", body = crate::error::ProblemDetails),
        (status = 404, description = "Customer request not found", body = crate::error::ProblemDetails)
    )
)]
pub async fn update_request(
    State(state): State<AppState>,
    RequireOffice(session): RequireOffice,
    Path(id): Path<Uuid>,
    Json(payload): Json<UpdateCustomerRequestPayload>,
) -> Result<Json<CustomerRequestDto>, AppError> {
    let mut tx = TenantTx::begin(&state.pool, session.tenant.id).await?;
    let updated = sqlx::query_as::<_, RequestRow>(
        "UPDATE customer_requests
         SET status = $1
         WHERE id = $2
         RETURNING id, customer_name, customer_phone, customer_email, street, city, zip,
                   service_type, preferred_window, description, access_notes,
                   status, linked_job_id, status_token, received_at",
    )
    .bind(payload.status.as_str())
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::NotFound("Customer request not found.".into()))?;

    audit::record(
        &mut tx,
        Some(session.user_id),
        "request.updated",
        "customer_request",
        Some(updated.id),
        json!({ "status": &updated.status }),
    )
    .await?;
    events::notify(&mut tx, "request.updated", updated.id).await?;
    tx.commit().await?;

    Ok(Json(CustomerRequestDto::try_from(updated)?))
}

#[utoipa::path(
    post,
    path = "/api/v1/requests/{id}/schedule",
    tag = "Requests",
    params(
        ("id" = Uuid, Path, description = "Customer request UUID")
    ),
    request_body = ScheduleRequestPayload,
    responses(
        (status = 201, description = "Request atomically converted into property + scheduled work order", body = ScheduleRequestResponse),
        (status = 400, description = "Validation error", body = crate::error::ProblemDetails),
        (status = 403, description = "Office role required", body = crate::error::ProblemDetails),
        (status = 404, description = "Request or crew not found", body = crate::error::ProblemDetails),
        (status = 409, description = "Request already scheduled", body = crate::error::ProblemDetails)
    )
)]
pub async fn schedule_request(
    State(state): State<AppState>,
    RequireOffice(session): RequireOffice,
    Path(id): Path<Uuid>,
    payload: Option<Json<ScheduleRequestPayload>>,
) -> Result<(StatusCode, Json<ScheduleRequestResponse>), AppError> {
    let payload = payload.map(|Json(p)| p).unwrap_or_default();

    let start_minute = hours_to_minutes(payload.start_hour.unwrap_or(9.0), true, "startHour")?;
    let duration_minutes =
        hours_to_minutes(payload.duration_hours.unwrap_or(2.0), false, "durationHours")?;
    let estimated_cents = payload.estimated_cents.unwrap_or(0);
    if estimated_cents < 0 {
        return Err(AppError::BadRequest(
            "estimatedCents cannot be negative.".into(),
        ));
    }

    let mut tx = TenantTx::begin(&state.pool, session.tenant.id).await?;
    let req_row = sqlx::query_as::<_, RequestRow>(
        "SELECT id, customer_name, customer_phone, customer_email, street, city, zip,
                service_type, preferred_window, description, access_notes,
                status, linked_job_id, status_token, received_at
         FROM customer_requests
         WHERE id = $1
         FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::NotFound("Customer request not found.".into()))?;

    if req_row.linked_job_id.is_some() || req_row.status == "scheduled" {
        tx.rollback().await?;
        return Err(AppError::Conflict(
            "This customer request has already been scheduled onto the board.".into(),
        ));
    }

    if let Some(cid) = payload.crew_id {
        let ok: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM crews WHERE id = $1)")
            .bind(cid)
            .fetch_one(&mut *tx)
            .await?;
        if !ok {
            tx.rollback().await?;
            return Err(AppError::NotFound("Crew not found.".into()));
        }
    }

    // 1. Find or create property by normalized address
    let normalized = normalize_address(&req_row.street, &req_row.city, &req_row.zip);
    let existing_prop = sqlx::query_as::<_, PropertyRow>(
        "SELECT id, street, city, state, zip, customer_name, customer_phone, customer_email,
                property_type, gate_code, access_notes, lat, lng, created_at, updated_at
         FROM properties
         WHERE normalized_address = $1",
    )
    .bind(&normalized)
    .fetch_optional(&mut *tx)
    .await?;

    let property = match existing_prop {
        Some(p) => p,
        None => {
            sqlx::query_as::<_, PropertyRow>(
                "INSERT INTO properties (
                     tenant_id, street, city, state, zip, normalized_address,
                     customer_name, customer_phone, customer_email, access_notes
                 )
                 VALUES ($1, $2, $3, '', $4, $5, $6, $7, $8, $9)
                 RETURNING id, street, city, state, zip, customer_name, customer_phone, customer_email,
                           property_type, gate_code, access_notes, lat, lng, created_at, updated_at",
            )
            .bind(session.tenant.id)
            .bind(&req_row.street)
            .bind(&req_row.city)
            .bind(&req_row.zip)
            .bind(&normalized)
            .bind(&req_row.customer_name)
            .bind(&req_row.customer_phone)
            .bind(&req_row.customer_email)
            .bind(&req_row.access_notes)
            .fetch_one(&mut *tx)
            .await?
        }
    };

    // 2. Create job inheriting the request's opaque status_token so the customer tracking link stays valid
    let job_number = allocate_job_number(&mut tx).await?;
    let first_name = req_row
        .customer_name
        .split_whitespace()
        .next()
        .unwrap_or("Customer");
    let default_title = if req_row.service_type.trim().is_empty() {
        format!("Service Visit — {first_name}")
    } else {
        format!("{} — {first_name}", req_row.service_type.trim())
    };
    let title = payload
        .title
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or(default_title);

    let scheduled_date = payload
        .scheduled_date
        .unwrap_or_else(|| Utc::now().date_naive());
    let office_notes = payload.office_notes.unwrap_or_else(|| {
        if req_row.preferred_window.is_empty() {
            req_row.description.clone()
        } else {
            format!(
                "From web request ({}). {}",
                req_row.preferred_window, req_row.description
            )
        }
    });
    let crew_notes = payload.crew_notes.unwrap_or_else(|| {
        if req_row.access_notes.is_empty() {
            req_row.description.clone()
        } else {
            req_row.access_notes.clone()
        }
    });

    let job_row = sqlx::query_as::<_, JobRow>(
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
    .bind(&req_row.service_type)
    .bind(property.id)
    .bind(payload.crew_id)
    .bind(scheduled_date)
    .bind(start_minute)
    .bind(duration_minutes)
    .bind(estimated_cents)
    .bind(office_notes.trim())
    .bind(crew_notes.trim())
    .bind(&req_row.status_token)
    .fetch_one(&mut *tx)
    .await?;

    // 3. Link request -> job and mark scheduled
    let updated_req = sqlx::query_as::<_, RequestRow>(
        "UPDATE customer_requests
         SET status = 'scheduled', linked_job_id = $1
         WHERE id = $2
         RETURNING id, customer_name, customer_phone, customer_email, street, city, zip,
                   service_type, preferred_window, description, access_notes,
                   status, linked_job_id, status_token, received_at",
    )
    .bind(job_row.id)
    .bind(req_row.id)
    .fetch_one(&mut *tx)
    .await?;

    audit::record(
        &mut tx,
        Some(session.user_id),
        "request.scheduled",
        "customer_request",
        Some(updated_req.id),
        json!({ "jobId": job_row.id, "jobNumber": &job_row.job_number, "propertyId": property.id }),
    )
    .await?;
    events::notify(&mut tx, "job.created", job_row.id).await?;
    events::notify(&mut tx, "request.scheduled", updated_req.id).await?;
    tx.commit().await?;

    Ok((
        StatusCode::CREATED,
        Json(ScheduleRequestResponse {
            request: CustomerRequestDto::try_from(updated_req)?,
            job: job_row.into_office_dto()?,
            property: property.into(),
        }),
    ))
}
