mod common;

use axum::body::{to_bytes, Body};
use axum::http::{Request, StatusCode};
use axum::routing::post;
use common::{make_state_with_registry, spawn_mock_upstream, StaticRegistry};
use llm_gateway_auth::hash_api_key;
use llm_gateway_api::proxy;
use llm_gateway_api::ResolvedChannel;
use llm_gateway_storage::{ApiKey, Model};
use sqlx::PgPool;
use std::collections::HashMap;
use std::sync::Arc;
use tower::ServiceExt;
use uuid::Uuid;

fn build_app(state: Arc<llm_gateway_api::AppState>) -> axum::Router {
    axum::Router::new()
        .route("/v1/responses", post(proxy::responses))
        .route(
            "/v1/responses/{id}",
            axum::routing::get(proxy::responses_detail).delete(proxy::responses_delete),
        )
        .route("/v1/responses/{id}/cancel", post(proxy::responses_cancel))
        .with_state(state)
}

async fn seed(pool: &PgPool) -> (Arc<llm_gateway_api::AppState>, String) {
    let base_url = spawn_mock_upstream().await;
    let channel_id = Uuid::new_v4();
    let channel = ResolvedChannel {
        channel_id,
        provider_id: "prov-mock".into(),
        name: "mock-openai".into(),
        endpoint_openai: Some(format!("{}/v1", base_url)),
        endpoint_anthropic: None,
        upstream_api_key: "sk-mock".into(),
        adapter: proxy::ProxyProtocol::OpenaiResponses,
        timeout_ms: 30_000,
        priority: 1,
        weight: None,
        model_overrides: HashMap::from([(
            "gpt-4o".to_lowercase(),
            proxy::ChannelModelEnriched {
                upstream_model_name: None,
                pricing_policy_id: None,
                markup_ratio: 10_000,
                extra_params: None,
            },
        )]),
        proxy_url: None,
        group_id: None,
        available_hours: None,
    };
    let state = make_state_with_registry(pool.clone(), Arc::new(StaticRegistry(vec![channel])));

    state.storage.create_model(&Model {
        id: Uuid::new_v4().to_string(),
        name: "gpt-4o".into(),
        model_type: None,
        pricing_policy_id: None,
        created_at: chrono::Utc::now(),
    }).await.unwrap();

    state.storage.create_key(&ApiKey {
        id: Uuid::new_v4().to_string(),
        name: "test-key".into(),
        key_hash: hash_api_key("sk-test-responses"),
        key_prefix: Some("sk-test".into()),
        rate_limit: None,
        budget_monthly: None,
        enabled: true,
        created_by: None,
        model_fallback_id: None,
        created_at: chrono::Utc::now(),
        updated_at: chrono::Utc::now(),
    }).await.unwrap();

    (state, channel_id.to_string())
}

#[sqlx::test(migrator = "llm_gateway_storage::MIGRATOR")]
async fn post_responses_non_stream_writes_mapping(pool: PgPool) {
    let (state, _channel_id) = seed(&pool).await;
    let app = build_app(state.clone());

    let resp = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/v1/responses")
                .header("authorization", "Bearer sk-test-responses")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({"model": "gpt-4o", "input": "Hello"}).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let bytes = to_bytes(resp.into_body(), usize::MAX).await.unwrap();
    let v: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(v["id"], serde_json::json!("resp_mock_123"));

    let mapping = state.storage.get_response_mapping("resp_mock_123").await.unwrap().unwrap();
    assert_eq!(mapping.model_name.as_deref(), Some("gpt-4o"));
}

#[sqlx::test(migrator = "llm_gateway_storage::MIGRATOR")]
async fn post_responses_stream_forwards_sse_and_writes_mapping(pool: PgPool) {
    let (state, _channel_id) = seed(&pool).await;
    let app = build_app(state.clone());

    let resp = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/v1/responses")
                .header("authorization", "Bearer sk-test-responses")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({"model": "gpt-4o", "input": "Hello", "stream": true}).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let bytes = to_bytes(resp.into_body(), usize::MAX).await.unwrap();
    let text = String::from_utf8_lossy(&bytes);
    assert!(text.contains("response.created"));
    assert!(text.contains("response.completed"));
    assert!(text.contains("resp_mock_stream"));

    // process_sse_stream runs in a spawned task; poll for the mapping
    for _ in 0..40 {
        if state.storage.get_response_mapping("resp_mock_stream").await.unwrap().is_some() {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    panic!("response mapping was not written after stream completed");
}

#[sqlx::test(migrator = "llm_gateway_storage::MIGRATOR")]
async fn get_response_detail_routes_to_mock_upstream(pool: PgPool) {
    let (state, channel_id) = seed(&pool).await;
    state.storage.insert_response_mapping(&llm_gateway_storage::ResponseMapping {
        response_id: "resp_mock_123".into(),
        channel_id,
        model_name: Some("gpt-4o".into()),
        key_id: None,
        created_at: None,
    }).await.unwrap();

    let app = build_app(state.clone());
    let resp = app
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/v1/responses/resp_mock_123")
                .header("authorization", "Bearer sk-test-responses")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let bytes = to_bytes(resp.into_body(), usize::MAX).await.unwrap();
    let v: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(v["id"], serde_json::json!("resp_mock_123"));
    assert_eq!(v["status"], serde_json::json!("completed"));
}

#[sqlx::test(migrator = "llm_gateway_storage::MIGRATOR")]
async fn cancel_response_routes_to_mock_upstream(pool: PgPool) {
    let (state, channel_id) = seed(&pool).await;
    state.storage.insert_response_mapping(&llm_gateway_storage::ResponseMapping {
        response_id: "resp_mock_123".into(),
        channel_id,
        model_name: Some("gpt-4o".into()),
        key_id: None,
        created_at: None,
    }).await.unwrap();

    let app = build_app(state.clone());
    let resp = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/v1/responses/resp_mock_123/cancel")
                .header("authorization", "Bearer sk-test-responses")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let bytes = to_bytes(resp.into_body(), usize::MAX).await.unwrap();
    let v: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(v["status"], serde_json::json!("cancelled"));
}

#[sqlx::test(migrator = "llm_gateway_storage::MIGRATOR")]
async fn delete_response_removes_mapping(pool: PgPool) {
    let (state, channel_id) = seed(&pool).await;
    state.storage.insert_response_mapping(&llm_gateway_storage::ResponseMapping {
        response_id: "resp_mock_123".into(),
        channel_id,
        model_name: None,
        key_id: None,
        created_at: None,
    }).await.unwrap();

    let app = build_app(state.clone());
    let resp = app
        .oneshot(
            Request::builder()
                .method("DELETE")
                .uri("/v1/responses/resp_mock_123")
                .header("authorization", "Bearer sk-test-responses")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::NO_CONTENT);
    assert!(state.storage.get_response_mapping("resp_mock_123").await.unwrap().is_none());
}

#[sqlx::test(migrator = "llm_gateway_storage::MIGRATOR")]
async fn get_unknown_response_returns_404(pool: PgPool) {
    let (state, _channel_id) = seed(&pool).await;
    let app = build_app(state);

    let resp = app
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/v1/responses/resp_does_not_exist")
                .header("authorization", "Bearer sk-test-responses")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::NOT_FOUND);
}

#[sqlx::test(migrator = "llm_gateway_storage::MIGRATOR")]
async fn invalid_response_id_returns_400(pool: PgPool) {
    let (state, _channel_id) = seed(&pool).await;
    let app = build_app(state);

    let resp = app
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/v1/responses/bad%20id%21")
                .header("authorization", "Bearer sk-test-responses")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
}

#[sqlx::test(migrator = "llm_gateway_storage::MIGRATOR")]
async fn aux_endpoint_rejects_wrong_owner(pool: PgPool) {
    let (state, channel_id) = seed(&pool).await;

    let other_key = state.storage.create_key(&ApiKey {
        id: Uuid::new_v4().to_string(),
        name: "other-key".into(),
        key_hash: hash_api_key("sk-test-other"),
        key_prefix: Some("sk-test-oth".into()),
        rate_limit: None,
        budget_monthly: None,
        enabled: true,
        created_by: None,
        model_fallback_id: None,
        created_at: chrono::Utc::now(),
        updated_at: chrono::Utc::now(),
    }).await.unwrap();

    state.storage.insert_response_mapping(&llm_gateway_storage::ResponseMapping {
        response_id: "resp_owned".into(),
        channel_id,
        model_name: Some("gpt-4o".into()),
        key_id: Some(other_key.id.clone()),
        created_at: None,
    }).await.unwrap();

    let app = build_app(state.clone());

    // Non-owner key gets 404 (no existence oracle)
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/v1/responses/resp_owned")
                .header("authorization", "Bearer sk-test-responses")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::NOT_FOUND);

    // Owner key gets 200 with the response body
    let resp = app
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/v1/responses/resp_owned")
                .header("authorization", "Bearer sk-test-other")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let bytes = to_bytes(resp.into_body(), usize::MAX).await.unwrap();
    let v: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(v["id"], serde_json::json!("resp_owned"));
}

#[sqlx::test(migrator = "llm_gateway_storage::MIGRATOR")]
async fn disabled_key_gets_403(pool: PgPool) {
    let (state, _channel_id) = seed(&pool).await;
    let app = build_app(state.clone());

    let mut key = state.storage
        .get_key_by_hash(&hash_api_key("sk-test-responses"))
        .await
        .unwrap()
        .unwrap();
    key.enabled = false;
    state.storage.update_key(&key).await.unwrap();

    let resp = app
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/v1/responses/resp_mock_123")
                .header("authorization", "Bearer sk-test-responses")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::FORBIDDEN);
}

#[sqlx::test(migrator = "llm_gateway_storage::MIGRATOR")]
async fn aux_endpoint_requires_auth(pool: PgPool) {
    let (state, _channel_id) = seed(&pool).await;
    let app = build_app(state);

    let resp = app
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/v1/responses/resp_mock_123")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
}
