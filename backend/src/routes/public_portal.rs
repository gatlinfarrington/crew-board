use axum::{
    Json,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
};
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    AppState,
    auth::{audit, crypto::generate_status_token},
    db::tenant_tx::TenantTx,
    error::AppError,
    events,
    middleware::tenant::ResolvedTenant,
    routes::jobs::JobStatus,
};

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreatePublicRequestPayload {
    pub customer_name: String,
    pub customer_phone: String,
    #[serde(default)]
    pub customer_email: String,
    pub street: String,
    #[serde(default)]
    pub city: String,
    #[serde(default)]
    pub zip: String,
    #[serde(default)]
    pub service_type: String,
    #[serde(default)]
    pub preferred_window: String,
    pub description: String,
    #[serde(default)]
    pub access_notes: String,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PublicRequestReceiptDto {
    pub id: Uuid,
    pub status: String,
    pub status_token: String,
    pub received_at: DateTime<Utc>,
}

/// Minimal public live-status projection strictly stripped of PII, gate codes,
/// customer contact info, street addresses, and financial/pricing data.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PublicJobStatusDto {
    pub shop_name: String,
    pub shop_phone: String,
    pub job_number: String,
    pub service_label: String,
    pub status: JobStatus,
    pub scheduled_date: NaiveDate,
    pub start_hour: f64,
    pub duration_hours: f64,
    pub crew_first_name: Option<String>,
    pub crew_label: Option<String>,
    pub checklist_done: i64,
    pub checklist_total: i64,
    pub started_at: Option<DateTime<Utc>>,
    pub completed_at: Option<DateTime<Utc>>,
}

#[derive(sqlx::FromRow)]
struct PublicJobStatusRow {
    job_number: String,
    trade_tag: String,
    status: String,
    scheduled_date: NaiveDate,
    start_minute: i16,
    duration_minutes: i16,
    crew_name: Option<String>,
    crew_lead_name: Option<String>,
    checklist_done: i64,
    checklist_total: i64,
    started_at: Option<DateTime<Utc>>,
    completed_at: Option<DateTime<Utc>>,
}

fn extract_client_key(headers: &HeaderMap) -> String {
    if let Some(xff) = headers
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        && let Some(first) = xff.split(',').next().map(str::trim)
        && !first.is_empty()
    {
        return first.chars().take(64).collect();
    }
    if let Some(real_ip) = headers.get("x-real-ip").and_then(|v| v.to_str().ok()) {
        let trimmed = real_ip.trim();
        if !trimmed.is_empty() {
            return trimmed.chars().take(64).collect();
        }
    }
    "direct".to_string()
}

#[utoipa::path(
    post,
    path = "/api/v1/public/requests",
    tag = "Public",
    params(
        ("x-tenant-slug" = Option<String>, Header, description = "Optional tenant subdomain override for local development")
    ),
    request_body = CreatePublicRequestPayload,
    responses(
        (status = 201, description = "Public service request accepted into shop inbox", body = PublicRequestReceiptDto),
        (status = 400, description = "Validation error", body = crate::error::ProblemDetails),
        (status = 404, description = "Tenant not found", body = crate::error::ProblemDetails),
        (status = 429, description = "Rate limit exceeded", body = crate::error::ProblemDetails)
    )
)]
pub async fn submit_public_request(
    State(state): State<AppState>,
    tenant: ResolvedTenant,
    headers: HeaderMap,
    Json(payload): Json<CreatePublicRequestPayload>,
) -> Result<(StatusCode, Json<PublicRequestReceiptDto>), AppError> {
    let client_key = extract_client_key(&headers);
    state.rate_limiter.check_and_record(tenant.id, &client_key)?;

    let customer_name = payload.customer_name.trim().to_string();
    let customer_phone = payload.customer_phone.trim().to_string();
    let street = payload.street.trim().to_string();
    let description = payload.description.trim().to_string();

    if customer_name.is_empty()
        || customer_phone.is_empty()
        || street.is_empty()
        || description.is_empty()
    {
        return Err(AppError::BadRequest(
            "Name, phone number, street address, and service description are required.".into(),
        ));
    }

    let status_token = generate_status_token()?;
    let mut tx = TenantTx::begin(&state.pool, tenant.id).await?;

    let (id, received_at): (Uuid, DateTime<Utc>) = sqlx::query_as(
        "INSERT INTO customer_requests (
             tenant_id, customer_name, customer_phone, customer_email,
             street, city, zip, service_type, preferred_window,
             description, access_notes, status, status_token
         )
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, 'new', $12)
         RETURNING id, received_at",
    )
    .bind(tenant.id)
    .bind(&customer_name)
    .bind(&customer_phone)
    .bind(payload.customer_email.trim())
    .bind(&street)
    .bind(payload.city.trim())
    .bind(payload.zip.trim())
    .bind(payload.service_type.trim())
    .bind(payload.preferred_window.trim())
    .bind(&description)
    .bind(payload.access_notes.trim())
    .bind(&status_token)
    .fetch_one(&mut *tx)
    .await?;

    audit::record(
        &mut tx,
        None,
        "request.public_submitted",
        "customer_request",
        Some(id),
        json!({ "serviceType": payload.service_type.trim() }),
    )
    .await?;
    events::notify(&mut tx, "request.created", id).await?;
    tx.commit().await?;

    Ok((
        StatusCode::CREATED,
        Json(PublicRequestReceiptDto {
            id,
            status: "new".to_string(),
            status_token,
            received_at,
        }),
    ))
}

#[utoipa::path(
    get,
    path = "/api/v1/public/status/{token}",
    tag = "Public",
    params(
        ("token" = String, Path, description = "Opaque customer live-status token"),
        ("x-tenant-slug" = Option<String>, Header, description = "Optional tenant subdomain override for local development")
    ),
    responses(
        (status = 200, description = "PII-stripped live job status", body = PublicJobStatusDto),
        (status = 404, description = "Status token not found for this shop", body = crate::error::ProblemDetails)
    )
)]
pub async fn get_public_status(
    State(state): State<AppState>,
    tenant: ResolvedTenant,
    Path(token): Path<String>,
) -> Result<Json<PublicJobStatusDto>, AppError> {
    let trimmed = token.trim();
    if trimmed.is_empty() || trimmed.len() > 128 {
        return Err(AppError::NotFound("Status link not found.".into()));
    }

    let mut tx = TenantTx::begin(&state.pool, tenant.id).await?;
    let row = sqlx::query_as::<_, PublicJobStatusRow>(
        "SELECT j.job_number,
                j.trade_tag,
                j.status,
                j.scheduled_date,
                j.start_minute,
                j.duration_minutes,
                c.name AS crew_name,
                c.lead_name AS crew_lead_name,
                COUNT(ci.id) FILTER (WHERE ci.done) AS checklist_done,
                COUNT(ci.id) AS checklist_total,
                j.started_at,
                j.completed_at
         FROM jobs j
         LEFT JOIN crews c ON c.id = j.crew_id
         LEFT JOIN job_checklist_items ci ON ci.job_id = j.id
         WHERE j.status_token = $1
         GROUP BY j.id, c.name, c.lead_name",
    )
    .bind(trimmed)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;

    let row = row.ok_or_else(|| AppError::NotFound("Status link not found.".into()))?;
    let status = JobStatus::parse_db(&row.status)
        .ok_or_else(|| AppError::Internal("unknown job status in database".into()))?;

    let crew_first_name = row
        .crew_lead_name
        .as_deref()
        .and_then(|lead| lead.split_whitespace().next())
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned);

    let service_label = if row.trade_tag.trim().is_empty() {
        "Scheduled service visit".to_string()
    } else {
        row.trade_tag
    };

    Ok(Json(PublicJobStatusDto {
        shop_name: tenant.shop_name,
        shop_phone: tenant.shop_phone,
        job_number: row.job_number,
        service_label,
        status,
        scheduled_date: row.scheduled_date,
        start_hour: f64::from(row.start_minute) / 60.0,
        duration_hours: f64::from(row.duration_minutes) / 60.0,
        crew_first_name,
        crew_label: row.crew_name,
        checklist_done: row.checklist_done,
        checklist_total: row.checklist_total,
        started_at: row.started_at,
        completed_at: row.completed_at,
    }))
}
