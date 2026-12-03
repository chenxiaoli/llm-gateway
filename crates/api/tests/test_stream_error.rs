mod common;

use axum::body::{to_bytes, Body};
use axum::http::{Request, StatusCode};
use axum::routing::post;
use common::make_state_with_registry;
use llm_gateway_api::proxy;
use llm_gateway_api::{ChannelRegistry, ResolvedChannel};
use llm_gateway_auth::hash_api_key;
use llm_gateway_storage::{ApiKey, Model};
use sqlx::PgPool;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tower::ServiceExt;
use uuid::Uuid;

/// Registry that records circuit-break calls so tests can assert that an
/// in-stream error was detected (the same `saw_error` flag drives the audit
/// status and the RouteAttempt error message).
struct RecordingRegistry {
    channel: ResolvedChannel,
    disables: Mutex<Vec<(String, String)>>,
}

#[async_trait::async_trait]
impl ChannelRegistry for RecordingRegistry {
    async fn resolve(&self, channel_id: &str) -> Option<ResolvedChannel> {
        if self.channel.channel_id.to_string() == channel_id {
            Some(self.channel.clone())
        } else {
            None
        }
    }
    async fn resolve_by_model(&self, model: &str) -> Vec<ResolvedChannel> {
        if self.channel.model_overrides.contains_key(&model.to_lowercase()) {
            vec![self.channel.clone()]
        } else {
            Vec::new()
        }
    }
    async fn reload(&self) {}
    fn disable_channel_model(&self, channel_id: &str, model_name: &str, _until: std::time::Instant) {
        self.disables
            .lock()
            .unwrap()
            .push((channel_id.to_string(), model_name.to_string()));
    }
    fn is_circuit_broken(&self, _channel_id: &str, _model_name: &str) -> bool {
        false
    }
}

/// Mock upstream answering HTTP 200 with an SSE stream whose first data
/// payload is a z.ai-style error object (no `event: error` line), then the
/// stream closes without [DONE].
async fn spawn_zai_style_error_stream_upstream() -> String {
    use axum::routing::post;

    let app = axum::Router::new().route(
        "/v1/chat/completions",
        post(|| async move {
            axum::http::Response::builder()
                .status(StatusCode::OK)
                .header("content-type", "text/event-stream")
                .body(Body::from(
                    "data: {\"error\":{\"code\":\"1302\",\"message\":\"Insufficient balance\"}}\n\n",
                ))
                .unwrap()
        }),
    );

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    format!("http://{}/v1", addr)
}

async fn seed(pool: &PgPool) -> (Arc<llm_gateway_api::AppState>, Arc<RecordingRegistry>) {
    let base_url = spawn_zai_style_error_stream_upstream().await;

    let channel = ResolvedChannel {
        channel_id: Uuid::new_v4(),
        provider_id: "prov-zai".into(),
        name: "zai-mock".into(),
        endpoint_openai: Some(base_url.clone()),
        endpoint_anthropic: None,
        upstream_api_key: "sk-mock".into(),
        adapter: proxy::ProxyProtocol::OpenAI,
        timeout_ms: 30_000,
        priority: 1,
        weight: None,
        model_overrides: HashMap::from([(
            "stream-model".to_lowercase(),
            proxy::ChannelModelEnriched {
                upstream_model_name: None,
                pricing_policy_id: None,
                markup_ratio: 0,
                extra_params: None,
            },
        )]),
        proxy_url: None,
        group_id: None,
        available_hours: None,
    };

    let registry = Arc::new(RecordingRegistry {
        channel: channel.clone(),
        disables: Mutex::new(Vec::new()),
    });
    let state = make_state_with_registry(pool.clone(), registry.clone());

    state
        .storage
        .create_model(&Model {
            id: Uuid::new_v4().to_string(),
            name: "stream-model".into(),
            model_type: None,
            pricing_policy_id: None,
            created_at: chrono::Utc::now(),
        })
        .await
        .unwrap();

    state
        .storage
        .create_key(&ApiKey {
            id: Uuid::new_v4().to_string(),
            name: "test-stream-key".into(),
            key_hash: hash_api_key("sk-test-stream"),
            key_prefix: Some("sk-test".into()),
            rate_limit: None,
            budget_monthly: None,
            enabled: true,
            created_by: None,
            model_fallback_id: None,
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
        })
        .await
        .unwrap();

    (state, registry)
}

/// Regression (z.ai): upstream answers HTTP 200 but the SSE stream carries a
/// data-only error payload `data: {"error":{...}}`. The gateway must detect
/// it — circuit-break the (channel, model) pair. The same `saw_error` flag
/// drives the audit dispatch, which must no longer record status 200.
#[sqlx::test(migrator = "llm_gateway_storage::MIGRATOR")]
async fn stream_data_only_error_is_detected_and_circuit_breaks(pool: PgPool) {
    let (state, registry) = seed(&pool).await;
    let app = axum::Router::new()
        .route("/v1/chat/completions", post(proxy::proxy_with_protocol))
        .with_state(state.clone());

    let resp = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/v1/chat/completions")
                .header("authorization", "Bearer sk-test-stream")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "model": "stream-model",
                        "stream": true,
                        "messages": [{"role": "user", "content": "hi"}]
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();

    // The HTTP status is already committed as 200 — the error event itself is
    // forwarded to the client unchanged (passthrough behavior).
    assert_eq!(resp.status(), StatusCode::OK);
    let bytes = to_bytes(resp.into_body(), usize::MAX).await.unwrap();
    let text = String::from_utf8_lossy(&bytes);
    assert!(
        text.contains("\"error\"") && text.contains("1302"),
        "client should receive the upstream error event, got: {}",
        text
    );

    // process_sse_stream runs in a spawned task — poll for the circuit-break
    // call that proves the data-only error was detected (saw_error = true).
    for _ in 0..40 {
        let calls = registry.disables.lock().unwrap().clone();
        if !calls.is_empty() {
            assert_eq!(
                calls[0].1, "stream-model",
                "circuit-break should target the streamed model"
            );
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    panic!("data-only SSE error was not detected — no circuit-break call recorded");
}
