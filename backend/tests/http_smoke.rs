use std::sync::Arc;

use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use crewboard_api::{
    AppState, build_app,
    config::{Config, LogFormat},
    db::{connect_pool, run_migrations},
};
use http_body_util::BodyExt;
use serde_json::Value;
use tower::ServiceExt;
use uuid::Uuid;

fn test_config(app_url: String) -> Config {
    Config {
        database_url: app_url,
        database_admin_url: None,
        bind_addr: "127.0.0.1:0".parse().unwrap_or_else(|_| ([127, 0, 0, 1], 0).into()),
        cors_origins: vec!["http://localhost:5179".into()],
        app_base_domain: "crewboard.com".into(),
        cookie_secure: false,
        session_ttl_hours: 24,
        mfa_encryption_key: [7u8; 32],
        run_migrations_on_boot: false,
        log_format: LogFormat::Pretty,
    }
}

#[tokio::test]
async fn http_health_openapi_and_tenant_resolution_work() -> Result<(), Box<dyn std::error::Error>> {
    let _ = dotenvy::dotenv();

    let app_url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://crewboard_app:crewboard_app_dev@127.0.0.1:55432/crewboard".into());
    let admin_url = std::env::var("DATABASE_ADMIN_URL")
        .unwrap_or_else(|_| "postgres://crewboard_owner:crewboard_owner_dev@127.0.0.1:55432/crewboard".into());

    let admin_pool = connect_pool(&admin_url, 2).await?;
    run_migrations(&admin_pool).await?;
    let app_pool = connect_pool(&app_url, 4).await?;

    let suffix = Uuid::new_v4().simple().to_string();
    let slug = format!("smoke-{}", &suffix[..8]);
    let tenant_id: Uuid = sqlx::query_scalar(
        "INSERT INTO tenants (shop_name, subdomain, city_region, shop_phone, plan)
         VALUES ($1, $2, $3, $4, 'pro') RETURNING id",
    )
    .bind("Smoke Test Plumbing")
    .bind(&slug)
    .bind("Phoenix, AZ")
    .bind("(480) 555-0194")
    .fetch_one(&admin_pool)
    .await?;

    let (app, _) = build_app(AppState {
        pool: app_pool.clone(),
        config: Arc::new(test_config(app_url)),
    });

    // 1. /healthz + security & request-id headers
    let res = app
        .clone()
        .oneshot(Request::builder().uri("/healthz").body(Body::empty())?)
        .await?;
    assert_eq!(res.status(), StatusCode::OK);
    assert!(res.headers().contains_key("x-request-id"));
    assert_eq!(
        res.headers().get("x-content-type-options").and_then(|v| v.to_str().ok()),
        Some("nosniff")
    );

    // 2. /readyz checks live PostgreSQL connection
    let res = app
        .clone()
        .oneshot(Request::builder().uri("/readyz").body(Body::empty())?)
        .await?;
    assert_eq!(res.status(), StatusCode::OK);

    // 3. /api/v1/openapi.json serves OpenAPI 3.1
    let res = app
        .clone()
        .oneshot(Request::builder().uri("/api/v1/openapi.json").body(Body::empty())?)
        .await?;
    assert_eq!(res.status(), StatusCode::OK);
    let body = res.into_body().collect().await?.to_bytes();
    let spec: Value = serde_json::from_slice(&body)?;
    assert_eq!(spec.get("openapi").and_then(Value::as_str), Some("3.1.0"));

    // 4. /api/v1/public/tenant-config resolves by Host subdomain
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/public/tenant-config")
                .header("host", format!("{slug}.crewboard.com"))
                .body(Body::empty())?,
        )
        .await?;
    assert_eq!(res.status(), StatusCode::OK);
    let body = res.into_body().collect().await?.to_bytes();
    let cfg: Value = serde_json::from_slice(&body)?;
    assert_eq!(cfg.get("shopName").and_then(Value::as_str), Some("Smoke Test Plumbing"));
    assert_eq!(cfg.get("subdomain").and_then(Value::as_str), Some(slug.as_str()));

    // 5. Unknown tenant returns structured 404 ProblemDetails
    let res = app
        .oneshot(
            Request::builder()
                .uri("/api/v1/public/tenant-config")
                .header("x-tenant-slug", "definitely-missing-shop")
                .body(Body::empty())?,
        )
        .await?;
    assert_eq!(res.status(), StatusCode::NOT_FOUND);
    let body = res.into_body().collect().await?.to_bytes();
    let err: Value = serde_json::from_slice(&body)?;
    assert_eq!(err.get("code").and_then(Value::as_str), Some("tenant_not_found"));

    sqlx::query("DELETE FROM tenants WHERE id = $1")
        .bind(tenant_id)
        .execute(&admin_pool)
        .await?;

    app_pool.close().await;
    admin_pool.close().await;
    Ok(())
}
