//! The admin "test channel" endpoint must not hang when the upstream stalls.
//!
//! It used to build its client with `reqwest::Client::new()` — no timeout at
//! all — so an upstream that never answered kept the admin request (and the
//! browser tab behind it) waiting forever. It now uses the same timeout the
//! proxy uses.

mod common;

use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::routing::any;
use axum::Router;

use llm_gateway_api::management::channels::{test_channel, TestChannelQuery};
use llm_gateway_api::{AppState, ChannelRegistry, ResolvedChannel, SystemInfo};
use llm_gateway_auth::create_jwt;
use llm_gateway_ratelimit::RateLimiter;
use llm_gateway_storage::*;

use common::mock_storage::MockStorage;

const JWT_SECRET: &str = "test-jwt-secret";
const CHANNEL_ID: &str = "11111111-1111-1111-1111-111111111111";
const PROVIDER_ID: &str = "22222222-2222-2222-2222-222222222222";
const MODEL_ID: &str = "33333333-3333-3333-3333-333333333333";

struct EmptyRegistry;

#[async_trait::async_trait]
impl ChannelRegistry for EmptyRegistry {
    async fn resolve_by_model(&self, _model: &str) -> Vec<ResolvedChannel> {
        Vec::new()
    }
    async fn resolve(&self, _channel_id: &str) -> Option<ResolvedChannel> {
        None
    }
    async fn reload(&self) {}
    fn disable_channel_model(&self, _channel_id: &str, _model_name: &str, _until: Instant) {}
    fn is_circuit_broken(&self, _channel_id: &str, _model_name: &str) -> bool {
        false
    }
}

/// An upstream that never answers within the test's lifetime.
async fn stalling_upstream() -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let app = Router::new().fallback(any(|| async {
        tokio::time::sleep(Duration::from_secs(30)).await;
        axum::response::Response::new(axum::body::Body::empty())
    }));
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    format!("http://127.0.0.1:{}", port)
}

fn admin_headers() -> HeaderMap {
    let token = create_jwt("admin-1", "admin", JWT_SECRET).unwrap();
    let mut headers = HeaderMap::new();
    headers.insert("authorization", format!("Bearer {}", token).parse().unwrap());
    headers
}

#[tokio::test]
async fn the_channel_test_gives_up_on_a_stalled_upstream() {
    let upstream = stalling_upstream().await;

    let storage = MockStorage::default();
    storage.providers.lock().unwrap().push(Provider {
        id: PROVIDER_ID.to_string(),
        name: "fake".to_string(),
        slug: "fake".to_string(),
        endpoints: Some(serde_json::json!({ "openai": upstream }).to_string()),
        proxy_url: None,
        enabled: true,
        created_at: chrono::Utc::now(),
        updated_at: chrono::Utc::now(),
    });
    storage.channels.lock().unwrap().push(Channel {
        id: CHANNEL_ID.to_string(),
        provider_id: PROVIDER_ID.to_string(),
        name: "fake".to_string(),
        api_key: "upstream-key".to_string(),
        priority: 1,
        pricing_policy_id: None,
        markup_ratio: 10_000,
        rpm_limit: None,
        tpm_limit: None,
        balance: None,
        weight: None,
        enabled: true,
        disabled_until: None,
        available_hours: None,
        created_by: None,
        group_id: None,
        created_at: chrono::Utc::now(),
        updated_at: chrono::Utc::now(),
    });
    storage.channel_models.lock().unwrap().push(ChannelModel {
        id: "cm-1".to_string(),
        channel_id: CHANNEL_ID.to_string(),
        model_id: MODEL_ID.to_string(),
        upstream_model_name: None,
        priority_override: None,
        pricing_policy_id: None,
        markup_ratio: 10_000,
        enabled: true,
        extra_params: None,
        created_at: chrono::Utc::now(),
        updated_at: chrono::Utc::now(),
    });

    let state = Arc::new(AppState {
        storage: Arc::new(storage) as Arc<dyn Storage>,
        rate_limiter: Arc::new(RateLimiter::new(60)),
        jwt_secret: JWT_SECRET.to_string(),
        encryption_key: [0u8; 32],
        nats_publisher: None,
        registry: Arc::new(EmptyRegistry),
        system_info: SystemInfo {
            server_bind_address: "127.0.0.1:0".to_string(),
            database_driver: "memory".to_string(),
            rate_limit_window_secs: 60,
            rate_limit_flush_interval_secs: 30,
            upstream_timeout_secs: 1,
            audit_retention_days: None,
        },
    });

    let started = Instant::now();
    let results = test_channel(
        State(state),
        admin_headers(),
        Path(CHANNEL_ID.to_string()),
        Query(TestChannelQuery {
            endpoint_key: Some("openai".to_string()),
            stream: Some(false),
        }),
    )
    .await
    .expect("the channel test must answer, not hang");

    let elapsed = started.elapsed();
    assert!(
        elapsed < Duration::from_secs(10),
        "the channel test must give up at the configured timeout, took {:?}",
        elapsed
    );

    let result = &results[0];
    assert!(!result.success, "a stalled upstream is not a success");
    assert!(
        result.error.as_deref().unwrap_or("").to_lowercase().contains("timeout")
            || result.error.as_deref().unwrap_or("").to_lowercase().contains("timed out"),
        "the error must say the upstream timed out: {:?}",
        result.error
    );
}
