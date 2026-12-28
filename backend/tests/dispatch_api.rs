use std::{sync::Arc, time::Duration};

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
    events::PublicRateLimiter,
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;
use uuid::Uuid;

fn test_config(app_url: String) -> Config {
    Config {
        database_url: app_url,
        database_admin_url: None,
        bind_addr: "127.0.0.1:0"
            .parse()
            .unwrap_or_else(|_| ([127, 0, 0, 1], 0).into()),
        cors_origins: vec!["http://localhost:5179".into()],
        app_base_domain: "crewboard.com".into(),
        cookie_secure: false,
        session_ttl_hours: 24,
        mfa_encryption_key: [0x55u8; 32],
        run_migrations_on_boot: false,
        log_format: LogFormat::Pretty,
    }
}

async fn login_bearer(
    app: &axum::Router,
    slug: &str,
    email: &str,
    password: &str,
) -> Result<String, Box<dyn std::error::Error>> {
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .header("x-tenant-slug", slug)
                .body(Body::from(
                    json!({
                        "email": email,
                        "password": password,
                        "clientKind": "mobile_bearer"
                    })
                    .to_string(),
                ))?,
        )
        .await?;
    assert_eq!(res.status(), StatusCode::OK);
    let body: Value = serde_json::from_slice(&res.into_body().collect().await?.to_bytes())?;
    let token = body["bearerToken"].as_str().unwrap_or("").to_string();
    assert!(!token.is_empty());
    Ok(token)
}

async fn json_body(res: axum::response::Response) -> Result<Value, Box<dyn std::error::Error>> {
    let bytes = res.into_body().collect().await?.to_bytes();
    Ok(serde_json::from_slice(&bytes)?)
}

fn assert_no_financial_fields(obj: &Value) {
    let forbidden = [
        "estimatedCents",
        "billingStatus",
        "invoiceNumber",
        "billedAt",
        "paidAt",
        "officeNotes",
        "statusToken",
    ];
    for key in forbidden {
        assert!(
            obj.get(key).is_none(),
            "crew response must NOT contain restricted field `{key}`: {obj}"
        );
    }
}

#[tokio::test]
async fn dispatch_crud_move_auto_assign_rbac_rls_public_csv_and_sse()
-> Result<(), Box<dyn std::error::Error>> {
    let _ = dotenvy::dotenv();

    let app_url = std::env::var("DATABASE_URL").unwrap_or_else(|_| {
        "postgres://crewboard_app:crewboard_app_dev@127.0.0.1:55432/crewboard".into()
    });
    let admin_url = std::env::var("DATABASE_ADMIN_URL").unwrap_or_else(|_| {
        "postgres://crewboard_owner:crewboard_owner_dev@127.0.0.1:55432/crewboard".into()
    });

    let admin_pool = connect_pool(&admin_url, 2).await?;
    run_migrations(&admin_pool).await?;
    let app_pool = connect_pool(&app_url, 8).await?;

    let suffix = Uuid::new_v4().simple().to_string();
    let slug_a = format!("disp-a-{}", &suffix[..8]);
    let slug_b = format!("disp-b-{}", &suffix[..8]);

    let tenant_a: Uuid = sqlx::query_scalar(
        "INSERT INTO tenants (shop_name, subdomain, shop_phone, hq_lat, hq_lng)
         VALUES ($1, $2, '(480) 555-0100', 33.4484, -112.0740) RETURNING id",
    )
    .bind("Desert Ridge Service Co")
    .bind(&slug_a)
    .fetch_one(&admin_pool)
    .await?;

    let tenant_b: Uuid = sqlx::query_scalar(
        "INSERT INTO tenants (shop_name, subdomain, shop_phone)
         VALUES ($1, $2, '(602) 555-0199') RETURNING id",
    )
    .bind("Canyon Plumbing LLC")
    .bind(&slug_b)
    .fetch_one(&admin_pool)
    .await?;

    let pw = "dispatch-test-secret-42";
    let pw_hash = hash_password(pw.to_string()).await?;

    // Seed owners for Tenant A and Tenant B
    let mut tx_a = TenantTx::begin(&app_pool, tenant_a).await?;
    sqlx::query(
        "INSERT INTO users (tenant_id, email, full_name, role, password_hash)
         VALUES ($1, 'owner@tenanta.test', 'Dana Owner', 'owner', $2),
                ($1, 'dispatch@tenanta.test', 'Hannah Dispatch', 'dispatcher', $2)",
    )
    .bind(tenant_a)
    .bind(&pw_hash)
    .execute(&mut *tx_a)
    .await?;
    tx_a.commit().await?;

    let mut tx_b = TenantTx::begin(&app_pool, tenant_b).await?;
    sqlx::query(
        "INSERT INTO users (tenant_id, email, full_name, role, password_hash)
         VALUES ($1, 'owner@tenantb.test', 'Sam Owner', 'owner', $2)",
    )
    .bind(tenant_b)
    .bind(&pw_hash)
    .execute(&mut *tx_b)
    .await?;
    tx_b.commit().await?;

    let state = AppState::new(app_pool.clone(), Arc::new(test_config(app_url)))
        .with_rate_limiter(PublicRateLimiter::new(3, Duration::from_secs(60)));
    state.start_event_listener();
    // Give the background PG LISTEN task a moment to subscribe before mutations
    tokio::time::sleep(Duration::from_millis(150)).await;

    let (app, _) = build_app(state);

    let owner_a = login_bearer(&app, &slug_a, "owner@tenanta.test", pw).await?;
    let dispatch_a = login_bearer(&app, &slug_a, "dispatch@tenanta.test", pw).await?;
    let owner_b = login_bearer(&app, &slug_b, "owner@tenantb.test", pw).await?;

    // =========================================================================
    // 1. Tenant Settings update (Owner allowed, Dispatcher forbidden)
    // =========================================================================
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PATCH")
                .uri("/api/v1/tenant/settings")
                .header(header::CONTENT_TYPE, "application/json")
                .header("x-tenant-slug", &slug_a)
                .header(header::AUTHORIZATION, format!("Bearer {dispatch_a}"))
                .body(Body::from(json!({ "shopName": "Nope" }).to_string()))?,
        )
        .await?;
    assert_eq!(res.status(), StatusCode::FORBIDDEN);

    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PATCH")
                .uri("/api/v1/tenant/settings")
                .header(header::CONTENT_TYPE, "application/json")
                .header("x-tenant-slug", &slug_a)
                .header(header::AUTHORIZATION, format!("Bearer {owner_a}"))
                .body(Body::from(
                    json!({
                        "shopName": "Desert Ridge Field Services",
                        "workStartHour": 7,
                        "workEndHour": 18,
                        "hqLat": 33.45,
                        "hqLng": -112.07
                    })
                    .to_string(),
                ))?,
        )
        .await?;
    assert_eq!(res.status(), StatusCode::OK);
    let settings_body = json_body(res).await?;
    assert_eq!(settings_body["shopName"], "Desert Ridge Field Services");
    assert_eq!(settings_body["workStartHour"], 7);

    // =========================================================================
    // 2. Crews CRUD & Time-Off validation
    // =========================================================================
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/crews")
                .header(header::CONTENT_TYPE, "application/json")
                .header("x-tenant-slug", &slug_a)
                .header(header::AUTHORIZATION, format!("Bearer {owner_a}"))
                .body(Body::from(
                    json!({
                        "name": "Crew 1 - HVAC",
                        "leadName": "Mike Delgado",
                        "phone": "(480) 555-0111",
                        "colorHex": "#7C1D3A",
                        "specialty": "HVAC & Air Systems",
                        "skills": ["hvac", "cooling"]
                    })
                    .to_string(),
                ))?,
        )
        .await?;
    assert_eq!(res.status(), StatusCode::CREATED);
    let crew1 = json_body(res).await?;
    let crew1_id = crew1["id"].as_str().unwrap_or("").to_string();

    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/crews")
                .header(header::CONTENT_TYPE, "application/json")
                .header("x-tenant-slug", &slug_a)
                .header(header::AUTHORIZATION, format!("Bearer {owner_a}"))
                .body(Body::from(
                    json!({
                        "name": "Crew 2 - Plumbing",
                        "leadName": "Devon Brooks",
                        "phone": "(480) 555-0112",
                        "colorHex": "#1D4E89",
                        "specialty": "Plumbing & Leak Repair",
                        "skills": ["plumbing", "leak"]
                    })
                    .to_string(),
                ))?,
        )
        .await?;
    assert_eq!(res.status(), StatusCode::CREATED);
    let crew2 = json_body(res).await?;
    let crew2_id = crew2["id"].as_str().unwrap_or("").to_string();

    // Update crew 2
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PATCH")
                .uri(format!("/api/v1/crews/{crew2_id}"))
                .header(header::CONTENT_TYPE, "application/json")
                .header("x-tenant-slug", &slug_a)
                .header(header::AUTHORIZATION, format!("Bearer {dispatch_a}"))
                .body(Body::from(json!({ "truckNumber": "Truck #2" }).to_string()))?,
        )
        .await?;
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(json_body(res).await?["truckNumber"], "Truck #2");

    // Create a crew_lead user linked specifically to Crew 1 for strict RBAC verification
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/users")
                .header(header::CONTENT_TYPE, "application/json")
                .header("x-tenant-slug", &slug_a)
                .header(header::AUTHORIZATION, format!("Bearer {owner_a}"))
                .body(Body::from(
                    json!({
                        "email": "mike@tenanta.test",
                        "fullName": "Mike Delgado",
                        "role": "crew_lead",
                        "crewId": crew1_id,
                        "password": pw
                    })
                    .to_string(),
                ))?,
        )
        .await?;
    assert_eq!(res.status(), StatusCode::CREATED);
    let crew_user_a = login_bearer(&app, &slug_a, "mike@tenanta.test", pw).await?;

    // Invalid time-off (dateEnd < dateStart) returns 400
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/time-off")
                .header(header::CONTENT_TYPE, "application/json")
                .header("x-tenant-slug", &slug_a)
                .header(header::AUTHORIZATION, format!("Bearer {dispatch_a}"))
                .body(Body::from(
                    json!({
                        "crewId": crew1_id,
                        "dateStart": "2026-12-30",
                        "dateEnd": "2026-12-29",
                        "reason": "Invalid range"
                    })
                    .to_string(),
                ))?,
        )
        .await?;
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);

    // Valid time-off on Crew 1 for 2026-12-30 08:00..12:00
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/time-off")
                .header(header::CONTENT_TYPE, "application/json")
                .header("x-tenant-slug", &slug_a)
                .header(header::AUTHORIZATION, format!("Bearer {dispatch_a}"))
                .body(Body::from(
                    json!({
                        "crewId": crew1_id,
                        "dateStart": "2026-12-30",
                        "dateEnd": "2026-12-30",
                        "startHour": 8.0,
                        "durationHours": 4.0,
                        "reason": "Morning truck maintenance"
                    })
                    .to_string(),
                ))?,
        )
        .await?;
    assert_eq!(res.status(), StatusCode::CREATED);
    let time_off = json_body(res).await?;
    let time_off_id = time_off["id"].as_str().unwrap_or("").to_string();

    // =========================================================================
    // 3. Properties CRUD & CSV Customer Import
    // =========================================================================
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/properties")
                .header(header::CONTENT_TYPE, "application/json")
                .header("x-tenant-slug", &slug_a)
                .header(header::AUTHORIZATION, format!("Bearer {dispatch_a}"))
                .body(Body::from(
                    json!({
                        "street": "4120 E Camelback Rd",
                        "city": "Phoenix",
                        "state": "AZ",
                        "zip": "85018",
                        "customerName": "Elena Vasquez",
                        "customerPhone": "(480) 555-0188",
                        "customerEmail": "elena@example.com",
                        "gateCode": "#4821",
                        "accessNotes": "Side gate left of garage",
                        "lat": 33.5091,
                        "lng": -111.9920
                    })
                    .to_string(),
                ))?,
        )
        .await?;
    assert_eq!(res.status(), StatusCode::CREATED);
    let prop1 = json_body(res).await?;
    let prop1_id = prop1["id"].as_str().unwrap_or("").to_string();

    // CSV import: 1 update (existing normalized address), 1 create, 1 invalid row
    let csv_payload = "\
street,city,state,zip,customer_name,phone,gate_code,lat,lng
4120 E Camelback Rd,Phoenix,AZ,85018,Elena Vasquez,(480) 555-9999,#4821,33.5091,-111.9920
7712 N Scottsdale Rd,Scottsdale,AZ,85253,Marcus Reid,(480) 555-0177,#9910,33.5480,-111.9260
,Tempe,AZ,85281,Missing Street Person,(480) 555-0000,,,
";
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/import/customers")
                .header(header::CONTENT_TYPE, "application/json")
                .header("x-tenant-slug", &slug_a)
                .header(header::AUTHORIZATION, format!("Bearer {dispatch_a}"))
                .body(Body::from(json!({ "csv": csv_payload }).to_string()))?,
        )
        .await?;
    assert_eq!(res.status(), StatusCode::OK);
    let csv_summary = json_body(res).await?;
    assert_eq!(csv_summary["created"], 1);
    assert_eq!(csv_summary["updated"], 1);
    assert_eq!(csv_summary["skipped"], 1);
    assert_eq!(csv_summary["errors"].as_array().map(Vec::len), Some(1));

    // Search properties by gate code
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/properties?q=%239910")
                .header("x-tenant-slug", &slug_a)
                .header(header::AUTHORIZATION, format!("Bearer {dispatch_a}"))
                .body(Body::empty())?,
        )
        .await?;
    assert_eq!(res.status(), StatusCode::OK);
    let props_list = json_body(res).await?;
    assert_eq!(props_list["total"], 1);
    let prop2_id = props_list["items"][0]["id"]
        .as_str()
        .unwrap_or("")
        .to_string();

    // =========================================================================
    // 4. Jobs CRUD, Optimistic Locking (409), Time-Off Conflict (409), Checklist, Notes
    // =========================================================================
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/jobs")
                .header(header::CONTENT_TYPE, "application/json")
                .header("x-tenant-slug", &slug_a)
                .header(header::AUTHORIZATION, format!("Bearer {dispatch_a}"))
                .body(Body::from(
                    json!({
                        "title": "AC Compressor Diagnostic",
                        "tradeTag": "HVAC",
                        "propertyId": prop1_id,
                        "crewId": crew1_id,
                        "scheduledDate": "2026-12-30",
                        "startHour": 13.0,
                        "durationHours": 2.0,
                        "estimatedCents": 48500,
                        "officeNotes": "VIP maintenance contract",
                        "crewNotes": "Check condenser coils",
                        "checklistItems": ["Inspect coils", "Test capacitor"]
                    })
                    .to_string(),
                ))?,
        )
        .await?;
    assert_eq!(res.status(), StatusCode::CREATED);
    let job1 = json_body(res).await?;
    let job1_id = job1["id"].as_str().unwrap_or("").to_string();
    let job1_token = job1["statusToken"].as_str().unwrap_or("").to_string();
    let chk1_id = job1["checklistItems"][0]["id"]
        .as_str()
        .unwrap_or("")
        .to_string();
    assert_eq!(job1["estimatedCents"], 48500);
    assert!(job1_token.len() >= 22, "statusToken must have >=128 bits entropy");

    // Create a second job assigned to Crew 2 to verify crew-linked user isolation
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/jobs")
                .header(header::CONTENT_TYPE, "application/json")
                .header("x-tenant-slug", &slug_a)
                .header(header::AUTHORIZATION, format!("Bearer {dispatch_a}"))
                .body(Body::from(
                    json!({
                        "title": "Main Line Leak Repair",
                        "tradeTag": "Plumbing",
                        "propertyId": prop2_id,
                        "crewId": crew2_id,
                        "scheduledDate": "2026-12-30",
                        "startHour": 9.0,
                        "durationHours": 2.0,
                        "estimatedCents": 92000
                    })
                    .to_string(),
                ))?,
        )
        .await?;
    assert_eq!(res.status(), StatusCode::CREATED);
    let job2 = json_body(res).await?;
    let job2_id = job2["id"].as_str().unwrap_or("").to_string();

    // Move job1 into Crew 1's time-off block (09:00 on 2026-12-30) -> 409 Conflict
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PATCH")
                .uri(format!("/api/v1/jobs/{job1_id}/move"))
                .header(header::CONTENT_TYPE, "application/json")
                .header("x-tenant-slug", &slug_a)
                .header(header::AUTHORIZATION, format!("Bearer {dispatch_a}"))
                .body(Body::from(
                    json!({
                        "crewId": crew1_id,
                        "scheduledDate": "2026-12-30",
                        "startHour": 9.0,
                        "expectedVersion": 1
                    })
                    .to_string(),
                ))?,
        )
        .await?;
    assert_eq!(res.status(), StatusCode::CONFLICT);

    // Move job1 into time-off window WITH overrideTimeOff: true -> 200 OK (version increments to 2)
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PATCH")
                .uri(format!("/api/v1/jobs/{job1_id}/move"))
                .header(header::CONTENT_TYPE, "application/json")
                .header("x-tenant-slug", &slug_a)
                .header(header::AUTHORIZATION, format!("Bearer {dispatch_a}"))
                .body(Body::from(
                    json!({
                        "crewId": crew1_id,
                        "scheduledDate": "2026-12-30",
                        "startHour": 14.0,
                        "expectedVersion": 1,
                        "overrideTimeOff": true
                    })
                    .to_string(),
                ))?,
        )
        .await?;
    assert_eq!(res.status(), StatusCode::OK);
    let moved_job1 = json_body(res).await?;
    assert_eq!(moved_job1["version"], 2);
    assert_eq!(moved_job1["startHour"], 14.0);

    // Stale optimistic concurrency check on PATCH /jobs/{id} -> 409 Conflict
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PATCH")
                .uri(format!("/api/v1/jobs/{job1_id}"))
                .header(header::CONTENT_TYPE, "application/json")
                .header("x-tenant-slug", &slug_a)
                .header(header::AUTHORIZATION, format!("Bearer {dispatch_a}"))
                .body(Body::from(
                    json!({ "version": 1, "title": "Stale Edit" }).to_string(),
                ))?,
        )
        .await?;
    assert_eq!(res.status(), StatusCode::CONFLICT);

    // =========================================================================
    // 5. Strict RBAC: Crew sees ZERO financials, scoped to own crew, blocked from office routes
    // =========================================================================
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/jobs?date=2026-12-30")
                .header("x-tenant-slug", &slug_a)
                .header(header::AUTHORIZATION, format!("Bearer {crew_user_a}"))
                .body(Body::empty())?,
        )
        .await?;
    assert_eq!(res.status(), StatusCode::OK);
    let crew_jobs = json_body(res).await?;
    let crew_jobs_arr = crew_jobs.as_array().ok_or("expected array")?;
    assert_eq!(crew_jobs_arr.len(), 1, "crew user linked to crew1 must only see crew1 jobs");
    assert_eq!(crew_jobs_arr[0]["id"], job1_id);
    assert_no_financial_fields(&crew_jobs_arr[0]);

    // Crew detail on own job has ZERO financial fields
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/api/v1/jobs/{job1_id}"))
                .header("x-tenant-slug", &slug_a)
                .header(header::AUTHORIZATION, format!("Bearer {crew_user_a}"))
                .body(Body::empty())?,
        )
        .await?;
    assert_eq!(res.status(), StatusCode::OK);
    assert_no_financial_fields(&json_body(res).await?);

    // Crew detail on property strips financial fields from job history
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/api/v1/properties/{prop1_id}"))
                .header("x-tenant-slug", &slug_a)
                .header(header::AUTHORIZATION, format!("Bearer {crew_user_a}"))
                .body(Body::empty())?,
        )
        .await?;
    assert_eq!(res.status(), StatusCode::OK);
    let prop_crew = json_body(res).await?;
    assert_no_financial_fields(&prop_crew["jobs"][0]);

    // Crew blocked from viewing Crew 2's job (403)
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/api/v1/jobs/{job2_id}"))
                .header("x-tenant-slug", &slug_a)
                .header(header::AUTHORIZATION, format!("Bearer {crew_user_a}"))
                .body(Body::empty())?,
        )
        .await?;
    assert_eq!(res.status(), StatusCode::FORBIDDEN);

    // Crew blocked from office-only endpoints (403)
    for (method, uri, body) in [
        ("POST", "/api/v1/crews", json!({"name": "Rogue"}).to_string()),
        ("POST", "/api/v1/properties", json!({"street": "1 Main", "city": "Phx", "customerName": "X"}).to_string()),
        ("GET", "/api/v1/requests", String::new()),
        ("POST", "/api/v1/jobs/auto-assign", json!({"date": "2026-12-30"}).to_string()),
    ] {
        let mut builder = Request::builder()
            .method(method)
            .uri(uri)
            .header("x-tenant-slug", &slug_a)
            .header(header::AUTHORIZATION, format!("Bearer {crew_user_a}"));
        if !body.is_empty() {
            builder = builder.header(header::CONTENT_TYPE, "application/json");
        }
        let res = app.clone().oneshot(builder.body(Body::from(body))?).await?;
        assert_eq!(res.status(), StatusCode::FORBIDDEN, "{method} {uri} must reject crew");
    }

    // Crew advances status (in_progress -> completed), toggles checklist, adds immutable note
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PATCH")
                .uri(format!("/api/v1/jobs/{job1_id}/checklist/{chk1_id}"))
                .header(header::CONTENT_TYPE, "application/json")
                .header("x-tenant-slug", &slug_a)
                .header(header::AUTHORIZATION, format!("Bearer {crew_user_a}"))
                .body(Body::from(json!({ "done": true }).to_string()))?,
        )
        .await?;
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(json_body(res).await?["done"], true);

    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/v1/jobs/{job1_id}/notes"))
                .header(header::CONTENT_TYPE, "application/json")
                .header("x-tenant-slug", &slug_a)
                .header(header::AUTHORIZATION, format!("Bearer {crew_user_a}"))
                .body(Body::from(
                    json!({ "body": "Replaced run capacitor, airflow normal." }).to_string(),
                ))?,
        )
        .await?;
    assert_eq!(res.status(), StatusCode::CREATED);
    let note = json_body(res).await?;
    assert_eq!(note["authorName"], "Mike Delgado");

    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/v1/jobs/{job1_id}/status"))
                .header(header::CONTENT_TYPE, "application/json")
                .header("x-tenant-slug", &slug_a)
                .header(header::AUTHORIZATION, format!("Bearer {crew_user_a}"))
                .body(Body::from(json!({ "status": "in_progress" }).to_string()))?,
        )
        .await?;
    assert_eq!(res.status(), StatusCode::OK);
    let in_prog = json_body(res).await?;
    assert_eq!(in_prog["status"], "in_progress");
    assert!(in_prog["startedAt"].is_string());
    assert_no_financial_fields(&in_prog);

    // =========================================================================
    // 6. Auto-Assign (skill-aware, respects time-off & existing crew windows)
    // =========================================================================
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/jobs")
                .header(header::CONTENT_TYPE, "application/json")
                .header("x-tenant-slug", &slug_a)
                .header(header::AUTHORIZATION, format!("Bearer {dispatch_a}"))
                .body(Body::from(
                    json!({
                        "title": "Emergency Cooling Tune-Up",
                        "tradeTag": "HVAC",
                        "propertyId": prop2_id,
                        "scheduledDate": "2026-12-30",
                        "startHour": 9.0,
                        "durationHours": 2.0
                    })
                    .to_string(),
                ))?,
        )
        .await?;
    assert_eq!(res.status(), StatusCode::CREATED);
    let unassigned_job = json_body(res).await?;
    let unassigned_id = unassigned_job["id"].as_str().unwrap_or("").to_string();

    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/jobs/auto-assign")
                .header(header::CONTENT_TYPE, "application/json")
                .header("x-tenant-slug", &slug_a)
                .header(header::AUTHORIZATION, format!("Bearer {dispatch_a}"))
                .body(Body::from(json!({ "date": "2026-12-30" }).to_string()))?,
        )
        .await?;
    assert_eq!(res.status(), StatusCode::OK);
    let auto_res = json_body(res).await?;
    assert_eq!(auto_res["assigned"].as_array().map(Vec::len), Some(1));
    assert_eq!(auto_res["assigned"][0]["jobId"], unassigned_id);
    // Must assign to HVAC-skilled Crew 1, avoiding its 08:00..12:00 time-off block (e.g. 12:00 or 16:00)
    assert_eq!(auto_res["assigned"][0]["crewId"], crew1_id);
    let assigned_hour = auto_res["assigned"][0]["startHour"].as_f64().unwrap_or(0.0);
    assert!(
        assigned_hour >= 12.0 || assigned_hour + 2.0 <= 8.0,
        "auto-assign must avoid Crew 1's 8..12 time-off block, got {assigned_hour}"
    );

    // Delete time-off block
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("DELETE")
                .uri(format!("/api/v1/time-off/{time_off_id}"))
                .header("x-tenant-slug", &slug_a)
                .header(header::AUTHORIZATION, format!("Bearer {dispatch_a}"))
                .body(Body::empty())?,
        )
        .await?;
    assert_eq!(res.status(), StatusCode::NO_CONTENT);

    // =========================================================================
    // 7. Public Portal -> Atomic Schedule -> Public Status PII Stripping + Rate Limit
    // =========================================================================
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/public/requests")
                .header(header::CONTENT_TYPE, "application/json")
                .header("x-tenant-slug", &slug_a)
                .header("x-forwarded-for", "198.51.100.10")
                .body(Body::from(
                    json!({
                        "customerName": "Clara Bennett",
                        "customerPhone": "(480) 555-0144",
                        "customerEmail": "clara@example.com",
                        "street": "901 W Osborn Rd",
                        "city": "Phoenix",
                        "zip": "85013",
                        "serviceType": "Plumbing & Leak Repair",
                        "preferredWindow": "Tomorrow morning",
                        "description": "Kitchen sink P-trap leaking under cabinet",
                        "accessNotes": "Gate code #7712, friendly dog"
                    })
                    .to_string(),
                ))?,
        )
        .await?;
    assert_eq!(res.status(), StatusCode::CREATED);
    let pub_receipt = json_body(res).await?;
    let req_id = pub_receipt["id"].as_str().unwrap_or("").to_string();
    let req_token = pub_receipt["statusToken"]
        .as_str()
        .unwrap_or("")
        .to_string();

    // Schedule request atomically inside one TenantTx
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/v1/requests/{req_id}/schedule"))
                .header(header::CONTENT_TYPE, "application/json")
                .header("x-tenant-slug", &slug_a)
                .header(header::AUTHORIZATION, format!("Bearer {dispatch_a}"))
                .body(Body::from(
                    json!({
                        "crewId": crew2_id,
                        "scheduledDate": "2026-12-31",
                        "startHour": 10.0,
                        "durationHours": 2.0,
                        "estimatedCents": 32500
                    })
                    .to_string(),
                ))?,
        )
        .await?;
    assert_eq!(res.status(), StatusCode::CREATED);
    let scheduled = json_body(res).await?;
    assert_eq!(scheduled["request"]["status"], "scheduled");
    assert_eq!(
        scheduled["request"]["scheduledJobId"],
        scheduled["job"]["id"]
    );
    assert_eq!(scheduled["job"]["statusToken"], req_token);

    // Public live status endpoint returns minimal PII-stripped view
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/api/v1/public/status/{job1_token}"))
                .header("x-tenant-slug", &slug_a)
                .body(Body::empty())?,
        )
        .await?;
    assert_eq!(res.status(), StatusCode::OK);
    let pub_status = json_body(res).await?;
    assert_eq!(pub_status["shopName"], "Desert Ridge Field Services");
    assert_eq!(pub_status["crewFirstName"], "Mike");
    assert_eq!(pub_status["checklistDone"], 1);
    assert_eq!(pub_status["checklistTotal"], 2);
    for forbidden in [
        "gateCode",
        "customerPhone",
        "customerEmail",
        "customerName",
        "street",
        "accessNotes",
        "estimatedCents",
        "billingStatus",
        "invoiceNumber",
    ] {
        assert!(
            pub_status.get(forbidden).is_none(),
            "public status must strip `{forbidden}`: {pub_status}"
        );
    }

    // Rate-limit check on /api/v1/public/requests (configured max 3 per IP+tenant)
    for attempt in 0..3 {
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/public/requests")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header("x-tenant-slug", &slug_a)
                    .header("x-forwarded-for", "198.51.100.10")
                    .body(Body::from(
                        json!({
                            "customerName": "Spammer",
                            "customerPhone": "555-0100",
                            "street": "100 Main St",
                            "description": "Test"
                        })
                        .to_string(),
                    ))?,
            )
            .await?;
        if attempt < 2 {
            assert_eq!(res.status(), StatusCode::CREATED);
        } else {
            assert_eq!(res.status(), StatusCode::TOO_MANY_REQUESTS);
        }
    }

    // =========================================================================
    // 8. Cross-Tenant RLS Isolation (Tenant B cannot access any Tenant A entity)
    // =========================================================================
    for uri in [
        format!("/api/v1/jobs/{job1_id}"),
        format!("/api/v1/properties/{prop1_id}"),
    ] {
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri(&uri)
                    .header("x-tenant-slug", &slug_b)
                    .header(header::AUTHORIZATION, format!("Bearer {owner_b}"))
                    .body(Body::empty())?,
            )
            .await?;
        assert_eq!(res.status(), StatusCode::NOT_FOUND, "Tenant B must get 404 on {uri}");
    }

    // Cross-tenant public status token returns 404
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/api/v1/public/status/{job1_token}"))
                .header("x-tenant-slug", &slug_b)
                .body(Body::empty())?,
        )
        .await?;
    assert_eq!(res.status(), StatusCode::NOT_FOUND);

    // =========================================================================
    // 9. SSE LISTEN/NOTIFY real-time event emission filtered strictly by tenant_id
    // =========================================================================
    let res_sse_a = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/events")
                .header("x-tenant-slug", &slug_a)
                .header(header::AUTHORIZATION, format!("Bearer {owner_a}"))
                .body(Body::empty())?,
        )
        .await?;
    assert_eq!(res_sse_a.status(), StatusCode::OK);
    let mut body_a = res_sse_a.into_body();

    let res_sse_b = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/events")
                .header("x-tenant-slug", &slug_b)
                .header(header::AUTHORIZATION, format!("Bearer {owner_b}"))
                .body(Body::empty())?,
        )
        .await?;
    assert_eq!(res_sse_b.status(), StatusCode::OK);
    let mut body_b = res_sse_b.into_body();

    // Trigger a Tenant A status change -> should notify Tenant A ONLY
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/v1/jobs/{job1_id}/status"))
                .header(header::CONTENT_TYPE, "application/json")
                .header("x-tenant-slug", &slug_a)
                .header(header::AUTHORIZATION, format!("Bearer {crew_user_a}"))
                .body(Body::from(json!({ "status": "completed" }).to_string()))?,
        )
        .await?;
    assert_eq!(res.status(), StatusCode::OK);

    let frame_a = tokio::time::timeout(Duration::from_secs(3), body_a.frame())
        .await?
        .ok_or("expected SSE frame for Tenant A")??;
    let text_a = String::from_utf8_lossy(
        frame_a
            .data_ref()
            .ok_or("expected data frame")?,
    )
    .to_string();
    assert!(
        text_a.contains("event: job.status") && text_a.contains(&job1_id),
        "Tenant A SSE stream must receive job.status event, got: {text_a}"
    );
    assert!(
        !text_a.contains("estimatedCents") && !text_a.contains("48500"),
        "SSE payload must never contain financial data: {text_a}"
    );

    // Tenant B must NOT receive Tenant A's event
    let leak_check = tokio::time::timeout(Duration::from_millis(300), body_b.frame()).await;
    assert!(
        leak_check.is_err(),
        "Tenant B must NOT receive Tenant A SSE events"
    );

    // Cleanup test tenants (cascades all test rows)
    sqlx::query("DELETE FROM tenants WHERE id IN ($1, $2)")
        .bind(tenant_a)
        .bind(tenant_b)
        .execute(&admin_pool)
        .await?;

    app_pool.close().await;
    admin_pool.close().await;
    Ok(())
}
