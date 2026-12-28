use std::collections::HashMap;

use axum::{
    Json,
    body::Bytes,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode, header},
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
};

const VALID_PROPERTY_TYPES: &[&str] = &["Residential", "Commercial", "HOA / Multi-Unit"];

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PropertyDto {
    pub id: Uuid,
    pub street: String,
    pub city: String,
    pub state: String,
    pub zip: String,
    pub customer_name: String,
    pub customer_phone: String,
    pub customer_email: String,
    pub property_type: String,
    pub gate_code: String,
    pub access_notes: String,
    pub lat: Option<f64>,
    pub lng: Option<f64>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PropertyListResponse {
    pub items: Vec<PropertyDto>,
    pub total: i64,
    pub limit: i64,
    pub offset: i64,
}

#[derive(Debug, Deserialize, IntoParams)]
#[serde(rename_all = "camelCase")]
pub struct ListPropertiesQuery {
    pub q: Option<String>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreatePropertyRequest {
    pub street: String,
    pub city: String,
    #[serde(default)]
    pub state: String,
    #[serde(default)]
    pub zip: String,
    pub customer_name: String,
    #[serde(default)]
    pub customer_phone: String,
    #[serde(default)]
    pub customer_email: String,
    pub property_type: Option<String>,
    #[serde(default)]
    pub gate_code: String,
    #[serde(default)]
    pub access_notes: String,
    pub lat: Option<f64>,
    pub lng: Option<f64>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UpdatePropertyRequest {
    pub street: Option<String>,
    pub city: Option<String>,
    pub state: Option<String>,
    pub zip: Option<String>,
    pub customer_name: Option<String>,
    pub customer_phone: Option<String>,
    pub customer_email: Option<String>,
    pub property_type: Option<String>,
    pub gate_code: Option<String>,
    pub access_notes: Option<String>,
    pub lat: Option<f64>,
    pub lng: Option<f64>,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PropertyJobHistoryOfficeDto {
    pub id: Uuid,
    pub job_number: String,
    pub title: String,
    pub trade_tag: String,
    pub crew_id: Option<Uuid>,
    pub scheduled_date: NaiveDate,
    pub start_hour: f64,
    pub duration_hours: f64,
    pub status: String,
    pub estimated_cents: i64,
    pub billing_status: String,
    pub invoice_number: String,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PropertyJobHistoryCrewDto {
    pub id: Uuid,
    pub job_number: String,
    pub title: String,
    pub trade_tag: String,
    pub crew_id: Option<Uuid>,
    pub scheduled_date: NaiveDate,
    pub start_hour: f64,
    pub duration_hours: f64,
    pub status: String,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PropertyDetailOfficeDto {
    #[serde(flatten)]
    pub property: PropertyDto,
    pub jobs: Vec<PropertyJobHistoryOfficeDto>,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PropertyDetailCrewDto {
    #[serde(flatten)]
    pub property: PropertyDto,
    pub jobs: Vec<PropertyJobHistoryCrewDto>,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(untagged)]
pub enum PropertyDetailResponse {
    Office(PropertyDetailOfficeDto),
    Crew(PropertyDetailCrewDto),
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CsvImportRequest {
    /// Raw UTF-8 CSV document with a header row (requires `street` and `customer_name` columns).
    pub csv: String,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CsvImportRowError {
    pub row: usize,
    pub message: String,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CsvImportSummaryDto {
    pub created: usize,
    pub updated: usize,
    pub skipped: usize,
    pub errors: Vec<CsvImportRowError>,
}

#[derive(sqlx::FromRow)]
pub struct PropertyRow {
    pub id: Uuid,
    pub street: String,
    pub city: String,
    pub state: String,
    pub zip: String,
    pub customer_name: String,
    pub customer_phone: String,
    pub customer_email: String,
    pub property_type: String,
    pub gate_code: String,
    pub access_notes: String,
    pub lat: Option<f64>,
    pub lng: Option<f64>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<PropertyRow> for PropertyDto {
    fn from(r: PropertyRow) -> Self {
        Self {
            id: r.id,
            street: r.street,
            city: r.city,
            state: r.state,
            zip: r.zip,
            customer_name: r.customer_name,
            customer_phone: r.customer_phone,
            customer_email: r.customer_email,
            property_type: r.property_type,
            gate_code: r.gate_code,
            access_notes: r.access_notes,
            lat: r.lat,
            lng: r.lng,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}

#[derive(sqlx::FromRow)]
struct PropertyJobRow {
    id: Uuid,
    job_number: String,
    title: String,
    trade_tag: String,
    crew_id: Option<Uuid>,
    scheduled_date: NaiveDate,
    start_minute: i16,
    duration_minutes: i16,
    status: String,
    amount_cents: i64,
    billing_status: String,
    invoice_number: String,
}

pub fn normalize_address(street: &str, city: &str, zip: &str) -> String {
    let collapse = |s: &str| {
        s.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_ascii_lowercase()
    };
    let zip5: String = zip.trim().chars().take(5).collect();
    format!("{}|{}|{}", collapse(street), collapse(city), zip5)
}

fn validate_property_type(raw: &str) -> Result<String, AppError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok("Residential".to_string());
    }
    for &valid in VALID_PROPERTY_TYPES {
        if valid.eq_ignore_ascii_case(trimmed) {
            return Ok(valid.to_string());
        }
    }
    Err(AppError::BadRequest(
        "propertyType must be 'Residential', 'Commercial', or 'HOA / Multi-Unit'.".into(),
    ))
}

fn validate_coords(lat: Option<f64>, lng: Option<f64>) -> Result<(), AppError> {
    if let Some(v) = lat
        && (!v.is_finite() || !(-90.0..=90.0).contains(&v))
    {
        return Err(AppError::BadRequest(
            "lat must be between -90 and 90.".into(),
        ));
    }
    if let Some(v) = lng
        && (!v.is_finite() || !(-180.0..=180.0).contains(&v))
    {
        return Err(AppError::BadRequest(
            "lng must be between -180 and 180.".into(),
        ));
    }
    Ok(())
}

#[utoipa::path(
    get,
    path = "/api/v1/properties",
    tag = "Properties",
    params(ListPropertiesQuery),
    responses(
        (status = 200, description = "Paginated customer properties", body = PropertyListResponse),
        (status = 401, description = "Not authenticated", body = crate::error::ProblemDetails)
    )
)]
pub async fn list_properties(
    State(state): State<AppState>,
    session: AuthSession,
    Query(query): Query<ListPropertiesQuery>,
) -> Result<Json<PropertyListResponse>, AppError> {
    let limit = query.limit.unwrap_or(50).clamp(1, 200);
    let offset = query.offset.unwrap_or(0).max(0);
    let pattern = query
        .q
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("%{s}%"));

    let mut tx = TenantTx::begin(&state.pool, session.tenant.id).await?;
    let total: i64 = sqlx::query_scalar(
        "SELECT COUNT(*)
         FROM properties
         WHERE ($1::text IS NULL
                OR street ILIKE $1
                OR city ILIKE $1
                OR zip ILIKE $1
                OR customer_name ILIKE $1
                OR customer_phone ILIKE $1
                OR customer_email ILIKE $1
                OR gate_code ILIKE $1
                OR access_notes ILIKE $1)",
    )
    .bind(&pattern)
    .fetch_one(&mut *tx)
    .await?;

    let rows = sqlx::query_as::<_, PropertyRow>(
        "SELECT id, street, city, state, zip, customer_name, customer_phone, customer_email,
                property_type, gate_code, access_notes, lat, lng, created_at, updated_at
         FROM properties
         WHERE ($1::text IS NULL
                OR street ILIKE $1
                OR city ILIKE $1
                OR zip ILIKE $1
                OR customer_name ILIKE $1
                OR customer_phone ILIKE $1
                OR customer_email ILIKE $1
                OR gate_code ILIKE $1
                OR access_notes ILIKE $1)
         ORDER BY updated_at DESC, street ASC
         LIMIT $2 OFFSET $3",
    )
    .bind(&pattern)
    .bind(limit)
    .bind(offset)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(Json(PropertyListResponse {
        items: rows.into_iter().map(Into::into).collect(),
        total,
        limit,
        offset,
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/properties",
    tag = "Properties",
    request_body = CreatePropertyRequest,
    responses(
        (status = 201, description = "Property created", body = PropertyDto),
        (status = 400, description = "Validation error", body = crate::error::ProblemDetails),
        (status = 403, description = "Office role required", body = crate::error::ProblemDetails),
        (status = 409, description = "Property address already exists", body = crate::error::ProblemDetails)
    )
)]
pub async fn create_property(
    State(state): State<AppState>,
    RequireOffice(session): RequireOffice,
    Json(payload): Json<CreatePropertyRequest>,
) -> Result<(StatusCode, Json<PropertyDto>), AppError> {
    let street = payload.street.trim().to_string();
    let city = payload.city.trim().to_string();
    let customer_name = payload.customer_name.trim().to_string();
    if street.is_empty() || customer_name.is_empty() {
        return Err(AppError::BadRequest(
            "Street address and customer name are required.".into(),
        ));
    }
    let property_type = validate_property_type(
        payload.property_type.as_deref().unwrap_or("Residential"),
    )?;
    validate_coords(payload.lat, payload.lng)?;

    let normalized = normalize_address(&street, &city, &payload.zip);

    let mut tx = TenantTx::begin(&state.pool, session.tenant.id).await?;
    let inserted = sqlx::query_as::<_, PropertyRow>(
        "INSERT INTO properties (
             tenant_id, street, city, state, zip, normalized_address,
             customer_name, customer_phone, customer_email, property_type,
             gate_code, access_notes, lat, lng
         )
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)
         RETURNING id, street, city, state, zip, customer_name, customer_phone, customer_email,
                   property_type, gate_code, access_notes, lat, lng, created_at, updated_at",
    )
    .bind(session.tenant.id)
    .bind(&street)
    .bind(&city)
    .bind(payload.state.trim())
    .bind(payload.zip.trim())
    .bind(&normalized)
    .bind(&customer_name)
    .bind(payload.customer_phone.trim())
    .bind(payload.customer_email.trim())
    .bind(&property_type)
    .bind(payload.gate_code.trim())
    .bind(payload.access_notes.trim())
    .bind(payload.lat)
    .bind(payload.lng)
    .fetch_one(&mut *tx)
    .await
    .map_err(|err| {
        if let sqlx::Error::Database(ref db_err) = err
            && db_err.code().as_deref() == Some("23505")
        {
            return AppError::Conflict(
                "A property with that address already exists in this workspace.".into(),
            );
        }
        AppError::Database(err)
    })?;

    audit::record(
        &mut tx,
        Some(session.user_id),
        "property.created",
        "property",
        Some(inserted.id),
        json!({ "street": &inserted.street, "customerName": &inserted.customer_name }),
    )
    .await?;
    tx.commit().await?;

    Ok((StatusCode::CREATED, Json(inserted.into())))
}

#[utoipa::path(
    get,
    path = "/api/v1/properties/{id}",
    tag = "Properties",
    params(
        ("id" = Uuid, Path, description = "Property UUID")
    ),
    responses(
        (status = 200, description = "Property detail and role-filtered job history", body = PropertyDetailResponse),
        (status = 401, description = "Not authenticated", body = crate::error::ProblemDetails),
        (status = 404, description = "Property not found", body = crate::error::ProblemDetails)
    )
)]
pub async fn get_property(
    State(state): State<AppState>,
    session: AuthSession,
    Path(id): Path<Uuid>,
) -> Result<Json<PropertyDetailResponse>, AppError> {
    let mut tx = TenantTx::begin(&state.pool, session.tenant.id).await?;
    let prop = sqlx::query_as::<_, PropertyRow>(
        "SELECT id, street, city, state, zip, customer_name, customer_phone, customer_email,
                property_type, gate_code, access_notes, lat, lng, created_at, updated_at
         FROM properties
         WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::NotFound("Property not found.".into()))?;

    let crew_filter = if session.role.is_office_staff() {
        None
    } else {
        session.crew_id
    };

    let jobs = sqlx::query_as::<_, PropertyJobRow>(
        "SELECT id, job_number, title, trade_tag, crew_id, scheduled_date,
                start_minute, duration_minutes, status, amount_cents, billing_status, invoice_number
         FROM jobs
         WHERE property_id = $1
           AND ($2::uuid IS NULL OR crew_id = $2)
         ORDER BY scheduled_date DESC, start_minute DESC",
    )
    .bind(id)
    .bind(crew_filter)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let property: PropertyDto = prop.into();
    if session.role.is_office_staff() {
        let office_jobs = jobs
            .into_iter()
            .map(|j| PropertyJobHistoryOfficeDto {
                id: j.id,
                job_number: j.job_number,
                title: j.title,
                trade_tag: j.trade_tag,
                crew_id: j.crew_id,
                scheduled_date: j.scheduled_date,
                start_hour: f64::from(j.start_minute) / 60.0,
                duration_hours: f64::from(j.duration_minutes) / 60.0,
                status: j.status,
                estimated_cents: j.amount_cents,
                billing_status: j.billing_status,
                invoice_number: j.invoice_number,
            })
            .collect();
        Ok(Json(PropertyDetailResponse::Office(
            PropertyDetailOfficeDto {
                property,
                jobs: office_jobs,
            },
        )))
    } else {
        let crew_jobs = jobs
            .into_iter()
            .map(|j| PropertyJobHistoryCrewDto {
                id: j.id,
                job_number: j.job_number,
                title: j.title,
                trade_tag: j.trade_tag,
                crew_id: j.crew_id,
                scheduled_date: j.scheduled_date,
                start_hour: f64::from(j.start_minute) / 60.0,
                duration_hours: f64::from(j.duration_minutes) / 60.0,
                status: j.status,
            })
            .collect();
        Ok(Json(PropertyDetailResponse::Crew(PropertyDetailCrewDto {
            property,
            jobs: crew_jobs,
        })))
    }
}

#[utoipa::path(
    patch,
    path = "/api/v1/properties/{id}",
    tag = "Properties",
    params(
        ("id" = Uuid, Path, description = "Property UUID")
    ),
    request_body = UpdatePropertyRequest,
    responses(
        (status = 200, description = "Property updated", body = PropertyDto),
        (status = 400, description = "Validation error", body = crate::error::ProblemDetails),
        (status = 403, description = "Office role required", body = crate::error::ProblemDetails),
        (status = 404, description = "Property not found", body = crate::error::ProblemDetails),
        (status = 409, description = "Address already exists", body = crate::error::ProblemDetails)
    )
)]
pub async fn update_property(
    State(state): State<AppState>,
    RequireOffice(session): RequireOffice,
    Path(id): Path<Uuid>,
    Json(payload): Json<UpdatePropertyRequest>,
) -> Result<Json<PropertyDto>, AppError> {
    let mut tx = TenantTx::begin(&state.pool, session.tenant.id).await?;
    let existing = sqlx::query_as::<_, PropertyRow>(
        "SELECT id, street, city, state, zip, customer_name, customer_phone, customer_email,
                property_type, gate_code, access_notes, lat, lng, created_at, updated_at
         FROM properties
         WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::NotFound("Property not found.".into()))?;

    let street = match payload.street {
        Some(v) => {
            let trimmed = v.trim().to_string();
            if trimmed.is_empty() {
                return Err(AppError::BadRequest("Street address cannot be empty.".into()));
            }
            trimmed
        }
        None => existing.street,
    };
    let city = payload
        .city
        .map_or(existing.city, |v| v.trim().to_string());
    let state_val = payload
        .state
        .map_or(existing.state, |v| v.trim().to_string());
    let zip = payload.zip.map_or(existing.zip, |v| v.trim().to_string());
    let customer_name = match payload.customer_name {
        Some(v) => {
            let trimmed = v.trim().to_string();
            if trimmed.is_empty() {
                return Err(AppError::BadRequest("Customer name cannot be empty.".into()));
            }
            trimmed
        }
        None => existing.customer_name,
    };
    let customer_phone = payload
        .customer_phone
        .map_or(existing.customer_phone, |v| v.trim().to_string());
    let customer_email = payload
        .customer_email
        .map_or(existing.customer_email, |v| v.trim().to_string());
    let property_type = match payload.property_type.as_deref() {
        Some(raw) => validate_property_type(raw)?,
        None => existing.property_type,
    };
    let gate_code = payload
        .gate_code
        .map_or(existing.gate_code, |v| v.trim().to_string());
    let access_notes = payload
        .access_notes
        .map_or(existing.access_notes, |v| v.trim().to_string());
    let lat = payload.lat.or(existing.lat);
    let lng = payload.lng.or(existing.lng);
    validate_coords(lat, lng)?;

    let normalized = normalize_address(&street, &city, &zip);

    let updated = sqlx::query_as::<_, PropertyRow>(
        "UPDATE properties
         SET street = $1,
             city = $2,
             state = $3,
             zip = $4,
             normalized_address = $5,
             customer_name = $6,
             customer_phone = $7,
             customer_email = $8,
             property_type = $9,
             gate_code = $10,
             access_notes = $11,
             lat = $12,
             lng = $13
         WHERE id = $14
         RETURNING id, street, city, state, zip, customer_name, customer_phone, customer_email,
                   property_type, gate_code, access_notes, lat, lng, created_at, updated_at",
    )
    .bind(&street)
    .bind(&city)
    .bind(&state_val)
    .bind(&zip)
    .bind(&normalized)
    .bind(&customer_name)
    .bind(&customer_phone)
    .bind(&customer_email)
    .bind(&property_type)
    .bind(&gate_code)
    .bind(&access_notes)
    .bind(lat)
    .bind(lng)
    .bind(id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|err| {
        if let sqlx::Error::Database(ref db_err) = err
            && db_err.code().as_deref() == Some("23505")
        {
            return AppError::Conflict(
                "Another property already uses that normalized address.".into(),
            );
        }
        AppError::Database(err)
    })?;

    audit::record(
        &mut tx,
        Some(session.user_id),
        "property.updated",
        "property",
        Some(updated.id),
        json!({ "street": &updated.street }),
    )
    .await?;
    tx.commit().await?;

    Ok(Json(updated.into()))
}

struct ParsedCsvProperty {
    street: String,
    city: String,
    state: String,
    zip: String,
    normalized_address: String,
    customer_name: String,
    customer_phone: String,
    customer_email: String,
    property_type: String,
    gate_code: String,
    access_notes: String,
    lat: Option<f64>,
    lng: Option<f64>,
}

fn find_col(headers: &HashMap<String, usize>, aliases: &[&str]) -> Option<usize> {
    for &alias in aliases {
        if let Some(&idx) = headers.get(alias) {
            return Some(idx);
        }
    }
    None
}

fn cell(record: &csv::StringRecord, idx: Option<usize>) -> String {
    idx.and_then(|i| record.get(i))
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

fn parse_optional_f64(raw: &str, field: &str) -> Result<Option<f64>, String> {
    if raw.is_empty() {
        return Ok(None);
    }
    let val = raw
        .parse::<f64>()
        .map_err(|_| format!("invalid numeric value for {field}: '{raw}'"))?;
    if !val.is_finite() {
        return Err(format!("{field} must be finite"));
    }
    Ok(Some(val))
}

#[utoipa::path(
    post,
    path = "/api/v1/import/customers",
    tag = "Properties",
    request_body = CsvImportRequest,
    responses(
        (status = 200, description = "CSV import summary", body = CsvImportSummaryDto),
        (status = 400, description = "Invalid CSV or missing required columns", body = crate::error::ProblemDetails),
        (status = 403, description = "Office role required", body = crate::error::ProblemDetails)
    )
)]
pub async fn import_customers_csv(
    State(state): State<AppState>,
    RequireOffice(session): RequireOffice,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<CsvImportSummaryDto>, AppError> {
    const MAX_CSV_BYTES: usize = 2 * 1024 * 1024;
    if body.len() > MAX_CSV_BYTES {
        return Err(AppError::BadRequest(
            "CSV payload exceeds 2 MB limit.".into(),
        ));
    }

    let content_type = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_ascii_lowercase();

    let csv_text = if content_type.starts_with("text/csv") || content_type.starts_with("text/plain")
    {
        std::str::from_utf8(&body)
            .map_err(|_| AppError::BadRequest("CSV payload must be valid UTF-8.".into()))?
            .to_string()
    } else {
        let req: CsvImportRequest = serde_json::from_slice(&body)
            .map_err(|e| AppError::BadRequest(format!("Invalid JSON payload: {e}")))?;
        req.csv
    };

    if csv_text.trim().is_empty() {
        return Err(AppError::BadRequest("CSV content is empty.".into()));
    }

    let mut reader = csv::ReaderBuilder::new()
        .flexible(true)
        .trim(csv::Trim::All)
        .from_reader(csv_text.as_bytes());

    let raw_headers = reader
        .headers()
        .map_err(|e| AppError::BadRequest(format!("Unable to parse CSV header row: {e}")))?;

    let mut header_map = HashMap::new();
    for (idx, h) in raw_headers.iter().enumerate() {
        let norm = h
            .trim()
            .trim_start_matches('\u{feff}')
            .to_ascii_lowercase()
            .replace([' ', '-'], "_");
        header_map.insert(norm, idx);
    }

    let col_street = find_col(&header_map, &["street", "address", "street_address"]);
    let col_customer = find_col(
        &header_map,
        &["customer_name", "customer", "name", "full_name"],
    );
    if col_street.is_none() || col_customer.is_none() {
        return Err(AppError::BadRequest(
            "CSV must include `street` (or `address`) and `customer_name` (or `name`) columns."
                .into(),
        ));
    }

    let col_city = find_col(&header_map, &["city"]);
    let col_state = find_col(&header_map, &["state"]);
    let col_zip = find_col(&header_map, &["zip", "postal_code", "zip_code"]);
    let col_phone = find_col(&header_map, &["customer_phone", "phone", "phone_number"]);
    let col_email = find_col(&header_map, &["customer_email", "email"]);
    let col_type = find_col(&header_map, &["property_type", "type"]);
    let col_gate = find_col(&header_map, &["gate_code", "gate"]);
    let col_notes = find_col(&header_map, &["access_notes", "notes"]);
    let col_lat = find_col(&header_map, &["lat", "latitude"]);
    let col_lng = find_col(&header_map, &["lng", "lon", "longitude"]);

    let mut parsed_rows: Vec<ParsedCsvProperty> = Vec::new();
    let mut errors: Vec<CsvImportRowError> = Vec::new();
    let mut skipped: usize = 0;

    for (idx, result) in reader.records().enumerate() {
        let row_num = idx + 2; // 1-indexed including header row
        let record = match result {
            Ok(r) => r,
            Err(err) => {
                errors.push(CsvImportRowError {
                    row: row_num,
                    message: format!("CSV parse error: {err}"),
                });
                skipped += 1;
                continue;
            }
        };

        if record.iter().all(|c| c.trim().is_empty()) {
            skipped += 1;
            continue;
        }

        let street = cell(&record, col_street);
        let customer_name = cell(&record, col_customer);
        if street.is_empty() {
            errors.push(CsvImportRowError {
                row: row_num,
                message: "Missing required street address.".into(),
            });
            skipped += 1;
            continue;
        }
        if customer_name.is_empty() {
            errors.push(CsvImportRowError {
                row: row_num,
                message: "Missing required customer_name.".into(),
            });
            skipped += 1;
            continue;
        }

        let raw_type = cell(&record, col_type);
        let property_type = match validate_property_type(&raw_type) {
            Ok(t) => t,
            Err(AppError::BadRequest(msg)) => {
                errors.push(CsvImportRowError {
                    row: row_num,
                    message: msg,
                });
                skipped += 1;
                continue;
            }
            Err(other) => return Err(other),
        };

        let lat = match parse_optional_f64(&cell(&record, col_lat), "lat") {
            Ok(v) => v,
            Err(msg) => {
                errors.push(CsvImportRowError {
                    row: row_num,
                    message: msg,
                });
                skipped += 1;
                continue;
            }
        };
        let lng = match parse_optional_f64(&cell(&record, col_lng), "lng") {
            Ok(v) => v,
            Err(msg) => {
                errors.push(CsvImportRowError {
                    row: row_num,
                    message: msg,
                });
                skipped += 1;
                continue;
            }
        };
        if let Err(AppError::BadRequest(msg)) = validate_coords(lat, lng) {
            errors.push(CsvImportRowError {
                row: row_num,
                message: msg,
            });
            skipped += 1;
            continue;
        }

        let city = cell(&record, col_city);
        let zip = cell(&record, col_zip);
        let normalized_address = normalize_address(&street, &city, &zip);

        parsed_rows.push(ParsedCsvProperty {
            street,
            city,
            state: cell(&record, col_state),
            zip,
            normalized_address,
            customer_name,
            customer_phone: cell(&record, col_phone),
            customer_email: cell(&record, col_email),
            property_type,
            gate_code: cell(&record, col_gate),
            access_notes: cell(&record, col_notes),
            lat,
            lng,
        });
    }

    let mut tx = TenantTx::begin(&state.pool, session.tenant.id).await?;
    let mut created = 0usize;
    let mut updated = 0usize;

    for item in parsed_rows {
        let existing = sqlx::query_as::<_, PropertyRow>(
            "SELECT id, street, city, state, zip, customer_name, customer_phone, customer_email,
                    property_type, gate_code, access_notes, lat, lng, created_at, updated_at
             FROM properties
             WHERE normalized_address = $1",
        )
        .bind(&item.normalized_address)
        .fetch_optional(&mut *tx)
        .await?;

        match existing {
            None => {
                sqlx::query(
                    "INSERT INTO properties (
                         tenant_id, street, city, state, zip, normalized_address,
                         customer_name, customer_phone, customer_email, property_type,
                         gate_code, access_notes, lat, lng
                     )
                     VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)",
                )
                .bind(session.tenant.id)
                .bind(&item.street)
                .bind(&item.city)
                .bind(&item.state)
                .bind(&item.zip)
                .bind(&item.normalized_address)
                .bind(&item.customer_name)
                .bind(&item.customer_phone)
                .bind(&item.customer_email)
                .bind(&item.property_type)
                .bind(&item.gate_code)
                .bind(&item.access_notes)
                .bind(item.lat)
                .bind(item.lng)
                .execute(&mut *tx)
                .await?;
                created += 1;
            }
            Some(prev) => {
                let next_state = if item.state.is_empty() {
                    prev.state.clone()
                } else {
                    item.state
                };
                let next_phone = if item.customer_phone.is_empty() {
                    prev.customer_phone.clone()
                } else {
                    item.customer_phone
                };
                let next_email = if item.customer_email.is_empty() {
                    prev.customer_email.clone()
                } else {
                    item.customer_email
                };
                let next_gate = if item.gate_code.is_empty() {
                    prev.gate_code.clone()
                } else {
                    item.gate_code
                };
                let next_notes = if item.access_notes.is_empty() {
                    prev.access_notes.clone()
                } else {
                    item.access_notes
                };
                let next_lat = item.lat.or(prev.lat);
                let next_lng = item.lng.or(prev.lng);

                let changed = prev.street != item.street
                    || prev.city != item.city
                    || prev.state != next_state
                    || prev.zip != item.zip
                    || prev.customer_name != item.customer_name
                    || prev.customer_phone != next_phone
                    || prev.customer_email != next_email
                    || prev.property_type != item.property_type
                    || prev.gate_code != next_gate
                    || prev.access_notes != next_notes
                    || prev.lat != next_lat
                    || prev.lng != next_lng;

                if changed {
                    sqlx::query(
                        "UPDATE properties
                         SET street = $1,
                             city = $2,
                             state = $3,
                             zip = $4,
                             customer_name = $5,
                             customer_phone = $6,
                             customer_email = $7,
                             property_type = $8,
                             gate_code = $9,
                             access_notes = $10,
                             lat = $11,
                             lng = $12
                         WHERE id = $13",
                    )
                    .bind(&item.street)
                    .bind(&item.city)
                    .bind(&next_state)
                    .bind(&item.zip)
                    .bind(&item.customer_name)
                    .bind(&next_phone)
                    .bind(&next_email)
                    .bind(&item.property_type)
                    .bind(&next_gate)
                    .bind(&next_notes)
                    .bind(next_lat)
                    .bind(next_lng)
                    .bind(prev.id)
                    .execute(&mut *tx)
                    .await?;
                    updated += 1;
                } else {
                    skipped += 1;
                }
            }
        }
    }

    audit::record(
        &mut tx,
        Some(session.user_id),
        "property.csv_imported",
        "property",
        None,
        json!({
            "created": created,
            "updated": updated,
            "skipped": skipped,
            "errorCount": errors.len(),
        }),
    )
    .await?;
    tx.commit().await?;

    Ok(Json(CsvImportSummaryDto {
        created,
        updated,
        skipped,
        errors,
    }))
}
