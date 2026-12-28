use std::{
    collections::{HashMap, VecDeque},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::postgres::PgListener;
use tokio::{sync::broadcast, task::AbortHandle};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{db::tenant_tx::TenantTx, error::AppError};

pub const DISPATCH_CHANNEL: &str = "crewboard_dispatch_events";

/// Compact, PII-free and finance-free dispatch event broadcast over PostgreSQL LISTEN/NOTIFY
/// and fanned out to authenticated SSE clients scoped strictly by `tenant_id`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DispatchEvent {
    pub tenant_id: Uuid,
    pub kind: String,
    pub entity_id: Uuid,
    pub occurred_at: DateTime<Utc>,
}

/// Public SSE payload emitted to clients (omits internal fields and never carries financials).
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SseDispatchPayload {
    pub kind: String,
    pub entity_id: Uuid,
    pub occurred_at: DateTime<Utc>,
}

struct AbortOnDrop(AbortHandle);

impl Drop for AbortOnDrop {
    fn drop(&mut self) {
        self.0.abort();
    }
}

#[derive(Clone)]
pub struct EventBus {
    tx: broadcast::Sender<DispatchEvent>,
    listener_guard: Arc<Mutex<Option<AbortOnDrop>>>,
}

impl Default for EventBus {
    fn default() -> Self {
        Self::new()
    }
}

impl EventBus {
    pub fn new() -> Self {
        let (tx, _) = broadcast::channel(512);
        Self {
            tx,
            listener_guard: Arc::new(Mutex::new(None)),
        }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<DispatchEvent> {
        self.tx.subscribe()
    }

    /// Spawns a background PostgreSQL `LISTEN crewboard_dispatch_events` task using a dedicated
    /// connection outside the query pool so closing the query pool never hangs. The task aborts
    /// cleanly when the final `EventBus` clone is dropped.
    pub fn start_pg_listener(&self, database_url: String) {
        let tx = self.tx.clone();
        let handle = tokio::spawn(async move {
            loop {
                match PgListener::connect(&database_url).await {
                    Ok(mut listener) => {
                        if let Err(err) = listener.listen(DISPATCH_CHANNEL).await {
                            tracing::warn!(error = %err, "failed to LISTEN on dispatch channel");
                            tokio::time::sleep(Duration::from_secs(2)).await;
                            continue;
                        }
                        tracing::debug!(channel = DISPATCH_CHANNEL, "PostgreSQL LISTEN active");
                        loop {
                            match listener.recv().await {
                                Ok(notification) => {
                                    match serde_json::from_str::<DispatchEvent>(
                                        notification.payload(),
                                    ) {
                                        Ok(event) => {
                                            let _ = tx.send(event);
                                        }
                                        Err(err) => {
                                            tracing::warn!(
                                                error = %err,
                                                "discarded malformed dispatch notification"
                                            );
                                        }
                                    }
                                }
                                Err(err) => {
                                    tracing::warn!(
                                        error = %err,
                                        "PostgreSQL LISTEN connection dropped; reconnecting"
                                    );
                                    break;
                                }
                            }
                        }
                    }
                    Err(err) => {
                        tracing::warn!(
                            error = %err,
                            "unable to open PostgreSQL LISTEN connection; retrying"
                        );
                    }
                }
                tokio::time::sleep(Duration::from_secs(2)).await;
            }
        });

        if let Ok(mut guard) = self.listener_guard.lock() {
            *guard = Some(AbortOnDrop(handle.abort_handle()));
        }
    }
}

/// Emits a transactional `pg_notify('crewboard_dispatch_events', ...)` inside an active `TenantTx`.
/// PostgreSQL guarantees the notification is delivered ONLY after the transaction commits.
pub async fn notify(
    tx: &mut TenantTx<'_>,
    kind: &str,
    entity_id: Uuid,
) -> Result<(), AppError> {
    let event = DispatchEvent {
        tenant_id: tx.tenant_id(),
        kind: kind.to_owned(),
        entity_id,
        occurred_at: Utc::now(),
    };
    let payload = serde_json::to_string(&event)
        .map_err(|e| AppError::Internal(format!("failed to serialize dispatch event: {e}")))?;

    sqlx::query("SELECT pg_notify($1, $2)")
        .bind(DISPATCH_CHANNEL)
        .bind(payload)
        .execute(&mut **tx)
        .await?;

    Ok(())
}

type RateBuckets = HashMap<(Uuid, String), VecDeque<Instant>>;

/// Lightweight in-memory sliding-window rate limiter keyed by `(tenant_id, client_ip)`
/// protecting public unauthenticated portal endpoints against spam/abuse.
#[derive(Clone)]
pub struct PublicRateLimiter {
    max_requests: usize,
    window: Duration,
    buckets: Arc<Mutex<RateBuckets>>,
}

impl PublicRateLimiter {
    pub fn new(max_requests: usize, window: Duration) -> Self {
        Self {
            max_requests,
            window,
            buckets: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn check_and_record(&self, tenant_id: Uuid, client_key: &str) -> Result<(), AppError> {
        let now = Instant::now();
        let mut map = self
            .buckets
            .lock()
            .map_err(|_| AppError::Internal("rate limiter mutex poisoned".into()))?;

        // Bound memory if many unique IPs hit the endpoint
        if map.len() > 10_000 {
            let window = self.window;
            map.retain(|_, q| {
                while let Some(&front) = q.front() {
                    if now.duration_since(front) > window {
                        q.pop_front();
                    } else {
                        break;
                    }
                }
                !q.is_empty()
            });
        }

        let entry = map
            .entry((tenant_id, client_key.to_owned()))
            .or_default();

        while let Some(&front) = entry.front() {
            if now.duration_since(front) > self.window {
                entry.pop_front();
            } else {
                break;
            }
        }

        if entry.len() >= self.max_requests {
            return Err(AppError::TooManyRequests(
                "Too many requests submitted from this network. Please wait a few minutes and try again."
                    .into(),
            ));
        }

        entry.push_back(now);
        Ok(())
    }
}
