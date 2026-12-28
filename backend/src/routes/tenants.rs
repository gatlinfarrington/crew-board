use axum::{Json, extract::State};
use serde::{Deserialize, Serialize};
use serde_json::json;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    AppState,
    auth::{audit, session::RequireOwner},
    db::tenant_tx::TenantTx,
    error::AppError,
    middleware::tenant::{
        PrintSheetFieldsDto, ResolvedTenant, TenantFeaturesDto, TenantModulesDto,
    },
};

const VALID_TRADE_PRESETS: &[&str] = &[
    "general_contracting",
    "restoration_carpet",
    "hvac_plumbing",
];
const VALID_TERMINOLOGY: &[&str] = &["Crew", "Tech", "Truck"];
const VALID_ACCENTS: &[&str] = &["burgundy", "cobalt", "forest", "slate", "terracotta"];

/// Safe public tenant branding and feature configuration exposed to unauthenticated routes
/// (`/request`, `/status/:token`, login screen) based on `Host` or `X-Tenant-Slug`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PublicTenantConfigDto {
    pub tenant_id: Uuid,
    pub shop_name: String,
    pub subdomain: String,
    pub city_region: String,
    pub shop_phone: String,
    pub timezone: String,
    pub brand_accent: String,
    pub terminology: String,
    pub work_start_hour: i16,
    pub work_end_hour: i16,
    pub hq_lat: Option<f64>,
    pub hq_lng: Option<f64>,
    pub modules: TenantModulesDto,
    pub features: TenantFeaturesDto,
}

impl From<ResolvedTenant> for PublicTenantConfigDto {
    fn from(t: ResolvedTenant) -> Self {
        Self {
            tenant_id: t.id,
            shop_name: t.shop_name,
            subdomain: t.subdomain,
            city_region: t.city_region,
            shop_phone: t.shop_phone,
            timezone: t.timezone,
            brand_accent: t.brand_accent,
            terminology: t.terminology,
            work_start_hour: t.work_start_hour,
            work_end_hour: t.work_end_hour,
            hq_lat: t.hq_lat,
            hq_lng: t.hq_lng,
            modules: t.modules,
            features: t.features,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TenantSettingsDto {
    pub tenant_id: Uuid,
    pub shop_name: String,
    pub subdomain: String,
    pub custom_domain: Option<String>,
    pub city_region: String,
    pub shop_phone: String,
    pub timezone: String,
    pub plan: String,
    pub seat_limit: i16,
    pub brand_accent: String,
    pub trade_preset: String,
    pub terminology: String,
    pub work_start_hour: i16,
    pub work_end_hour: i16,
    pub hq_lat: Option<f64>,
    pub hq_lng: Option<f64>,
    pub modules: TenantModulesDto,
    pub features: TenantFeaturesDto,
    pub print_fields: PrintSheetFieldsDto,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateTenantSettingsRequest {
    pub shop_name: Option<String>,
    pub shop_phone: Option<String>,
    pub city_region: Option<String>,
    pub timezone: Option<String>,
    pub custom_domain: Option<String>,
    pub trade_preset: Option<String>,
    pub terminology: Option<String>,
    pub brand_accent: Option<String>,
    pub work_start_hour: Option<i16>,
    pub work_end_hour: Option<i16>,
    pub hq_lat: Option<f64>,
    pub hq_lng: Option<f64>,
    pub modules: Option<TenantModulesDto>,
    pub features: Option<TenantFeaturesDto>,
    pub print_fields: Option<PrintSheetFieldsDto>,
}

#[derive(sqlx::FromRow)]
struct UpdatedTenantRow {
    id: Uuid,
    shop_name: String,
    subdomain: String,
    custom_domain: Option<String>,
    city_region: String,
    shop_phone: String,
    timezone: String,
    plan: String,
    seat_limit: i16,
    brand_accent: String,
    trade_preset: String,
    terminology: String,
    work_start_hour: i16,
    work_end_hour: i16,
    hq_lat: Option<f64>,
    hq_lng: Option<f64>,
    modules: sqlx::types::Json<TenantModulesDto>,
    features: sqlx::types::Json<TenantFeaturesDto>,
    print_fields: sqlx::types::Json<PrintSheetFieldsDto>,
}

impl From<UpdatedTenantRow> for TenantSettingsDto {
    fn from(r: UpdatedTenantRow) -> Self {
        Self {
            tenant_id: r.id,
            shop_name: r.shop_name,
            subdomain: r.subdomain,
            custom_domain: r.custom_domain,
            city_region: r.city_region,
            shop_phone: r.shop_phone,
            timezone: r.timezone,
            plan: r.plan,
            seat_limit: r.seat_limit,
            brand_accent: r.brand_accent,
            trade_preset: r.trade_preset,
            terminology: r.terminology,
            work_start_hour: r.work_start_hour,
            work_end_hour: r.work_end_hour,
            hq_lat: r.hq_lat,
            hq_lng: r.hq_lng,
            modules: r.modules.0,
            features: r.features.0,
            print_fields: r.print_fields.0,
        }
    }
}

#[utoipa::path(
    get,
    path = "/api/v1/public/tenant-config",
    tag = "Public",
    params(
        ("x-tenant-slug" = Option<String>, Header, description = "Optional tenant subdomain override for local development")
    ),
    responses(
        (status = 200, description = "Resolved public tenant configuration", body = PublicTenantConfigDto),
        (status = 404, description = "Tenant not found for host", body = crate::error::ProblemDetails)
    )
)]
pub async fn get_public_tenant_config(tenant: ResolvedTenant) -> Json<PublicTenantConfigDto> {
    Json(tenant.into())
}

#[utoipa::path(
    patch,
    path = "/api/v1/tenant/settings",
    tag = "Tenant",
    request_body = UpdateTenantSettingsRequest,
    responses(
        (status = 200, description = "Tenant settings updated", body = TenantSettingsDto),
        (status = 400, description = "Validation error", body = crate::error::ProblemDetails),
        (status = 403, description = "Shop owner role required", body = crate::error::ProblemDetails),
        (status = 409, description = "Custom domain already in use", body = crate::error::ProblemDetails)
    )
)]
pub async fn update_tenant_settings(
    State(state): State<AppState>,
    RequireOwner(session): RequireOwner,
    Json(payload): Json<UpdateTenantSettingsRequest>,
) -> Result<Json<TenantSettingsDto>, AppError> {
    let cur = session.tenant;

    let shop_name = match payload.shop_name {
        Some(v) => {
            let trimmed = v.trim().to_string();
            if trimmed.is_empty() {
                return Err(AppError::BadRequest("Shop name cannot be empty.".into()));
            }
            trimmed
        }
        None => cur.shop_name,
    };
    let shop_phone = payload
        .shop_phone
        .map_or(cur.shop_phone, |v| v.trim().to_string());
    let city_region = payload
        .city_region
        .map_or(cur.city_region, |v| v.trim().to_string());
    let timezone = match payload.timezone {
        Some(v) => {
            let trimmed = v.trim().to_string();
            if trimmed.is_empty() {
                return Err(AppError::BadRequest("Timezone cannot be empty.".into()));
            }
            trimmed
        }
        None => cur.timezone,
    };
    let custom_domain = match payload.custom_domain {
        Some(v) => {
            let trimmed = v.trim().to_ascii_lowercase();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed)
            }
        }
        None => cur.custom_domain,
    };
    let trade_preset = match payload.trade_preset {
        Some(v) => {
            let trimmed = v.trim();
            if !VALID_TRADE_PRESETS.contains(&trimmed) {
                return Err(AppError::BadRequest(
                    "tradePreset must be general_contracting, restoration_carpet, or hvac_plumbing."
                        .into(),
                ));
            }
            trimmed.to_string()
        }
        None => cur.trade_preset,
    };
    let terminology = match payload.terminology {
        Some(v) => {
            let trimmed = v.trim();
            if !VALID_TERMINOLOGY.contains(&trimmed) {
                return Err(AppError::BadRequest(
                    "terminology must be Crew, Tech, or Truck.".into(),
                ));
            }
            trimmed.to_string()
        }
        None => cur.terminology,
    };
    let brand_accent = match payload.brand_accent {
        Some(v) => {
            let trimmed = v.trim();
            if !VALID_ACCENTS.contains(&trimmed) {
                return Err(AppError::BadRequest(
                    "brandAccent must be burgundy, cobalt, forest, slate, or terracotta.".into(),
                ));
            }
            trimmed.to_string()
        }
        None => cur.brand_accent,
    };

    let work_start_hour = payload.work_start_hour.unwrap_or(cur.work_start_hour);
    let work_end_hour = payload.work_end_hour.unwrap_or(cur.work_end_hour);
    if !(0..=22).contains(&work_start_hour)
        || !(1..=24).contains(&work_end_hour)
        || work_end_hour <= work_start_hour
    {
        return Err(AppError::BadRequest(
            "workStartHour (0..22) must be less than workEndHour (1..24).".into(),
        ));
    }

    let hq_lat = payload.hq_lat.or(cur.hq_lat);
    let hq_lng = payload.hq_lng.or(cur.hq_lng);
    if let Some(v) = hq_lat
        && (!v.is_finite() || !(-90.0..=90.0).contains(&v))
    {
        return Err(AppError::BadRequest(
            "hqLat must be between -90 and 90.".into(),
        ));
    }
    if let Some(v) = hq_lng
        && (!v.is_finite() || !(-180.0..=180.0).contains(&v))
    {
        return Err(AppError::BadRequest(
            "hqLng must be between -180 and 180.".into(),
        ));
    }

    let modules = payload.modules.unwrap_or(cur.modules);
    let features = payload.features.unwrap_or(cur.features);
    let print_fields = payload.print_fields.unwrap_or(cur.print_fields);

    let mut tx = TenantTx::begin(&state.pool, cur.id).await?;
    let updated = sqlx::query_as::<_, UpdatedTenantRow>(
        "UPDATE tenants
         SET shop_name = $1,
             shop_phone = $2,
             city_region = $3,
             timezone = $4,
             custom_domain = $5,
             trade_preset = $6,
             terminology = $7,
             brand_accent = $8,
             work_start_hour = $9,
             work_end_hour = $10,
             hq_lat = $11,
             hq_lng = $12,
             modules = $13,
             features = $14,
             print_fields = $15
         WHERE id = $16
         RETURNING id, shop_name, subdomain::text AS subdomain,
                   custom_domain::text AS custom_domain,
                   city_region, shop_phone, timezone, plan, seat_limit,
                   brand_accent, trade_preset, terminology,
                   work_start_hour, work_end_hour, hq_lat, hq_lng,
                   modules, features, print_fields",
    )
    .bind(&shop_name)
    .bind(&shop_phone)
    .bind(&city_region)
    .bind(&timezone)
    .bind(&custom_domain)
    .bind(&trade_preset)
    .bind(&terminology)
    .bind(&brand_accent)
    .bind(work_start_hour)
    .bind(work_end_hour)
    .bind(hq_lat)
    .bind(hq_lng)
    .bind(sqlx::types::Json(&modules))
    .bind(sqlx::types::Json(&features))
    .bind(sqlx::types::Json(&print_fields))
    .bind(cur.id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|err| {
        if let sqlx::Error::Database(ref db_err) = err
            && db_err.code().as_deref() == Some("23505")
        {
            return AppError::Conflict("That custom domain is already in use.".into());
        }
        AppError::Database(err)
    })?;

    audit::record(
        &mut tx,
        Some(session.user_id),
        "tenant.settings_updated",
        "tenant",
        Some(cur.id),
        json!({
            "shopName": &updated.shop_name,
            "tradePreset": &updated.trade_preset,
            "workStartHour": updated.work_start_hour,
            "workEndHour": updated.work_end_hour,
        }),
    )
    .await?;
    tx.commit().await?;

    Ok(Json(updated.into()))
}
