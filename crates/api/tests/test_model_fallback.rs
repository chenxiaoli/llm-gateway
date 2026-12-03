mod common;

use axum::body::{to_bytes, Body};
use axum::http::{Request, StatusCode};
use axum::routing::post;
use common::{make_state_with_registry, StaticRegistry};
use llm_gateway_api::proxy;
use llm_gateway_api::ResolvedChannel;
use llm_gateway_auth::hash_api_key;
use llm_gateway_storage::{
    ApiKey, Model, ModelFallbackConfig, ModelFallbackGroup,
};
use sqlx::PgPool;
use std::collections::HashMap;
use std::sync::Arc;
use tower::ServiceExt;
use uuid::Uuid;

fn build_app(state: Arc<llm_gateway_api::AppState>) -> axum::Router {
    axum::Router::new()
        .route("/v1/chat/completions", post(proxy::proxy_with_protocol))
        .with_state(state)
}

/// Spawn a mock OpenAI-compatible upstream that returns 403 for requests
/// whose body has `"model":"model-a"` and 200 for requests with `"model":"model-b"`.
async fn spawn_branching_mock_upstream() -> String {
    use axum::routing::post;

    let app = axum::Router::new().route(
        "/v1/chat/completions",
        post(|body: axum::body::Bytes| async move {
            let parsed: serde_json::Value =
                serde_json::from_slice(&body).unwrap_or(serde_json::Value::Null);
            let model = parsed
                .get("model")
                .and_then(|m| m.as_str())
                .unwrap_or("");
            if model == "model-a" {
                axum::http::Response::builder()
                    .status(StatusCode::FORBIDDEN)
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"error":{"code":"SUBSCRIPTION_NOT_FOUND","message":"No active subscription"}}"#,
                    ))
                    .unwrap()
            } else if model == "model-b" {
                axum::http::Response::builder()
                    .status(StatusCode::OK)
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"id":"chatcmpl-success","object":"chat.completion","model":"model-b","choices":[]}"#,
                    ))
                    .unwrap()
            } else {
                axum::http::Response::builder()
                    .status(StatusCode::INTERNAL_SERVER_ERROR)
                    .body(Body::from("unexpected model in test"))
                    .unwrap()
            }
        }),
    );

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    format!("http://{}/v1", addr)
}

/// Seed: v1.x has no channel, but the StaticRegistry exposes one channel each
/// for model-a (priority 1) and model-b (priority 2). Both share the same
/// branching mock upstream. Fallback group contains all three models so the
/// proxy must iterate: v1.x → model-a → model-b.
async fn seed(pool: &PgPool) -> Arc<llm_gateway_api::AppState> {
    let base_url = spawn_branching_mock_upstream().await;

    let channel_a = ResolvedChannel {
        channel_id: Uuid::new_v4(),
        provider_id: "prov-mock-a".into(),
        name: "mock-a".into(),
        endpoint_openai: Some(base_url.clone()),
        endpoint_anthropic: None,
        upstream_api_key: "sk-mock-a".into(),
        adapter: proxy::ProxyProtocol::OpenAI,
        timeout_ms: 30_000,
        priority: 1,
        weight: None,
        model_overrides: HashMap::from([(
            "model-a".to_lowercase(),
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
    let channel_b = ResolvedChannel {
        channel_id: Uuid::new_v4(),
        provider_id: "prov-mock-b".into(),
        name: "mock-b".into(),
        endpoint_openai: Some(base_url.clone()),
        endpoint_anthropic: None,
        upstream_api_key: "sk-mock-b".into(),
        adapter: proxy::ProxyProtocol::OpenAI,
        timeout_ms: 30_000,
        priority: 2,
        weight: None,
        model_overrides: HashMap::from([(
            "model-b".to_lowercase(),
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
    let state = make_state_with_registry(
        pool.clone(),
        Arc::new(StaticRegistry(vec![channel_a, channel_b])),
    );

    for name in ["v1.x", "model-a", "model-b"] {
        state
            .storage
            .create_model(&Model {
                id: Uuid::new_v4().to_string(),
                name: name.into(),
                model_type: None,
                pricing_policy_id: None,
                created_at: chrono::Utc::now(),
            })
            .await
            .unwrap();
    }

    let fallback = state
        .storage
        .create_model_fallback(&ModelFallbackConfig {
            id: "fb-1".into(),
            name: "v1.x fallback".into(),
            config: vec![ModelFallbackGroup {
                models: vec![
                    "v1.x".into(),
                    "model-a".into(),
                    "model-b".into(),
                ],
                priorities: vec![1, 2, 3],
            }],
            created_by: None,
            created_at: chrono::Utc::now(),
        })
        .await
        .unwrap();

    state
        .storage
        .create_key(&ApiKey {
            id: Uuid::new_v4().to_string(),
            name: "test-fallback-key".into(),
            key_hash: hash_api_key("sk-test-fallback"),
            key_prefix: Some("sk-test".into()),
            rate_limit: None,
            budget_monthly: None,
            enabled: true,
            created_by: None,
            model_fallback_id: Some(fallback.id),
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
        })
        .await
        .unwrap();

    state
}

/// Regression: when a fallback model returns 4xx, the proxy MUST continue
/// to the next model in the fallback chain rather than returning the 4xx
/// to the client. Reproduces the user-reported scenario:
/// fallback chain [v1.x, model-a, model-b] where model-a's upstream
/// returns 403 SUBSCRIPTION_NOT_FOUND. The proxy must reach model-b.
#[sqlx::test(migrator = "llm_gateway_storage::MIGRATOR")]
async fn fallback_continues_past_4xx_to_next_model(pool: PgPool) {
    let state = seed(&pool).await;
    let app = build_app(state.clone());

    let resp = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/v1/chat/completions")
                .header("authorization", "Bearer sk-test-fallback")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "model": "v1.x",
                        "messages": [{"role": "user", "content": "hi"}]
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(
        resp.status(),
        StatusCode::OK,
        "expected fallback to reach model-b; got {}",
        resp.status()
    );
    let bytes = to_bytes(resp.into_body(), usize::MAX).await.unwrap();
    let v: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(v["id"], serde_json::json!("chatcmpl-success"));
    assert_eq!(v["model"], serde_json::json!("model-b"));
}
