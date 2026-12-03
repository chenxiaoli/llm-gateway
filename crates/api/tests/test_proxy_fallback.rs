//! Proxy tests for routing, failover and the model-fallback chain.
//!
//! The upstream is a real HTTP server on localhost (the proxy talks to it over
//! reqwest, exactly as it would to a provider), the storage is an in-memory
//! double, and the event publisher records the audit events the proxy emits —
//! so the whole request path runs without NATS or PostgreSQL.

mod common;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::body::Bytes;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::response::Response;
use axum::routing::any;
use axum::Router;

use llm_gateway_api::proxy::proxy_with_protocol;
use llm_gateway_api::{AppState, ChannelRegistry, InMemoryChannelRegistry, ResolvedChannel, SystemInfo};
use llm_gateway_auth::hash_api_key;
use llm_gateway_nats_publisher::{AuditEvent, EventPublisher, StreamStatusInfo, UsageEvent};
use llm_gateway_ratelimit::RateLimiter;
use llm_gateway_storage::*;

use common::mock_storage::MockStorage;

// ── Test doubles ───────────────────────────────────────────────────────────

/// Registry that never resolves anything, so the proxy takes its database
/// routing path (models → channel_models → channels), but keeps the circuit
/// breaker the 429 handler populates.
#[derive(Default)]
struct EmptyRegistry {
    broken: Mutex<HashMap<(String, String), Instant>>,
}

#[async_trait::async_trait]
impl ChannelRegistry for EmptyRegistry {
    async fn resolve_by_model(&self, _model: &str) -> Vec<ResolvedChannel> {
        Vec::new()
    }
    async fn resolve(&self, _channel_id: &str) -> Option<ResolvedChannel> {
        None
    }
    async fn reload(&self) {}
    fn disable_channel_model(&self, channel_id: &str, model_name: &str, until: Instant) {
        self.broken
            .lock()
            .unwrap()
            .insert((channel_id.to_string(), model_name.to_lowercase()), until);
    }
    fn is_circuit_broken(&self, channel_id: &str, model_name: &str) -> bool {
        let key = (channel_id.to_string(), model_name.to_lowercase());
        match self.broken.lock().unwrap().get(&key) {
            Some(until) => Instant::now() < *until,
            None => false,
        }
    }
}

/// Publisher that records what the proxy emits.
#[derive(Default)]
struct RecordingPublisher {
    audits: Mutex<Vec<AuditEvent>>,
    usages: Mutex<Vec<UsageEvent>>,
}

#[async_trait::async_trait]
impl EventPublisher for RecordingPublisher {
    async fn publish_usage(
        &self,
        event: &UsageEvent,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        self.usages.lock().unwrap().push(event.clone());
        Ok(())
    }

    async fn publish_audit(
        &self,
        event: &AuditEvent,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        self.audits.lock().unwrap().push(event.clone());
        Ok(())
    }

    async fn stream_info(&self, _name: &str) -> Result<StreamStatusInfo, String> {
        Err("no streams in tests".to_string())
    }
}

/// What the fake upstream answers with.
#[derive(Clone)]
struct FakeResponse {
    status: u16,
    body: String,
    content_type: String,
    /// Delay before answering — used to hang the upstream on purpose.
    delay: Duration,
    /// When set, the body is delivered as this many chunks, `interval_ms`
    /// apart — a stream that keeps producing, slowly.
    chunks: Option<(usize, u64)>,
}

impl FakeResponse {
    fn new(status: u16, body: &str) -> Self {
        FakeResponse {
            status,
            body: body.to_string(),
            content_type: "application/json".to_string(),
            delay: Duration::ZERO,
            chunks: None,
        }
    }

    fn slow(status: u16, body: &str, delay_ms: u64) -> Self {
        FakeResponse {
            status,
            body: body.to_string(),
            content_type: "application/json".to_string(),
            delay: Duration::from_millis(delay_ms),
            chunks: None,
        }
    }

    /// A server-sent-events response.
    fn sse(body: &str) -> Self {
        FakeResponse {
            status: 200,
            body: body.to_string(),
            content_type: "text/event-stream".to_string(),
            delay: Duration::ZERO,
            chunks: None,
        }
    }

    /// A server-sent-events response whose body arrives in `chunks` pieces,
    /// `interval_ms` apart — a stream that keeps producing, slowly.
    fn sse_chunked(body: &str, chunks: usize, interval_ms: u64) -> Self {
        FakeResponse {
            status: 200,
            body: body.to_string(),
            content_type: "text/event-stream".to_string(),
            delay: Duration::ZERO,
            chunks: Some((chunks, interval_ms)),
        }
    }
}

/// One request the fake upstream received.
#[derive(Clone, Debug)]
struct RecordedRequest {
    path: String,
    model: String,
    /// The raw request body the upstream received.
    body: String,
    x_api_key: Option<String>,
    anthropic_version: Option<String>,
}

/// The fake upstream: records every request it receives and answers with
/// whatever the test configured for that model.
#[derive(Clone)]
struct FakeUpstream {
    base_url: String,
    requests: Arc<Mutex<Vec<RecordedRequest>>>,
}

impl FakeUpstream {
    async fn start(responses: HashMap<String, FakeResponse>) -> Self {
        let requests: Arc<Mutex<Vec<RecordedRequest>>> = Arc::new(Mutex::new(Vec::new()));
        let state = (requests.clone(), Arc::new(responses));

        let app = Router::new()
            .fallback(any(upstream_handler))
            .with_state(state);

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        FakeUpstream {
            base_url: format!("http://127.0.0.1:{}", port),
            requests,
        }
    }

    /// Models this upstream was asked for, in order.
    fn hits(&self) -> Vec<String> {
        self.requests
            .lock()
            .unwrap()
            .iter()
            .map(|r| r.model.clone())
            .collect()
    }

    /// Every request this upstream received, in order.
    fn requests(&self) -> Vec<RecordedRequest> {
        self.requests.lock().unwrap().clone()
    }
}

async fn upstream_handler(
    State((requests, responses)): State<(
        Arc<Mutex<Vec<RecordedRequest>>>,
        Arc<HashMap<String, FakeResponse>>,
    )>,
    uri: axum::http::Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let parsed: serde_json::Value = serde_json::from_slice(&body).unwrap_or(serde_json::Value::Null);
    let model = parsed
        .get("model")
        .and_then(|m| m.as_str())
        .unwrap_or("")
        .to_string();
    requests.lock().unwrap().push(RecordedRequest {
        path: uri.path().to_string(),
        model: model.clone(),
        body: String::from_utf8_lossy(&body).to_string(),
        x_api_key: headers
            .get("x-api-key")
            .and_then(|v| v.to_str().ok())
            .map(|v| v.to_string()),
        anthropic_version: headers
            .get("anthropic-version")
            .and_then(|v| v.to_str().ok())
            .map(|v| v.to_string()),
    });

    let response = responses.get(&model).cloned().unwrap_or(FakeResponse {
        status: 200,
        body: format!("{{\"served_by\":\"{}\"}}", model),
        content_type: "application/json".to_string(),
        delay: Duration::ZERO,
        chunks: None,
    });

    if !response.delay.is_zero() {
        tokio::time::sleep(response.delay).await;
    }

    // A chunked body: the pieces arrive `interval_ms` apart, so the client
    // sees a stream that keeps producing.
    if let Some((chunk_count, interval_ms)) = response.chunks {
        let body = response.body.clone();
        let bytes_per_chunk = (body.len() + chunk_count - 1) / chunk_count.max(1);
        let stream = futures::stream::unfold(0u32, move |state| {
            let body = body.clone();
            async move {
                if state as usize >= chunk_count {
                    return None;
                }
                let start = (state as usize) * bytes_per_chunk;
                let end = (start + bytes_per_chunk).min(body.len());
                let piece = body[start..end].to_string();
                // The first piece arrives immediately (time-to-first-token);
                // the gap applies between the pieces that follow.
                if state > 0 {
                    tokio::time::sleep(Duration::from_millis(interval_ms)).await;
                }
                Some((Ok::<Bytes, std::io::Error>(Bytes::from(piece)), state + 1))
            }
        });
        return Response::builder()
            .status(response.status)
            .header("content-type", response.content_type.clone())
            .body(axum::body::Body::from_stream(stream))
            .unwrap();
    }

    Response::builder()
        .status(response.status)
        .header("content-type", response.content_type.clone())
        .body(axum::body::Body::from(response.body))
        .unwrap()
}

// ── Fixture ────────────────────────────────────────────────────────────────

const RAW_KEY: &str = "sk-test-key";

/// Channel ids are UUIDs in production — the proxy parses them into a `Uuid`,
/// and the circuit breaker is keyed by that parsed id.
const CH1: &str = "11111111-1111-1111-1111-111111111111";
const CH2: &str = "22222222-2222-2222-2222-222222222222";

/// How the fixture gateway is wired up.
#[derive(Default)]
struct FixtureOptions {
    /// What channel-1's upstream answers per model.
    responses_c1: HashMap<String, FakeResponse>,
    /// What channel-2's upstream answers per model.
    responses_c2: HashMap<String, FakeResponse>,
    /// (channel, model) pairs: which channels serve which model.
    bindings: Vec<(&'static str, &'static str)>,
    /// Bind a fallback config to the key (glm-5.1 → minimax-m3.1-flash).
    with_fallback: bool,
    /// Models present in the gateway's registry.
    registered_models: Vec<String>,
    /// Channel that points at an unreachable endpoint (connection refused).
    dead_channel: Option<&'static str>,
    /// Group the key's user belongs to — channels of other groups are skipped.
    user_group: Option<&'static str>,
    /// (channel, group) — the group a channel is restricted to.
    channel_group: Option<(&'static str, &'static str)>,
    /// (channel, availability window) — a channel is only used inside it.
    channel_available_hours: Option<(&'static str, Vec<TimeSlot>)>,
    /// Channel that is disabled entirely.
    disabled_channel: Option<&'static str>,
    /// Channel whose model binding is disabled.
    disabled_channel_model: Option<&'static str>,
    /// `[upstream] timeout_secs`.
    upstream_timeout_secs: u64,
    /// Whether the provider exposes an "anthropic" endpoint.
    anthropic_endpoint: bool,
    /// Pricing policy attached to the model.
    pricing: Option<PricingPolicy>,
    /// The channel's markup ratio in basis points (10000 = no markup).
    markup_ratio: i64,
    /// The key's RPM limit (None = unlimited).
    rate_limit: Option<i64>,
    /// The models of the key's fallback group (the first one is the entry
    /// point, the rest are the candidates).
    fallback_group: Vec<String>,
    /// Build the production channel registry over the fixture's storage
    /// (`InMemoryChannelRegistry` + a reload), so the request is routed
    /// through the registry cache — the path almost every production
    /// request takes.
    production_registry: bool,
    /// The request-parameter overrides the channel-model binding carries.
    /// Applied to the bindings the fixture creates — the production registry
    /// picks them up from there.
    extra_params: Option<serde_json::Value>,
}

impl FixtureOptions {
    fn new() -> Self {
        FixtureOptions {
            responses_c1: HashMap::new(),
            responses_c2: HashMap::new(),
            bindings: vec![
                (CH1, "glm-5.1"),
                (CH2, "glm-5.1"),
                (CH1, "minimax-m3.1-flash"),
            ],
            with_fallback: true,
            registered_models: vec!["glm-5.1".to_string(), "minimax-m3.1-flash".to_string()],
            dead_channel: None,
            user_group: None,
            channel_group: None,
            channel_available_hours: None,
            disabled_channel: None,
            disabled_channel_model: None,
            upstream_timeout_secs: 30,
            anthropic_endpoint: true,
            pricing: None,
            markup_ratio: 10_000,
            rate_limit: None,
            fallback_group: vec![
                "glm-5.1".to_string(),
                "minimax-m3.1-flash".to_string(),
            ],
            production_registry: false,
            extra_params: None,
        }
    }
}

/// The pricing policy the billing tests use: $3.00 / $6.00 / $0.30 per 1M
/// tokens (100M subunits = $1).
fn per_token_pricing(id: &str) -> PricingPolicy {
    PricingPolicy {
        id: id.to_string(),
        name: "standard".to_string(),
        billing_type: "per_token".to_string(),
        config: serde_json::json!({
            "input_price_1m": 300_000_000i64,
            "output_price_1m": 600_000_000i64,
            "cache_read_price_1m": 30_000_000i64,
        }),
        created_at: chrono::Utc::now(),
        updated_at: chrono::Utc::now(),
    }
}

struct Fixture {
    state: Arc<AppState>,
    /// The storage the fixture seeded — the same storage the production
    /// registry reads its cache from.
    storage: Arc<MockStorage>,
    publisher: Arc<RecordingPublisher>,
    /// The upstream behind channel-1.
    upstream_c1: FakeUpstream,
    /// The upstream behind channel-2.
    upstream_c2: FakeUpstream,
}

/// Builds a gateway with one provider, two channels for `glm-5.1` and one for
/// `minimax-m3.1-flash`, and (optionally) a fallback config binding the two
/// models together.
async fn fixture(options: FixtureOptions) -> Fixture {
    let upstream_c1 = FakeUpstream::start(options.responses_c1.clone()).await;
    let upstream_c2 = FakeUpstream::start(options.responses_c2.clone()).await;

    let storage = Arc::new(MockStorage::default());

    if let Some(group) = options.user_group {
        storage.users.lock().unwrap().push(User {
            id: "user-1".to_string(),
            username: "tester".to_string(),
            password: "x".to_string(),
            role: "user".to_string(),
            enabled: true,
            refresh_token: None,
            group_id: Some(group.to_string()),
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
        });
    }

    storage.keys.lock().unwrap().push(ApiKey {
        id: "key-1".to_string(),
        name: "test".to_string(),
        key_hash: hash_api_key(RAW_KEY),
        key_prefix: None,
        budget_monthly: None,
        enabled: true,
        created_by: options.user_group.map(|_| "user-1".to_string()),
        rate_limit: options.rate_limit,
        model_fallback_id: if options.with_fallback {
            Some("fb-1".to_string())
        } else {
            None
        },
        created_at: chrono::Utc::now(),
        updated_at: chrono::Utc::now(),
    });

    if let Some(policy) = &options.pricing {
        storage
            .pricing_policies
            .lock()
            .unwrap()
            .push(policy.clone());
    }

    for name in &options.registered_models {
        storage.models.lock().unwrap().push(Model {
            id: format!("m-{}", name),
            name: name.clone(),
            model_type: None,
            pricing_policy_id: options.pricing.as_ref().map(|p| p.id.clone()),
            created_at: chrono::Utc::now(),
        });
    }

    for (id, name, base_url) in [
        ("p-1", "fake-1", upstream_c1.base_url.clone()),
        ("p-2", "fake-2", upstream_c2.base_url.clone()),
    ] {
        storage.providers.lock().unwrap().push(Provider {
            id: id.to_string(),
            name: name.to_string(),
            slug: name.to_string(),
            endpoints: Some(if options.anthropic_endpoint {
                serde_json::json!({ "openai": base_url, "anthropic": base_url }).to_string()
            } else {
                serde_json::json!({ "openai": base_url }).to_string()
            }),
            proxy_url: None,
            enabled: true,
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
        });
    }
    // A provider whose endpoint refuses connections.
    storage.providers.lock().unwrap().push(Provider {
        id: "p-dead".to_string(),
        name: "dead".to_string(),
        slug: "dead".to_string(),
        endpoints: Some(serde_json::json!({ "openai": "http://127.0.0.1:1" }).to_string()),
        proxy_url: None,
        enabled: true,
        created_at: chrono::Utc::now(),
        updated_at: chrono::Utc::now(),
    });

    for (id, name, priority) in [(CH1, "channel-1", 1), (CH2, "channel-2", 2)] {
        let provider_id = if options.dead_channel == Some(id) {
            "p-dead"
        } else if id == CH1 {
            "p-1"
        } else {
            "p-2"
        };
        let group_id = options
            .channel_group
            .filter(|(cid, _)| *cid == id)
            .map(|(_, group)| group.to_string());
        // (borrowed above, the Option<&(…)> is Copy)
        let available_hours = options
            .channel_available_hours
            .as_ref()
            .filter(|(cid, _)| *cid == id)
            .map(|(_, slots)| slots.clone());
        storage.channels.lock().unwrap().push(Channel {
            id: id.to_string(),
            provider_id: provider_id.to_string(),
            name: name.to_string(),
            api_key: "upstream-key".to_string(),
            priority,
            pricing_policy_id: None,
            markup_ratio: options.markup_ratio,
            rpm_limit: None,
            tpm_limit: None,
            balance: None,
            weight: None,
            enabled: options.disabled_channel != Some(id),
            disabled_until: None,
            available_hours,
            created_by: None,
            group_id,
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
        });
    }

    for (i, (channel_id, model)) in options.bindings.iter().enumerate() {
        if !options
            .registered_models
            .iter()
            .any(|m| m == model)
        {
            continue;
        }
        storage.channel_models.lock().unwrap().push(ChannelModel {
            id: format!("cm-{}", i),
            channel_id: channel_id.to_string(),
            model_id: format!("m-{}", model),
            upstream_model_name: None,
            priority_override: None,
            pricing_policy_id: None,
            markup_ratio: options.markup_ratio,
            enabled: options.disabled_channel_model != Some(channel_id),
            extra_params: options.extra_params.clone(),
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
        });
    }

    if options.with_fallback {
        let priorities = (1..=options.fallback_group.len() as i32).collect();
        storage.fallbacks.lock().unwrap().push(ModelFallbackConfig {
            id: "fb-1".to_string(),
            name: "fallback group".to_string(),
            config: vec![ModelFallbackGroup {
                models: options.fallback_group.clone(),
                priorities,
            }],
            created_by: None,
            created_at: chrono::Utc::now(),
        });
    }

    let publisher = Arc::new(RecordingPublisher::default());

    // The production registry: it reads the very same storage the fixture
    // seeded and fills its cache from it, exactly as the gateway does at
    // boot. The cache path (registry hit) is the path almost every
    // production request takes, so the tests must exercise it as built.
    let registry: Arc<dyn ChannelRegistry> = if options.production_registry {
        let registry = InMemoryChannelRegistry::new(
            storage.clone() as Arc<dyn Storage>,
            [0u8; 32],
            Duration::from_secs(60),
        );
        registry.reload().await;
        Arc::new(registry)
    } else {
        Arc::new(EmptyRegistry::default())
    };

    let state = Arc::new(AppState {
        storage: storage.clone() as Arc<dyn Storage>,
        rate_limiter: Arc::new(RateLimiter::new(60)),
        jwt_secret: "test".to_string(),
        encryption_key: [0u8; 32],
        nats_publisher: Some(publisher.clone() as Arc<dyn EventPublisher>),
        registry,
        system_info: SystemInfo {
            server_bind_address: "127.0.0.1:0".to_string(),
            database_driver: "memory".to_string(),
            rate_limit_window_secs: 60,
            rate_limit_flush_interval_secs: 30,
            upstream_timeout_secs: options.upstream_timeout_secs,
            audit_retention_days: None,
        },
    });

    Fixture {
        state,
        storage,
        publisher,
        upstream_c1,
        upstream_c2,
    }
}

async fn proxy_request(state: Arc<AppState>, model: &str) -> (u16, String) {
    let body = format!(
        "{{\"model\":\"{}\",\"messages\":[{{\"role\":\"user\",\"content\":\"hi\"}}]}}",
        model
    );
    proxy_request_with_body(state, &body).await
}

/// A request with a caller-supplied body.
async fn proxy_request_with_body(state: Arc<AppState>, body: &str) -> (u16, String) {
    let mut headers = HeaderMap::new();
    headers.insert(
        "authorization",
        format!("Bearer {}", RAW_KEY).parse().unwrap(),
    );

    match proxy_with_protocol(axum::extract::State(state), headers, body.to_string()).await {
        Ok(response) => {
            let status = response.status().as_u16();
            let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
                .await
                .unwrap();
            (status, String::from_utf8_lossy(&bytes).to_string())
        }
        // The axum layer turns an ApiError into the same status/body the
        // client sees; the proxy itself returns it as an error value.
        Err(err) => (err.status_code(), err.message()),
    }
}

/// A streaming request (`"stream": true`).
async fn proxy_stream_request(state: Arc<AppState>, model: &str) -> (u16, String) {
    let mut headers = HeaderMap::new();
    headers.insert(
        "authorization",
        format!("Bearer {}", RAW_KEY).parse().unwrap(),
    );
    let body = format!(
        "{{\"model\":\"{}\",\"stream\":true,\"messages\":[{{\"role\":\"user\",\"content\":\"hi\"}}]}}",
        model
    );

    match proxy_with_protocol(axum::extract::State(state), headers, body).await {
        Ok(response) => {
            let status = response.status().as_u16();
            let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
                .await
                .unwrap();
            (status, String::from_utf8_lossy(&bytes).to_string())
        }
        Err(err) => (err.status_code(), err.message()),
    }
}

fn audits(fixture: &Fixture) -> Vec<AuditEvent> {
    fixture.publisher.audits.lock().unwrap().clone()
}

// ── Model fallback ─────────────────────────────────────────────────────────

#[tokio::test]
async fn upstream_4xx_exhausts_the_models_channels_before_the_fallback_runs() {
    let fixture = fixture(FixtureOptions {
        responses_c1: HashMap::from([
            (
                "glm-5.1".to_string(),
                FakeResponse::new(404, "{\"error\":\"no such model\"}"),
            ),
            (
                "minimax-m3.1-flash".to_string(),
                FakeResponse::new(200, "{\"served_by\":\"minimax\"}"),
            ),
        ]),
        responses_c2: HashMap::from([(
            "glm-5.1".to_string(),
            FakeResponse::new(404, "{\"error\":\"no such model\"}"),
        )]),
        ..FixtureOptions::new()
    })
    .await;

    let (status, body) = proxy_request(fixture.state.clone(), "glm-5.1").await;

    // The fallback served the request.
    assert_eq!(status, 200);
    assert!(body.contains("minimax"), "body: {}", body);

    // Both channels of glm-5.1 were contacted, then the fallback model.
    assert_eq!(fixture.upstream_c1.hits(), vec!["glm-5.1", "minimax-m3.1-flash"]);
    assert_eq!(fixture.upstream_c2.hits(), vec!["glm-5.1"]);

    // Exactly one audit event, carrying the whole chain — and the chain shows
    // the order the channels were tried in.
    let audits = audits(&fixture);
    assert_eq!(audits.len(), 1, "one request must produce one audit event");
    let audit = &audits[0];
    assert_eq!(audit.status_code, 200);
    assert_eq!(audit.original_model.as_deref(), Some("glm-5.1"));
    assert_eq!(audit.model_name, "minimax-m3.1-flash");
    assert_eq!(
        audit.model_override_reason.as_deref(),
        Some("model_fallback")
    );

    let routes = audit.routes.as_ref().expect("routes must be recorded");
    assert_eq!(routes.len(), 3, "routes: {:?}", routes);
    assert_eq!((routes[0].model.as_str(), routes[0].channel_id.as_str()), ("glm-5.1", CH1));
    assert_eq!(routes[0].status_code, 404);
    assert_eq!((routes[1].model.as_str(), routes[1].channel_id.as_str()), ("glm-5.1", CH2));
    assert_eq!(routes[1].status_code, 404);
    assert_eq!((routes[2].model.as_str(), routes[2].channel_id.as_str()), ("minimax-m3.1-flash", CH1));
    assert_eq!(routes[2].status_code, 200);
}

#[tokio::test]
async fn without_a_fallback_the_upstream_error_is_returned_verbatim() {
    let fixture = fixture(FixtureOptions {
        responses_c1: HashMap::from([(
            "glm-5.1".to_string(),
            FakeResponse::new(404, "{\"error\":\"no such model\"}"),
        )]),
        responses_c2: HashMap::from([(
            "glm-5.1".to_string(),
            FakeResponse::new(404, "{\"error\":\"no such model\"}"),
        )]),
        with_fallback: false,
        ..FixtureOptions::new()
    })
    .await;

    let (status, body) = proxy_request(fixture.state.clone(), "glm-5.1").await;

    assert_eq!(status, 404);
    assert!(body.contains("no such model"), "body: {}", body);

    // Both channels were tried, and no fallback was.
    assert_eq!(fixture.upstream_c1.hits(), vec!["glm-5.1"]);
    assert_eq!(fixture.upstream_c2.hits(), vec!["glm-5.1"]);

    let audits = audits(&fixture);
    assert_eq!(audits.len(), 1);
    assert_eq!(audits[0].status_code, 404);
    let routes = audits[0].routes.as_ref().unwrap();
    assert_eq!(routes.len(), 2);
    assert!(routes.iter().all(|r| r.model == "glm-5.1"));
}

#[tokio::test]
async fn a_failing_fallback_still_returns_the_original_upstream_error() {
    let fixture = fixture(FixtureOptions {
        responses_c1: HashMap::from([
            (
                "glm-5.1".to_string(),
                FakeResponse::new(503, "{\"error\":\"unavailable\"}"),
            ),
            (
                "minimax-m3.1-flash".to_string(),
                FakeResponse::new(500, "{\"error\":\"also down\"}"),
            ),
        ]),
        responses_c2: HashMap::from([(
            "glm-5.1".to_string(),
            FakeResponse::new(503, "{\"error\":\"unavailable\"}"),
        )]),
        ..FixtureOptions::new()
    })
    .await;

    let (status, body) = proxy_request(fixture.state.clone(), "glm-5.1").await;

    // A pure 5xx chain has no upstream error to hand back — the client gets
    // the gateway's own "all channels failed" error (the 4xx path is the one
    // that passes the upstream body through).
    assert_eq!(status, 502);
    assert!(body.contains("All channels failed"), "body: {}", body);

    // Both channels of glm-5.1, then the fallback model.
    assert_eq!(fixture.upstream_c1.hits(), vec!["glm-5.1", "minimax-m3.1-flash"]);
    assert_eq!(fixture.upstream_c2.hits(), vec!["glm-5.1"]);

    let audits = audits(&fixture);
    assert_eq!(audits.len(), 1, "the chain must not produce a row per attempt");
    assert_eq!(audits[0].status_code, 503);
    let routes = audits[0].routes.as_ref().unwrap();
    assert_eq!(routes.len(), 3);
}

#[tokio::test]
async fn a_fallback_candidate_that_errors_does_not_end_the_chain() {
    let fixture = fixture(FixtureOptions {
        responses_c1: HashMap::from([
            (
                "glm-5.1".to_string(),
                FakeResponse::new(404, "{\"error\":\"no such model\"}"),
            ),
            (
                "minimax-m3.1-flash".to_string(),
                FakeResponse::new(404, "{\"error\":\"not here either\"}"),
            ),
        ]),
        responses_c2: HashMap::from([(
            "glm-5.1".to_string(),
            FakeResponse::new(404, "{\"error\":\"no such model\"}"),
        )]),
        ..FixtureOptions::new()
    })
    .await;

    let (status, _body) = proxy_request(fixture.state.clone(), "glm-5.1").await;

    assert_eq!(status, 404);
    // The failing fallback candidate was tried, and the chain continued.
    assert_eq!(fixture.upstream_c1.hits(), vec!["glm-5.1", "minimax-m3.1-flash"]);
    assert_eq!(fixture.upstream_c2.hits(), vec!["glm-5.1"]);

    let audits = audits(&fixture);
    assert_eq!(audits.len(), 1);
    let routes = audits[0].routes.as_ref().unwrap();
    assert_eq!(routes.len(), 3);
    assert_eq!(routes[2].model, "minimax-m3.1-flash");
    assert_eq!(routes[2].status_code, 404);
}

#[tokio::test]
async fn a_model_missing_from_the_registry_is_served_by_the_fallback() {
    // The requested model is not registered at all — the fallback chain is the
    // only way the request can be served.
    let fixture = fixture(FixtureOptions {
        responses_c1: HashMap::from([(
            "minimax-m3.1-flash".to_string(),
            FakeResponse::new(200, "{\"served_by\":\"minimax\"}"),
        )]),
        registered_models: vec!["minimax-m3.1-flash".to_string()],
        ..FixtureOptions::new()
    })
    .await;

    let (status, body) = proxy_request(fixture.state.clone(), "glm-5.1").await;

    assert_eq!(status, 200);
    assert!(body.contains("minimax"), "body: {}", body);
    assert_eq!(fixture.upstream_c1.hits(), vec!["minimax-m3.1-flash"]);
    assert!(fixture.upstream_c2.hits().is_empty());

    let audits = audits(&fixture);
    assert_eq!(audits.len(), 1);
    assert_eq!(audits[0].original_model.as_deref(), Some("glm-5.1"));
    assert_eq!(audits[0].model_name, "minimax-m3.1-flash");
}

#[tokio::test]
async fn an_unknown_model_never_reaches_an_upstream() {
    let fixture = fixture(FixtureOptions {
        responses_c1: HashMap::from([(
            "minimax-m3.1-flash".to_string(),
            FakeResponse::new(200, "{\"served_by\":\"minimax\"}"),
        )]),
        ..FixtureOptions::new()
    })
    .await;

    let (status, body) = proxy_request(fixture.state.clone(), "not-a-model").await;

    // The model is not in the registry and no fallback group contains it →
    // the client gets a 404 and no upstream was contacted.
    assert_eq!(status, 404);
    assert!(body.contains("not found"), "body: {}", body);
    assert!(fixture.upstream_c1.hits().is_empty());
    assert!(fixture.upstream_c2.hits().is_empty());

    // The routing failure is audited now (it used to vanish entirely).
    let audits = audits(&fixture);
    assert_eq!(audits.len(), 1);
    assert_eq!(audits[0].status_code, 404);
    let routes = audits[0].routes.as_ref().unwrap();
    assert_eq!(routes.len(), 1);
    assert!(routes[0]
        .error_message
        .as_ref()
        .unwrap()
        .contains("not in registry"));
}

// ── Failover ───────────────────────────────────────────────────────────────

#[tokio::test]
async fn upstream_5xx_fails_over_to_the_next_channel() {
    let fixture = fixture(FixtureOptions {
        responses_c1: HashMap::from([(
            "glm-5.1".to_string(),
            FakeResponse::new(500, "{\"error\":\"boom\"}"),
        )]),
        responses_c2: HashMap::from([(
            "glm-5.1".to_string(),
            FakeResponse::new(200, "{\"served_by\":\"glm-via-c2\"}"),
        )]),
        ..FixtureOptions::new()
    })
    .await;

    let (status, body) = proxy_request(fixture.state.clone(), "glm-5.1").await;

    // The second channel of the same model served it — the fallback was not
    // needed.
    assert_eq!(status, 200);
    assert!(body.contains("glm-via-c2"), "body: {}", body);
    assert_eq!(fixture.upstream_c1.hits(), vec!["glm-5.1"]);
    assert_eq!(fixture.upstream_c2.hits(), vec!["glm-5.1"]);

    let audits = audits(&fixture);
    assert_eq!(audits.len(), 1);
    assert_eq!(audits[0].status_code, 200);
    let routes = audits[0].routes.as_ref().unwrap();
    assert_eq!(routes.len(), 2);
    assert_eq!(routes[0].status_code, 500);
    assert_eq!(routes[0].channel_id, CH1);
    assert_eq!(routes[1].status_code, 200);
    assert_eq!(routes[1].channel_id, CH2);
}

#[tokio::test]
async fn upstream_429_circuit_breaks_the_channel_for_later_requests() {
    let fixture = fixture(FixtureOptions {
        responses_c1: HashMap::from([(
            "glm-5.1".to_string(),
            FakeResponse::new(429, "{\"error\":\"slow down\"}"),
        )]),
        responses_c2: HashMap::from([(
            "glm-5.1".to_string(),
            FakeResponse::new(200, "{\"served_by\":\"glm-via-c2\"}"),
        )]),
        ..FixtureOptions::new()
    })
    .await;

    let (status, _body) = proxy_request(fixture.state.clone(), "glm-5.1").await;
    assert_eq!(status, 200);
    // The rate-limited channel was tried, then the next one served the request.
    assert_eq!(fixture.upstream_c1.hits(), vec!["glm-5.1"]);
    assert_eq!(fixture.upstream_c2.hits(), vec!["glm-5.1"]);

    // The (channel, model) pair is now circuit-broken: the next request skips
    // the rate-limited channel entirely.
    let (status, _body) = proxy_request(fixture.state.clone(), "glm-5.1").await;
    assert_eq!(status, 200);
    assert_eq!(
        fixture.upstream_c1.hits(),
        vec!["glm-5.1"],
        "the circuit-broken channel must be skipped"
    );
    assert_eq!(fixture.upstream_c2.hits(), vec!["glm-5.1", "glm-5.1"]);
}

#[tokio::test]
async fn a_connection_error_fails_over_to_the_next_channel() {
    let fixture = fixture(FixtureOptions {
        responses_c2: HashMap::from([(
            "glm-5.1".to_string(),
            FakeResponse::new(200, "{\"served_by\":\"glm-via-c2\"}"),
        )]),
        dead_channel: Some(CH1),
        ..FixtureOptions::new()
    })
    .await;

    let (status, body) = proxy_request(fixture.state.clone(), "glm-5.1").await;

    assert_eq!(status, 200);
    assert!(body.contains("glm-via-c2"), "body: {}", body);
    // The dead channel never reached its upstream; the live one served it.
    assert!(fixture.upstream_c1.hits().is_empty());
    assert_eq!(fixture.upstream_c2.hits(), vec!["glm-5.1"]);

    let audits = audits(&fixture);
    assert_eq!(audits.len(), 1);
    let routes = audits[0].routes.as_ref().unwrap();
    assert_eq!(routes.len(), 2);
    assert_eq!(routes[0].status_code, 0, "a connection error has no status");
    assert!(routes[0]
        .error_message
        .as_ref()
        .unwrap()
        .contains("Connection error"));
}

#[tokio::test]
async fn a_hanging_upstream_times_out_and_fails_over() {
    let fixture = fixture(FixtureOptions {
        responses_c1: HashMap::from([(
            "glm-5.1".to_string(),
            FakeResponse::slow(200, "{\"served_by\":\"slow\"}", 3_000),
        )]),
        responses_c2: HashMap::from([
            (
                "glm-5.1".to_string(),
                FakeResponse::slow(200, "{\"served_by\":\"slow\"}", 3_000),
            ),
            (
                "minimax-m3.1-flash".to_string(),
                FakeResponse::new(200, "{\"served_by\":\"minimax\"}"),
            ),
        ]),
        // The fallback model is served by the second channel.
        bindings: vec![
            (CH1, "glm-5.1"),
            (CH2, "glm-5.1"),
            (CH2, "minimax-m3.1-flash"),
        ],
        upstream_timeout_secs: 1,
        ..FixtureOptions::new()
    })
    .await;

    let (status, body) = proxy_request(fixture.state.clone(), "glm-5.1").await;

    // Both glm-5.1 channels hung and timed out; the fallback served it.
    assert_eq!(status, 200);
    assert!(body.contains("minimax"), "body: {}", body);
    assert_eq!(fixture.upstream_c1.hits(), vec!["glm-5.1"]);
    assert_eq!(
        fixture.upstream_c2.hits(),
        vec!["glm-5.1", "minimax-m3.1-flash"]
    );

    let audits = audits(&fixture);
    assert_eq!(audits.len(), 1);
    let routes = audits[0].routes.as_ref().unwrap();
    assert_eq!(routes.len(), 3);
    assert_eq!(routes[0].status_code, 0);
    let error = routes[0].error_message.clone().unwrap().to_lowercase();
    assert!(
        error.contains("timed out") || error.contains("timeout"),
        "the audit must show that the upstream timed out, not just that the \
         request failed: {}",
        error
    );
}

#[tokio::test]
async fn a_successful_request_records_one_audit_row() {
    let fixture = fixture(FixtureOptions {
        responses_c1: HashMap::from([(
            "glm-5.1".to_string(),
            FakeResponse::new(200, "{\"served_by\":\"glm\"}"),
        )]),
        ..FixtureOptions::new()
    })
    .await;

    let (status, body) = proxy_request(fixture.state.clone(), "glm-5.1").await;

    assert_eq!(status, 200);
    assert!(body.contains("glm"), "body: {}", body);
    assert_eq!(fixture.upstream_c1.hits(), vec!["glm-5.1"]);

    let audits = audits(&fixture);
    assert_eq!(audits.len(), 1);
    assert_eq!(audits[0].status_code, 200);
    assert_eq!(audits[0].model_name, "glm-5.1");
    assert_eq!(audits[0].original_model.as_deref(), Some("glm-5.1"));
    assert_eq!(audits[0].model_override_reason, None);
    let routes = audits[0].routes.as_ref().unwrap();
    assert_eq!(routes.len(), 1);
    assert_eq!(routes[0].status_code, 200);
}

// ── Streaming (SSE) ────────────────────────────────────────────────────────

#[tokio::test]
async fn a_streaming_request_forwards_the_events_and_audits_them() {
    let fixture = fixture(FixtureOptions {
        responses_c1: HashMap::from([(
            "glm-5.1".to_string(),
            FakeResponse::sse(
                "data: {\"choices\":[{\"delta\":{\"content\":\"he\"}}]}\n\n\
                 data: {\"choices\":[{\"delta\":{\"content\":\"llo\"}}]}\n\n\
                 data: [DONE]\n\n",
            ),
        )]),
        ..FixtureOptions::new()
    })
    .await;

    let (status, body) = proxy_stream_request(fixture.state.clone(), "glm-5.1").await;

    assert_eq!(status, 200);
    assert!(body.contains("hello") || body.contains("he"), "body: {}", body);

    let audits = audits(&fixture);
    assert_eq!(audits.len(), 1);
    assert!(audits[0].stream, "the audit must be marked as a stream");
    assert_eq!(audits[0].status_code, 200);
    assert!(
        audits[0].response_body.contains("hello")
            || audits[0].response_body.contains("he"),
        "the audit must contain the streamed events: {}",
        audits[0].response_body
    );
}

#[tokio::test]
async fn an_sse_error_event_circuit_breaks_the_channel() {
    let fixture = fixture(FixtureOptions {
        responses_c1: HashMap::from([(
            "glm-5.1".to_string(),
            FakeResponse::sse(
                "event: error\ndata: {\"error\":{\"message\":\"upstream exploded\"}}\n\n",
            ),
        )]),
        responses_c2: HashMap::from([(
            "glm-5.1".to_string(),
            FakeResponse::sse("data: {\"choices\":[{\"delta\":{\"content\":\"ok\"}}]}\n\ndata: [DONE]\n\n"),
        )]),
        ..FixtureOptions::new()
    })
    .await;

    // The stream is already committed to the client, so the error event is
    // forwarded rather than turned into another model.
    let (status, body) = proxy_stream_request(fixture.state.clone(), "glm-5.1").await;
    assert_eq!(status, 200);
    assert!(body.contains("upstream exploded"), "body: {}", body);
    assert_eq!(fixture.upstream_c1.hits(), vec!["glm-5.1"]);

    // The (channel, model) pair is circuit-broken now: the next request skips
    // the channel that produced the error event.
    let (status, body) = proxy_stream_request(fixture.state.clone(), "glm-5.1").await;
    assert_eq!(status, 200);
    assert!(body.contains("ok"), "body: {}", body);
    assert_eq!(
        fixture.upstream_c1.hits(),
        vec!["glm-5.1"],
        "the circuit-broken channel must be skipped"
    );
    assert_eq!(fixture.upstream_c2.hits(), vec!["glm-5.1"]);
}

#[tokio::test]
async fn a_streaming_request_fails_over_to_the_next_channel_on_5xx() {
    let fixture = fixture(FixtureOptions {
        responses_c1: HashMap::from([(
            "glm-5.1".to_string(),
            FakeResponse::new(500, "{\"error\":\"boom\"}"),
        )]),
        responses_c2: HashMap::from([(
            "glm-5.1".to_string(),
            FakeResponse::sse("data: {\"choices\":[{\"delta\":{\"content\":\"ok\"}}]}\n\ndata: [DONE]\n\n"),
        )]),
        ..FixtureOptions::new()
    })
    .await;

    let (status, body) = proxy_stream_request(fixture.state.clone(), "glm-5.1").await;

    assert_eq!(status, 200);
    assert!(body.contains("ok"), "body: {}", body);
    assert_eq!(fixture.upstream_c1.hits(), vec!["glm-5.1"]);
    assert_eq!(fixture.upstream_c2.hits(), vec!["glm-5.1"]);

    let audits = audits(&fixture);
    assert_eq!(audits.len(), 1);
    assert!(audits[0].stream);
    let routes = audits[0].routes.as_ref().unwrap();
    assert_eq!(routes.len(), 2);
    assert_eq!(routes[0].status_code, 500);
    assert_eq!(routes[1].status_code, 200);
}

#[tokio::test]
async fn a_streaming_request_falls_back_when_every_channel_fails() {
    let fixture = fixture(FixtureOptions {
        responses_c1: HashMap::from([
            (
                "glm-5.1".to_string(),
                FakeResponse::new(404, "{\"error\":\"no such model\"}"),
            ),
            (
                "minimax-m3.1-flash".to_string(),
                FakeResponse::sse("data: {\"choices\":[{\"delta\":{\"content\":\"from-minimax\"}}]}\n\ndata: [DONE]\n\n"),
            ),
        ]),
        responses_c2: HashMap::from([(
            "glm-5.1".to_string(),
            FakeResponse::new(404, "{\"error\":\"no such model\"}"),
        )]),
        ..FixtureOptions::new()
    })
    .await;

    let (status, body) = proxy_stream_request(fixture.state.clone(), "glm-5.1").await;

    // The fallback served the stream.
    assert_eq!(status, 200);
    assert!(body.contains("from-minimax"), "body: {}", body);
    assert_eq!(
        fixture.upstream_c1.hits(),
        vec!["glm-5.1", "minimax-m3.1-flash"]
    );
    assert_eq!(fixture.upstream_c2.hits(), vec!["glm-5.1"]);

    let audits = audits(&fixture);
    assert_eq!(audits.len(), 1, "the chain must not produce a row per attempt");
    assert!(audits[0].stream);
    assert_eq!(audits[0].model_name, "minimax-m3.1-flash");
    assert_eq!(audits[0].original_model.as_deref(), Some("glm-5.1"));
    assert_eq!(
        audits[0].model_override_reason.as_deref(),
        Some("model_fallback")
    );
    let routes = audits[0].routes.as_ref().unwrap();
    assert_eq!(routes.len(), 3);
}

// ── Anthropic protocol ─────────────────────────────────────────────────────

#[tokio::test]
async fn an_anthropic_request_is_forwarded_to_the_messages_endpoint() {
    let fixture = fixture(FixtureOptions {
        responses_c1: HashMap::from([(
            "glm-5.1".to_string(),
            FakeResponse::new(200, "{\"content\":[{\"type\":\"text\",\"text\":\"hi\"}]}"),
        )]),
        ..FixtureOptions::new()
    })
    .await;

    let mut headers = HeaderMap::new();
    headers.insert("authorization", format!("Bearer {}", RAW_KEY).parse().unwrap());
    headers.insert("x-api-key", "client-key".parse().unwrap());
    headers.insert("anthropic-version", "2023-06-01".parse().unwrap());
    let body = "{\"model\":\"glm-5.1\",\"max_tokens\":16,\"messages\":[{\"role\":\"user\",\"content\":\"hi\"}]}";

    let response = llm_gateway_api::proxy::messages(
        axum::extract::State(fixture.state.clone()),
        headers,
        body.to_string(),
    )
    .await
    .expect("the anthropic request should succeed");

    assert_eq!(response.status().as_u16(), 200);

    let requests = fixture.upstream_c1.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(
        requests[0].path, "/v1/messages",
        "the anthropic protocol must keep the /v1 prefix"
    );
    assert_eq!(requests[0].model, "glm-5.1");
    assert_eq!(
        requests[0].anthropic_version.as_deref(),
        Some("2023-06-01"),
        "the gateway must set the anthropic-version header"
    );
    assert_eq!(
        requests[0].x_api_key.as_deref(),
        Some("upstream-key"),
        "the upstream credentials must be used, not the client's"
    );

    let audits = audits(&fixture);
    assert_eq!(audits.len(), 1);
    assert_eq!(audits[0].protocol, "anthropic");
}

#[tokio::test]
async fn an_anthropic_request_falls_back_when_the_model_is_not_registered() {
    let fixture = fixture(FixtureOptions {
        responses_c1: HashMap::from([(
            "minimax-m3.1-flash".to_string(),
            FakeResponse::new(200, "{\"content\":[{\"type\":\"text\",\"text\":\"from-minimax\"}]}"),
        )]),
        registered_models: vec!["minimax-m3.1-flash".to_string()],
        ..FixtureOptions::new()
    })
    .await;

    let mut headers = HeaderMap::new();
    headers.insert("authorization", format!("Bearer {}", RAW_KEY).parse().unwrap());
    let body = "{\"model\":\"glm-5.1\",\"max_tokens\":16,\"messages\":[{\"role\":\"user\",\"content\":\"hi\"}]}";

    let response = llm_gateway_api::proxy::messages(
        axum::extract::State(fixture.state.clone()),
        headers,
        body.to_string(),
    )
    .await
    .expect("the anthropic request should succeed");

    assert_eq!(response.status().as_u16(), 200);
    assert_eq!(fixture.upstream_c1.hits(), vec!["minimax-m3.1-flash"]);

    let audits = audits(&fixture);
    assert_eq!(audits.len(), 1);
    assert_eq!(audits[0].protocol, "anthropic");
    assert_eq!(audits[0].original_model.as_deref(), Some("glm-5.1"));
    assert_eq!(audits[0].model_name, "minimax-m3.1-flash");
}

// ── Channel filtering ──────────────────────────────────────────────────────

#[tokio::test]
async fn a_channel_of_another_group_is_not_tried() {
    // The key's user is in group "g-1"; channel-1 belongs to "g-2" and must
    // not be used.
    let fixture = fixture(FixtureOptions {
        responses_c1: HashMap::from([(
            "glm-5.1".to_string(),
            FakeResponse::new(200, "{\"served_by\":\"c1\"}"),
        )]),
        responses_c2: HashMap::from([(
            "glm-5.1".to_string(),
            FakeResponse::new(200, "{\"served_by\":\"c2\"}"),
        )]),
        user_group: Some("g-1"),
        channel_group: Some((CH1, "g-2")),
        ..FixtureOptions::new()
    })
    .await;

    let (status, body) = proxy_request(fixture.state.clone(), "glm-5.1").await;

    assert_eq!(status, 200);
    assert!(body.contains("c2"), "body: {}", body);
    assert!(
        fixture.upstream_c1.hits().is_empty(),
        "a channel of another group must not be used"
    );
    assert_eq!(fixture.upstream_c2.hits(), vec!["glm-5.1"]);
}

#[tokio::test]
async fn a_channel_outside_its_availability_window_is_not_tried() {
    // An empty window (start == end) is never inside.
    let fixture = fixture(FixtureOptions {
        responses_c1: HashMap::from([(
            "glm-5.1".to_string(),
            FakeResponse::new(200, "{\"served_by\":\"c1\"}"),
        )]),
        responses_c2: HashMap::from([(
            "glm-5.1".to_string(),
            FakeResponse::new(200, "{\"served_by\":\"c2\"}"),
        )]),
        channel_available_hours: Some((
            CH1,
            vec![TimeSlot {
                days: vec!["mon".to_string(), "tue".to_string(), "wed".to_string()],
                start: "00:00".to_string(),
                end: "00:00".to_string(),
            }],
        )),
        ..FixtureOptions::new()
    })
    .await;

    let (status, body) = proxy_request(fixture.state.clone(), "glm-5.1").await;

    assert_eq!(status, 200);
    assert!(body.contains("c2"), "body: {}", body);
    assert!(
        fixture.upstream_c1.hits().is_empty(),
        "a channel outside its availability window must not be used"
    );
    assert_eq!(fixture.upstream_c2.hits(), vec!["glm-5.1"]);
}

#[tokio::test]
async fn a_disabled_channel_is_not_tried() {
    let fixture = fixture(FixtureOptions {
        responses_c1: HashMap::from([(
            "glm-5.1".to_string(),
            FakeResponse::new(200, "{\"served_by\":\"c1\"}"),
        )]),
        responses_c2: HashMap::from([(
            "glm-5.1".to_string(),
            FakeResponse::new(200, "{\"served_by\":\"c2\"}"),
        )]),
        disabled_channel: Some(CH1),
        ..FixtureOptions::new()
    })
    .await;

    let (status, body) = proxy_request(fixture.state.clone(), "glm-5.1").await;

    assert_eq!(status, 200);
    assert!(body.contains("c2"), "body: {}", body);
    assert!(fixture.upstream_c1.hits().is_empty());
    assert_eq!(fixture.upstream_c2.hits(), vec!["glm-5.1"]);
}

#[tokio::test]
async fn a_disabled_model_binding_is_not_tried() {
    // The channel is enabled, but the model is not bound to it anymore.
    let fixture = fixture(FixtureOptions {
        responses_c1: HashMap::from([(
            "glm-5.1".to_string(),
            FakeResponse::new(200, "{\"served_by\":\"c1\"}"),
        )]),
        responses_c2: HashMap::from([(
            "glm-5.1".to_string(),
            FakeResponse::new(200, "{\"served_by\":\"c2\"}"),
        )]),
        disabled_channel_model: Some(CH1),
        ..FixtureOptions::new()
    })
    .await;

    let (status, body) = proxy_request(fixture.state.clone(), "glm-5.1").await;

    assert_eq!(status, 200);
    assert!(body.contains("c2"), "body: {}", body);
    assert!(fixture.upstream_c1.hits().is_empty());
    assert_eq!(fixture.upstream_c2.hits(), vec!["glm-5.1"]);
}

#[tokio::test]
async fn a_provider_without_the_protocol_endpoint_is_skipped() {
    // The provider only exposes an "openai" endpoint, so it cannot serve an
    // Anthropic request — the gateway must say so instead of failing with
    // reqwest's "relative URL without a base".
    let fixture = fixture(FixtureOptions {
        responses_c1: HashMap::from([
            (
                "glm-5.1".to_string(),
                FakeResponse::new(200, "{\"served_by\":\"glm\"}"),
            ),
            (
                "minimax-m3.1-flash".to_string(),
                FakeResponse::new(200, "{\"served_by\":\"minimax\"}"),
            ),
        ]),
        anthropic_endpoint: false,
        ..FixtureOptions::new()
    })
    .await;

    let mut headers = HeaderMap::new();
    headers.insert("authorization", format!("Bearer {}", RAW_KEY).parse().unwrap());
    let body = "{\"model\":\"glm-5.1\",\"max_tokens\":16,\"messages\":[{\"role\":\"user\",\"content\":\"hi\"}]}";

    let result = llm_gateway_api::proxy::messages(
        axum::extract::State(fixture.state.clone()),
        headers,
        body.to_string(),
    )
    .await;

    // Every channel was skipped for the same reason.
    let err = result.expect_err("the request cannot be served");
    assert!(
        err.message().contains("has no 'anthropic' endpoint"),
        "message: {}",
        err.message()
    );
    assert!(fixture.upstream_c1.hits().is_empty());
}

// ── Billing ────────────────────────────────────────────────────────────────

/// The usage events the proxy published.
fn usages(fixture: &Fixture) -> Vec<UsageEvent> {
    fixture.publisher.usages.lock().unwrap().clone()
}

#[tokio::test]
async fn an_openai_response_records_its_token_usage() {
    let fixture = fixture(FixtureOptions {
        responses_c1: HashMap::from([(
            "glm-5.1".to_string(),
            FakeResponse::new(
                200,
                "{\"choices\":[{\"message\":{\"content\":\"hi\"}}],\"usage\":{\"prompt_tokens\":100,\
                 \"completion_tokens\":50,\"prompt_tokens_details\":{\"cache_read_tokens\":20}}}",
            ),
        )]),
        pricing: Some(per_token_pricing("pp-1")),
        ..FixtureOptions::new()
    })
    .await;

    let (status, _body) = proxy_request(fixture.state.clone(), "glm-5.1").await;
    assert_eq!(status, 200);

    let usages = usages(&fixture);
    assert_eq!(usages.len(), 1, "one request must produce one usage event");
    let usage = &usages[0];
    // OpenAI's prompt_tokens includes the cached ones.
    assert_eq!(usage.input_tokens, Some(80));
    assert_eq!(usage.output_tokens, Some(50));
    assert_eq!(usage.cache_read_tokens, Some(20));
    // 80 input + 50 output + 20 cache read at $3.00 / $6.00 / $0.30 per 1M.
    assert_eq!(usage.cost, 24_000 + 30_000 + 600);
    assert_eq!(usage.model_name, "glm-5.1");
    assert_eq!(usage.protocol, "openai");
    // Weighted tokens price the output and the cache relative to the input:
    // 80 + 50 × (6.00/3.00) + 20 × (0.30/3.00) = 182.
    assert_eq!(usage.weighted_tokens, 182);
}

#[tokio::test]
async fn an_anthropic_response_records_its_token_usage() {
    let fixture = fixture(FixtureOptions {
        responses_c1: HashMap::from([(
            "glm-5.1".to_string(),
            FakeResponse::new(
                200,
                "{\"content\":[{\"type\":\"text\",\"text\":\"hi\"}],\"usage\":{\"input_tokens\":100,\
                 \"output_tokens\":50,\"cache_read_input_tokens\":20}}",
            ),
        )]),
        pricing: Some(per_token_pricing("pp-1")),
        ..FixtureOptions::new()
    })
    .await;

    let mut headers = HeaderMap::new();
    headers.insert("authorization", format!("Bearer {}", RAW_KEY).parse().unwrap());
    let body = "{\"model\":\"glm-5.1\",\"max_tokens\":16,\"messages\":[{\"role\":\"user\",\"content\":\"hi\"}]}";

    let response = llm_gateway_api::proxy::messages(
        axum::extract::State(fixture.state.clone()),
        headers,
        body.to_string(),
    )
    .await
    .expect("the anthropic request should succeed");
    assert_eq!(response.status().as_u16(), 200);

    let usages = usages(&fixture);
    assert_eq!(usages.len(), 1);
    let usage = &usages[0];
    // Anthropic's input_tokens already exclude the cache.
    assert_eq!(usage.input_tokens, Some(100));
    assert_eq!(usage.output_tokens, Some(50));
    assert_eq!(usage.cache_read_tokens, Some(20));
    assert_eq!(usage.cost, 30_000 + 30_000 + 600);
    assert_eq!(usage.protocol, "anthropic");
}

#[tokio::test]
async fn the_markup_ratio_is_applied_to_the_cost() {
    let fixture = fixture(FixtureOptions {
        responses_c1: HashMap::from([(
            "glm-5.1".to_string(),
            FakeResponse::new(
                200,
                "{\"choices\":[],\"usage\":{\"prompt_tokens\":1000000,\"completion_tokens\":0}}",
            ),
        )]),
        pricing: Some(per_token_pricing("pp-1")),
        markup_ratio: 20_000,
        ..FixtureOptions::new()
    })
    .await;

    let (status, _body) = proxy_request(fixture.state.clone(), "glm-5.1").await;
    assert_eq!(status, 200);

    let usages = usages(&fixture);
    assert_eq!(usages.len(), 1);
    // $3.00/M on 1M tokens = 300_000_000 subunits, doubled by the 200% markup.
    assert_eq!(usages[0].cost, 600_000_000);
}

#[tokio::test]
async fn a_streamed_response_records_its_token_usage() {
    let fixture = fixture(FixtureOptions {
        responses_c1: HashMap::from([(
            "glm-5.1".to_string(),
            FakeResponse::sse(
                "data: {\"choices\":[{\"delta\":{\"content\":\"hi\"}}]}\n\n\
                 data: {\"choices\":[],\"usage\":{\"prompt_tokens\":10,\"completion_tokens\":2}}\n\n\
                 data: [DONE]\n\n",
            ),
        )]),
        pricing: Some(per_token_pricing("pp-1")),
        ..FixtureOptions::new()
    })
    .await;

    let (status, _body) = proxy_stream_request(fixture.state.clone(), "glm-5.1").await;
    assert_eq!(status, 200);

    let usages = usages(&fixture);
    assert_eq!(usages.len(), 1);
    assert_eq!(usages[0].input_tokens, Some(10));
    assert_eq!(usages[0].output_tokens, Some(2));
    // 10 input + 2 output at $3.00 / $6.00 per 1M.
    assert_eq!(usages[0].cost, 3_000 + 1_200);
}

#[tokio::test]
async fn a_request_without_a_pricing_policy_is_not_billed() {
    let fixture = fixture(FixtureOptions {
        responses_c1: HashMap::from([(
            "glm-5.1".to_string(),
            FakeResponse::new(
                200,
                "{\"choices\":[],\"usage\":{\"prompt_tokens\":100,\"completion_tokens\":50}}",
            ),
        )]),
        ..FixtureOptions::new()
    })
    .await;

    let (status, _body) = proxy_request(fixture.state.clone(), "glm-5.1").await;
    assert_eq!(status, 200);

    let usages = usages(&fixture);
    assert_eq!(usages.len(), 1);
    assert_eq!(usages[0].input_tokens, Some(100));
    assert_eq!(usages[0].cost, 0, "without a pricing policy nothing is charged");
}

// ── Rate limiting ──────────────────────────────────────────────────────────

#[tokio::test]
async fn a_key_over_its_rate_limit_is_rejected() {
    let fixture = fixture(FixtureOptions {
        responses_c1: HashMap::from([(
            "glm-5.1".to_string(),
            FakeResponse::new(200, "{\"served_by\":\"glm\"}"),
        )]),
        rate_limit: Some(2),
        ..FixtureOptions::new()
    })
    .await;

    // The first two requests are served.
    for _ in 0..2 {
        let (status, _body) = proxy_request(fixture.state.clone(), "glm-5.1").await;
        assert_eq!(status, 200);
    }

    // The third one is over the limit.
    let mut headers = HeaderMap::new();
    headers.insert("authorization", format!("Bearer {}", RAW_KEY).parse().unwrap());
    let body = "{\"model\":\"glm-5.1\",\"messages\":[{\"role\":\"user\",\"content\":\"hi\"}]}";
    let response = proxy_with_protocol(
        axum::extract::State(fixture.state.clone()),
        headers,
        body.to_string(),
    )
    .await
    .expect_err("the request must be rejected");

    assert_eq!(response.status_code(), 429);
    assert!(response.message().contains("Rate limit exceeded"));
    assert_eq!(
        response.status_code(),
        429,
        "the client must see a 429, not a 500"
    );

    // The rejected request never reached the upstream.
    assert_eq!(fixture.upstream_c1.hits(), vec!["glm-5.1", "glm-5.1"]);
}

#[tokio::test]
async fn a_key_without_a_rate_limit_is_never_rejected() {
    let fixture = fixture(FixtureOptions {
        responses_c1: HashMap::from([(
            "glm-5.1".to_string(),
            FakeResponse::new(200, "{\"served_by\":\"glm\"}"),
        )]),
        rate_limit: None,
        ..FixtureOptions::new()
    })
    .await;

    for _ in 0..5 {
        let (status, _body) = proxy_request(fixture.state.clone(), "glm-5.1").await;
        assert_eq!(status, 200);
    }
    assert_eq!(fixture.upstream_c1.hits().len(), 5);
}

// ── Merged 1.9.x semantics ────────────────────────────────────────────────

#[tokio::test]
async fn the_fallback_chain_continues_past_a_candidate_that_answers_4xx() {
    // Three models in the group: the requested one, a candidate that answers
    // 4xx, and a candidate that works. The 4xx must not end the chain.
    let fixture = fixture(FixtureOptions {
        responses_c1: HashMap::from([
            (
                "glm-5.1".to_string(),
                FakeResponse::new(404, "{\"error\":\"no such model\"}"),
            ),
            (
                "candidate-1".to_string(),
                FakeResponse::new(400, "{\"error\":\"bad request upstream\"}"),
            ),
            (
                "candidate-2".to_string(),
                FakeResponse::new(200, "{\"served_by\":\"candidate-2\"}"),
            ),
        ]),
        responses_c2: HashMap::from([(
            "glm-5.1".to_string(),
            FakeResponse::new(404, "{\"error\":\"no such model\"}"),
        )]),
        registered_models: vec![
            "glm-5.1".to_string(),
            "candidate-1".to_string(),
            "candidate-2".to_string(),
        ],
        bindings: vec![
            (CH1, "glm-5.1"),
            (CH2, "glm-5.1"),
            (CH1, "candidate-1"),
            (CH1, "candidate-2"),
        ],
        fallback_group: vec![
            "glm-5.1".to_string(),
            "candidate-1".to_string(),
            "candidate-2".to_string(),
        ],
        ..FixtureOptions::new()
    })
    .await;

    let (status, body) = proxy_request(fixture.state.clone(), "glm-5.1").await;

    assert_eq!(status, 200);
    assert!(body.contains("candidate-2"), "body: {}", body);

    // The chain walked: the requested model, then the 4xx candidate, then the
    // one that worked.
    assert_eq!(
        fixture.upstream_c1.hits(),
        vec!["glm-5.1", "candidate-1", "candidate-2"]
    );
    assert_eq!(fixture.upstream_c2.hits(), vec!["glm-5.1"]);

    // One audit row for the whole chain.
    let audits = audits(&fixture);
    assert_eq!(audits.len(), 1);
    assert_eq!(audits[0].status_code, 200);
    assert_eq!(audits[0].model_name, "candidate-2");
    assert_eq!(audits[0].original_model.as_deref(), Some("glm-5.1"));
    let routes = audits[0].routes.as_ref().unwrap();
    assert_eq!(routes.len(), 4, "routes: {:?}", routes);
    assert_eq!(routes[2].model, "candidate-1");
    assert_eq!(routes[2].status_code, 400);
    assert_eq!(routes[3].model, "candidate-2");
    assert_eq!(routes[3].status_code, 200);
}

#[tokio::test]
async fn a_sse_error_payload_without_an_event_line_is_recorded_as_502() {
    // z.ai style: the error arrives as a plain data line, without
    // "event: error". It must not be recorded as a successful stream.
    let fixture = fixture(FixtureOptions {
        responses_c1: HashMap::from([(
            "glm-5.1".to_string(),
            FakeResponse::sse(
                "data: {\"error\":{\"code\":\"1302\",\"message\":\"upstream exploded\"}}\n\n",
            ),
        )]),
        ..FixtureOptions::new()
    })
    .await;

    let (status, body) = proxy_stream_request(fixture.state.clone(), "glm-5.1").await;

    // The stream was already committed to the client, so the client sees it.
    assert_eq!(status, 200);
    assert!(body.contains("upstream exploded"), "body: {}", body);

    // The audit must not call it a success.
    let audits = audits(&fixture);
    assert_eq!(audits.len(), 1);
    assert_eq!(
        audits[0].status_code, 502,
        "an SSE error payload must be recorded as a failure"
    );
}

#[tokio::test]
async fn the_routing_failure_audit_row_explains_why_routing_failed() {
    let fixture = fixture(FixtureOptions {
        responses_c1: HashMap::from([(
            "minimax-m3.1-flash".to_string(),
            FakeResponse::new(200, "{\"served_by\":\"minimax\"}"),
        )]),
        registered_models: vec!["minimax-m3.1-flash".to_string()],
        // The key's group does not mention glm-5.1, so there is nothing to
        // fall back to.
        fallback_group: vec![
            "minimax-m3.1-flash".to_string(),
            "another-model".to_string(),
        ],
        ..FixtureOptions::new()
    })
    .await;

    // "glm-5.1" is not registered and no group contains it → nothing to serve.
    let (status, _body) = proxy_request(fixture.state.clone(), "glm-5.1").await;
    assert_eq!(status, 404);

    let audits = audits(&fixture);
    assert_eq!(audits.len(), 1, "a routing failure must be audited");
    let audit = &audits[0];
    assert_eq!(audit.status_code, 404);
    assert_eq!(audit.model_name, "glm-5.1", "the requested model");
    assert_eq!(audit.original_model.as_deref(), Some("glm-5.1"));

    let routes = audit.routes.as_ref().expect("the routes must explain the failure");
    assert_eq!(routes.len(), 1);
    assert!(
        routes[0]
            .error_message
            .as_ref()
            .unwrap()
            .contains("not in registry"),
        "the route must say why routing failed: {:?}",
        routes[0]
    );
}

// ── Per-model request parameter overrides ──────────────────────────────────

/// The client's body: it explicitly disables thinking and carries a second
/// key inside `thinking` that the binding's override must not inherit.
const CLIENT_BODY: &str = concat!(
    r#"{"model":"glm-5.1","thinking":{"type":"disabled","budget_tokens":100},"#,
    r#""messages":[{"role":"user","content":"hi"}]}"#
);

/// The body the fake upstream received, parsed.
fn received_body(fixture: &Fixture) -> serde_json::Value {
    let requests = fixture.upstream_c1.requests();
    assert_eq!(requests.len(), 1, "the upstream must be called once");
    serde_json::from_str(&requests[0].body).expect("the upstream received JSON")
}

#[tokio::test]
async fn the_override_reaches_the_upstream_instead_of_the_clients_value() {
    // The client sends {"model":"glm-5.1","thinking":{"type":"disabled"}};
    // the binding carries {"thinking":{"type":"adaptive"}}.
    let fixture = fixture(FixtureOptions {
        responses_c1: HashMap::from([(
            "glm-5.1".to_string(),
            FakeResponse::new(200, "{\"served_by\":\"glm\"}"),
        )]),
        extra_params: Some(serde_json::json!({"thinking": {"type": "adaptive"}})),
        ..FixtureOptions::new()
    })
    .await;

    let (status, _body) = proxy_request_with_body(fixture.state.clone(), CLIENT_BODY).await;
    assert_eq!(status, 200);

    let received = received_body(&fixture);
    assert_eq!(
        received["thinking"],
        serde_json::json!({"type": "adaptive"})
    );
    assert_ne!(received["thinking"]["type"], serde_json::json!("disabled"));

    // The audit keeps the client's body — the override only shapes the
    // request the upstream receives.
    let audits = audits(&fixture);
    assert_eq!(audits.len(), 1);
    assert!(
        audits[0].request_body.contains("\"disabled\""),
        "the audit must record the client's body: {}",
        audits[0].request_body
    );
}

#[tokio::test]
async fn the_registry_cache_carries_the_bindings_override_set() {
    // The registry cache is filled by `do_reload` from the very same rows
    // the storage holds. The binding's override set must survive that hop —
    // without it the feature is dead for every request the cache serves.
    let fixture = fixture(FixtureOptions {
        registered_models: vec!["glm-5.1".to_string()],
        bindings: vec![(CH1, "glm-5.1")],
        production_registry: true,
        extra_params: Some(serde_json::json!({"thinking": {"type": "adaptive"}})),
        ..FixtureOptions::new()
    })
    .await;

    let resolved = fixture.state.registry.resolve_by_model("glm-5.1").await;
    assert_eq!(resolved.len(), 1, "the cache must hold the channel");
    let enriched = resolved[0]
        .model_overrides
        .get("glm-5.1")
        .expect("the cache must hold the model's binding");
    assert_eq!(
        enriched.extra_params,
        Some(serde_json::json!({"thinking": {"type": "adaptive"}})),
        "the reload must carry the binding's override set into the cache"
    );
}

#[tokio::test]
async fn the_override_also_applies_on_the_registry_cache_path() {
    // The registry cache is the path almost every production request takes,
    // and it is built by `do_reload` from the storage rows. The binding is
    // removed from the storage after the reload, so only the cache can
    // serve the request — the override set must have survived the reload.
    let fixture = fixture(FixtureOptions {
        responses_c1: HashMap::from([(
            "glm-5.1".to_string(),
            FakeResponse::new(200, "{\"served_by\":\"glm\"}"),
        )]),
        // Only the requested model is registered: neither the database nor
        // the fallback chain can serve the request — only the cache can.
        registered_models: vec!["glm-5.1".to_string()],
        bindings: vec![(CH1, "glm-5.1")],
        production_registry: true,
        extra_params: Some(serde_json::json!({"thinking": {"type": "adaptive"}})),
        ..FixtureOptions::new()
    })
    .await;

    // The database no longer holds the binding: the request can only be
    // served through the registry cache.
    fixture.storage.channel_models.lock().unwrap().clear();

    let (status, _body) = proxy_request_with_body(fixture.state.clone(), CLIENT_BODY).await;
    assert_eq!(status, 200);

    let received = received_body(&fixture);
    assert_eq!(
        received["thinking"],
        serde_json::json!({"type": "adaptive"})
    );
    assert_ne!(received["thinking"]["type"], serde_json::json!("disabled"));

    // The cached channel served the request — the database holds no binding
    // for the model, so no other route could have served it.
    let audits = audits(&fixture);
    assert_eq!(audits.len(), 1);
    let routes = audits[0]
        .routes
        .as_ref()
        .expect("the routes must be recorded");
    assert_eq!(routes.len(), 1);
    assert_eq!(routes[0].channel_id, CH1);
}

// ── /v1/models fallback aliases ───────────────────────────────────────────

/// GET /v1/models for the key of the fixture.
async fn list_models(fixture: &Fixture) -> Vec<String> {
    let mut headers = HeaderMap::new();
    headers.insert(
        "authorization",
        format!("Bearer {}", RAW_KEY).parse().unwrap(),
    );
    let response = llm_gateway_api::models::list_models(
        axum::extract::State(fixture.state.clone()),
        headers,
    )
    .await
    .expect("listing models must succeed");

    response
        .0
        .get("data")
        .and_then(|d| d.as_array())
        .map(|items| {
            items
                .iter()
                .filter_map(|m| m.get("id").and_then(|id| id.as_str()))
                .map(|id| id.to_string())
                .collect()
        })
        .unwrap_or_default()
}

#[tokio::test]
async fn a_model_served_only_through_the_fallback_is_listed_in_v1_models() {
    // "glm-5.1" has no channel of its own — it is served by minimax through
    // the fallback group. A client must be able to see it.
    let fixture = fixture(FixtureOptions {
        responses_c1: HashMap::from([(
            "minimax-m3.1-flash".to_string(),
            FakeResponse::new(200, "{\"served_by\":\"minimax\"}"),
        )]),
        registered_models: vec!["minimax-m3.1-flash".to_string()],
        ..FixtureOptions::new()
    })
    .await;

    let models = list_models(&fixture).await;
    assert!(
        models.iter().any(|m| m == "glm-5.1"),
        "the fallback alias must be listed: {:?}",
        models
    );
    assert!(
        models.iter().any(|m| m == "minimax-m3.1-flash"),
        "the servable model must be listed: {:?}",
        models
    );

    // And the listed alias is actually servable.
    let (status, body) = proxy_request(fixture.state.clone(), "glm-5.1").await;
    assert_eq!(status, 200);
    assert!(body.contains("minimax"), "body: {}", body);
}

#[tokio::test]
async fn a_key_without_a_fallback_config_does_not_see_the_aliases() {
    // The alias belongs to the key's fallback config — a key without one
    // must not be offered a model it cannot serve.
    let fixture = fixture(FixtureOptions {
        responses_c1: HashMap::from([(
            "minimax-m3.1-flash".to_string(),
            FakeResponse::new(200, "{\"served_by\":\"minimax\"}"),
        )]),
        registered_models: vec!["minimax-m3.1-flash".to_string()],
        with_fallback: false,
        ..FixtureOptions::new()
    })
    .await;

    let models = list_models(&fixture).await;
    assert!(
        !models.iter().any(|m| m == "glm-5.1"),
        "a key without a fallback config must not see the alias: {:?}",
        models
    );
    assert!(models.iter().any(|m| m == "minimax-m3.1-flash"));
}

// ── Streaming and the upstream timeout ──────────────────────────────────────

/// A stream that keeps producing, slowly, must not be severed by the
/// upstream timeout: the timeout bounds the *idle gap* between chunks, not
/// the wall-clock length of the generation.
///
/// (Issue #14: the timeout was applied as reqwest's total request deadline —
/// "from when the request starts connecting until the response body has
/// finished" — which cut every generation longer than the deadline at ~30 s
/// while still answering HTTP 200.)
#[tokio::test]
async fn a_slow_stream_is_not_truncated_by_the_upstream_timeout() {
    let fixture = fixture(FixtureOptions {
        responses_c1: HashMap::from([(
            "glm-5.1".to_string(),
            FakeResponse::sse_chunked(
                "data: {\"chunk\":1}\n\ndata: {\"chunk\":2}\n\ndata: {\"chunk\":3}\n\ndata: {\"chunk\":4}\n\ndata: {\"chunk\":5}\n\n",
                5,
                400,
            ),
        )]),
        // The whole generation takes ~2 s — longer than the timeout — but no
        // single gap between chunks exceeds it.
        upstream_timeout_secs: 1,
        ..FixtureOptions::new()
    })
    .await;

    let (status, body) = proxy_stream_request(fixture.state.clone(), "glm-5.1").await;

    assert_eq!(status, 200);
    for chunk in 1..=5 {
        assert!(
            body.contains(&format!("\"chunk\":{}", chunk)),
            "chunk {} never arrived — the stream was truncated: {:?}",
            chunk,
            body
        );
    }
}

/// A genuinely stalled upstream is still cut off by the timeout — but the
/// client must be told, instead of being handed a half-stream under HTTP 200.
#[tokio::test]
async fn a_stalled_stream_is_cut_off_and_the_client_is_told() {
    let fixture = fixture(FixtureOptions {
        responses_c1: HashMap::from([(
            "glm-5.1".to_string(),
            FakeResponse::sse_chunked("data: {\"chunk\":1}\n\n", 5, 2_000),
        )]),
        // The upstream stalls for 2 s between chunks — longer than the timeout.
        upstream_timeout_secs: 1,
        ..FixtureOptions::new()
    })
    .await;

    let (status, body) = proxy_stream_request(fixture.state.clone(), "glm-5.1").await;

    assert_eq!(status, 200);
    assert!(
        body.contains("event: error") || body.contains("\"type\":\"error\""),
        "the client must be told the stream failed: {:?}",
        body
    );
    assert!(
        !body.contains("\"chunk\":5"),
        "the stalled stream must not be forwarded in full: {:?}",
        body
    );

    // The audit row records the failure, not a fake success.
    let audits = audits(&fixture);
    assert_eq!(audits.len(), 1);
    assert_eq!(
        audits[0].status_code, 502,
        "a severed stream must be audited as a failure"
    );
}
