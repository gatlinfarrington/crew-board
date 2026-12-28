use std::process::ExitCode;

use crewboard_api::{
    auth::crypto::hash_password,
    config::Config,
    db::{connect_pool, run_migrations, tenant_tx::TenantTx},
};
use serde_json::json;
use uuid::Uuid;

/// Idempotently seeds a local development tenant (`sonoranridge`) and 3 sample accounts
/// (Owner, Dispatcher, Tech) so developers can log in immediately against the local Postgres DB.
#[tokio::main]
async fn main() -> ExitCode {
    let _ = dotenvy::dotenv();

    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("seed_dev failed: {err}");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<(), Box<dyn std::error::Error>> {
    let config = Config::from_env()?;
    let admin_url = config
        .database_admin_url
        .as_deref()
        .unwrap_or(&config.database_url);

    let admin_pool = connect_pool(admin_url, 2).await?;
    run_migrations(&admin_pool).await?;

    let pro_modules = json!({
        "requests": true,
        "equipment": true,
        "billing": true
    });
    let pro_features = json!({
        "dispatchMap": true,
        "weekView": true,
        "monthView": true,
        "timeOff": true,
        "autoAssign": true,
        "printSheets": true,
        "mobileCrewApp": true,
        "customerLiveStatus": true,
        "csvExport": true
    });

    let tenant_id: Uuid = sqlx::query_scalar(
        "INSERT INTO tenants (
             shop_name, subdomain, city_region, shop_phone, timezone,
             plan, seat_limit, brand_accent, trade_preset, terminology, modules, features
         )
         VALUES ($1, $2, $3, $4, $5, 'pro', 15, 'burgundy', 'restoration_carpet', 'Crew', $6, $7)
         ON CONFLICT (subdomain) DO UPDATE
         SET shop_name = EXCLUDED.shop_name
         RETURNING id",
    )
    .bind("Sonoran Ridge Property Services")
    .bind("sonoranridge")
    .bind("Phoenix Metro, AZ")
    .bind("(480) 555-0194")
    .bind("America/Phoenix")
    .bind(sqlx::types::Json(pro_modules))
    .bind(sqlx::types::Json(pro_features))
    .fetch_one(&admin_pool)
    .await?;

    let app_pool = connect_pool(&config.database_url, 4).await?;
    let dev_password =
        std::env::var("SEED_DEV_PASSWORD").unwrap_or_else(|_| "crewboard-dev-pass".to_string());
    let password_hash = hash_password(dev_password.clone()).await?;

    let sample_users = [
        ("owner@sonoranridge.com", "Dana Alvarez", "(480) 555-0101", "owner"),
        ("dispatch@sonoranridge.com", "Hannah Patel", "(480) 555-0102", "dispatcher"),
        ("mike@sonoranridge.com", "Mike Delgado", "(480) 555-0103", "crew_lead"),
    ];

    let mut tx = TenantTx::begin(&app_pool, tenant_id).await?;
    for (email, name, phone, role) in sample_users {
        sqlx::query(
            "INSERT INTO users (tenant_id, email, full_name, phone, role, password_hash)
             VALUES ($1, $2, $3, $4, $5, $6)
             ON CONFLICT (tenant_id, email) DO NOTHING",
        )
        .bind(tenant_id)
        .bind(email)
        .bind(name)
        .bind(phone)
        .bind(role)
        .bind(&password_hash)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;

    println!("Seeded tenant `sonoranridge` ({tenant_id}) with dev accounts:");
    for (email, _, _, role) in sample_users {
        println!("  - {email} ({role}) / password: {dev_password}");
    }

    app_pool.close().await;
    admin_pool.close().await;
    Ok(())
}
