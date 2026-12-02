//! Admin API for per-binding request parameter overrides (`extra_params`).
//!
//! The update handler has to tell three cases apart, and all three arrive as
//! JSON: an absent field (keep the current set), an explicit `null` (clear
//! it) and an object (replace it). A value that is not an object is rejected.

mod common;

use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::Json;
use common::mock_storage::MockStorage;
use llm_gateway_api::management::{channel_models, channels};
use llm_gateway_api::{AppState, ChannelRegistry, ResolvedChannel, SystemInfo};
use llm_gateway_ratelimit::RateLimiter;
use llm_gateway_storage::{Channel, ChannelModel, Model, Provider, Storage};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

const CHANNEL_ID: &str = "chan-1";
const MODEL_ID: &str = "model-1";
const BINDING_ID: &str = "cm-1";

/// Registry that counts reloads, so a test can assert that a write takes
/// effect on the next request instead of on the next 30-second refresh.
struct CountingRegistry {
    reloads: AtomicUsize,
}

#[async_trait::async_trait]
impl ChannelRegistry for CountingRegistry {
    async fn resolve(&self, _channel_id: &str) -> Option<ResolvedChannel> {
        None
    }
    async fn resolve_by_model(&self, _model: &str) -> Vec<ResolvedChannel> {
        Vec::new()
    }
    async fn reload(&self) {
        self.reloads.fetch_add(1, Ordering::SeqCst);
    }
    fn disable_channel_model(&self, _channel_id: &str, _model_name: &str, _until: std::time::Instant) {}
    fn is_circuit_broken(&self, _channel_id: &str, _model_name: &str) -> bool {
        false
    }
}

fn make_state(storage: Arc<MockStorage>, registry: Arc<CountingRegistry>) -> Arc<AppState> {
    let storage: Arc<dyn Storage> = storage;
    Arc::new(AppState {
        storage,
        rate_limiter: Arc::new(RateLimiter::new(60)),
        jwt_secret: common::TEST_JWT_SECRET.to_string(),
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

fn admin_headers() -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert(
        "authorization",
        format!("Bearer {}", common::make_admin_token().token)
            .parse()
            .unwrap(),
    );
    headers
}

/// Seed storage with one provider, one channel, one model and one binding
/// between channel and model.
fn seed(storage: &MockStorage, extra_params: Option<serde_json::Value>) {
    storage.providers.lock().unwrap().push(Provider {
        id: "prov-1".to_string(),
        name: "provider-1".to_string(),
        slug: "provider-1".to_string(),
        endpoints: None,
        proxy_url: None,
        enabled: true,
        created_at: chrono::Utc::now(),
        updated_at: chrono::Utc::now(),
    });
    storage.channels.lock().unwrap().push(Channel {
        id: CHANNEL_ID.to_string(),
        provider_id: "prov-1".to_string(),
        name: "channel-1".to_string(),
        api_key: "enc".to_string(),
        priority: 0,
        pricing_policy_id: None,
        markup_ratio: 10_000,
        rpm_limit: None,
        tpm_limit: None,
        balance: None,
        weight: None,
        enabled: true,
        available_hours: None,
        created_by: None,
        group_id: None,
        disabled_until: None,
        created_at: chrono::Utc::now(),
        updated_at: chrono::Utc::now(),
    });
    storage.models.lock().unwrap().push(Model {
        id: MODEL_ID.to_string(),
        name: "model-1".to_string(),
        model_type: None,
        pricing_policy_id: None,
        created_at: chrono::Utc::now(),
    });
    storage
        .channel_models
        .lock()
        .unwrap()
        .push(ChannelModel {
            id: BINDING_ID.to_string(),
            channel_id: CHANNEL_ID.to_string(),
            model_id: MODEL_ID.to_string(),
            upstream_model_name: None,
            priority_override: None,
            pricing_policy_id: None,
            markup_ratio: 10_000,
            enabled: true,
            extra_params,
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
        });
}

/// The override set as it is currently stored.
fn stored(storage: &MockStorage) -> Option<serde_json::Value> {
    storage.channel_models.lock().unwrap()[0].extra_params.clone()
}

#[tokio::test]
async fn a_non_object_override_set_is_rejected() {
    let storage = Arc::new(MockStorage::default());
    seed(&storage, Some(serde_json::json!({"thinking": {"type": "adaptive"}})));
    let state = make_state(storage.clone(), Arc::new(CountingRegistry { reloads: AtomicUsize::new(0) }));

    let input = serde_json::from_value(serde_json::json!({"extra_params": [1, 2]})).unwrap();
    let err = channel_models::update_channel_model(
        State(state),
        admin_headers(),
        Path(BINDING_ID.to_string()),
        Json(input),
    )
    .await
    .expect_err("an array is not a valid override set");

    assert_eq!(err.status_code(), 400);
    assert_eq!(
        stored(&storage),
        Some(serde_json::json!({"thinking": {"type": "adaptive"}})),
        "a rejected update must not touch the stored set"
    );
}

#[tokio::test]
async fn an_update_that_omits_extra_params_keeps_the_current_set() {
    let storage = Arc::new(MockStorage::default());
    seed(&storage, Some(serde_json::json!({"thinking": {"type": "adaptive"}})));
    let state = make_state(storage.clone(), Arc::new(CountingRegistry { reloads: AtomicUsize::new(0) }));

    let input = serde_json::from_value(serde_json::json!({"enabled": false})).unwrap();
    let _ = channel_models::update_channel_model(
        State(state),
        admin_headers(),
        Path(BINDING_ID.to_string()),
        Json(input),
    )
    .await
    .expect("an update without extra_params is valid");

    assert_eq!(
        stored(&storage),
        Some(serde_json::json!({"thinking": {"type": "adaptive"}})),
        "an absent field must leave the stored set alone"
    );
}

#[tokio::test]
async fn an_update_that_sends_null_clears_the_set() {
    let storage = Arc::new(MockStorage::default());
    seed(&storage, Some(serde_json::json!({"thinking": {"type": "adaptive"}})));
    let state = make_state(storage.clone(), Arc::new(CountingRegistry { reloads: AtomicUsize::new(0) }));

    let input = serde_json::from_value(serde_json::json!({"extra_params": null})).unwrap();
    let _ = channel_models::update_channel_model(
        State(state),
        admin_headers(),
        Path(BINDING_ID.to_string()),
        Json(input),
    )
    .await
    .expect("an explicit null is a valid update");

    assert_eq!(stored(&storage), None, "an explicit null must clear the set");
}

#[tokio::test]
async fn an_update_that_sends_an_object_replaces_the_set() {
    let storage = Arc::new(MockStorage::default());
    seed(&storage, Some(serde_json::json!({"thinking": {"type": "adaptive"}})));
    let state = make_state(storage.clone(), Arc::new(CountingRegistry { reloads: AtomicUsize::new(0) }));

    let input = serde_json::from_value(serde_json::json!({"extra_params": {"reasoning_split": true}})).unwrap();
    let resp = channel_models::update_channel_model(
        State(state),
        admin_headers(),
        Path(BINDING_ID.to_string()),
        Json(input),
    )
    .await
    .expect("an object is a valid override set");

    assert_eq!(
        stored(&storage),
        Some(serde_json::json!({"reasoning_split": true})),
        "an object must replace the stored set"
    );
    assert_eq!(
        resp.0.extra_params,
        Some(serde_json::json!({"reasoning_split": true})),
        "the response must echo the stored set"
    );
}

#[tokio::test]
async fn an_update_reloads_the_registry() {
    let storage = Arc::new(MockStorage::default());
    seed(&storage, None);
    let registry = Arc::new(CountingRegistry { reloads: AtomicUsize::new(0) });
    let state = make_state(storage.clone(), registry.clone());

    let input = serde_json::from_value(serde_json::json!({"extra_params": {"reasoning_split": true}})).unwrap();
    let _ = channel_models::update_channel_model(
        State(state),
        admin_headers(),
        Path(BINDING_ID.to_string()),
        Json(input),
    )
    .await
    .expect("update succeeds");

    assert_eq!(
        registry.reloads.load(Ordering::SeqCst),
        1,
        "the registry must be reloaded so the next request sees the change"
    );
}

#[tokio::test]
async fn creating_a_channel_model_stores_the_override_set() {
    let storage = Arc::new(MockStorage::default());
    seed(&storage, None);
    let state = make_state(storage.clone(), Arc::new(CountingRegistry { reloads: AtomicUsize::new(0) }));

    let input = serde_json::from_value(serde_json::json!({
        "model_id": MODEL_ID,
        "extra_params": {"thinking": {"type": "adaptive"}}
    }))
    .unwrap();
    let resp = channel_models::create_channel_model_by_channel(
        State(state),
        admin_headers(),
        Path(CHANNEL_ID.to_string()),
        Json(input),
    )
    .await
    .expect("creating a channel model succeeds");

    assert_eq!(
        resp.0.extra_params,
        Some(serde_json::json!({"thinking": {"type": "adaptive"}}))
    );
    let created = storage.channel_models.lock().unwrap();
    let created = created.iter().find(|cm| cm.id != BINDING_ID).unwrap();
    assert_eq!(
        created.extra_params,
        Some(serde_json::json!({"thinking": {"type": "adaptive"}}))
    );
}

#[tokio::test]
async fn creating_a_channel_model_by_provider_stores_the_override_set() {
    let storage = Arc::new(MockStorage::default());
    seed(&storage, None);
    let state = make_state(storage.clone(), Arc::new(CountingRegistry { reloads: AtomicUsize::new(0) }));

    let input = serde_json::from_value(serde_json::json!({
        "channel_id": CHANNEL_ID,
        "model_id": MODEL_ID,
        "extra_params": {"thinking": {"type": "adaptive"}}
    }))
    .unwrap();
    let resp = channel_models::create_channel_model(
        State(state),
        admin_headers(),
        Path("prov-1".to_string()),
        Json(input),
    )
    .await
    .expect("creating a channel model succeeds");

    assert_eq!(
        resp.0.extra_params,
        Some(serde_json::json!({"thinking": {"type": "adaptive"}}))
    );
}

#[tokio::test]
async fn creating_a_channel_with_models_stores_the_override_set() {
    let storage = Arc::new(MockStorage::default());
    seed(&storage, None);
    let state = make_state(storage.clone(), Arc::new(CountingRegistry { reloads: AtomicUsize::new(0) }));

    let input = serde_json::from_value(serde_json::json!({
        "provider_id": "prov-1",
        "name": "channel-2",
        "api_key": "sk-test",
        "models": [{"model_id": MODEL_ID, "extra_params": {"thinking": {"type": "adaptive"}}}]
    }))
    .unwrap();
    let _ = channels::create_channel(State(state), admin_headers(), Json(input))
        .await
        .expect("creating a channel with models succeeds");

    let created = storage.channel_models.lock().unwrap();
    let created = created.iter().find(|cm| cm.id != BINDING_ID).unwrap();
    assert_eq!(
        created.extra_params,
        Some(serde_json::json!({"thinking": {"type": "adaptive"}})),
        "the bulk path must carry the override set onto the binding"
    );
}

#[tokio::test]
async fn creating_a_channel_with_models_rejects_a_non_object_override_set() {
    let storage = Arc::new(MockStorage::default());
    seed(&storage, None);
    let state = make_state(storage.clone(), Arc::new(CountingRegistry { reloads: AtomicUsize::new(0) }));

    let input = serde_json::from_value(serde_json::json!({
        "provider_id": "prov-1",
        "name": "channel-2",
        "api_key": "sk-test",
        "models": [{"model_id": MODEL_ID, "extra_params": "nope"}]
    }))
    .unwrap();
    let err = channels::create_channel(State(state), admin_headers(), Json(input))
        .await
        .expect_err("a scalar is not a valid override set");

    assert_eq!(err.status_code(), 400);
}
