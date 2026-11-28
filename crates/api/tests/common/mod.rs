pub mod mock_storage;

use llm_gateway_storage::postgres::PostgresStorage;
use llm_gateway_storage::Storage;
use llm_gateway_auth::create_jwt;
use llm_gateway_api::{AppState, ChannelRegistry, ResolvedChannel, SystemInfo};
use llm_gateway_ratelimit::RateLimiter;
use sqlx::postgres::PgPool;
use std::sync::Arc;

pub struct MockChannelRegistry;

#[async_trait::async_trait]
impl ChannelRegistry for MockChannelRegistry {
    async fn resolve(&self, _channel_id: &str) -> Option<ResolvedChannel> {
        None
    }
    async fn resolve_by_model(&self, _model: &str) -> Vec<ResolvedChannel> {
        Vec::new()
    }
    async fn reload(&self) {}
    fn disable_channel_model(&self, _channel_id: &str, _model_name: &str, _until: std::time::Instant) {}
    fn is_circuit_broken(&self, _channel_id: &str, _model_name: &str) -> bool { false }
}

pub const TEST_JWT_SECRET: &str = "test-jwt-secret";

#[allow(dead_code)]
pub struct TestUser {
    #[allow(dead_code)]
    pub id: String,
    #[allow(dead_code)]
    pub username: String,
    #[allow(dead_code)]
    pub role: String,
    pub token: String,
}

pub fn make_state_with_registry(
    pool: PgPool,
    registry: Arc<dyn ChannelRegistry>,
) -> Arc<AppState> {
    let db = PostgresStorage::from_pool(pool);
    Arc::new(AppState {
        storage: Arc::new(db) as Arc<dyn Storage>,
        rate_limiter: Arc::new(RateLimiter::new(60)),
        jwt_secret: TEST_JWT_SECRET.to_string(),
        encryption_key: [0u8; 32],
        nats_publisher: None,
        registry,
        system_info: SystemInfo {
            server_bind_address: "0.0.0.0:8080".to_string(),
            database_driver: "postgres".to_string(),
            rate_limit_window_secs: 60,
            rate_limit_flush_interval_secs: 30,
            upstream_timeout_secs: 30,
            audit_retention_days: Some(90),
        },
    })
}

pub fn make_state(pool: PgPool) -> Arc<AppState> {
    make_state_with_registry(pool, Arc::new(MockChannelRegistry))
}

#[allow(dead_code)]
pub fn make_admin_token() -> TestUser {
    let id = "admin-1".to_string();
    let token = create_jwt(&id, "admin", TEST_JWT_SECRET).unwrap();
    TestUser {
        id,
        username: "admin".to_string(),
        role: "admin".to_string(),
        token,
    }
}

#[allow(dead_code)]
pub fn make_user_token(user_id: &str) -> TestUser {
    let token = create_jwt(user_id, "user", TEST_JWT_SECRET).unwrap();
    TestUser {
        id: user_id.to_string(),
        username: "testuser".to_string(),
        role: "user".to_string(),
        token,
    }
}

/// Registry that resolves channels from a fixed list (by id and by model override).
pub struct StaticRegistry(pub Vec<ResolvedChannel>);

#[async_trait::async_trait]
impl ChannelRegistry for StaticRegistry {
    async fn resolve(&self, channel_id: &str) -> Option<ResolvedChannel> {
        self.0.iter().find(|c| c.channel_id.to_string() == channel_id).cloned()
    }
    async fn resolve_by_model(&self, model: &str) -> Vec<ResolvedChannel> {
        self.0
            .iter()
            .filter(|c| c.model_overrides.contains_key(&model.to_lowercase()))
            .cloned()
            .collect()
    }
    async fn reload(&self) {}
    fn disable_channel_model(&self, _channel_id: &str, _model_name: &str, _until: std::time::Instant) {}
    fn is_circuit_broken(&self, _channel_id: &str, _model_name: &str) -> bool { false }
}

/// Spawns a local axum server mimicking an OpenAI-compatible /v1/responses upstream.
/// Returns the base URL (e.g. http://127.0.0.1:PORT) — endpoints live under /v1.
pub async fn spawn_mock_upstream() -> String {
    use axum::response::IntoResponse as _;
    use axum::routing::{get, post};

    let app = axum::Router::new()
        .route(
            "/v1/responses",
            post(|body: axum::body::Bytes| async move {
                let is_stream = serde_json::from_slice::<serde_json::Value>(&body)
                    .ok()
                    .and_then(|v| v.get("stream").and_then(|s| s.as_bool()))
                    .unwrap_or(false);
                if is_stream {
                    let sse = "event: response.created\n\
                               data: {\"type\":\"response.created\",\"response\":{\"id\":\"resp_mock_stream\"}}\n\n\
                               event: response.completed\n\
                               data: {\"type\":\"response.completed\",\"response\":{\"id\":\"resp_mock_stream\",\"usage\":{\"input_tokens\":100,\"output_tokens\":50,\"input_tokens_details\":{\"cached_tokens\":20}}}}\n\n";
                    axum::http::Response::builder()
                        .status(200)
                        .header("content-type", "text/event-stream")
                        .body(axum::body::Body::from(sse))
                        .unwrap()
                } else {
                    axum::Json(serde_json::json!({
                        "id": "resp_mock_123",
                        "object": "response",
                        "model": "gpt-4o",
                        "usage": {
                            "input_tokens": 100,
                            "input_tokens_details": {"cached_tokens": 20},
                            "output_tokens": 50,
                            "total_tokens": 150
                        }
                    }))
                    .into_response()
                }
            }),
        )
        .route(
            "/v1/responses/{id}",
            get(|axum::extract::Path(id): axum::extract::Path<String>| async move {
                axum::Json(serde_json::json!({"id": id, "object": "response", "status": "completed"}))
            })
            .delete(|| async move { axum::http::StatusCode::NO_CONTENT }),
        )
        .route(
            "/v1/responses/{id}/cancel",
            post(|axum::extract::Path(id): axum::extract::Path<String>| async move {
                axum::Json(serde_json::json!({"id": id, "object": "response", "status": "cancelled"}))
            }),
        );

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    format!("http://{}", addr)
}
