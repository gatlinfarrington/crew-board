use std::{convert::Infallible, time::Duration};

use axum::{
    extract::State,
    http::{HeaderMap, HeaderName, HeaderValue, header},
    response::{
        IntoResponse,
        sse::{Event, KeepAlive, Sse},
    },
};
use tokio_stream::{StreamExt, wrappers::BroadcastStream};

use crate::{AppState, auth::session::AuthSession, events::SseDispatchPayload};

#[utoipa::path(
    get,
    path = "/api/v1/events",
    tag = "Events",
    responses(
        (status = 200, description = "Server-Sent Events stream of tenant-scoped dispatch updates", content_type = "text/event-stream"),
        (status = 401, description = "Not authenticated", body = crate::error::ProblemDetails)
    )
)]
pub async fn stream_events(
    State(state): State<AppState>,
    session: AuthSession,
) -> impl IntoResponse {
    let tenant_id = session.tenant.id;
    let rx = state.events.subscribe();

    let stream = BroadcastStream::new(rx).filter_map(move |msg| {
        let Ok(event) = msg else {
            return None;
        };
        if event.tenant_id != tenant_id {
            return None;
        }
        let payload = SseDispatchPayload {
            kind: event.kind.clone(),
            entity_id: event.entity_id,
            occurred_at: event.occurred_at,
        };
        let sse_event = match Event::default().event(event.kind).json_data(payload) {
            Ok(ev) => ev,
            Err(_) => return None,
        };
        Some(Ok::<Event, Infallible>(sse_event))
    });

    let sse = Sse::new(stream).keep_alive(
        KeepAlive::new()
            .interval(Duration::from_secs(25))
            .text("keep-alive"),
    );

    let mut headers = HeaderMap::new();
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-cache, no-transform"),
    );
    headers.insert(
        HeaderName::from_static("x-accel-buffering"),
        HeaderValue::from_static("no"),
    );

    (headers, sse)
}
