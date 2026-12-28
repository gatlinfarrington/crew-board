use std::ops::{Deref, DerefMut};

use sqlx::{PgConnection, PgPool, Postgres, Transaction};
use uuid::Uuid;

/// A PostgreSQL transaction guaranteed to have `app.tenant_id` scoped via `set_config(..., true)`
/// (equivalent to `SET LOCAL app.tenant_id = '<uuid>'`).
///
/// Every tenant-owned table enforces PostgreSQL Row-Level Security against `app_current_tenant_id()`,
/// so any query executed through `TenantTx` is strictly isolated to `tenant_id` at the database layer.
pub struct TenantTx<'a> {
    tenant_id: Uuid,
    tx: Transaction<'a, Postgres>,
}

impl<'a> TenantTx<'a> {
    pub async fn begin(pool: &'a PgPool, tenant_id: Uuid) -> Result<Self, sqlx::Error> {
        let mut tx = pool.begin().await?;
        sqlx::query("SELECT set_config('app.tenant_id', $1, true)")
            .bind(tenant_id.to_string())
            .execute(&mut *tx)
            .await?;

        Ok(Self { tenant_id, tx })
    }

    pub fn tenant_id(&self) -> Uuid {
        self.tenant_id
    }

    pub async fn commit(self) -> Result<(), sqlx::Error> {
        self.tx.commit().await
    }

    pub async fn rollback(self) -> Result<(), sqlx::Error> {
        self.tx.rollback().await
    }
}

impl Deref for TenantTx<'_> {
    type Target = PgConnection;

    fn deref(&self) -> &Self::Target {
        &self.tx
    }
}

impl DerefMut for TenantTx<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.tx
    }
}
