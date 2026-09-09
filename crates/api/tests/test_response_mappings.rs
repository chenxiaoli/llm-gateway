mod common;

use common::make_state;
use llm_gateway_storage::{ResponseMapping, Storage};

#[sqlx::test(migrator = "llm_gateway_storage::MIGRATOR")]
async fn response_mapping_roundtrip(pool: sqlx::PgPool) {
    let state = make_state(pool.clone());
    let storage = &state.storage;

    let mapping = ResponseMapping {
        response_id: "resp_test_1".into(),
        channel_id: "chan-1".into(),
        model_name: Some("gpt-4o".into()),
        key_id: Some("key-1".into()),
        created_at: None,
    };
    storage.insert_response_mapping(&mapping).await.unwrap();

    let got = storage.get_response_mapping("resp_test_1").await.unwrap().unwrap();
    assert_eq!(got.channel_id, "chan-1");
    assert_eq!(got.model_name.as_deref(), Some("gpt-4o"));
    assert!(got.created_at.is_some());

    // Upsert overwrites
    let updated = ResponseMapping {
        response_id: "resp_test_1".into(),
        channel_id: "chan-2".into(),
        model_name: None,
        key_id: None,
        created_at: None,
    };
    storage.insert_response_mapping(&updated).await.unwrap();
    let got = storage.get_response_mapping("resp_test_1").await.unwrap().unwrap();
    assert_eq!(got.channel_id, "chan-2");
    assert_eq!(got.model_name, None);

    storage.delete_response_mapping("resp_test_1").await.unwrap();
    let gone = storage.get_response_mapping("resp_test_1").await.unwrap();
    assert!(gone.is_none());
}

#[sqlx::test(migrator = "llm_gateway_storage::MIGRATOR")]
async fn delete_expired_response_mappings(pool: sqlx::PgPool) {
    let state = make_state(pool.clone());
    let storage = &state.storage;

    storage.insert_response_mapping(&ResponseMapping {
        response_id: "resp_old".into(),
        channel_id: "chan-1".into(),
        model_name: None,
        key_id: None,
        created_at: None,
    }).await.unwrap();
    storage.insert_response_mapping(&ResponseMapping {
        response_id: "resp_fresh".into(),
        channel_id: "chan-1".into(),
        model_name: None,
        key_id: None,
        created_at: None,
    }).await.unwrap();

    sqlx::query("UPDATE response_mappings SET created_at = now() - interval '40 days' WHERE response_id = 'resp_old'")
        .execute(&pool)
        .await
        .unwrap();

    let deleted = storage.delete_expired_response_mappings(30).await.unwrap();
    assert_eq!(deleted, 1);
    assert!(storage.get_response_mapping("resp_old").await.unwrap().is_none());
    assert!(storage.get_response_mapping("resp_fresh").await.unwrap().is_some());
}
