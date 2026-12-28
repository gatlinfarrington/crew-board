use serde_json::Value;
use uuid::Uuid;

use crate::{db::tenant_tx::TenantTx, error::AppError};

/// Appends an immutable record to `audit_logs` within the active tenant transaction.
/// Note: `crewboard_app` has `UPDATE` and `DELETE` revoked on `audit_logs`.
pub async fn record(
    tx: &mut TenantTx<'_>,
    actor_user_id: Option<Uuid>,
    action: &str,
    entity_type: &str,
    entity_id: Option<Uuid>,
    metadata: Value,
) -> Result<(), AppError> {
    sqlx::query(
        "INSERT INTO audit_logs (tenant_id, actor_user_id, action, entity_type, entity_id, metadata)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(tx.tenant_id())
    .bind(actor_user_id)
    .bind(action)
    .bind(entity_type)
    .bind(entity_id)
    .bind(sqlx::types::Json(metadata))
    .execute(&mut **tx)
    .await?;

    Ok(())
}
