//! The usage list carries the API key's name, so an operator can tell which
//! key spent the tokens without looking up an id.

mod common;

use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use llm_gateway_api::{management, AppState};
use serde_json::Value;
use sqlx::PgPool;
use std::sync::Arc;
use tower::ServiceExt;

fn build_app(state: Arc<AppState>) -> axum::Router {
    management::management_router().with_state(state)
}

fn bearer_token(token: &str) -> String {
    format!("Bearer {}", token)
}

async fn seed_usage_record(pool: &PgPool, id: &str, key_id: &str, key_name: &str) {
    sqlx::query(
        "INSERT INTO api_keys (id, name, key_hash, created_at, updated_at) \
         VALUES ($1, $2, 'hash-' || $1, NOW(), NOW()) \
         ON CONFLICT (id) DO NOTHING",
    )
    .bind(key_id)
    .bind(key_name)
    .execute(pool)
    .await
    .unwrap();

    sqlx::query(
        "INSERT INTO usage_records \
         (id, request_id, key_id, model_name, provider_id, channel_id, protocol, \
          input_tokens, output_tokens, cache_read_tokens, cache_creation_tokens, \
          cost, weighted_tokens, created_at) \
         VALUES ($1, 'req-1', $2, 'm', 'p', NULL, 'openai', 10, 20, 0, 0, 5, 30, NOW())",
    )
    .bind(id)
    .bind(key_id)
    .execute(pool)
    .await
    .unwrap();
}

#[sqlx::test(migrator = "llm_gateway_storage::MIGRATOR")]
async fn test_usage_includes_the_api_key_name(pool: PgPool) {
    let app = build_app(common::make_state(pool.clone()));
    let admin = common::make_admin_token();

    seed_usage_record(&pool, "usage-key-name", "key-usage-1", "Production Claude Code").await;

    let resp = app
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/v1/usage?page=1&page_size=20")
                .header("authorization", bearer_token(&admin.token))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    let status = resp.status();
    let body_bytes = to_bytes(resp.into_body(), usize::MAX).await.unwrap();
    let body_str = String::from_utf8_lossy(&body_bytes);
    assert_eq!(status, StatusCode::OK, "body was: {body_str}");

    let body: Value = serde_json::from_str(&body_str).unwrap();
    let item = body["items"]
        .as_array()
        .and_then(|items| items.iter().find(|i| i["id"] == "usage-key-name"))
        .unwrap_or_else(|| panic!("usage-key-name missing from: {body_str}"));

    assert_eq!(item["key_name"], Value::String("Production Claude Code".to_string()));
    assert_eq!(item["key_id"], Value::String("key-usage-1".to_string()));
}
