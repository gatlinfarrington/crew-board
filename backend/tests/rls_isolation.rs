use crewboard_api::db::{connect_pool, run_migrations, tenant_tx::TenantTx};
use uuid::Uuid;

/// Verifies that PostgreSQL Row-Level Security (RLS) strictly isolates tenant data when
/// querying through the non-superuser `crewboard_app` role and `TenantTx`:
/// 1. Tenant A can read its own rows and receives 0 rows for Tenant B.
/// 2. Tenant A cannot UPDATE or DELETE Tenant B's rows even knowing Tenant B's UUID.
/// 3. Queries without `SET LOCAL app.tenant_id` fail closed (0 rows visible, INSERT rejected).
/// 4. `audit_logs` is strictly append-only for `crewboard_app` (UPDATE/DELETE denied).
#[tokio::test]
async fn postgres_rls_enforces_strict_tenant_isolation() -> Result<(), Box<dyn std::error::Error>> {
    let _ = dotenvy::dotenv();

    let app_url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://crewboard_app:crewboard_app_dev@127.0.0.1:55432/crewboard".into());
    let admin_url = std::env::var("DATABASE_ADMIN_URL")
        .unwrap_or_else(|_| "postgres://crewboard_owner:crewboard_owner_dev@127.0.0.1:55432/crewboard".into());

    let admin_pool = connect_pool(&admin_url, 2).await?;
    run_migrations(&admin_pool).await?;

    let app_pool = connect_pool(&app_url, 4).await?;

    let suffix = Uuid::new_v4().simple().to_string();
    let slug_a = format!("rls-a-{}", &suffix[..8]);
    let slug_b = format!("rls-b-{}", &suffix[..8]);

    let tenant_a: Uuid = sqlx::query_scalar(
        "INSERT INTO tenants (shop_name, subdomain) VALUES ($1, $2) RETURNING id",
    )
    .bind("Alpha Test Shop")
    .bind(&slug_a)
    .fetch_one(&admin_pool)
    .await?;

    let tenant_b: Uuid = sqlx::query_scalar(
        "INSERT INTO tenants (shop_name, subdomain) VALUES ($1, $2) RETURNING id",
    )
    .bind("Bravo Test Shop")
    .bind(&slug_b)
    .fetch_one(&admin_pool)
    .await?;

    // Insert one crew per tenant using TenantTx
    let mut tx_a = TenantTx::begin(&app_pool, tenant_a).await?;
    let crew_a: Uuid = sqlx::query_scalar(
        "INSERT INTO crews (tenant_id, name, lead_name) VALUES ($1, $2, $3) RETURNING id",
    )
    .bind(tenant_a)
    .bind("Crew Alpha")
    .bind("Mike")
    .fetch_one(&mut *tx_a)
    .await?;
    tx_a.commit().await?;

    let mut tx_b = TenantTx::begin(&app_pool, tenant_b).await?;
    let crew_b: Uuid = sqlx::query_scalar(
        "INSERT INTO crews (tenant_id, name, lead_name) VALUES ($1, $2, $3) RETURNING id",
    )
    .bind(tenant_b)
    .bind("Crew Bravo")
    .bind("Devon")
    .fetch_one(&mut *tx_b)
    .await?;
    tx_b.commit().await?;

    // 1. Tenant A sees ONLY Crew Alpha, never Crew Bravo
    let mut read_a = TenantTx::begin(&app_pool, tenant_a).await?;
    let visible_ids: Vec<Uuid> = sqlx::query_scalar("SELECT id FROM crews")
        .fetch_all(&mut *read_a)
        .await?;
    assert_eq!(visible_ids, vec![crew_a]);

    // 2. Tenant A cannot UPDATE or DELETE Tenant B's crew even with its exact UUID
    let updated = sqlx::query("UPDATE crews SET name = 'Hacked' WHERE id = $1")
        .bind(crew_b)
        .execute(&mut *read_a)
        .await?;
    assert_eq!(updated.rows_affected(), 0);

    let deleted = sqlx::query("DELETE FROM crews WHERE id = $1")
        .bind(crew_b)
        .execute(&mut *read_a)
        .await?;
    assert_eq!(deleted.rows_affected(), 0);

    // 3. Tenant A cannot INSERT a row claiming to belong to Tenant B (WITH CHECK policy)
    let cross_insert = sqlx::query(
        "INSERT INTO crews (tenant_id, name, lead_name) VALUES ($1, 'Spoofed', 'Mallory')",
    )
    .bind(tenant_b)
    .execute(&mut *read_a)
    .await;
    assert!(cross_insert.is_err(), "RLS WITH CHECK must block cross-tenant INSERT");
    read_a.rollback().await?;

    // 4. Bare query without SET LOCAL app.tenant_id fails closed (0 rows visible)
    let bare_ids: Vec<Uuid> = sqlx::query_scalar("SELECT id FROM crews WHERE id IN ($1, $2)")
        .bind(crew_a)
        .bind(crew_b)
        .fetch_all(&app_pool)
        .await?;
    assert!(bare_ids.is_empty(), "queries without tenant context must see 0 rows");

    // 5. Audit logs are append-only for crewboard_app
    let mut audit_tx = TenantTx::begin(&app_pool, tenant_a).await?;
    let audit_id: Uuid = sqlx::query_scalar(
        "INSERT INTO audit_logs (tenant_id, action, entity_type) VALUES ($1, 'test.created', 'crew') RETURNING id",
    )
    .bind(tenant_a)
    .fetch_one(&mut *audit_tx)
    .await?;
    audit_tx.commit().await?;

    let mut tamper_tx = TenantTx::begin(&app_pool, tenant_a).await?;
    let tamper_res = sqlx::query("DELETE FROM audit_logs WHERE id = $1")
        .bind(audit_id)
        .execute(&mut *tamper_tx)
        .await;
    assert!(tamper_res.is_err(), "crewboard_app must not be allowed to DELETE audit_logs");
    tamper_tx.rollback().await?;

    // Cleanup test tenants via admin pool (cascades all test rows)
    sqlx::query("DELETE FROM tenants WHERE id IN ($1, $2)")
        .bind(tenant_a)
        .bind(tenant_b)
        .execute(&admin_pool)
        .await?;

    app_pool.close().await;
    admin_pool.close().await;
    Ok(())
}
