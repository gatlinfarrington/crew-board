use axum::{
    extract::FromRequestParts,
    http::request::Parts,
};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{AppState, error::AppError};

/// Resolved tenant context extracted from the incoming request (`X-Tenant-Slug` header in local dev
/// or `Host` subdomain / custom domain in production).
#[derive(Debug, Clone)]
pub struct ResolvedTenant {
    pub id: Uuid,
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

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TenantModulesDto {
    pub requests: bool,
    pub equipment: bool,
    pub billing: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TenantFeaturesDto {
    pub dispatch_map: bool,
    pub week_view: bool,
    pub month_view: bool,
    pub time_off: bool,
    pub auto_assign: bool,
    pub print_sheets: bool,
    pub mobile_crew_app: bool,
    pub customer_live_status: bool,
    pub csv_export: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PrintSheetFieldsDto {
    pub show_customer_phone: bool,
    pub show_gate_notes: bool,
    pub show_checklist: bool,
    pub show_equipment: bool,
    pub show_signature_box: bool,
}

/// Extracts a normalized host (lowercase, port stripped) or explicit `X-Tenant-Slug` header.
pub fn extract_tenant_lookup(parts: &Parts, base_domain: &str) -> Option<TenantLookup> {
    if let Some(raw_slug) = parts
        .headers
        .get("x-tenant-slug")
        .and_then(|v| v.to_str().ok())
    {
        let slug = sanitize_slug(raw_slug);
        if !slug.is_empty() {
            return Some(TenantLookup::Subdomain(slug));
        }
    }

    let raw_host = parts
        .headers
        .get(axum::http::header::HOST)
        .and_then(|v| v.to_str().ok())?;

    let host = raw_host
        .split(':')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();

    if host.is_empty() || host == "localhost" || host == "127.0.0.1" {
        return None;
    }

    // Support `{slug}.localhost` for local multi-tenant testing
    if let Some(slug) = host.strip_suffix(".localhost") {
        let clean = sanitize_slug(slug);
        if !clean.is_empty() {
            return Some(TenantLookup::Subdomain(clean));
        }
    }

    // Support `{slug}.{APP_BASE_DOMAIN}` (e.g. `sonoranridge.crewboard.com`)
    let suffix = format!(".{base_domain}");
    if let Some(slug) = host.strip_suffix(&suffix) {
        let clean = sanitize_slug(slug);
        if !clean.is_empty() && clean != "www" && clean != "api" {
            return Some(TenantLookup::Subdomain(clean));
        }
    }

    Some(TenantLookup::CustomDomain(host))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TenantLookup {
    Subdomain(String),
    CustomDomain(String),
}

fn sanitize_slug(raw: &str) -> String {
    raw.trim()
        .to_ascii_lowercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .collect()
}

#[derive(sqlx::FromRow)]
struct TenantRow {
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

impl From<TenantRow> for ResolvedTenant {
    fn from(r: TenantRow) -> Self {
        Self {
            id: r.id,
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

impl FromRequestParts<AppState> for ResolvedTenant {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let lookup = extract_tenant_lookup(parts, &state.config.app_base_domain)
            .ok_or(AppError::TenantNotFound)?;

        let row = match lookup {
            TenantLookup::Subdomain(slug) => {
                sqlx::query_as::<_, TenantRow>(
                    "SELECT id, shop_name, subdomain::text AS subdomain,
                            custom_domain::text AS custom_domain,
                            city_region, shop_phone, timezone, plan, seat_limit,
                            brand_accent, trade_preset, terminology,
                            work_start_hour, work_end_hour, hq_lat, hq_lng,
                            modules, features, print_fields
                     FROM tenants
                     WHERE subdomain = $1",
                )
                .bind(slug)
                .fetch_optional(&state.pool)
                .await?
            }
            TenantLookup::CustomDomain(domain) => {
                sqlx::query_as::<_, TenantRow>(
                    "SELECT id, shop_name, subdomain::text AS subdomain,
                            custom_domain::text AS custom_domain,
                            city_region, shop_phone, timezone, plan, seat_limit,
                            brand_accent, trade_preset, terminology,
                            work_start_hour, work_end_hour, hq_lat, hq_lng,
                            modules, features, print_fields
                     FROM tenants
                     WHERE custom_domain = $1",
                )
                .bind(domain)
                .fetch_optional(&state.pool)
                .await?
            }
        };

        row.map(Into::into).ok_or(AppError::TenantNotFound)
    }
}
