use std::sync::Arc;

use axum::{
    body::Body,
    http::{Request, StatusCode, header},
};
use crewboard_api::{
    AppState,
    auth::crypto::hash_password,
    build_app,
    config::{Config, LogFormat},
    db::{connect_pool, run_migrations, tenant_tx::TenantTx},
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use totp_rs::{Builder as TotpBuilder, Secret as TotpSecret};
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
        mfa_encryption_key: [0x42u8; 32],
        run_migrations_on_boot: false,
        log_format: LogFormat::Pretty,
    }
}

fn extract_cookie_pair(set_cookie: &str) -> String {
    set_cookie
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_string()
}

#[tokio::test]
async fn auth_sessions_rbac_seat_limit_csrf_and_totp_mfa_work()
-> Result<(), Box<dyn std::error::Error>> {
    let _ = dotenvy::dotenv();

    let app_url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://crewboard_app:crewboard_app_dev@127.0.0.1:55432/crewboard".into());
    let admin_url = std::env::var("DATABASE_ADMIN_URL")
        .unwrap_or_else(|_| "postgres://crewboard_owner:crewboard_owner_dev@127.0.0.1:55432/crewboard".into());

    let admin_pool = connect_pool(&admin_url, 2).await?;
    run_migrations(&admin_pool).await?;
    let app_pool = connect_pool(&app_url, 4).await?;

    let suffix = Uuid::new_v4().simple().to_string();
    let slug_a = format!("auth-a-{}", &suffix[..8]);
    let slug_b = format!("auth-b-{}", &suffix[..8]);

    // Tenant A has seat_limit = 2 so we can test seat enforcement cleanly
    let tenant_a: Uuid = sqlx::query_scalar(
        "INSERT INTO tenants (shop_name, subdomain, seat_limit) VALUES ($1, $2, 2) RETURNING id",
    )
    .bind("Auth Shop A")
    .bind(&slug_a)
    .fetch_one(&admin_pool)
    .await?;

    let tenant_b: Uuid = sqlx::query_scalar(
        "INSERT INTO tenants (shop_name, subdomain) VALUES ($1, $2) RETURNING id",
    )
    .bind("Auth Shop B")
    .bind(&slug_b)
    .fetch_one(&admin_pool)
    .await?;

    // Seed an owner in Tenant A
    let owner_pw = "owner-super-secret-123";
    let owner_hash = hash_password(owner_pw.to_string()).await?;
    let mut seed_tx = TenantTx::begin(&app_pool, tenant_a).await?;
    sqlx::query(
        "INSERT INTO users (tenant_id, email, full_name, role, password_hash)
         VALUES ($1, 'owner@shopa.com', 'Dana Owner', 'owner', $2)",
    )
    .bind(tenant_a)
    .bind(&owner_hash)
    .execute(&mut *seed_tx)
    .await?;
    seed_tx.commit().await?;

    let (app, _) = build_app(AppState {
        pool: app_pool.clone(),
        config: Arc::new(test_config(app_url)),
    });

    // 1. Bad password fails with 401
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .header("x-tenant-slug", &slug_a)
                .body(Body::from(
                    json!({ "email": "owner@shopa.com", "password": "wrong-password" }).to_string(),
                ))?,
        )
        .await?;
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);

    // 2. Valid web login returns 200 and HttpOnly SameSite=Lax cookie
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .header("x-tenant-slug", &slug_a)
                .body(Body::from(
                    json!({ "email": "owner@shopa.com", "password": owner_pw }).to_string(),
                ))?,
        )
        .await?;
    assert_eq!(res.status(), StatusCode::OK);
    let set_cookie = res
        .headers()
        .get(header::SET_COOKIE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    assert!(set_cookie.contains("cb_session="));
    assert!(set_cookie.contains("HttpOnly"));
    assert!(set_cookie.contains("SameSite=Lax"));
    let owner_cookie = extract_cookie_pair(&set_cookie);

    // 3. /api/v1/auth/me works for Tenant A
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/auth/me")
                .header("x-tenant-slug", &slug_a)
                .header(header::COOKIE, &owner_cookie)
                .body(Body::empty())?,
        )
        .await?;
    assert_eq!(res.status(), StatusCode::OK);
    let me_body: Value = serde_json::from_slice(&res.into_body().collect().await?.to_bytes())?;
    assert_eq!(me_body["user"]["role"], "owner");

    // 4. Tenant A cookie is REJECTED on Tenant B (RLS session isolation)
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/auth/me")
                .header("x-tenant-slug", &slug_b)
                .header(header::COOKIE, &owner_cookie)
                .body(Body::empty())?,
        )
        .await?;
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);

    // 5. CSRF Origin check rejects cookie-authenticated mutation from untrusted Origin
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/users")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::ORIGIN, "https://evil.example")
                .header("x-tenant-slug", &slug_a)
                .header(header::COOKIE, &owner_cookie)
                .body(Body::from(
                    json!({
                        "email": "evil@shopa.com",
                        "fullName": "Mallory",
                        "role": "tech",
                        "password": "long-enough-password"
                    })
                    .to_string(),
                ))?,
        )
        .await?;
    assert_eq!(res.status(), StatusCode::FORBIDDEN);

    // 6. Owner creates a Tech user (2nd seat out of 2) -> 201 Created
    let tech_pw = "tech-field-password-99";
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/users")
                .header(header::CONTENT_TYPE, "application/json")
                .header("x-tenant-slug", &slug_a)
                .header(header::COOKIE, &owner_cookie)
                .body(Body::from(
                    json!({
                        "email": "tech@shopa.com",
                        "fullName": "Mike Tech",
                        "role": "tech",
                        "password": tech_pw
                    })
                    .to_string(),
                ))?,
        )
        .await?;
    assert_eq!(res.status(), StatusCode::CREATED);

    // 7. 3rd active user hits seat_limit (2) -> 403 Forbidden
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/users")
                .header(header::CONTENT_TYPE, "application/json")
                .header("x-tenant-slug", &slug_a)
                .header(header::COOKIE, &owner_cookie)
                .body(Body::from(
                    json!({
                        "email": "third@shopa.com",
                        "fullName": "Third Person",
                        "role": "dispatcher",
                        "password": "another-strong-password"
                    })
                    .to_string(),
                ))?,
        )
        .await?;
    assert_eq!(res.status(), StatusCode::FORBIDDEN);

    // 8. Tech logs in using mobile_bearer token; RBAC blocks /api/v1/users (403)
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .header("x-tenant-slug", &slug_a)
                .body(Body::from(
                    json!({
                        "email": "tech@shopa.com",
                        "password": tech_pw,
                        "clientKind": "mobile_bearer"
                    })
                    .to_string(),
                ))?,
        )
        .await?;
    assert_eq!(res.status(), StatusCode::OK);
    let tech_login: Value = serde_json::from_slice(&res.into_body().collect().await?.to_bytes())?;
    let bearer = tech_login["bearerToken"].as_str().unwrap_or("").to_string();
    assert!(!bearer.is_empty());

    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/users")
                .header("x-tenant-slug", &slug_a)
                .header(header::AUTHORIZATION, format!("Bearer {bearer}"))
                .body(Body::empty())?,
        )
        .await?;
    assert_eq!(res.status(), StatusCode::FORBIDDEN);

    // 9. TOTP MFA setup -> verify -> login challenge -> recovery code single-use consumption
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth/mfa/setup")
                .header("x-tenant-slug", &slug_a)
                .header(header::COOKIE, &owner_cookie)
                .body(Body::empty())?,
        )
        .await?;
    assert_eq!(res.status(), StatusCode::OK);
    let mfa_setup: Value = serde_json::from_slice(&res.into_body().collect().await?.to_bytes())?;
    let secret_b32 = mfa_setup["secretBase32"].as_str().unwrap_or("");
    let recovery_code = mfa_setup["recoveryCodes"][0]
        .as_str()
        .unwrap_or("")
        .to_string();
    assert!(mfa_setup["otpauthUrl"].as_str().unwrap_or("").starts_with("otpauth://totp/"));
    assert_eq!(mfa_setup["recoveryCodes"].as_array().map(Vec::len), Some(8));

    let totp = TotpBuilder::new()
        .with_secret(TotpSecret::try_from_base32(secret_b32)?)
        .with_issuer(Some("CrewBoard"))
        .with_account_name("owner@shopa.com")
        .build()?;
    let live_code = totp.generate_current().to_string();

    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth/mfa/verify")
                .header(header::CONTENT_TYPE, "application/json")
                .header("x-tenant-slug", &slug_a)
                .header(header::COOKIE, &owner_cookie)
                .body(Body::from(json!({ "code": live_code }).to_string()))?,
        )
        .await?;
    assert_eq!(res.status(), StatusCode::OK);

    // Login without mfaCode now requires MFA
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .header("x-tenant-slug", &slug_a)
                .body(Body::from(
                    json!({ "email": "owner@shopa.com", "password": owner_pw }).to_string(),
                ))?,
        )
        .await?;
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
    let mfa_err: Value = serde_json::from_slice(&res.into_body().collect().await?.to_bytes())?;
    assert_eq!(mfa_err["code"], "mfa_required");

    // Login with valid live TOTP succeeds
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .header("x-tenant-slug", &slug_a)
                .body(Body::from(
                    json!({
                        "email": "owner@shopa.com",
                        "password": owner_pw,
                        "mfaCode": totp.generate_current().to_string()
                    })
                    .to_string(),
                ))?,
        )
        .await?;
    assert_eq!(res.status(), StatusCode::OK);

    // Login with recovery code succeeds once, then replay is rejected
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .header("x-tenant-slug", &slug_a)
                .body(Body::from(
                    json!({
                        "email": "owner@shopa.com",
                        "password": owner_pw,
                        "mfaCode": recovery_code
                    })
                    .to_string(),
                ))?,
        )
        .await?;
    assert_eq!(res.status(), StatusCode::OK);

    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .header("x-tenant-slug", &slug_a)
                .body(Body::from(
                    json!({
                        "email": "owner@shopa.com",
                        "password": owner_pw,
                        "mfaCode": recovery_code
                    })
                    .to_string(),
                ))?,
        )
        .await?;
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);

    // 10. Logout revokes session so reusing owner_cookie fails with 401
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth/logout")
                .header("x-tenant-slug", &slug_a)
                .header(header::COOKIE, &owner_cookie)
                .body(Body::empty())?,
        )
        .await?;
    assert_eq!(res.status(), StatusCode::NO_CONTENT);

    let res = app
        .oneshot(
            Request::builder()
                .uri("/api/v1/auth/me")
                .header("x-tenant-slug", &slug_a)
                .header(header::COOKIE, &owner_cookie)
                .body(Body::empty())?,
        )
        .await?;
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);

    // Cleanup test tenants
    sqlx::query("DELETE FROM tenants WHERE id IN ($1, $2)")
        .bind(tenant_a)
        .bind(tenant_b)
        .execute(&admin_pool)
        .await?;

    app_pool.close().await;
    admin_pool.close().await;
    Ok(())
}
