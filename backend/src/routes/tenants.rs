use axum::Json;
use serde::Serialize;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::middleware::tenant::{ResolvedTenant, TenantFeaturesDto, TenantModulesDto};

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
            modules: t.modules,
            features: t.features,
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
