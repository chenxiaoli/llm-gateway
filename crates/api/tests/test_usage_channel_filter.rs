//! The usage list can be filtered by the channel that served the request,
//! so an operator can see what one upstream channel cost them.

use llm_gateway_storage::postgres::PostgresStorage;
use llm_gateway_storage::{Storage, UsageFilter};
use sqlx::PgPool;

async fn seed_provider(pool: &PgPool, id: &str) {
    sqlx::query(
        "INSERT INTO providers (id, name, slug, created_at, updated_at) \
         VALUES ($1, $1, $1, NOW(), NOW()) \
         ON CONFLICT (id) DO NOTHING",
    )
    .bind(id)
    .execute(pool)
    .await
    .unwrap();
}

async fn seed_channel(pool: &PgPool, id: &str, provider_id: &str) {
    sqlx::query(
        "INSERT INTO channels (id, provider_id, name, api_key, created_at, updated_at) \
         VALUES ($1, $2, $1, 'sk-' || $1, NOW(), NOW()) \
         ON CONFLICT (id) DO NOTHING",
    )
    .bind(id)
    .bind(provider_id)
    .execute(pool)
    .await
    .unwrap();
}

async fn seed_api_key(pool: &PgPool, id: &str) {
    sqlx::query(
        "INSERT INTO api_keys (id, name, key_hash, created_at, updated_at) \
         VALUES ($1, $1, 'hash-' || $1, NOW(), NOW()) \
         ON CONFLICT (id) DO NOTHING",
    )
    .bind(id)
    .execute(pool)
    .await
    .unwrap();
}

async fn seed_usage_record(pool: &PgPool, id: &str, key_id: &str, model: &str, channel_id: &str) {
    sqlx::query(
        "INSERT INTO usage_records \
         (id, request_id, key_id, model_name, provider_id, channel_id, protocol, \
          input_tokens, output_tokens, cache_read_tokens, cache_creation_tokens, \
          cost, weighted_tokens, created_at) \
         VALUES ($1, $2, $3, $4, 'prov-1', $5, 'openai', 10, 20, 0, 0, 5, 30, NOW())",
    )
    .bind(id)
    .bind(format!("req-{id}"))
    .bind(key_id)
    .bind(model)
    .bind(channel_id)
    .execute(pool)
    .await
    .unwrap();
}

/// Seeds one provider, two channels and one usage row per channel.
async fn seed_usage(pool: &PgPool) {
    seed_provider(pool, "prov-1").await;
    seed_channel(pool, "ch-a", "prov-1").await;
    seed_channel(pool, "ch-b", "prov-1").await;
    seed_api_key(pool, "key-a").await;
    seed_usage_record(pool, "row-a", "key-a", "m-a", "ch-a").await;
    seed_usage_record(pool, "row-b", "key-a", "m-b", "ch-b").await;
}

#[sqlx::test(migrator = "llm_gateway_storage::MIGRATOR")]
async fn test_usage_filtered_by_channel_returns_only_that_channel(pool: PgPool) {
    seed_usage(&pool).await;

    let storage = PostgresStorage::from_pool(pool);
    let filtered = storage
        .query_usage_paginated(
            &UsageFilter {
                channel_id: Some("ch-a".into()),
                ..Default::default()
            },
            1,
            20,
        )
        .await
        .unwrap();

    assert_eq!(filtered.total, 1);
    assert_eq!(filtered.items[0].id, "row-a");
}

#[sqlx::test(migrator = "llm_gateway_storage::MIGRATOR")]
async fn test_usage_channel_filter_composes_with_other_filters(pool: PgPool) {
    seed_usage(&pool).await;

    let storage = PostgresStorage::from_pool(pool);

    // The channel filter must bind to the channel column, not to another
    // filter's placeholder.
    let matching = storage
        .query_usage_paginated(
            &UsageFilter {
                channel_id: Some("ch-a".into()),
                model_name: Some("m-a".into()),
                ..Default::default()
            },
            1,
            20,
        )
        .await
        .unwrap();
    assert_eq!(matching.total, 1);
    assert_eq!(matching.items[0].id, "row-a");

    let mismatched = storage
        .query_usage_paginated(
            &UsageFilter {
                channel_id: Some("ch-a".into()),
                model_name: Some("m-b".into()),
                ..Default::default()
            },
            1,
            20,
        )
        .await
        .unwrap();
    assert_eq!(mismatched.total, 0);
}
