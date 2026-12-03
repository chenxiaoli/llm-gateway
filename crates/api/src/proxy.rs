use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::sse::{Event, KeepAlive, Sse};
use rand::Rng as _;
use axum::response::IntoResponse;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;
use uuid::Uuid;
use chrono::Utc;

use async_trait::async_trait;

use llm_gateway_auth::hash_api_key;
use llm_gateway_storage::types::TimeSlot;
use llm_gateway_storage::Protocol;

use llm_gateway_nats_publisher::{AuditEvent, UsageEvent};

use crate::error::ApiError;
use crate::extractors::extract_bearer_token;
use crate::AppState;
use crate::AuditTask;

// ─── Resolved Channel ────────────────────────────────────────────────────────

/// Per-model enrichment for a channel (upstream_model_name, pricing, markup).
#[derive(Clone, Debug)]
pub struct ChannelModelEnriched {
    pub upstream_model_name: Option<String>,
    pub pricing_policy_id: Option<String>,
    pub markup_ratio: i64,
    /// Per-binding request-body overrides applied to every upstream request
    /// routed through this channel-model binding.
    pub extra_params: Option<serde_json::Value>,
}

#[derive(Clone, Debug)]
pub struct ResolvedChannel {
    pub channel_id: Uuid,
    pub provider_id: String,
    pub name: String,
    /// Per-protocol endpoint base URLs (already includes provider-specific path segments).
    /// openai endpoint → append /chat/completions
    /// anthropic endpoint → append /messages
    pub endpoint_openai: Option<String>,
    pub endpoint_anthropic: Option<String>,
    pub upstream_api_key: String, // decrypted
    pub adapter: ProxyProtocol,
    pub timeout_ms: u64,
    pub priority: i32,
    pub weight: Option<i32>,
    /// Per-model overrides: keyed by lowercase model name.
    pub model_overrides: HashMap<String, ChannelModelEnriched>,
    pub proxy_url: Option<String>,
    pub group_id: Option<String>,
    pub available_hours: Option<Vec<TimeSlot>>,
}

/// Builds the upstream URL by combining a base endpoint with the request path,
/// stripping the `/v1` prefix for OpenAI protocol.
pub fn build_upstream_url(base_url: &str, request_path: &str, protocol: ProxyProtocol) -> String {
    let base = base_url.trim_end_matches('/');
    let suffix = match protocol {
        // Strip /v1 prefix - endpoints already include /v1
        ProxyProtocol::OpenAI | ProxyProtocol::OpenaiResponses => {
            request_path.strip_prefix("/v1").unwrap_or(request_path)
        }
        ProxyProtocol::Anthropic => request_path,
    };
    format!("{}{}", base, suffix)
}

impl ResolvedChannel {
    /// The endpoint this channel exposes for the given protocol, if any.
    pub fn endpoint_for(&self, protocol: ProxyProtocol) -> Option<&str> {
        match protocol {
            ProxyProtocol::OpenAI | ProxyProtocol::OpenaiResponses => self.endpoint_openai.as_deref(),
            ProxyProtocol::Anthropic => self.endpoint_anthropic.as_deref(),
        }
    }

    /// Returns the upstream URL for the given protocol.
    pub fn upstream_url(&self, request_path: &str, protocol: ProxyProtocol) -> String {
        build_upstream_url(
            self.endpoint_for(protocol).unwrap_or_default(),
            request_path,
            protocol,
        )
    }
}

// ─── Channel Registry ────────────────────────────────────────────────────────

#[async_trait]
pub trait ChannelRegistry: Send + Sync {
    async fn resolve_by_model(&self, model: &str) -> Vec<ResolvedChannel>;
    async fn resolve(&self, channel_id: &str) -> Option<ResolvedChannel>;
    async fn reload(&self);
    fn disable_channel_model(&self, channel_id: &str, model_name: &str, until: Instant);
    fn is_circuit_broken(&self, channel_id: &str, model_name: &str) -> bool;
}

/// Protocol for determining which adapter to use
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ProxyProtocol {
    OpenAI,
    Anthropic,
    OpenaiResponses,
}

// ─── InMemoryChannelRegistry ─────────────────────────────────────────────────

use arc_swap::ArcSwap;
use dashmap::DashMap;

pub struct InMemoryChannelRegistry {
    cache: Arc<ArcSwap<HashMap<String, ResolvedChannel>>>,
    model_index: Arc<ArcSwap<HashMap<String, Vec<String>>>>,
    storage: Arc<dyn llm_gateway_storage::Storage>,
    encryption_key: [u8; 32],
    refresh_interval: Duration,
    circuit_breaker: Arc<DashMap<(String, String), Instant>>,
}

impl InMemoryChannelRegistry {
    pub fn new(
        storage: Arc<dyn llm_gateway_storage::Storage>,
        encryption_key: [u8; 32],
        refresh_interval: Duration,
    ) -> Self {
        Self {
            cache: Arc::new(ArcSwap::from_pointee(HashMap::new())),
            model_index: Arc::new(ArcSwap::from_pointee(HashMap::new())),
            storage,
            encryption_key,
            refresh_interval,
            circuit_breaker: Arc::new(DashMap::new()),
        }
    }

    pub async fn start_refresh_loop(self: Arc<Self>) {
        self.reload().await;
        let mut interval = tokio::time::interval(self.refresh_interval);
        loop {
            interval.tick().await;
            if let Err(e) = self.do_reload().await {
                tracing::warn!("ChannelRegistry reload failed: {}", e);
            }
        }
    }

    async fn reload(&self) {
        if let Err(e) = self.do_reload().await {
            tracing::warn!("ChannelRegistry reload failed: {}", e);
        }
    }

    async fn do_reload(&self) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let channels = self.storage.list_channels().await?;
        let channel_models = self.storage.list_channel_models().await?;
        let providers = self.storage.list_providers().await?;
        let all_storage_models = self.storage.list_models().await?;

        let mut cache = HashMap::new();
        let mut model_index: HashMap<String, Vec<String>> = HashMap::new();

        let provider_map: HashMap<&str, &llm_gateway_storage::Provider> =
            providers.iter().map(|p| (p.id.as_str(), p)).collect();

        let cm_by_channel: HashMap<&str, Vec<&llm_gateway_storage::ChannelModel>> = {
            let mut m: HashMap<&str, Vec<&llm_gateway_storage::ChannelModel>> = HashMap::new();
            for cm in &channel_models {
                m.entry(cm.channel_id.as_str()).or_default().push(cm);
            }
            m
        };

        for channel in &channels {
            if !channel.enabled {
                continue;
            }

            // Skip channels that are temporarily disabled (e.g., due to SSE errors)
            if let Some(disabled_until) = channel.disabled_until {
                if disabled_until > Utc::now() {
                    tracing::debug!("[PROXY] Channel '{}' is temporarily disabled until {}", channel.name, disabled_until);
                    continue;
                }
            }

            let provider = match provider_map.get(channel.provider_id.as_str()) {
                Some(p) => p,
                None => continue,
            };

            let endpoints: serde_json::Value = provider
                .endpoints
                .as_ref()
                .and_then(|e| serde_json::from_str(e).ok())
                .unwrap_or(serde_json::Value::Null);

            let endpoint_openai = endpoints
                .get("openai")
                .and_then(|v| v.as_str())
                .or_else(|| endpoints.get("default").and_then(|v| v.as_str()))
                .map(|s| s.to_string());

            let endpoint_anthropic = endpoints
                .get("anthropic")
                .and_then(|v| v.as_str())
                .or_else(|| endpoints.get("default").and_then(|v| v.as_str()))
                .map(|s| s.to_string());

            let proxy_url = provider.proxy_url.clone();

            let api_key = llm_gateway_encryption::decrypt(&channel.api_key, &self.encryption_key)
                .unwrap_or_else(|_| channel.api_key.clone());

            // Pre-enrich with per-model overrides (upstream_model_name, pricing, markup)
            let mut model_overrides: HashMap<String, ChannelModelEnriched> = HashMap::new();
            if let Some(cms) = cm_by_channel.get(channel.id.as_str()) {
                for cm in cms {
                    if !cm.enabled {
                        continue;
                    }
                    if let Some(model) = all_storage_models.iter().find(|m| m.model.id == cm.model_id) {
                        let model_name_lower = model.model.name.to_lowercase();
                        model_overrides.insert(
                            model_name_lower,
                            ChannelModelEnriched {
                                upstream_model_name: cm.upstream_model_name.clone(),
                                pricing_policy_id: cm.pricing_policy_id.clone().or_else(|| channel.pricing_policy_id.clone()),
                                markup_ratio: cm.markup_ratio,
                                extra_params: cm.extra_params.clone(),
                            },
                        );
                    }
                }
            }

            let resolved = ResolvedChannel {
                channel_id: Uuid::parse_str(&channel.id).unwrap_or_else(|_| Uuid::new_v4()),
                provider_id: channel.provider_id.clone(),
                name: channel.name.clone(),
                endpoint_openai,
                endpoint_anthropic,
                upstream_api_key: api_key,
                adapter: ProxyProtocol::OpenAI,
                timeout_ms: 60_000,
                priority: channel.priority,
                weight: channel.weight,
                model_overrides,
                proxy_url,
                group_id: channel.group_id.clone(),
                available_hours: channel.available_hours.clone(),
            };

            cache.insert(channel.id.clone(), resolved);

            // Build model_index: model_name -> channel_ids
            if let Some(cms) = cm_by_channel.get(channel.id.as_str()) {
                for cm in cms {
                    if !cm.enabled {
                        continue;
                    }
                    if let Some(model) = all_storage_models.iter().find(|m| m.model.id == cm.model_id) {
                        let model_name = model.model.name.to_lowercase();
                        model_index
                            .entry(model_name)
                            .or_default()
                            .push(channel.id.clone());
                    }
                }
            }
        }

        self.cache.store(Arc::new(cache));
        self.model_index.store(Arc::new(model_index));

        Ok(())
    }
}

fn is_available_now(slots: &Option<Vec<TimeSlot>>) -> bool {
    let slots = match slots {
        Some(s) if !s.is_empty() => s,
        _ => return true,
    };
    let now = chrono::Utc::now();
    let today = now.format("%a").to_string().to_lowercase();
    let now_minutes = now.format("%H").to_string().parse::<i32>().unwrap_or(0) * 60
        + now.format("%M").to_string().parse::<i32>().unwrap_or(0);

    slots.iter().any(|slot| {
        if !slot.days.contains(&today) {
            return false;
        }
        let parse_time = |t: &str| -> i32 {
            let parts: Vec<&str> = t.split(':').take(2).collect();
            let h: i32 = parts.first().and_then(|p| p.parse().ok()).unwrap_or(0);
            let m: i32 = parts.get(1).and_then(|p| p.parse().ok()).unwrap_or(0);
            h * 60 + m
        };
        let start = parse_time(&slot.start);
        let end = parse_time(&slot.end);
        if start <= end {
            now_minutes >= start && now_minutes < end
        } else {
            now_minutes >= start || now_minutes < end
        }
    })
}

fn select_weighted_order<T>(items: &mut Vec<T>, weight_fn: impl Fn(&T) -> i32) {
    let mut rng = rand::rng();
    for i in 0..items.len().saturating_sub(1) {
        let total_weight: i32 = items[i..].iter().map(|item| weight_fn(item).max(1)).sum();
        if total_weight == 0 {
            continue;
        }
        let mut roll = rng.random_range(0..total_weight);
        let mut selected = i;
        for (j, item) in items[i..].iter().enumerate() {
            roll -= weight_fn(item).max(1);
            if roll < 0 {
                selected = i + j;
                break;
            }
        }
        items.swap(i, selected);
    }
}

fn apply_weighted_routing(candidates: &mut Vec<(ResolvedChannel, llm_gateway_storage::ChannelModel)>) {
    candidates.sort_by(|a, b| a.0.priority.cmp(&b.0.priority));
    let mut result = Vec::with_capacity(candidates.len());
    let mut i = 0;
    while i < candidates.len() {
        let prio = candidates[i].0.priority;
        let start = i;
        while i < candidates.len() && candidates[i].0.priority == prio {
            i += 1;
        }
        let mut tier: Vec<_> = candidates[start..i].to_vec();
        if tier.len() > 1 {
            select_weighted_order(&mut tier, |c| c.0.weight.unwrap_or(100));
        }
        result.extend(tier);
    }
    candidates.clear();
    candidates.extend(result);
}

#[async_trait::async_trait]
impl ChannelRegistry for InMemoryChannelRegistry {
    async fn resolve_by_model(&self, model: &str) -> Vec<ResolvedChannel> {
        let model_key = model.to_lowercase();
        let now = Instant::now();

        // Lazy cleanup of expired circuit breaker entries
        self.circuit_breaker.retain(|_, until| *until > now);

        let channel_ids = self.model_index.load().get(&model_key).cloned();
        match channel_ids {
            Some(ids) => {
                let cache = self.cache.load();
                ids.iter()
                    .filter_map(|id| cache.get(id).cloned())
                    .filter(|ch| is_available_now(&ch.available_hours))
                    .filter(|ch| {
                        let key = (ch.channel_id.to_string(), model_key.clone());
                        match self.circuit_breaker.get(&key) {
                            Some(until) => now >= *until,
                            None => true,
                        }
                    })
                    .collect()
            }
            None => Vec::new(),
        }
    }

    async fn resolve(&self, channel_id: &str) -> Option<ResolvedChannel> {
        self.cache.load().get(channel_id).cloned()
    }

    async fn reload(&self) {
        Self::reload(self).await;
    }

    fn disable_channel_model(&self, channel_id: &str, model_name: &str, until: Instant) {
        let model_lower = model_name.to_lowercase();
        tracing::info!(
            "[CIRCUIT-BREAKER] Disabling channel_id={}, model={} until {:?}",
            channel_id, model_lower, until
        );
        self.circuit_breaker.insert(
            (channel_id.to_string(), model_lower),
            until,
        );
    }

    fn is_circuit_broken(&self, channel_id: &str, model_name: &str) -> bool {
        let model_lower = model_name.to_lowercase();
        match self.circuit_breaker.get(&(channel_id.to_string(), model_lower.clone())) {
            Some(until) => Instant::now() < *until,
            None => false,
        }
    }
}

/// Spawn the background refresh loop for a registry.
/// Call this after constructing InMemoryChannelRegistry, before converting to Arc<dyn ChannelRegistry>.
pub fn spawn_registry_refresh(registry: Arc<InMemoryChannelRegistry>) {
    tokio::spawn(async move {
        registry.start_refresh_loop().await;
    });
}

async fn publish_audit_events(
    state: &Arc<crate::AppState>,
    task: &crate::AuditTask,
    input_tokens: Option<i64>,
    output_tokens: Option<i64>,
    cache_read_tokens: Option<i64>,
    cache_creation_tokens: Option<i64>,
    cost: i64,
) {
    let nats = match &state.nats_publisher {
        Some(n) => n,
        None => return,
    };
    let now = chrono::Utc::now();

    let pricing_policy_json = task.pricing_policy.as_ref()
        .map(|p| serde_json::to_value(p).unwrap_or_default());
    let (pp_config, pp_billing_type) = match &task.pricing_policy {
        Some(p) => (Some(p.config.clone()), p.billing_type.as_str()),
        None => (None, "per_token"),
    };

    let usage_event = UsageEvent {
        id: uuid::Uuid::new_v4().to_string(),
        request_id: task.request_id.clone(),
        key_id: task.key_id.clone(),
        user_id: task.user_id.clone(),
        model_name: task.model_name.clone(),
        provider_id: task.provider_id.clone(),
        channel_id: task.channel_id.clone(),
        protocol: task.protocol.as_str().to_string(),
        input_tokens,
        output_tokens,
        cache_read_tokens,
        cache_creation_tokens,
        cost,
        pricing_policy: pricing_policy_json,
        weighted_tokens: crate::workers::calculate_weighted_tokens(
            &pp_config,
            pp_billing_type,
            input_tokens,
            output_tokens,
            cache_read_tokens,
            cache_creation_tokens,
        ),
        latency_ms: task.latency_ms,
        created_at: now.to_rfc3339(),
    };

    let audit_event = AuditEvent {
        id: uuid::Uuid::new_v4().to_string(),
        request_id: task.request_id.clone(),
        key_id: task.key_id.clone(),
        user_id: task.user_id.clone(),
        model_name: task.model_name.clone(),
        provider_id: task.provider_id.clone(),
        channel_id: task.channel_id.clone(),
        protocol: task.protocol.as_str().to_string(),
        stream: task.stream,
        status_code: task.status_code,
        latency_ms: task.latency_ms,
        original_model: task.original_model.clone(),
        upstream_model: task.upstream_model.clone(),
        model_override_reason: task.model_override_reason.clone(),
        request_path: task.request_path.clone(),
        upstream_url: task.upstream_url.clone(),
        request_body: task.request_body.clone(),
        response_body: String::from_utf8_lossy(&task.response_bytes)
            .chars()
            .map(|c| if c == '\0' || c == '\u{FFFD}' { ' ' } else { c })
            .collect::<String>(),
        request_headers: task.request_headers.clone(),
        response_headers: task.response_headers.clone(),
        created_at: now.to_rfc3339(),
        routes: Some(task.routes.clone()),
    };

    if let Err(e) = nats.publish_usage(&usage_event).await {
        tracing::warn!("[NATS] Failed to publish usage event: {}", e);
    }
    tracing::info!("[NATS] publishing audit event request_id={} status={} cost={}",
        audit_event.request_id, audit_event.status_code, cost);
    if let Err(e) = nats.publish_audit(&audit_event).await {
        tracing::warn!("[NATS] Failed to publish audit event: {}", e);
    }
}

async fn dispatch_audit_task(
    state: &Arc<crate::AppState>,
    task: crate::AuditTask,
) {
    let proto = task.protocol.clone();
    let stream = task.stream;
    let (input_tokens, output_tokens, cache_read_tokens, cache_creation_tokens) =
        crate::workers::parse_usage(&task.response_bytes, stream, proto);
    let (pp_config, pp_billing_type) = match &task.pricing_policy {
        Some(p) => (Some(p.config.clone()), p.billing_type.clone()),
        None => (None, "per_token".to_string()),
    };
    let cost = crate::workers::calculate_cost(
        &pp_config,
        &pp_billing_type,
        task.markup_ratio,
        input_tokens,
        output_tokens,
        cache_read_tokens,
        cache_creation_tokens,
    );
    publish_audit_events(state, &task, input_tokens, output_tokens, cache_read_tokens, cache_creation_tokens, cost).await;
}

/// Build the audit row for a request that never reached an upstream.
///
/// Routing failures used to return early with an error and no audit row at
/// all, so a 404 left nothing to debug against in the audit log. The row
/// carries the accumulated route attempts, which explain *why* routing failed
/// (model not registered, no enabled channel, circuit breaker open, …).
fn routing_failure_audit_task(
    request_id: &str,
    api_key: &llm_gateway_storage::ApiKey,
    client_requested_model: &str,
    served_model: Option<&str>,
    protocol: ProxyProtocol,
    is_stream: bool,
    body: &str,
    request_path: &str,
    status_code: i32,
    error_message: &str,
    routes: &[llm_gateway_storage::RouteAttempt],
) -> AuditTask {
    let proto = match protocol {
        ProxyProtocol::OpenAI => Protocol::Openai,
        ProxyProtocol::Anthropic => Protocol::Anthropic,
        ProxyProtocol::OpenaiResponses => Protocol::OpenaiResponses,
    };

    let response_body = serde_json::json!({
        "error": { "message": error_message, "type": status_code }
    })
    .to_string();

    AuditTask {
        request_id: request_id.to_string(),
        key_id: api_key.id.clone(),
        user_id: api_key.created_by.clone(),
        model_name: served_model
            .unwrap_or(client_requested_model)
            .to_string(),
        provider_id: String::new(),
        protocol: proto,
        stream: is_stream,
        request_body: body.to_string(),
        response_bytes: response_body.into_bytes(),
        status_code,
        latency_ms: 0,
        pricing_policy: None,
        markup_ratio: 0,
        channel_id: None,
        original_model: Some(client_requested_model.to_string()),
        upstream_model: None,
        model_override_reason: None,
        request_path: Some(request_path.to_string()),
        upstream_url: None,
        request_headers: None,
        response_headers: None,
        routes: routes.to_vec(),
    }
}

/// Parameters for SSE AuditTask construction
pub struct SseAuditParams {
    pub request_id: String,
    pub key_id: String,
    pub user_id: Option<String>,
    pub model_name: String,
    pub provider_id: String,
    pub protocol: llm_gateway_storage::Protocol,
    pub request_body: String,
    pub pricing_policy: Option<llm_gateway_storage::PricingPolicy>,
    pub markup_ratio: i64,
    pub channel_id: String,
    pub original_model: Option<String>,
    pub upstream_model: Option<String>,
    pub model_override_reason: Option<String>,
    pub request_path: String,
    pub upstream_url: String,
    pub request_headers: String,
    pub response_headers: String,
    /// Per-upstream-attempt history collected before this streaming attempt
    /// (failed attempts that came before this success). The success entry
    /// itself is appended at stream end.
    pub routes: Vec<llm_gateway_storage::RouteAttempt>,
    /// Channel name captured for the success RouteAttempt at stream end.
    pub channel_name: Option<String>,
    /// Wall-clock start of the first attempt (for total latency).
    pub start_total: Instant,
    /// The per-attempt `Instant` when this streaming attempt started.
    pub attempt_start: Instant,
    /// Body sent to upstream (the client-original body, possibly model-rewritten).
    pub modified_body: String,
}

/// Parse recovery timestamp from SSE error message.
/// Looks for patterns like "将在 2026-05-21 20:30:44 重置" (Chinese) or
/// "reset at YYYY-MM-DD HH:MM:SS", "will reset at ..." and returns the parsed datetime.
/// Returns None if no timestamp found (uses default disable duration instead).
fn parse_recovery_timestamp(error_message: &str) -> Option<chrono::DateTime<chrono::Utc>> {
    // Try to find Chinese pattern: "将在 YYYY-MM-DD HH:MM:SS 重置"
    if let Some(caps) = regex_lite::Regex::new(r"将在\s*(\d{4}-\d{2}-\d{2}\s+\d{2}:\d{2}:\d{2})")
        .ok()?
        .captures(error_message)
    {
        let ts_str = caps.get(1)?.as_str();
        if let Ok(dt) = chrono::NaiveDateTime::parse_from_str(ts_str, "%Y-%m-%d %H:%M:%S") {
            return Some(chrono::DateTime::from_naive_utc_and_offset(dt, chrono::Utc));
        }
    }

    // Try ISO 8601 pattern
    if let Some(caps) = regex_lite::Regex::new(r"(\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2})")
        .ok()?
        .captures(error_message)
    {
        let ts_str = caps.get(1)?.as_str();
        if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(ts_str) {
            return Some(dt.with_timezone(&chrono::Utc));
        }
    }

    None
}

/// True when an SSE data payload is itself an error object — e.g. z.ai style
/// `data: {"error":{"code":"1302","message":"..."}}` sent with no `event: error`
/// line. Ordinary chunks (choices / message_start / response.created …) and
/// `{"error":null}` return false.
fn sse_data_is_error(data: &str) -> bool {
    match serde_json::from_str::<serde_json::Value>(data) {
        Ok(v) => match v.get("error") {
            Some(serde_json::Value::Object(_)) | Some(serde_json::Value::String(_)) => true,
            _ => false,
        },
        Err(_) => false,
    }
}

/// Response ids must be short ASCII identifiers safe to store and match on.
fn valid_response_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 256
        && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// Extract `response.id` from an SSE data payload (e.g. `response.created`).
/// Returns None for events that don't carry a response object.
fn extract_streamed_response_id(data: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(data).ok()?;
    let id = v.get("response")?.get("id")?.as_str()?;
    if id.is_empty() { None } else { Some(id.to_string()) }
}

/// Extract top-level `id` from a non-streaming JSON response body.
fn extract_body_response_id(bytes: &[u8]) -> Option<String> {
    let v: serde_json::Value = serde_json::from_slice(bytes).ok()?;
    let id = v.get("id")?.as_str()?;
    if id.is_empty() { None } else { Some(id.to_string()) }
}

/// SSE passthrough with concurrent accumulation for DB logging.
async fn process_sse_stream(
    upstream_resp: reqwest::Response,
    tx: mpsc::Sender<Result<Event, std::convert::Infallible>>,
    state: Arc<crate::AppState>,
    audit_params: SseAuditParams,
) {
    let byte_stream = upstream_resp.bytes_stream();
    tokio::pin!(byte_stream);
    let mut line_buf = String::new();
    let mut accumulated = String::new();
    let mut captured_response_id: Option<String> = None;
    // Hoisted above the loop so they survive `break 'outer` — the audit
    // dispatch at stream end reads them to record the real outcome.
    let mut saw_error = false;
    let mut error_message = String::new();

    'outer: loop {
        match futures::TryStreamExt::try_next(&mut byte_stream).await {
            Ok(Some(chunk)) => {
                // Accumulate for audit
                line_buf.push_str(&String::from_utf8_lossy(&chunk).replace('\0', " "));

                // SSE events delimited by double newline
                loop {
                    match line_buf.find("\n\n") {
                        None => break,
                        Some(pos) => {
                            let raw_event = line_buf[..pos].to_owned();
                            line_buf = line_buf[pos + 2..].to_owned();

                            // Parse event block
                            let mut event_type: Option<String> = None;
                            let mut event_id: Option<String> = None;
                            let mut data_parts: Vec<String> = Vec::new();

                            for line in raw_event.lines() {
                                if let Some(part) = line.strip_prefix("data:") {
                                    data_parts.push(part.trim_start().to_owned());
                                } else if let Some(et) = line.strip_prefix("event:") {
                                    event_type = Some(et.trim_start().to_owned());
                                } else if let Some(id) = line.strip_prefix("id:") {
                                    event_id = Some(id.trim_start().to_owned());
                                }
                            }

                            if data_parts.is_empty() {
                                continue;
                            }

                            let data = data_parts.join("\n");

                            // Capture response id from the first event carrying one
                            // (OpenAI Responses protocol only, e.g. response.created).
                            if captured_response_id.is_none()
                                && matches!(audit_params.protocol, llm_gateway_storage::Protocol::OpenaiResponses)
                            {
                                if let Some(id) = extract_streamed_response_id(&data) {
                                    if valid_response_id(&id) {
                                        captured_response_id = Some(id);
                                    }
                                }
                            }

                            // Accumulate raw event block as-is for audit (exact upstream format)
                            accumulated.push_str(&raw_event);
                            accumulated.push_str("\n\n");

                            // Forward to client
                            let is_error_event = event_type.as_deref() == Some("error");
                            let mut sse_event = Event::default().data(&data);
                            if let Some(et) = event_type {
                                sse_event = sse_event.event(et.clone());
                            }
                            if let Some(id) = event_id {
                                sse_event = sse_event.id(id);
                            }
                            // Detect in-stream errors: either an `event: error`
                            // block or a data-only error payload (e.g. z.ai
                            // `data: {"error":{"code":"1302",...}}`).
                            if !saw_error && (is_error_event || sse_data_is_error(&data)) {
                                saw_error = true;
                                error_message = data.clone();
                            }
                            if tx.send(Ok(sse_event)).await.is_err() {
                                tracing::debug!("[PROXY] client disconnected");
                                break 'outer;
                            }

                            if data == "[DONE]" {
                                break 'outer;
                            }
                        }
                    }
                }
            }
            Ok(None) => break,
            Err(e) => {
                tracing::warn!("[PROXY] SSE upstream read error: {}", e);
                // The upstream stream was severed — an idle gap longer than
                // the timeout, or a transport error. Say so: a half-stream
                // under HTTP 200 is indistinguishable from a completed one,
                // and the audit row would record a fake success.
                saw_error = true;
                error_message = format!("upstream stream error: {}", e);
                let payload = serde_json::json!({
                    "type": "error",
                    "error": {
                        "type": "upstream_error",
                        "message": error_message.clone(),
                    },
                });
                let _ = tx
                    .send(Ok(Event::default().event("error").data(payload.to_string())))
                    .await;
                break;
            }
        }

        // Handle SSE error event: disable channel and break
        if saw_error {
            tracing::warn!(
                "[PROXY] SSE error event received on channel '{}' model '{}': {}",
                audit_params.channel_id,
                audit_params.model_name,
                error_message,
            );

            // Circuit-break the (channel, model) combination
            let recovery_instant = match parse_recovery_timestamp(&error_message) {
                Some(ts) => {
                    let dur = (ts - Utc::now()).max(chrono::Duration::seconds(5));
                    Instant::now() + dur.to_std().unwrap_or(Duration::from_secs(300))
                }
                None => Instant::now() + Duration::from_secs(300),
            };
            state.registry.disable_channel_model(
                &audit_params.channel_id,
                &audit_params.model_name,
                recovery_instant,
            );

            break 'outer;
        }
    }

    drop(tx);

    // Persist the captured response id -> channel mapping (best effort).
    if let Some(rid) = captured_response_id {
        let mapping = llm_gateway_storage::ResponseMapping {
            response_id: rid,
            channel_id: audit_params.channel_id.clone(),
            model_name: Some(audit_params.model_name.clone()),
            key_id: Some(audit_params.key_id.clone()),
            created_at: None,
        };
        if let Err(e) = state.storage.insert_response_mapping(&mapping).await {
            tracing::warn!("[PROXY] Failed to persist response mapping: {}", e);
        }
    }

    let latency_ms = audit_params.start_total.elapsed().as_millis() as i64;
    let attempt_latency_ms = audit_params.attempt_start.elapsed().as_millis() as i64;

    tracing::info!("[PROXY] SSE stream complete, latency={}ms", latency_ms);

    // In-stream error: the upstream answered 200 but the stream carried an
    // error payload. Record 502 (bad upstream payload) instead of a fake 200
    // so the audit log reflects the failed request.
    let final_status: i32 = if saw_error { 502 } else { 200 };

    // Build the terminal RouteAttempt and append it to the history collected
    // before this attempt. This produces the full routes array for the single
    // AuditTask dispatched at stream end.
    let mut routes = audit_params.routes.clone();
    routes.push(llm_gateway_storage::RouteAttempt {
        model: audit_params.model_name.clone(),
        channel_id: audit_params.channel_id.clone(),
        channel_name: audit_params.channel_name.clone(),
        provider_id: audit_params.provider_id.clone(),
        status_code: final_status,
        error_message: if saw_error { Some(error_message.clone()) } else { None },
        latency_ms: attempt_latency_ms,
        started_at: chrono::Utc::now(),
    });

    let task = AuditTask {
        request_id: audit_params.request_id,
        key_id: audit_params.key_id,
        user_id: audit_params.user_id,
        model_name: audit_params.model_name,
        provider_id: audit_params.provider_id,
        protocol: audit_params.protocol,
        stream: true,
        request_body: audit_params.modified_body,
        response_bytes: accumulated.into_bytes(),
        status_code: final_status,
        latency_ms,
        pricing_policy: audit_params.pricing_policy,
        markup_ratio: audit_params.markup_ratio,
        channel_id: Some(audit_params.channel_id),
        original_model: audit_params.original_model,
        upstream_model: audit_params.upstream_model,
        model_override_reason: audit_params.model_override_reason,
        request_path: Some(audit_params.request_path),
        upstream_url: Some(audit_params.upstream_url),
        request_headers: Some(audit_params.request_headers),
        response_headers: Some(audit_params.response_headers),
        routes,
    };
    dispatch_audit_task(&state, task).await;
}

// ─── Model fallback reporting ───────────────────────────────────────────────

/// What happened to the model-fallback chain for a request.
///
/// The chain used to be invisible: a routing failure returned a bare 404 and
/// the `routes` accumulator — which *did* contain every attempt — was dropped
/// on the floor. The report keeps that information and surfaces it both in the
/// audit row and in the client-facing error message.
#[derive(Debug, Clone, Default)]
pub struct FallbackReport {
    /// Set when no fallback was attempted at all (nothing bound to the key,
    /// no group for the requested model, or a group without other models).
    pub skip_reason: Option<String>,
    /// (fallback model, error message) for every candidate that was tried and
    /// failed, in the order they were tried.
    pub attempts: Vec<(String, String)>,
}

impl FallbackReport {
    /// The outcome of the chain, as plain text: why it was skipped, or which
    /// candidates were tried and how they failed.
    pub fn details(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        if let Some(reason) = &self.skip_reason {
            parts.push(format!("fallback skipped: {}", reason));
        }
        if !self.attempts.is_empty() {
            let tried = self.attempts
                .iter()
                .map(|(m, e)| format!("{} → {}", m, e))
                .collect::<Vec<_>>()
                .join("; ");
            parts.push(format!("fallback tried: {}", tried));
        }
        parts.join(", ")
    }

    /// Suffix appended to the client-facing error message. The original
    /// message is kept as the prefix so existing client-side matching on it
    /// keeps working.
    ///
    /// This is *not* written into the audit `routes` chain: the chain lists
    /// the attempts themselves, so a chain that stops at the routing miss is
    /// the signal that the fallback chain was never entered.
    pub fn describe(&self) -> String {
        let details = self.details();
        if details.is_empty() {
            String::new()
        } else {
            format!(" [{}]", details)
        }
    }
}

/// Normalize a model name for fallback matching: trim whitespace, lowercase.
///
/// The UI trims names on save, but configs created through the Management API
/// can carry stray whitespace, and an exact match against `"glm-5.1 "` would
/// silently disable the whole fallback chain.
fn normalize_model_name(name: &str) -> String {
    name.trim().to_lowercase()
}

/// Find the fallback group that contains the requested model.
fn find_fallback_group<'a>(
    config: &'a [llm_gateway_storage::ModelFallbackGroup],
    requested_model: &str,
) -> Option<&'a llm_gateway_storage::ModelFallbackGroup> {
    let target = normalize_model_name(requested_model);
    config
        .iter()
        .find(|g| g.models.iter().any(|m| normalize_model_name(m) == target))
}

/// Pick the fallback candidates of a group: every model except the requested
/// one, ordered by ascending priority.
///
/// `priorities` is positional — it pairs with `models` by index. The previous
/// implementation used `models.iter().zip(priorities.iter())`, and `zip`
/// truncates to the shorter side: a group whose `priorities` array was
/// shorter than its `models` array silently lost its trailing models, so the
/// fallback target could disappear with no error and no log line. Missing
/// priorities now default to `index + 1`, i.e. they are tried after every
/// explicitly prioritized model.
fn select_fallback_candidates(
    group: &llm_gateway_storage::ModelFallbackGroup,
    requested_model: &str,
) -> Vec<(String, i32)> {
    let target = normalize_model_name(requested_model);
    let mut candidates: Vec<(String, i32)> = group
        .models
        .iter()
        .enumerate()
        .filter(|(_, m)| normalize_model_name(m) != target)
        .map(|(i, m)| {
            let priority = group.priorities.get(i).copied().unwrap_or(i as i32 + 1);
            (m.trim().to_string(), priority)
        })
        .collect();
    candidates.sort_by_key(|(_, p)| *p);
    candidates
}

/// A candidate's upstream error, kept so it can be returned to the client
/// verbatim if the whole chain (channels + fallback) fails.
struct ClientError {
    status: u16,
    body: axum::body::Bytes,
    /// The route attempt this error produced (already recorded in `routes`).
    attempt: llm_gateway_storage::RouteAttempt,
    /// The upstream's response headers (recorded in the audit row).
    response_headers: String,
}

/// The innermost cause of an error — e.g. "operation timed out" for a reqwest
/// timeout, whose own message is only "error sending request for url (...)".
pub(crate) fn error_root_cause(err: &(dyn std::error::Error + 'static)) -> String {
    let mut cause = err.source();
    let mut last = err.to_string();
    while let Some(e) = cause {
        last = e.to_string();
        cause = e.source();
    }
    last
}

/// Build the client used for upstream requests.
///
/// The upstream timeout means different things for the two shapes of upstream
/// response:
///
/// - **buffered** — the whole response is one read, so a total deadline is the
///   right thing;
/// - **streaming (SSE)** — the body arrives over time, so the deadline must
///   bound the *idle gap* between chunks. reqwest's `timeout()` covers "from
///   when the request starts connecting until the response body has
///   finished"; with it, any generation longer than the timeout is severed
///   mid-flight while the client still sees HTTP 200 (issue #14).
///   `read_timeout()` applies to each read and resets after a successful
///   one, so a stream that keeps producing stays open while a stalled one is
///   still cut off.
pub(crate) fn build_upstream_client(
    timeout: Duration,
    is_stream: bool,
    proxy: Option<reqwest::Proxy>,
) -> Result<reqwest::Client, reqwest::Error> {
    let mut builder = reqwest::Client::builder().connect_timeout(timeout);
    if let Some(proxy) = proxy {
        builder = builder.proxy(proxy);
    }
    if is_stream {
        builder = builder.read_timeout(timeout);
    } else {
        builder = builder.timeout(timeout);
    }
    builder.build()
}

/// Whether a fallback candidate's response counts as "served".
///
/// Only a 200 counts. A candidate that answers with 4xx/5xx (or any other
/// status) is a failed attempt: the chain keeps walking instead of handing
/// the client the first error it runs into.
fn is_served_response(status: StatusCode) -> bool {
    status == StatusCode::OK
}

/// Context suffix for a routing entry recorded inside a fallback attempt.
///
/// The audit `routes` chain lists the attempts themselves — no synthetic
/// "fallback skipped" entry is added — so an entry recorded while serving a
/// fallback attempt names the model the client originally asked for.
fn attempt_context(fallback_depth: u32, client_requested_model: &str) -> String {
    if fallback_depth > 0 {
        format!(" (fallback for '{}')", client_requested_model)
    } else {
        String::new()
    }
}

/// Why the served model differs from the client's request: a model-fallback
/// substitution, or a channel-level upstream alias.
fn resolve_override_reason(
    client_requested_model: &str,
    model_name: &str,
    upstream_name: &str,
) -> Option<String> {
    if !client_requested_model.trim().eq_ignore_ascii_case(model_name.trim()) {
        Some("model_fallback".to_string())
    } else if upstream_name != model_name {
        Some("channel_mapping".to_string())
    } else {
        None
    }
}

/// Try fallback models when the initial model fails to route.
/// Returns `Some(response)` if a fallback succeeded, `None` otherwise, plus a
/// report describing what the chain did (skipped / which candidates failed).
/// Recurses into `proxy_route_and_forward` (not `proxy_inner`) so auth/balance/role
/// are not re-run on each attempt.
fn try_model_fallback<'a>(
    state: &'a Arc<AppState>,
    headers: &'a HeaderMap,
    body: &'a str,
    client_requested_model: &'a str,
    api_key: &'a llm_gateway_storage::ApiKey,
    request_user_id: &'a Option<String>,
    request_is_admin: bool,
    request_id: &'a str,
    protocol: ProxyProtocol,
    request_path: &'a str,
    routes: &'a mut Vec<llm_gateway_storage::RouteAttempt>,
) -> std::pin::Pin<Box<dyn std::future::Future<Output = (Option<axum::response::Response>, FallbackReport)> + Send + 'a>> {
    Box::pin(async move {
        let mut report = FallbackReport::default();

        let fallback_id = match api_key.model_fallback_id.as_ref() {
            Some(id) => id,
            None => {
                let reason = format!(
                    "API key '{}' has no model_fallback_id bound",
                    api_key.id
                );
                tracing::info!("[PROXY] {} — fallback skipped", reason);
                report.skip_reason = Some(reason);
                return (None, report);
            }
        };
        let fallback_config = match state.storage.get_model_fallback(fallback_id).await {
            Ok(Some(c)) => c,
            Ok(None) => {
                let reason = format!(
                    "model_fallback_id '{}' not found in DB (deleted?)",
                    fallback_id
                );
                tracing::warn!("[PROXY] {} — fallback skipped", reason);
                report.skip_reason = Some(reason);
                return (None, report);
            }
            Err(e) => {
                let reason = format!("failed to load model_fallback_id '{}': {:?}", fallback_id, e);
                tracing::warn!("[PROXY] {} — fallback skipped", reason);
                report.skip_reason = Some(reason);
                return (None, report);
            }
        };

        let group = match find_fallback_group(&fallback_config.config, client_requested_model) {
            Some(g) => g,
            None => {
                let reason = format!(
                    "no fallback group contains model '{}' (config '{}' has {} groups)",
                    client_requested_model,
                    fallback_config.name,
                    fallback_config.config.len()
                );
                tracing::info!("[PROXY] {} — fallback skipped", reason);
                report.skip_reason = Some(reason);
                return (None, report);
            }
        };

        let fallbacks = select_fallback_candidates(group, client_requested_model);
        if fallbacks.is_empty() {
            let reason = format!(
                "fallback group for model '{}' has no other model to fall back to",
                client_requested_model
            );
            tracing::info!("[PROXY] {} — fallback skipped", reason);
            report.skip_reason = Some(reason);
            return (None, report);
        }

        for (fallback_model, _) in fallbacks {
            tracing::info!("[PROXY] Trying fallback model '{}' for failed '{}'", fallback_model, client_requested_model);

            // Parse body, rewrite the model field, and keep both the serialized
            // fallback_body (for upstream forwarding) and the modified req_json
            // (to pass into the recursive call without re-parsing).
            let (fallback_body, fallback_req_json) = {
                let req_json: serde_json::Value = match serde_json::from_str(body) {
                    Ok(v) => v,
                    Err(e) => {
                        let reason = format!("failed to parse request body for fallback: {}", e);
                        tracing::warn!("[PROXY] {} — fallback skipped", reason);
                        report.skip_reason = Some(reason);
                        return (None, report);
                    }
                };
                let mut modified = req_json;
                if let Some(model_obj) = modified.get_mut("model") {
                    *model_obj = serde_json::Value::String(fallback_model.to_string());
                }
                let serialized = serde_json::to_string(&modified).unwrap_or_else(|_| body.to_string());
                (serialized, modified)
            };

            // Box the recursive proxy call to satisfy the compiler's sizing requirement.
            // Recurse into proxy_route_and_forward (not proxy_inner) so auth/balance/role
            // are not re-run on each fallback attempt. Pass the shared `routes` Vec by
            // re-borrow so every fallback attempt accumulates into the same chain.
            let result = Box::pin(proxy_route_and_forward(
                state.clone(),
                headers.clone(),
                fallback_body,
                fallback_req_json,
                request_id.to_string(),
                client_requested_model.to_string(),
                protocol,
                request_path.to_string(),
                api_key.clone(),
                request_user_id.clone(),
                request_is_admin,
                routes,
                1, // fallback depth — prevents re-triggering fallback in recursive call
            )).await;

            match result {
                Ok(response) => {
                    // A candidate that answers with an error status is a failed
                    // attempt, not a success: keep walking the chain instead of
                    // handing the client the first error we run into.
                    let status = response.status();
                    if !is_served_response(status) {
                        tracing::warn!(
                            "[PROXY] Fallback '{}' failed: upstream returned {}",
                            fallback_model,
                            status
                        );
                        report.attempts.push((
                            fallback_model.clone(),
                            format!("upstream returned {}", status),
                        ));
                        continue;
                    }
                    tracing::info!("[PROXY] Fallback to '{}' succeeded", fallback_model);
                    return (Some(response), report);
                }
                Err(e) => {
                    tracing::warn!("[PROXY] Fallback '{}' failed: {}", fallback_model, e.message());
                    report.attempts.push((fallback_model, e.message()));
                    continue;
                }
            }
        }

        (None, report)
    })
}

/// Context needed to record a routing-level failure (unknown model, no
/// enabled channel) — the request identity plus the fallback chain state.
struct RoutingFailureCtx<'a> {
    state: &'a Arc<AppState>,
    headers: &'a HeaderMap,
    body: &'a str,
    client_requested_model: &'a str,
    api_key: &'a llm_gateway_storage::ApiKey,
    request_user_id: &'a Option<String>,
    request_is_admin: bool,
    request_id: &'a str,
    protocol: ProxyProtocol,
    request_path: &'a str,
    fallback_depth: u32,
    is_stream: bool,
    /// Start of the whole request (top-level call), used for the audit latency.
    request_start: Instant,
}

/// Handle a routing-level failure.
///
/// Order of operations:
///   1. try the fallback chain (top level only — a fallback attempt must not
///      re-trigger a fallback);
///   2. dispatch an audit row — routing failures used to produce **no** audit
///      row at all, which is why a misconfigured fallback chain looked like
///      "the gateway ignored my config". The row carries the `routes` chain,
///      which is a pure attempt log: if the chain stops at the routing miss,
///      the fallback chain was never entered;
///   3. return the original 404, with the fallback outcome appended so the
///      client can see why the request could not be served.
async fn fail_routing(
    ctx: &RoutingFailureCtx<'_>,
    routes: &mut Vec<llm_gateway_storage::RouteAttempt>,
    base_message: String,
    served_model: Option<&str>,
) -> Result<axum::response::Response, ApiError> {
    let mut report = FallbackReport::default();

    if ctx.fallback_depth == 0 {
        let (response, r) = try_model_fallback(
            ctx.state,
            ctx.headers,
            ctx.body,
            ctx.client_requested_model,
            ctx.api_key,
            ctx.request_user_id,
            ctx.request_is_admin,
            ctx.request_id,
            ctx.protocol,
            ctx.request_path,
            routes,
        )
        .await;
        report = r;
        if let Some(response) = response {
            return Ok(response);
        }

        // No synthetic entry is added to `routes` here: the chain already
        // lists every attempt that was made (the routing miss, and one entry
        // per fallback candidate). If the chain stops at the routing miss,
        // the fallback chain was never entered — that is visible at a glance.

        dispatch_routing_failure_audit(
            ctx,
            routes,
            &format!("{}{}", base_message, report.describe()),
            served_model,
        )
        .await;
    }
    Err(ApiError::NotFound(format!("{}{}", base_message, report.describe())))
}

/// Dispatch the audit row for a routing-level failure.
///
/// The row carries the full `routes` chain — every routing miss and every
/// fallback attempt — so the fallback behaviour becomes visible in the admin
/// Logs page instead of only in the (debug-level) log stream.
async fn dispatch_routing_failure_audit(
    ctx: &RoutingFailureCtx<'_>,
    routes: &[llm_gateway_storage::RouteAttempt],
    error_message: &str,
    served_model: Option<&str>,
) {
    let mut task = routing_failure_audit_task(
        ctx.request_id,
        ctx.api_key,
        ctx.client_requested_model,
        served_model,
        ctx.protocol,
        ctx.is_stream,
        ctx.body,
        ctx.request_path,
        StatusCode::NOT_FOUND.as_u16() as i32,
        error_message,
        routes,
    );
    task.latency_ms = ctx.request_start.elapsed().as_millis() as i64;
    task.request_headers = Some(build_request_headers_json(ctx.headers));
    dispatch_audit_task(ctx.state, task).await;
}

/// Build the request-headers JSON recorded in the audit row (forwarded
/// headers only — sensitive and `x-forwarded-*` headers are excluded).
fn build_request_headers_json(headers: &HeaderMap) -> String {
    let mut map = serde_json::Map::new();
    for (name, value) in headers.iter() {
        match name.as_str() {
            "host" | "authorization" | "content-length" | "x-api-key" | "api-key" => continue,
            _ if name.as_str().to_lowercase().starts_with("x-forwarded-") => continue,
            _ => {
                if let Ok(v) = value.to_str() {
                    map.insert(name.to_string(), serde_json::Value::String(v.to_string()));
                }
            }
        }
    }
    serde_json::to_string(&map).unwrap_or_else(|_| "{}".to_string())
}

/// HTTP handler entry point. Runs once-per-request work (auth, balance check,
/// user role lookup, body parse, request_id) and delegates the rest to
/// `proxy_route_and_forward`. Not recursive — `try_model_fallback` recurses
/// into `proxy_route_and_forward` instead.
async fn proxy_inner(
    state: Arc<AppState>,
    headers: HeaderMap,
    body: String,
    protocol: ProxyProtocol,
    request_path: String,
) -> Result<axum::response::Response, ApiError> {
    // === Step 1: Auth ===
    let raw_token = extract_bearer_token(&headers)?;
    let token_hash = hash_api_key(&raw_token);
    let api_key = state
        .storage
        .get_key_by_hash(&token_hash)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?
        .ok_or(ApiError::Unauthorized)?;

    if !api_key.enabled {
        return Err(ApiError::Forbidden);
    }

    // === Step 1.5: Rate-limit check ===
    // `api_keys.rate_limit` is the per-key RPM limit. It was never enforced:
    // the limiter was built and put into the app state, but nothing ever
    // called it — and because the column is an INTEGER, a key with a limit
    // set could not even be loaded (see the storage layer).
    //
    // The limiter is in-memory and per gateway process, so the effective
    // limit is `rate_limit × number of gateway replicas`. The bucket is
    // per key, with the model dimension collapsed so the limit applies to
    // every model the key may call.
    if let Some(rpm) = api_key.rate_limit {
        let allowed = state
            .rate_limiter
            .check_and_increment(&api_key.id, "", Some(rpm), None, None)
            .await;
        if !allowed {
            tracing::warn!(
                "[PROXY] Rate limit exceeded for key '{}' ({} rpm)",
                api_key.id,
                rpm
            );
            return Err(ApiError::RateLimited {
                retry_after_secs: state.system_info.rate_limit_window_secs,
            });
        }
    }

    // === Step 2: Balance check ===
    // Keys with created_by = None (e.g. admin-created test keys) skip balance checks.
    // A threshold of 0 means "no limit" — skip the check in that case.
    if let Some(ref created_by) = api_key.created_by {
        if let Some(account) = state
            .storage
            .get_account_by_user_id(created_by)
            .await
            .map_err(|e| ApiError::Internal(e.to_string()))?
        {
            if account.threshold > 0 && account.balance < account.threshold {
                tracing::warn!(
                    "[PROXY] Balance check failed: user={}, balance={}, threshold={}",
                    created_by, account.balance, account.threshold
                );
                return Err(ApiError::PaymentRequired);
            }
        }
    }

    // === Step 2.5: Determine request user_id and is_admin for routing filter ===
    let request_user_id = api_key.created_by.clone();
    let request_is_admin = if let Some(ref uid) = request_user_id {
        match state.storage.get_user(uid).await {
            Ok(Some(u)) => u.role == "admin",
            Ok(None) => false,
            Err(e) => {
                tracing::warn!("[PROXY] Failed to look up user role for {}: {}", uid, e);
                false  // Fail-safe: treat as non-admin if lookup fails
            }
        }
    } else {
        false  // No user_id (legacy admin-created keys) — no filter applied
    };

    // === Step 3: Parse body and capture client_requested_model ===
    let req_json: serde_json::Value = serde_json::from_str(&body)
        .map_err(|e| ApiError::BadRequest(format!("Invalid JSON: {}", e)))?;

    let client_requested_model = req_json
        .get("model")
        .and_then(|m| m.as_str())
        .ok_or(ApiError::BadRequest("Missing 'model' field".to_string()))?
        .to_string();

    let request_id = uuid::Uuid::new_v4().to_string();

    // Single routes accumulator for the whole HTTP request. Threaded through
    // proxy_route_and_forward and try_model_fallback so every channel attempt
    // across every fallback model lands in the same Vec, and the single audit
    // row dispatched at the top of the chain sees the full history.
    let mut routes: Vec<llm_gateway_storage::RouteAttempt> = Vec::new();

    proxy_route_and_forward(
        state,
        headers,
        body,
        req_json,
        request_id,
        client_requested_model,
        protocol,
        request_path,
        api_key,
        request_user_id,
        request_is_admin,
        &mut routes,
        0,  // fallback_depth — entry call; allows try_model_fallback to fire
    )
    .await
}

/// One request parameter a binding's override replaced.
#[derive(Debug)]
struct ParamOverride {
    /// The key the override replaced.
    key: String,
    /// The value the client sent for that key — `None` when the client did
    /// not send the key at all.
    client_value: Option<serde_json::Value>,
    /// The value the override put in its place.
    override_value: serde_json::Value,
}

/// Apply the binding's request-parameter overrides to the upstream body.
///
/// Each key in `extra_params` replaces the client's value for that key,
/// whole — a deep merge would leave stale keys (a client's
/// `thinking.budget_tokens`) inside a replaced object. Returns what each
/// replacement did — the key, the value the client sent and the value that
/// took its place — so the caller can log what it changed.
fn apply_request_param_overrides(
    body: &mut serde_json::Value,
    extra_params: &serde_json::Value,
) -> Vec<ParamOverride> {
    let mut replaced = Vec::new();
    let Some(overrides) = extra_params.as_object() else {
        return replaced;
    };
    let Some(target) = body.as_object_mut() else {
        return replaced;
    };
    for (key, value) in overrides {
        let client_value = target.get(key).cloned();
        target.insert(key.clone(), value.clone());
        replaced.push(ParamOverride {
            key: key.clone(),
            client_value,
            override_value: value.clone(),
        });
    }
    replaced
}

/// Renders a request-body value for the operator-facing log: the client's
/// own JSON text, or `<absent>` when the client did not send the key.
fn describe_request_value(value: Option<&serde_json::Value>) -> String {
    value
        .map(|v| v.to_string())
        .unwrap_or_else(|| "<absent>".to_string())
}

/// Whether an override of this key desynchronizes the gateway from the
/// upstream.
///
/// The gateway derives the streaming behaviour from the *client's* body,
/// before the overrides are applied: an override that flips `stream` makes
/// the upstream answer with SSE while the gateway takes the buffered
/// branch (or the other way round). The merge may correct `model` and
/// `stream_options`, but `stream` is the gateway's own decision — a
/// mismatch is worth a warning.
fn is_control_flow_key(key: &str) -> bool {
    matches!(key, "stream")
}

/// Builds the upstream request body from the parsed client request:
/// rewrites the model name to the channel's upstream model name (if mapped)
/// and injects `stream_options: {"include_usage": true}` for streaming
/// chat-completions requests so usage reaches us in the final SSE frame.
///
/// `extra_params` is the channel-model binding's set of request-parameter
/// overrides. Every key it carries replaces the client's value for that key
/// (see `apply_request_param_overrides`), whatever protocol the channel
/// serves.
fn prepare_upstream_body(
    protocol: ProxyProtocol,
    req_json: &serde_json::Value,
    upstream_name: &str,
    model_name: &str,
    is_stream: bool,
    extra_params: Option<&serde_json::Value>,
    fallback_body: &str,
) -> String {
    let mut modified = req_json.clone();
    if upstream_name != model_name {
        if let Some(model_obj) = modified.get_mut("model") {
            *model_obj = serde_json::Value::String(upstream_name.to_string());
        }
    }
    // stream_options is a chat-completions-only parameter; the Responses API rejects it
    if is_stream
        && matches!(protocol, ProxyProtocol::OpenAI)
        && modified.get("stream_options").is_none()
    {
        if let Some(obj) = modified.as_object_mut() {
            obj.insert(
                "stream_options".to_string(),
                serde_json::json!({"include_usage": true}),
            );
        }
    }
    if let Some(extra_params) = extra_params {
        for replaced in apply_request_param_overrides(&mut modified, extra_params) {
            tracing::info!(
                "[PROXY] Applied request parameter override '{}': client value {} replaced by {}",
                replaced.key,
                describe_request_value(replaced.client_value.as_ref()),
                replaced.override_value,
            );
            if is_control_flow_key(&replaced.key) {
                tracing::warn!(
                    "[PROXY] Request parameter override rewrites the control-flow key '{}': the gateway handles the response as the client's body asked, not as this override asks (client value: {}, new value: {})",
                    replaced.key,
                    describe_request_value(replaced.client_value.as_ref()),
                    replaced.override_value,
                );
            }
        }
    }
    serde_json::to_string(&modified).unwrap_or_else(|_| fallback_body.to_string())
}

/// Routing core: model lookup → channel resolution → failover → audit.
/// Safe to recurse into — no auth, balance, or role lookups run here.
/// Entry point is `proxy_inner`; recursion comes from `try_model_fallback`.
async fn proxy_route_and_forward(
    state: Arc<AppState>,
    headers: HeaderMap,
    body: String,
    req_json: serde_json::Value,
    request_id: String,
    client_requested_model: String,
    protocol: ProxyProtocol,
    request_path: String,
    api_key: llm_gateway_storage::ApiKey,
    request_user_id: Option<String>,
    request_is_admin: bool,
    routes: &mut Vec<llm_gateway_storage::RouteAttempt>,
    fallback_depth: u32,
) -> Result<axum::response::Response, ApiError> {
    // Total request latency — stamped here so routing-level failures (which
    // return before the failover loop) report the full request duration.
    let start_total = Instant::now();

    // === Parse model (req_json is parsed by the caller and moved in) ===
    let model_name = req_json
        .get("model")
        .and_then(|m| m.as_str())
        .ok_or(ApiError::BadRequest("Missing 'model' field".to_string()))?
        .to_string();

    tracing::debug!(
        "[PROXY] Incoming request, model: {}, protocol: {:?}, fallback_depth: {}",
        model_name, protocol, fallback_depth
    );

    // === Step 3: Find model → provider → channels ===
    let models = state
        .storage
        .list_models()
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;

    tracing::debug!("[PROXY] Found {} models in database", models.len());

    let is_stream = req_json
        .get("stream")
        .and_then(|s| s.as_bool())
        .unwrap_or(false);

    // Context shared by every routing-level failure path (unknown model, no
    // enabled channel): it carries the fallback chain state and the audit
    // identity so a routing failure is recorded instead of vanishing.
    let failure_ctx = RoutingFailureCtx {
        state: &state,
        headers: &headers,
        body: &body,
        client_requested_model: &client_requested_model,
        api_key: &api_key,
        request_user_id: &request_user_id,
        request_is_admin,
        request_id: &request_id,
        protocol,
        request_path: &request_path,
        fallback_depth,
        is_stream,
        request_start: start_total,
    };

    // Inside a fallback attempt every routing entry records which model the
    // client actually asked for, so the audit `routes` chain reads as a
    // complete story:
    //   "Model 'glm-5.1' not in registry"
    //   "Model 'minimax-m3.1-flash' not in registry (fallback for 'glm-5.1')"
    // A chain that stops at the first entry means the fallback chain was
    // never entered.
    let attempt_ctx = attempt_context(fallback_depth, &client_requested_model);

    let model_entry = match models
        .iter()
        .find(|m| m.model.name.to_lowercase() == model_name.to_lowercase())
    {
        Some(m) => m,
        None => {
            // Record the routing miss so the chain shows why we fell back.
            routes.push(llm_gateway_storage::RouteAttempt {
                model: model_name.clone(),
                channel_id: String::new(),
                channel_name: None,
                provider_id: String::new(),
                status_code: 0,
                error_message: Some(format!("Model '{}' not in registry{}", model_name, attempt_ctx)),
                latency_ms: 0,
                started_at: chrono::Utc::now(),
            });
            return fail_routing(
                &failure_ctx,
                routes,
                format!("Model '{}' not found", model_name),
                None,
            )
            .await;
        }
    };

    // Normalize model_name to database canonical form for consistent usage/audit records
    let model_name = model_entry.model.name.clone();

    tracing::debug!("[PROXY] Found model: {} (id: {})", model_entry.model.name, model_entry.model.id);

    // === Step 3: Route via ChannelRegistry (cache-first) ===
    let resolved_channels = state.registry.resolve_by_model(&model_name).await;

    let mut routing_candidates: Vec<(ResolvedChannel, llm_gateway_storage::ChannelModel)> = if !resolved_channels.is_empty() {
        // Cache hit: use pre-enriched per-model data (no DB call needed)
        let model_key = model_name.to_lowercase();
        let mut candidates = Vec::new();
        for rc in resolved_channels {
            if let Some(enriched) = rc.model_overrides.get(&model_key) {
                let cm = llm_gateway_storage::ChannelModel {
                    id: Uuid::new_v4().to_string(), // not used in routing path
                    channel_id: rc.channel_id.to_string(),
                    model_id: model_entry.model.id.clone(),
                    enabled: true,
                    upstream_model_name: enriched.upstream_model_name.clone(),
                    pricing_policy_id: enriched.pricing_policy_id.clone(),
                    markup_ratio: enriched.markup_ratio,
                    priority_override: None,
                    extra_params: enriched.extra_params.clone(),
                    created_at: Utc::now(),
                    updated_at: Utc::now(),
                };
                candidates.push((rc, cm));
            }
        }
        if candidates.is_empty() {
            routes.push(llm_gateway_storage::RouteAttempt {
                model: model_name.clone(),
                channel_id: String::new(),
                channel_name: None,
                provider_id: String::new(),
                status_code: 0,
                error_message: Some(format!("No enabled channels for model '{}' (cache empty){}", model_name, attempt_ctx)),
                latency_ms: 0,
                started_at: chrono::Utc::now(),
            });
            return fail_routing(
                &failure_ctx,
                routes,
                format!("No enabled channels for model '{}'", model_name),
                Some(&model_name),
            )
            .await;
        }
        // Apply user-group routing filter
        if let Some(ref user_id) = request_user_id {
            if !request_is_admin {
                match state.storage.get_user_group_id(user_id).await {
                    Ok(Some(allowed_group_id)) => {
                        candidates.retain(|(rc, _)| {
                            rc.group_id.is_none() || rc.group_id.as_deref() == Some(&allowed_group_id)
                        });
                    }
                    Ok(None) => { /* User has no group — unrestricted */ }
                    Err(e) => {
                        tracing::warn!("[PROXY] Failed to look up group for user {}: {}", user_id, e);
                        /* Fail-open: don't filter */
                    }
                }
            }
        }
        // Already sorted by priority in do_reload()
        candidates
    } else {
        // Cache miss: use original DB routing logic
        let channel_models = state
            .storage
            .get_channel_models_for_model(&model_entry.model.id)
            .await
            .map_err(|e| ApiError::Internal(e.to_string()))?;

        let all_channels = state
            .storage
            .list_channels()
            .await
            .map_err(|e| ApiError::Internal(e.to_string()))?;

        let channel_map: std::collections::HashMap<&str, &llm_gateway_storage::Channel> = all_channels
            .iter()
            .map(|c| (c.id.as_str(), c))
            .collect();

        // Collect enabled + available channels first
        let mut available_channels: Vec<(&llm_gateway_storage::ChannelModel, &llm_gateway_storage::Channel)> =
            channel_models.iter()
                .filter(|cm| cm.enabled)
                .filter_map(|cm| {
                    channel_map.get(cm.channel_id.as_str()).and_then(|ch| {
                        if ch.enabled && is_available_now(&ch.available_hours) {
                            Some((cm, *ch))
                        } else {
                            None
                        }
                    })
                })
                .collect();

        // Apply user-group routing filter
        if let Some(ref user_id) = request_user_id {
            if !request_is_admin {
                if let Ok(Some(allowed_group_id)) = state.storage.get_user_group_id(user_id).await {
                    available_channels.retain(|(_, ch)| {
                        ch.group_id.is_none() || ch.group_id.as_deref() == Some(&allowed_group_id)
                    });
                }
            }
        }

        if available_channels.is_empty() {
            routes.push(llm_gateway_storage::RouteAttempt {
                model: model_name.clone(),
                channel_id: String::new(),
                channel_name: None,
                provider_id: String::new(),
                status_code: 0,
                error_message: Some(format!("No enabled channels for model '{}' (DB routing empty){}", model_name, attempt_ctx)),
                latency_ms: 0,
                started_at: chrono::Utc::now(),
            });
            return fail_routing(
                &failure_ctx,
                routes,
                format!("No enabled channels for model '{}'", model_name),
                Some(&model_name),
            )
            .await;
        }

        let mut candidates: Vec<(ResolvedChannel, llm_gateway_storage::ChannelModel)> = Vec::new();
        for (cm, channel) in &available_channels {
            // Each channel has its own provider, so the endpoint and the proxy
            // settings must be resolved per channel. Resolving the provider
            // once (from the first channel) sent every candidate — including
            // the fallback models — to the first channel's provider, with the
            // first channel's credentials.
            let provider = match state.storage.get_provider(&channel.provider_id).await {
                Ok(Some(p)) => p,
                Ok(None) => {
                    tracing::warn!(
                        "[PROXY] Provider '{}' not found for channel '{}' — channel skipped",
                        channel.provider_id, channel.name
                    );
                    continue;
                }
                Err(e) => {
                    tracing::warn!(
                        "[PROXY] Failed to load provider '{}' for channel '{}': {} — channel skipped",
                        channel.provider_id, channel.name, e
                    );
                    continue;
                }
            };

            let endpoints: serde_json::Value = provider
                .endpoints
                .as_ref()
                .and_then(|e| serde_json::from_str(e).ok())
                .unwrap_or(serde_json::Value::Null);
            let endpoint_openai = endpoints
                .get("openai")
                .and_then(|v| v.as_str())
                .or_else(|| endpoints.get("default").and_then(|v| v.as_str()))
                .map(|s| s.to_string());
            let endpoint_anthropic = endpoints
                .get("anthropic")
                .and_then(|v| v.as_str())
                .or_else(|| endpoints.get("default").and_then(|v| v.as_str()))
                .map(|s| s.to_string());

            let proxy_url = provider.proxy_url.clone();

            let api_key = llm_gateway_encryption::decrypt(&channel.api_key, &state.encryption_key)
                .unwrap_or_else(|_| channel.api_key.clone());

            let resolved = ResolvedChannel {
                channel_id: Uuid::parse_str(&channel.id).unwrap_or_else(|_| Uuid::new_v4()),
                provider_id: channel.provider_id.clone(),
                name: channel.name.clone(),
                endpoint_openai,
                endpoint_anthropic,
                upstream_api_key: api_key,
                adapter: protocol,
                timeout_ms: 60_000,
                priority: channel.priority,
                weight: channel.weight,
                model_overrides: HashMap::new(), // not used in cache-miss path
                proxy_url,
                group_id: channel.group_id.clone(),
                available_hours: channel.available_hours.clone(),
            };
            candidates.push((resolved, (*cm).clone()));
        }
        candidates.sort_by(|a, b| a.0.priority.cmp(&b.0.priority));
        // Filter out circuit-broken (channel, model) combinations
        let model_lower = model_name.to_lowercase();
        candidates.retain(|(ch, _)| {
            !state.registry.is_circuit_broken(&ch.channel_id.to_string(), &model_lower)
        });
        if candidates.is_empty() {
            routes.push(llm_gateway_storage::RouteAttempt {
                model: model_name.clone(),
                channel_id: String::new(),
                channel_name: None,
                provider_id: String::new(),
                status_code: 0,
                error_message: Some(format!("No enabled channels for model '{}' (all circuit-broken){}", model_name, attempt_ctx)),
                latency_ms: 0,
                started_at: chrono::Utc::now(),
            });
            return fail_routing(
                &failure_ctx,
                routes,
                format!("No enabled channels for model '{}'", model_name),
                Some(&model_name),
            )
            .await;
        }
        candidates
    };

    apply_weighted_routing(&mut routing_candidates);

    // Extract provider_id from resolved channel for audit/billing
    let provider_id = routing_candidates.first()
        .map(|(c, _)| c.provider_id.clone())
        .ok_or_else(|| ApiError::Internal("No channels available".to_string()))?;

    // The upstream timeout comes from the configuration (`[upstream]
    // timeout_secs`). It used to never be applied to the upstream request, so
    // a hanging upstream hung the request forever — and the fallback chain,
    // which exists for exactly that case, never got a chance to run.
    let upstream_timeout = Duration::from_secs(state.system_info.upstream_timeout_secs.max(1));
    let default_client = build_upstream_client(upstream_timeout, is_stream, None)
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let mut last_error = String::new();

    // The upstream error of the most recent 4xx attempt. A 4xx means "this
    // channel cannot serve this model" — it does not mean "this model is
    // unavailable": the remaining channels of the same model get their turn
    // first, and only when they are all exhausted is the model considered
    // unavailable (and the fallback chain, if any, takes over).
    //
    // The error is kept so it can be handed to the client verbatim if the
    // fallback chain also fails — the upstream's status code and body are
    // the client's answer, not a synthesized 502.
    let mut last_client_error: Option<ClientError> = None;

    // === Route with failover ===
    // `routes` is threaded in by the caller (proxy_inner allocates one Vec per
    // HTTP request; try_model_fallback passes the same Vec down through each
    // recursive fallback attempt) so that the single AuditTask dispatched at
    // the top of the chain sees every attempt — including fallbacks — in order.
    // `start_total` is stamped at the top of this function (see above) so the
    // latency reported for a routing-level failure covers the whole request.
    for (channel, channel_model) in &routing_candidates {
        // Use upstream_model_name if provided, otherwise use the model name from request
        let upstream_name = channel_model.upstream_model_name.as_deref().unwrap_or(&model_name);

        let modified_body = prepare_upstream_body(
            protocol,
            &req_json,
            upstream_name,
            &model_name,
            is_stream,
            channel_model.extra_params.as_ref(),
            &body,
        );

        let api_key_value = channel.upstream_api_key.clone();

        let upstream_url = channel.upstream_url(&request_path, protocol);

        // A provider that only exposes one protocol cannot serve the other
        // one. Say so plainly — building the URL without a base used to fail
        // later with reqwest's "relative URL without a base".
        if channel.endpoint_for(protocol).is_none() {
            let error_msg = format!(
                "Provider '{}' has no '{}' endpoint for channel '{}'",
                channel.provider_id,
                match protocol {
                    ProxyProtocol::OpenAI => "openai",
                    ProxyProtocol::Anthropic => "anthropic",
                    ProxyProtocol::OpenaiResponses => "openai",
                },
                channel.name
            );
            tracing::warn!("[PROXY] {}", error_msg);
            last_error = error_msg.clone();
            routes.push(llm_gateway_storage::RouteAttempt {
                model: upstream_name.to_string(),
                channel_id: channel.channel_id.to_string(),
                channel_name: Some(channel.name.clone()),
                provider_id: channel.provider_id.clone(),
                status_code: 0,
                error_message: Some(error_msg),
                latency_ms: 0,
                started_at: chrono::Utc::now(),
            });
            continue;
        }

        tracing::debug!("[PROXY] Upstream URL: {} -> {}", request_path, upstream_url);
        let proxy_build_start = Instant::now();
        let client: reqwest::Client = match &channel.proxy_url {
            Some(proxy_url) => {
                match reqwest::Proxy::all(proxy_url) {
                    Ok(proxy) => {
                        match build_upstream_client(upstream_timeout, is_stream, Some(proxy)) {
                            Ok(c) => c,
                            Err(e) => {
                                let proxy_build_latency_ms = proxy_build_start.elapsed().as_millis() as i64;
                                tracing::warn!("[PROXY] Failed to build proxied client for channel '{}': {}", channel.name, e);
                                let error_msg = format!("Proxy client error on channel '{}': {}", channel.name, e);
                                last_error = error_msg.clone();
                                // Record this failed attempt in the routes array so the audit
                                // row reflects the proxy-build failure (not silently dropped).
                                routes.push(llm_gateway_storage::RouteAttempt {
                                    model: upstream_name.to_string(),
                                    channel_id: channel.channel_id.to_string(),
                                    channel_name: Some(channel.name.clone()),
                                    provider_id: channel.provider_id.clone(),
                                    status_code: 0,
                                    error_message: Some(error_msg),
                                    latency_ms: proxy_build_latency_ms,
                                    started_at: chrono::Utc::now(),
                                });
                                continue;
                            }
                        }
                    }
                    Err(e) => {
                        let proxy_build_latency_ms = proxy_build_start.elapsed().as_millis() as i64;
                        tracing::warn!("[PROXY] Invalid proxy URL '{}' for channel '{}': {}", proxy_url, channel.name, e);
                        let error_msg = format!("Invalid proxy URL on channel '{}': {}", channel.name, e);
                        last_error = error_msg.clone();
                        // Record this failed attempt in the routes array so the audit
                        // row reflects the proxy-build failure (not silently dropped).
                        routes.push(llm_gateway_storage::RouteAttempt {
                            model: upstream_name.to_string(),
                            channel_id: channel.channel_id.to_string(),
                            channel_name: Some(channel.name.clone()),
                            provider_id: channel.provider_id.clone(),
                            status_code: 0,
                            error_message: Some(error_msg),
                            latency_ms: proxy_build_latency_ms,
                            started_at: chrono::Utc::now(),
                        });
                        continue;
                    }
                }
            }
            None => default_client.clone(),
        };
        let mut req = client.post(&upstream_url);

        match protocol {
            ProxyProtocol::OpenAI | ProxyProtocol::OpenaiResponses => {
                req = req.header("Content-Type", "application/json");
            }
            ProxyProtocol::Anthropic => {
                req = req
                    .header("x-api-key", &api_key_value)
                    .header("anthropic-version", "2023-06-01")
                    .header("Content-Type", "application/json");
            }
        }
        // Disable upstream compression — we forward raw bytes directly so downstream
        // clients receive the exact stream format without double-decompression.
        req = req.header("Accept-Encoding", "identity");

        req = req.header("Authorization", format!("Bearer {}", api_key_value));

        // Forward client headers to upstream with a blacklist — skip hop-by-hop,
        // auth, content-length, and browser-specific headers that can confuse upstream APIs.
        for (name, value) in headers.iter() {
            let lower = name.as_str().to_lowercase();
            match lower.as_str() {
                // Auth / identity
                "host" | "authorization" | "content-length" | "x-api-key" | "api-key" => continue,
                // Content negotiation already set by proxy
                "content-type" | "accept" | "accept-encoding" | "accept-language" => continue,
                // Connection / transport
                "connection" | "upgrade" | "keep-alive" | "transfer-encoding" | "te" | "trailer"
                | "proxy-connection" => continue,
                // x-forwarded-*
                _ if lower.starts_with("x-forwarded-") => continue,
                // Browser / CORS / Sec-*
                _ if lower.starts_with("sec-") || lower == "origin" || lower == "referer"
                    || lower == "priority" => continue,
                _ => {
                    req = req.header(name.clone(), value);
                }
            }
        }

        req = req.body(modified_body);

        let start = Instant::now();
        let resp = match req.send().await {
            Ok(r) => r,
            Err(e) => {
                let latency_ms = start.elapsed().as_millis() as i64;
                // Include the root cause: reqwest's own message only says
                // "error sending request for url (...)", which hides whether
                // the upstream refused the connection or the request timed
                // out — the two need different reactions.
                let error_msg = format!(
                    "Connection error on channel '{}': {} ({})",
                    channel.name,
                    e,
                    error_root_cause(&e)
                );
                last_error = error_msg.clone();

                // Record this failed attempt for the audit row. The single AuditTask
                // is dispatched at loop exit (or earlier on 4xx).
                routes.push(llm_gateway_storage::RouteAttempt {
                    model: upstream_name.to_string(),
                    channel_id: channel.channel_id.to_string(),
                    channel_name: Some(channel.name.clone()),
                    provider_id: channel.provider_id.clone(),
                    status_code: 0,
                    error_message: Some(error_msg),
                    latency_ms,
                    started_at: chrono::Utc::now(),
                });

                continue;
            }
        };
        let latency_ms = start.elapsed().as_millis() as i64;
        let status = resp.status().as_u16();

        tracing::debug!("[PROXY] Upstream response: channel={}, status={}, latency={}ms, content-encoding={:?}", channel.name, status, latency_ms, resp.headers().get("content-encoding"));

        if status >= 500 {
            last_error = format!("Server error {} on channel '{}'", status, channel.name);

            let error_body = resp.bytes().await.unwrap_or_default();
            let error_body_str = if error_body.len() >= 2 && error_body[0] == 0x1F && error_body[1] == 0x8B {
                use std::io::Read;
                let mut decoder = flate2::read::GzDecoder::new(&error_body[..]);
                let mut decompressed = String::new();
                match decoder.read_to_string(&mut decompressed) {
                    Ok(_) => decompressed,
                    Err(_) => String::from_utf8_lossy(&error_body).into_owned(),
                }
            } else {
                String::from_utf8_lossy(&error_body).into_owned()
            };
            let error_body_str = error_body_str.chars().map(|c| if c == '\0' || c == '\u{FFFD}' { ' ' } else { c }).collect::<String>();

            // Record this failed attempt for the audit row.
            routes.push(llm_gateway_storage::RouteAttempt {
                model: upstream_name.to_string(),
                channel_id: channel.channel_id.to_string(),
                channel_name: Some(channel.name.clone()),
                provider_id: channel.provider_id.clone(),
                status_code: status as i32,
                error_message: Some(error_body_str),
                latency_ms,
                started_at: chrono::Utc::now(),
            });

            continue;
        }

        if status == 429 {
            tracing::warn!("[PROXY] Rate limited (429) on channel '{}', trying next", channel.name);
            last_error = format!("Rate limited (429) on channel '{}'", channel.name);

            let error_body = resp.bytes().await.unwrap_or_default();
            let error_body_str = String::from_utf8_lossy(&error_body).into_owned();

            // Circuit-break the (channel, model) combination on 429
            let recovery_instant = match parse_recovery_timestamp(&error_body_str) {
                Some(ts) => {
                    let dur = (ts - Utc::now()).max(chrono::Duration::seconds(5));
                    Instant::now() + dur.to_std().unwrap_or(Duration::from_secs(30))
                }
                None => Instant::now() + Duration::from_secs(30),
            };
            state.registry.disable_channel_model(
                &channel.channel_id.to_string(),
                &model_name,
                recovery_instant,
            );

            // Record this failed attempt for the audit row.
            routes.push(llm_gateway_storage::RouteAttempt {
                model: upstream_name.to_string(),
                channel_id: channel.channel_id.to_string(),
                channel_name: Some(channel.name.clone()),
                provider_id: channel.provider_id.clone(),
                status_code: 429,
                error_message: Some(error_body_str),
                latency_ms,
                started_at: chrono::Utc::now(),
            });

            continue;
        }

if status != 200 && status < 500 {
            // Capture response headers before consuming body
            let response_headers_for_worker: String = {
                let mut map = serde_json::Map::new();
                for (name, value) in resp.headers().iter() {
                    if let Ok(v) = value.to_str() {
                        map.insert(name.to_string(), serde_json::Value::String(v.to_string()));
                    }
                }
                serde_json::to_string(&map).unwrap_or_else(|_| "{}".to_string())
            };

            // Get raw bytes and try to decompress gzip if needed
            let error_body = resp.bytes().await.unwrap_or_default();
            let error_body_str = if error_body.len() >= 2 && error_body[0] == 0x1F && error_body[1] == 0x8B {
                // Gzip magic bytes - decompress
                use std::io::Read;
                let mut decoder = flate2::read::GzDecoder::new(&error_body[..]);
                let mut decompressed = String::new();
                if let Ok(_) = decoder.read_to_string(&mut decompressed) {
                    decompressed
                } else {
                    String::from_utf8_lossy(&error_body).into_owned()
                }
            } else {
                String::from_utf8_lossy(&error_body).into_owned()
            };
            // Clean null bytes and replacement characters
            let error_body_str = error_body_str.chars().map(|c| if c == '\0' || c == '\u{FFFD}' { ' ' } else { c }).collect::<String>();
            tracing::debug!("[PROXY] Upstream error response: status={}, body_len={}", status, error_body_str.len());

            // Record this 4xx attempt in the routes array.
            let attempt = llm_gateway_storage::RouteAttempt {
                model: upstream_name.to_string(),
                channel_id: channel.channel_id.to_string(),
                channel_name: Some(channel.name.clone()),
                provider_id: channel.provider_id.clone(),
                status_code: status as i32,
                error_message: Some(error_body_str.clone()),
                latency_ms,
                started_at: chrono::Utc::now(),
            };
            routes.push(attempt.clone());

            // The upstream rejected the request on *this* channel. That does
            // not make the model unavailable yet — the remaining channels of
            // the same model get their turn first. Only when they are all
            // exhausted is the model considered unavailable, and only then
            // does the fallback chain (if the key has one) take over.
            //
            // The error is kept so it can be handed to the client verbatim if
            // the fallback chain fails too.
            last_error = format!("Upstream error {} on channel '{}'", status, channel.name);
            last_client_error = Some(ClientError {
                status,
                body: error_body,
                attempt,
                response_headers: response_headers_for_worker,
            });

            continue;
        }

        tracing::debug!("[PROXY] Upstream success response: status={}, is_stream={}", status, is_stream);

        // Build request headers JSON (for audit log — only forwarded headers, exclude sensitive ones and x-forwarded-*)
        let request_headers_for_worker = build_request_headers_json(&headers);

        // === Handle streaming: SSE passthrough with mpsc channel architecture ===
        if is_stream {
            // Capture upstream response headers (must happen before bytes_stream consumes resp)
            let response_headers_for_worker: String = {
                let mut map = serde_json::Map::new();
                for (name, value) in resp.headers().iter() {
                    if let Ok(v) = value.to_str() {
                        map.insert(name.to_string(), serde_json::Value::String(v.to_string()));
                    }
                }
                serde_json::to_string(&map).unwrap_or_else(|_| "{}".to_string())
            };
            let upstream_resp_headers: Vec<_> = resp.headers().iter().map(|(n, v)| (n.clone(), v.clone())).collect();

            let proto = match protocol {
                ProxyProtocol::OpenAI => llm_gateway_storage::Protocol::Openai,
                ProxyProtocol::Anthropic => llm_gateway_storage::Protocol::Anthropic,
                ProxyProtocol::OpenaiResponses => llm_gateway_storage::Protocol::OpenaiResponses,
            };

            // Resolve pricing policy for cost calculation
            let pricing_policy = {
                let policy_id = channel_model.pricing_policy_id.as_deref()
                    .or(model_entry.model.pricing_policy_id.as_deref());
                match policy_id {
                    Some(id) => {
                        state.storage.get_pricing_policy(id).await
                            .map_err(|e| ApiError::Internal(e.to_string()))?
                    }
                    None => None,
                }
            };

            let audit_params = SseAuditParams {
                request_id: request_id.clone(),
                key_id: api_key.id.clone(),
                user_id: api_key.created_by.clone(),
                model_name: upstream_name.to_string(),
                provider_id: channel.provider_id.clone(),
                protocol: proto,
                request_body: body.clone(),
                pricing_policy,
                markup_ratio: channel_model.markup_ratio,
                channel_id: channel.channel_id.to_string(),
                original_model: Some(client_requested_model.clone()),
                upstream_model: if upstream_name != &model_name { Some(upstream_name.to_string()) } else { None },
                model_override_reason: resolve_override_reason(&client_requested_model, &model_name, upstream_name),
                request_path: request_path.clone(),
                upstream_url: upstream_url.clone(),
                request_headers: request_headers_for_worker.clone(),
                response_headers: response_headers_for_worker,
                routes: routes.clone(),
                channel_name: Some(channel.name.clone()),
                start_total,
                attempt_start: start,
                modified_body: body.clone(),
            };

            let upstream_resp = resp;

            // mpsc channel for SSE events
            let (tx, rx) = mpsc::channel::<Result<Event, std::convert::Infallible>>(256);

            tokio::spawn(process_sse_stream(
                upstream_resp,
                tx,
                state.clone(),
                audit_params,
            ));

            let event_stream = tokio_stream::wrappers::ReceiverStream::new(rx);
            let sse_response = Sse::new(event_stream)
                .keep_alive(KeepAlive::new().interval(Duration::from_secs(15)).text("keep-alive"))
                .into_response();

            // Forward upstream headers (except content-length which is dynamic for streams)
            let mut response = sse_response;
            for (name, value) in upstream_resp_headers {
                if name.as_str() == "content-length" {
                    continue;
                }
                response.headers_mut().insert(name.clone(), value.clone());
            }
            response.headers_mut().insert(
                axum::http::header::CONTENT_TYPE,
                "text/event-stream; charset=utf-8".parse().unwrap(),
            );

            return Ok(response);
        }

        // Non-streaming: send to audit worker (it parses JSON, calculates cost, writes DB)
        // Capture response headers before consuming resp
        let response_headers_for_worker: String = {
            let mut map = serde_json::Map::new();
            for (name, value) in resp.headers().iter() {
                if let Ok(v) = value.to_str() {
                    map.insert(name.to_string(), serde_json::Value::String(v.to_string()));
                }
            }
            serde_json::to_string(&map).unwrap_or_else(|_| "{}".to_string())
        };
        let response_bytes = resp.bytes().await.unwrap_or_default().to_vec();

        // Capture response id for OpenAI Responses protocol so auxiliary requests
        // (GET/cancel/DELETE) can route back to the channel that created the response.
        if matches!(protocol, ProxyProtocol::OpenaiResponses) {
            if let Some(rid) = extract_body_response_id(&response_bytes).filter(|id| valid_response_id(id)) {
                let mapping = llm_gateway_storage::ResponseMapping {
                    response_id: rid,
                    channel_id: channel.channel_id.to_string(),
                    model_name: Some(upstream_name.to_string()),
                    key_id: Some(api_key.id.clone()),
                    created_at: None,
                };
                if let Err(e) = state.storage.insert_response_mapping(&mapping).await {
                    tracing::warn!("[PROXY] Failed to persist response mapping: {}", e);
                }
            }
        }

        // Resolve pricing policy for cost calculation
        let pricing_policy = {
            let policy_id = channel_model.pricing_policy_id.as_deref()
                .or(model_entry.model.pricing_policy_id.as_deref());
            match policy_id {
                Some(id) => {
                    state.storage.get_pricing_policy(id).await
                        .map_err(|e| ApiError::Internal(e.to_string()))?
                }
                None => None,
            }
        };

        let proto = match protocol {
            ProxyProtocol::OpenAI => Protocol::Openai,
            ProxyProtocol::Anthropic => Protocol::Anthropic,
            ProxyProtocol::OpenaiResponses => Protocol::OpenaiResponses,
        };

        // Build the success RouteAttempt and append it to the routes array.
        // This produces the full failover history for the single AuditTask.
        routes.push(llm_gateway_storage::RouteAttempt {
            model: upstream_name.to_string(),
            channel_id: channel.channel_id.to_string(),
            channel_name: Some(channel.name.clone()),
            provider_id: channel.provider_id.clone(),
            status_code: 200,
            error_message: None,
            latency_ms,
            started_at: chrono::Utc::now(),
        });

        let task = AuditTask {
            request_id: request_id.clone(),
            key_id: api_key.id.clone(),
            user_id: api_key.created_by.clone(),
            model_name: upstream_name.to_string(),
            provider_id: channel.provider_id.clone(),
            protocol: proto,
            stream: false,
            request_body: body.clone(),
            response_bytes: response_bytes.clone(),
            status_code: 200,
            latency_ms: start_total.elapsed().as_millis() as i64,
            pricing_policy,
            markup_ratio: channel_model.markup_ratio,
            channel_id: Some(channel.channel_id.to_string()),
            original_model: Some(client_requested_model.clone()),
            upstream_model: if upstream_name != &model_name { Some(upstream_name.to_string()) } else { None },
            model_override_reason: resolve_override_reason(&client_requested_model, &model_name, upstream_name),
            request_path: Some(request_path.clone()),
            upstream_url: Some(upstream_url.clone()),
            request_headers: Some(request_headers_for_worker.clone()),
            response_headers: Some(response_headers_for_worker),
            routes: routes.clone(),
        };
        dispatch_audit_task(&state, task).await;

        return Ok(response_bytes.into_response());
    }

    // All channels failed — the requested model is unavailable. If the key
    // has a fallback chain configured, run it now: every channel of the
    // requested model has been tried, so an equivalent model is the only way
    // left to serve the request.
    //
    // Snapshot the last attempt of the original routing pass first: the
    // fallback chain appends its own attempts to `routes`, and the audit row
    // should describe the original failure (the full chain lives in `routes`).
    let last_attempt = routes.last().cloned();

    let mut fallback_report = FallbackReport::default();
    if fallback_depth == 0 {
        let (response, r) = try_model_fallback(
            &state, &headers, &body, &client_requested_model, &api_key,
            &request_user_id, request_is_admin, &request_id,
            protocol, &request_path,
            routes,
        ).await;
        fallback_report = r;
        if let Some(resp) = response {
            return Ok(resp);
        }
        // No synthetic entry: `routes` lists the attempts themselves.
    }

    // All channels failed. At depth=0 (top of the chain) dispatch a single
    // audit row carrying the full failover history — including every fallback
    // attempt threaded through `routes`. At depth>0 the recursive call must
    // stay silent so it doesn't produce a duplicate row; the depth=0 caller
    // will dispatch once after `try_model_fallback` returns None.
    if fallback_depth == 0 {
        // What the client is about to receive: the upstream error when there
        // was one (that is what gets returned below), otherwise the last
        // channel attempt.
        let outcome = match &last_client_error {
            Some(err) => Some((
                err.attempt.model.clone(),
                err.attempt.channel_id.clone(),
                err.attempt.provider_id.clone(),
                err.status as i32,
                err.attempt.error_message.clone().unwrap_or_default().into_bytes(),
                Some(err.response_headers.clone()),
            )),
            None => last_attempt.as_ref().map(|last| (
                last.model.clone(),
                last.channel_id.clone(),
                last.provider_id.clone(),
                last.status_code,
                last.error_message.clone().unwrap_or_default().into_bytes(),
                None,
            )),
        };

        if let Some((model_name, channel_id, attempt_provider_id, status_code, response_bytes, response_headers)) = outcome {
            let proto = match protocol {
                ProxyProtocol::OpenAI => Protocol::Openai,
                ProxyProtocol::Anthropic => Protocol::Anthropic,
                ProxyProtocol::OpenaiResponses => Protocol::OpenaiResponses,
            };

            // Resolve pricing policy from the last-attempted channel (best effort;
            // we don't have channel_model here, fall back to the model's policy).
            let pricing_policy = match model_entry.model.pricing_policy_id.as_deref() {
                Some(id) => state.storage.get_pricing_policy(id).await
                    .map_err(|e| ApiError::Internal(e.to_string()))?,
                None => None,
            };

            let task = AuditTask {
                request_id: request_id.clone(),
                key_id: api_key.id.clone(),
                user_id: api_key.created_by.clone(),
                model_name,
                provider_id: if attempt_provider_id.is_empty() {
                    provider_id.clone()
                } else {
                    attempt_provider_id
                },
                protocol: proto,
                stream: is_stream,
                request_body: body.clone(),
                response_bytes,
                status_code,
                latency_ms: start_total.elapsed().as_millis() as i64,
                pricing_policy,
                markup_ratio: 0,
                channel_id: Some(channel_id),
                original_model: Some(client_requested_model.clone()),
                upstream_model: None,
                model_override_reason: None,
                request_path: Some(request_path.clone()),
                upstream_url: None,
                request_headers: Some(build_request_headers_json(&headers)),
                response_headers,
                routes: routes.clone(),
            };
            dispatch_audit_task(&state, task).await;
        }
    }

    // The upstream error is the client's answer when there was one: its status
    // code and body are passed through verbatim, exactly as if no fallback
    // chain existed.
    if let Some(err) = last_client_error {
        return Ok((
            StatusCode::from_u16(err.status).unwrap_or(StatusCode::BAD_GATEWAY),
            err.body,
        )
            .into_response());
    }

    Err(ApiError::UpstreamError(502, format!("All channels failed. Last error: {}{}", last_error, fallback_report.describe())))
}
/// Axum handler for proxy requests.
pub async fn proxy(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: String,
    protocol: ProxyProtocol,
    request_path: String,
) -> Result<axum::response::Response, ApiError> {
    proxy_inner(state, headers, body, protocol, request_path).await
}

/// Wrapper for /v1/chat/completions - uses OpenAI protocol
pub async fn proxy_with_protocol(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: String,
) -> Result<axum::response::Response, ApiError> {
    proxy_inner(state, headers, body, ProxyProtocol::OpenAI, "/v1/chat/completions".to_string()).await
}

/// Wrapper for /v1/messages - uses Anthropic protocol
pub async fn messages(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: String,
) -> Result<axum::response::Response, ApiError> {
    proxy_inner(state, headers, body, ProxyProtocol::Anthropic, "/v1/messages".to_string()).await
}

/// Wrapper for /v1/responses - uses OpenAI Responses protocol, passthrough all fields
pub async fn responses(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: String,
) -> Result<axum::response::Response, ApiError> {
    proxy_inner(state, headers, body, ProxyProtocol::OpenaiResponses, "/v1/responses".to_string()).await
}

/// GET /v1/responses/{id} — retrieve a stored response from its originating upstream.
pub async fn responses_detail(
    State(state): State<Arc<AppState>>,
    Path(response_id): Path<String>,
    headers: HeaderMap,
) -> Result<axum::response::Response, ApiError> {
    responses_aux_forward(state, headers, axum::http::Method::GET, &response_id, "").await
}

/// POST /v1/responses/{id}/cancel — cancel an in-progress response.
pub async fn responses_cancel(
    State(state): State<Arc<AppState>>,
    Path(response_id): Path<String>,
    headers: HeaderMap,
) -> Result<axum::response::Response, ApiError> {
    responses_aux_forward(state, headers, axum::http::Method::POST, &response_id, "/cancel").await
}

/// DELETE /v1/responses/{id} — delete a stored response upstream and locally.
pub async fn responses_delete(
    State(state): State<Arc<AppState>>,
    Path(response_id): Path<String>,
    headers: HeaderMap,
) -> Result<axum::response::Response, ApiError> {
    let resp = responses_aux_forward(state.clone(), headers, axum::http::Method::DELETE, &response_id, "").await?;
    if resp.status().is_success() {
        if let Err(e) = state.storage.delete_response_mapping(&response_id).await {
            tracing::warn!("[PROXY] Failed to delete response mapping '{}': {}", response_id, e);
        }
    }
    Ok(resp)
}

/// Shared forwarder for body-less /v1/responses auxiliary requests.
/// Auth → mapping lookup → channel resolve → passthrough GET/POST/DELETE.
async fn responses_aux_forward(
    state: Arc<AppState>,
    headers: HeaderMap,
    method: axum::http::Method,
    response_id: &str,
    path_suffix: &str,
) -> Result<axum::response::Response, ApiError> {
    if !valid_response_id(response_id) {
        return Err(ApiError::BadRequest("Invalid response id".to_string()));
    }

    let raw_token = extract_bearer_token(&headers)?;
    let token_hash = hash_api_key(&raw_token);
    let api_key = state
        .storage
        .get_key_by_hash(&token_hash)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?
        .ok_or(ApiError::Unauthorized)?;
    if !api_key.enabled {
        return Err(ApiError::Forbidden);
    }

    let mapping = state
        .storage
        .get_response_mapping(response_id)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?
        .ok_or(ApiError::NotFound(format!("Response '{}' not found", response_id)))?;

    if mapping.key_id.as_deref().is_some_and(|k| k != api_key.id) {
        return Err(ApiError::NotFound(format!("Response '{}' not found", response_id)));
    }

    let channel = state
        .registry
        .resolve(&mapping.channel_id)
        .await
        .ok_or(ApiError::NotFound(format!("Response '{}' not found", response_id)))?;

    let request_path = format!("/v1/responses/{}{}", response_id, path_suffix);
    let upstream_url = channel.upstream_url(&request_path, ProxyProtocol::OpenaiResponses);

    // The aux endpoints are buffered requests (fetch or cancel a stored
    // response), so the total deadline is the right shape — but it must be the
    // *configured* one, not a hardcoded 30 seconds.
    let upstream_timeout = Duration::from_secs(state.system_info.upstream_timeout_secs.max(1));
    let proxy = match &channel.proxy_url {
        Some(proxy_url) => Some(
            reqwest::Proxy::all(proxy_url)
                .map_err(|e| ApiError::UpstreamError(502, format!("Invalid proxy URL: {}", e)))?,
        ),
        None => None,
    };
    let client = build_upstream_client(upstream_timeout, false, proxy)
        .map_err(|e| ApiError::UpstreamError(502, format!("Client build error: {}", e)))?;

    let start = Instant::now();
    let resp = client
        .request(method, &upstream_url)
        .header("Authorization", format!("Bearer {}", channel.upstream_api_key))
        .header("Content-Type", "application/json")
        .header("Accept-Encoding", "identity")
        .send()
        .await
        .map_err(|e| ApiError::UpstreamError(502, format!("Connection error: {}", e)))?;

    let status = resp.status().as_u16();
    let body = resp
        .bytes()
        .await
        .map_err(|e| ApiError::UpstreamError(502, format!("Failed to read upstream body: {}", e)))?;

    let task = AuditTask {
        request_id: uuid::Uuid::new_v4().to_string(),
        key_id: api_key.id.clone(),
        user_id: api_key.created_by.clone(),
        model_name: mapping.model_name.clone().unwrap_or_default(),
        provider_id: channel.provider_id.clone(),
        protocol: llm_gateway_storage::Protocol::OpenaiResponses,
        stream: false,
        request_body: String::new(),
        response_bytes: body.to_vec(),
        status_code: status as i32,
        latency_ms: start.elapsed().as_millis() as i64,
        pricing_policy: None,
        markup_ratio: 0,
        channel_id: Some(mapping.channel_id.clone()),
        original_model: None,
        upstream_model: None,
        model_override_reason: None,
        request_path: Some(request_path),
        upstream_url: Some(upstream_url),
        request_headers: None,
        response_headers: None,
        routes: Vec::new(),
    };
    dispatch_audit_task(&state, task).await;

    Ok((
        StatusCode::from_u16(status).unwrap_or(StatusCode::BAD_GATEWAY),
        body,
    )
        .into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Stub registry that always returns fixed channels
    pub struct StubRegistry(pub Vec<ResolvedChannel>);

    /// A writer that appends everything to a shared buffer, so a test can
    /// read back what the code under test logged.
    struct BufferWriter(Arc<std::sync::Mutex<Vec<u8>>>);

    impl std::io::Write for BufferWriter {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    /// Runs `f` with a tracing subscriber that collects the log output into
    /// a string, and returns it.
    fn capture_logs<F: FnOnce()>(f: F) -> String {
        let buffer = Arc::new(std::sync::Mutex::new(Vec::new()));
        let writer = buffer.clone();
        let subscriber = tracing_subscriber::fmt()
            .with_ansi(false)
            .with_writer(move || BufferWriter(writer.clone()))
            .finish();
        tracing::subscriber::with_default(subscriber, f);
        let captured = buffer.lock().unwrap().clone();
        String::from_utf8(captured).expect("the log is UTF-8")
    }

    #[async_trait::async_trait]
    impl ChannelRegistry for StubRegistry {
        async fn resolve(&self, channel_id: &str) -> Option<ResolvedChannel> {
            self.0.iter().find(|c| c.channel_id.to_string() == channel_id).cloned()
        }
        async fn resolve_by_model(&self, _model: &str) -> Vec<ResolvedChannel> {
            self.0.clone()
        }
        async fn reload(&self) {}
        fn disable_channel_model(&self, _channel_id: &str, _model_name: &str, _until: Instant) {}
        fn is_circuit_broken(&self, _channel_id: &str, _model_name: &str) -> bool {
            false
        }
    }

    #[test]
    fn resolved_channel_carries_all_fields() {
        let model_key = "gpt-4o".to_lowercase();
        let rc = ResolvedChannel {
            channel_id: Uuid::new_v4(),
            provider_id: "prov-1".into(),
            name: "test-channel".into(),
            endpoint_openai: Some("https://api.openai.com/v1".into()),
            endpoint_anthropic: Some("https://api.anthropic.com".into()),
            upstream_api_key: "sk-test".into(),
            adapter: ProxyProtocol::OpenAI,
            timeout_ms: 30_000,
            priority: 1,
            weight: None,
            model_overrides: HashMap::from([(
                model_key.clone(),
                ChannelModelEnriched {
                    upstream_model_name: Some("gpt-4o".into()),
                    pricing_policy_id: Some("policy-1".into()),
                    markup_ratio: 15_000,
                    extra_params: None,
                },
            )]),
            proxy_url: None,
            group_id: None,
            available_hours: None,
        };
        let enriched = rc.model_overrides.get(&model_key).expect("should have model override");
        assert_eq!(enriched.markup_ratio, 15_000);
        assert_eq!(enriched.upstream_model_name.as_deref(), Some("gpt-4o"));
        assert_eq!(enriched.pricing_policy_id.as_deref(), Some("policy-1"));
        assert_eq!(rc.adapter, ProxyProtocol::OpenAI);
        assert_eq!(rc.provider_id, "prov-1");
        assert_eq!(rc.name, "test-channel");
    }

    #[tokio::test]
    async fn stub_registry_resolve_by_model() {
        let rc = ResolvedChannel {
            channel_id: Uuid::new_v4(),
            provider_id: "prov-1".into(),
            name: "test-channel".into(),
            endpoint_openai: Some("https://api.openai.com/v1".into()),
            endpoint_anthropic: None,
            upstream_api_key: "sk-test".into(),
            adapter: ProxyProtocol::OpenAI,
            timeout_ms: 30_000,
            priority: 1,
            weight: None,
            model_overrides: HashMap::new(),
            proxy_url: None,
            group_id: None,
            available_hours: None,
        };
        let registry = StubRegistry(vec![rc.clone()]);
        let result = registry.resolve_by_model("any-model").await;
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].provider_id, "prov-1");
    }

    #[tokio::test]
    async fn stub_registry_resolve_by_id() {
        let channel_id = Uuid::new_v4();
        let rc = ResolvedChannel {
            channel_id,
            provider_id: "prov-2".into(),
            name: "channel-by-id".into(),
            endpoint_openai: None,
            endpoint_anthropic: Some("https://api.anthropic.com".into()),
            upstream_api_key: "sk-ant".into(),
            adapter: ProxyProtocol::Anthropic,
            timeout_ms: 60_000,
            priority: 5,
            weight: None,
            model_overrides: HashMap::from([(
                "claude-3-5-sonnet".to_lowercase(),
                ChannelModelEnriched {
                    upstream_model_name: Some("claude-3-5-sonnet".into()),
                    pricing_policy_id: Some("policy-2".into()),
                    markup_ratio: 20_000,
                    extra_params: None,
                },
            )]),
            proxy_url: None,
            group_id: None,
            available_hours: None,
        };
        let registry = StubRegistry(vec![rc.clone()]);
        let result = registry.resolve(&channel_id.to_string()).await;
        assert!(result.is_some());
        let resolved = result.unwrap();
        assert_eq!(resolved.provider_id, "prov-2");
        assert_eq!(resolved.adapter, ProxyProtocol::Anthropic);
        let enriched = resolved.model_overrides.get("claude-3-5-sonnet").expect("should have model override");
        assert_eq!(enriched.markup_ratio, 20_000);
    }

    #[test]
    fn the_enriched_binding_carries_the_override_set() {
        let enriched = ChannelModelEnriched {
            upstream_model_name: None,
            pricing_policy_id: None,
            markup_ratio: 10_000,
            extra_params: Some(serde_json::json!({"thinking": {"type": "adaptive"}})),
        };
        assert!(enriched.extra_params.is_some());
    }

    #[test]
    fn proxy_protocol_variants() {
        assert_ne!(ProxyProtocol::OpenAI, ProxyProtocol::Anthropic);
        let openai = ProxyProtocol::OpenAI;
        let anthropic = ProxyProtocol::Anthropic;
        assert!(matches!(openai, ProxyProtocol::OpenAI));
        assert!(matches!(anthropic, ProxyProtocol::Anthropic));
    }

    #[test]
    fn sse_data_is_error_detects_data_only_error_payloads() {
        // z.ai style: top-level error object, no `event: error` line
        assert!(sse_data_is_error(
            r#"{"error":{"code":"1302","message":"Insufficient balance"}}"#
        ));
        // plain-string error
        assert!(sse_data_is_error(r#"{"error":"upstream boom"}"#));
        // Anthropic data payload also carries a top-level error key
        assert!(sse_data_is_error(
            r#"{"type":"error","error":{"type":"overloaded_error","message":"Overloaded"}}"#
        ));
    }

    #[test]
    fn sse_data_is_error_ignores_normal_payloads() {
        // null error field is not an error
        assert!(!sse_data_is_error(r#"{"error":null,"id":"x"}"#));
        // OpenAI chunk
        assert!(!sse_data_is_error(
            r#"{"id":"c1","object":"chat.completion.chunk","choices":[{"delta":{"content":"hi"}}]}"#
        ));
        // Anthropic events
        assert!(!sse_data_is_error(
            r#"{"type":"message_start","message":{"id":"msg_1"}}"#
        ));
        // Responses API created event (error nested under response — not top-level)
        assert!(!sse_data_is_error(
            r#"{"type":"response.created","response":{"id":"resp_1"}}"#
        ));
        // sentinel / non-JSON
        assert!(!sse_data_is_error("[DONE]"));
        assert!(!sse_data_is_error("not json"));
    }

    #[test]
    fn build_upstream_url_responses_strips_v1() {
        let url = build_upstream_url(
            "https://api.openai.com/v1",
            "/v1/responses",
            ProxyProtocol::OpenaiResponses,
        );
        assert_eq!(url, "https://api.openai.com/v1/responses");
    }

    #[test]
    fn prepare_upstream_body_openai_stream_injects_usage_option() {
        let req = serde_json::json!({"model": "gpt-4o", "stream": true});
        let out = prepare_upstream_body(
            ProxyProtocol::OpenAI,
            &req,
            "gpt-4o",
            "gpt-4o",
            true,
            None,
            "{}",
        );
        let v: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["stream_options"]["include_usage"], serde_json::json!(true));
    }

    #[test]
    fn prepare_upstream_body_responses_stream_does_not_inject() {
        let req = serde_json::json!({"model": "gpt-4o", "stream": true});
        let out = prepare_upstream_body(
            ProxyProtocol::OpenaiResponses,
            &req,
            "gpt-4o",
            "gpt-4o",
            true,
            None,
            "{}",
        );
        let v: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert!(v.get("stream_options").is_none());
    }

    #[test]
    fn prepare_upstream_body_rewrites_model() {
        let req = serde_json::json!({"model": "gpt-4o", "input": "hi"});
        let out = prepare_upstream_body(
            ProxyProtocol::OpenaiResponses,
            &req,
            "gpt-4o-2024-11-20",
            "gpt-4o",
            false,
            None,
            "{}",
        );
        let v: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["model"], serde_json::json!("gpt-4o-2024-11-20"));
        assert_eq!(v["input"], serde_json::json!("hi"));
    }

    #[test]
    fn an_override_replaces_the_clients_value_for_that_key() {
        let req = serde_json::json!({"model": "glm-5.1", "thinking": {"type": "disabled"}});
        let extra = serde_json::json!({"thinking": {"type": "adaptive"}});
        let out = prepare_upstream_body(
            ProxyProtocol::OpenAI, &req, "glm-5.1", "glm-5.1", false, Some(&extra), "{}",
        );
        let v: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["thinking"], serde_json::json!({"type": "adaptive"}));
    }

    #[test]
    fn an_override_replaces_the_whole_value_and_leaves_no_stale_keys() {
        // A deep merge would leave the client's budget_tokens behind.
        let req = serde_json::json!({"model": "glm-5.1", "thinking": {"type": "disabled", "budget_tokens": 100}});
        let extra = serde_json::json!({"thinking": {"type": "adaptive"}});
        let out = prepare_upstream_body(
            ProxyProtocol::OpenAI, &req, "glm-5.1", "glm-5.1", false, Some(&extra), "{}",
        );
        let v: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["thinking"], serde_json::json!({"type": "adaptive"}));
    }

    #[test]
    fn an_override_adds_a_key_the_client_did_not_send() {
        let req = serde_json::json!({"model": "glm-5.1"});
        let extra = serde_json::json!({"reasoning_split": true});
        let out = prepare_upstream_body(
            ProxyProtocol::OpenAI, &req, "glm-5.1", "glm-5.1", false, Some(&extra), "{}",
        );
        let v: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["reasoning_split"], serde_json::json!(true));
    }

    #[test]
    fn without_an_override_set_the_body_is_untouched() {
        let req = serde_json::json!({"model": "glm-5.1", "thinking": {"type": "disabled"}});
        let out = prepare_upstream_body(
            ProxyProtocol::OpenAI, &req, "glm-5.1", "glm-5.1", false, None, "{}",
        );
        let v: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["thinking"], serde_json::json!({"type": "disabled"}));
    }

    #[test]
    fn the_model_rename_and_the_override_apply_together() {
        let req = serde_json::json!({"model": "glm-5.1", "thinking": {"type": "disabled"}});
        let extra = serde_json::json!({"thinking": {"type": "adaptive"}});
        let out = prepare_upstream_body(
            ProxyProtocol::OpenAI, &req, "MiniMax-M3.1", "glm-5.1", false, Some(&extra), "{}",
        );
        let v: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["model"], serde_json::json!("MiniMax-M3.1"));
        assert_eq!(v["thinking"], serde_json::json!({"type": "adaptive"}));
    }

    #[test]
    fn the_override_log_names_the_client_value_it_replaced() {
        // The operator must see what the gateway changed, not only which key
        // it touched.
        let req = serde_json::json!({"model": "glm-5.1", "thinking": {"type": "disabled"}});
        let extra = serde_json::json!({"thinking": {"type": "adaptive"}});
        let logs = capture_logs(|| {
            prepare_upstream_body(
                ProxyProtocol::OpenAI, &req, "glm-5.1", "glm-5.1", false, Some(&extra), "{}",
            );
        });
        assert!(logs.contains("thinking"), "the log must name the key: {}", logs);
        assert!(
            logs.contains("\"disabled\""),
            "the log must name the client value it overrode: {}",
            logs
        );
        assert!(
            logs.contains("\"adaptive\""),
            "the log must name the value it applied: {}",
            logs
        );
    }

    #[test]
    fn the_override_log_says_when_the_client_did_not_send_the_key() {
        let req = serde_json::json!({"model": "glm-5.1"});
        let extra = serde_json::json!({"reasoning_split": true});
        let logs = capture_logs(|| {
            prepare_upstream_body(
                ProxyProtocol::OpenAI, &req, "glm-5.1", "glm-5.1", false, Some(&extra), "{}",
            );
        });
        assert!(
            logs.contains("reasoning_split"),
            "the log must name the key: {}",
            logs
        );
        assert!(
            logs.contains("<absent>"),
            "the log must say the client sent no value: {}",
            logs
        );
    }

    #[test]
    fn an_override_that_rewrites_the_stream_flag_is_warned_about() {
        // The gateway derives the streaming behaviour from the client's
        // body, before the overrides are applied — an override that flips
        // `stream` desynchronizes the gateway from the upstream.
        let req = serde_json::json!({"model": "glm-5.1", "stream": false});
        let extra = serde_json::json!({"stream": true});
        let logs = capture_logs(|| {
            prepare_upstream_body(
                ProxyProtocol::OpenAI, &req, "glm-5.1", "glm-5.1", false, Some(&extra), "{}",
            );
        });
        assert!(
            logs.contains("WARN"),
            "the override of a control-flow key must be warned about: {}",
            logs
        );
        assert!(
            logs.contains("'stream'"),
            "the warning must name the key: {}",
            logs
        );
    }

    #[test]
    fn an_override_of_another_key_does_not_warn_about_the_stream_flag() {
        let req = serde_json::json!({"model": "glm-5.1"});
        let extra = serde_json::json!({"thinking": {"type": "adaptive"}});
        let logs = capture_logs(|| {
            prepare_upstream_body(
                ProxyProtocol::OpenAI, &req, "glm-5.1", "glm-5.1", false, Some(&extra), "{}",
            );
        });
        assert!(
            !logs.contains("WARN"),
            "no warning is due for an ordinary parameter: {}",
            logs
        );
    }

    #[test]
    fn extract_streamed_response_id_from_response_event() {
        let data = r#"{"type":"response.created","response":{"id":"resp_abc"}}"#;
        assert_eq!(extract_streamed_response_id(data), Some("resp_abc".to_string()));
        assert_eq!(extract_streamed_response_id(r#"{"type":"response.output_text.delta","delta":"hi"}"#), None);
    }

    #[test]
    fn extract_body_response_id_from_json() {
        let body = br#"{"id":"resp_xyz","object":"response"}"#;
        assert_eq!(extract_body_response_id(body), Some("resp_xyz".to_string()));
        assert_eq!(extract_body_response_id(br#"{"error":"x"}"#), None);
    }

    #[test]
    fn valid_response_id_charset() {
        assert!(valid_response_id("resp_ABC-123_"));
        assert!(!valid_response_id("resp/abc"));
        assert!(!valid_response_id("bad id"));
        assert!(!valid_response_id(""));
        assert!(!valid_response_id("a%20b"));
    }

    #[test]
    fn routing_failure_audit_task_carries_status_and_route_history() {
        let api_key = llm_gateway_storage::ApiKey {
            id: "key-1".into(),
            name: "k".into(),
            key_hash: "hash".into(),
            key_prefix: None,
            rate_limit: None,
            budget_monthly: None,
            enabled: true,
            created_by: Some("user-1".into()),
            model_fallback_id: None,
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
        };
        let routes = vec![llm_gateway_storage::RouteAttempt {
            model: "glm-5.1".into(),
            channel_id: String::new(),
            channel_name: None,
            provider_id: String::new(),
            status_code: 0,
            error_message: Some("Model 'glm-5.1' not in registry".into()),
            latency_ms: 0,
            started_at: chrono::Utc::now(),
        }];

        let task = routing_failure_audit_task(
            "req-1",
            &api_key,
            "glm-5.1",
            None,
            ProxyProtocol::OpenAI,
            false,
            r#"{"model":"glm-5.1"}"#,
            "/v1/chat/completions",
            404,
            "Model 'glm-5.1' not found",
            &routes,
        );

        assert_eq!(task.status_code, 404);
        assert_eq!(task.model_name, "glm-5.1");
        assert_eq!(task.original_model.as_deref(), Some("glm-5.1"));
        assert_eq!(task.key_id, "key-1");
        assert_eq!(task.user_id.as_deref(), Some("user-1"));
        assert!(task.channel_id.is_none());
        assert_eq!(task.routes.len(), 1);
        assert_eq!(
            task.routes[0].error_message.as_deref(),
            Some("Model 'glm-5.1' not in registry")
        );
        // The stored response body mirrors the error the client receives.
        let body: serde_json::Value = serde_json::from_slice(&task.response_bytes).unwrap();
        assert_eq!(body["error"]["message"], serde_json::json!("Model 'glm-5.1' not found"));
        assert_eq!(body["error"]["type"], serde_json::json!(404));
    }

    // ─── Model fallback ─────────────────────────────────────────────────────

    fn group(models: &[&str], priorities: &[i32]) -> llm_gateway_storage::ModelFallbackGroup {
        llm_gateway_storage::ModelFallbackGroup {
            models: models.iter().map(|m| m.to_string()).collect(),
            priorities: priorities.to_vec(),
        }
    }

    #[test]
    fn fallback_group_matches_case_insensitively() {
        let config = vec![group(&["glm-5.1", "minimax-m3.1-flash"], &[1, 2])];
        assert!(find_fallback_group(&config, "glm-5.1").is_some());
        assert!(find_fallback_group(&config, "GLM-5.1").is_some());
        assert!(find_fallback_group(&config, "glm-5.2").is_none());
    }

    #[test]
    fn fallback_group_matches_after_trimming_whitespace() {
        // A config saved with a stray space ("glm-5.1 ") used to never match
        // the requested model, which silently disabled the whole chain.
        let config = vec![group(&["glm-5.1 ", "minimax-m3.1-flash"], &[1, 2])];
        assert!(find_fallback_group(&config, "glm-5.1").is_some());
    }

    #[test]
    fn fallback_candidates_exclude_the_requested_model() {
        let g = group(&["glm-5.1", "minimax-m3.1-flash"], &[1, 2]);
        let candidates = select_fallback_candidates(&g, "glm-5.1");
        assert_eq!(candidates.len(), 1);
        assert_eq!(candidates[0].0, "minimax-m3.1-flash");
        assert_eq!(candidates[0].1, 2);
    }

    #[test]
    fn fallback_candidates_are_ordered_by_priority() {
        let g = group(
            &["glm-5.1", "b-model", "a-model"],
            &[1, 5, 3],
        );
        let candidates = select_fallback_candidates(&g, "glm-5.1");
        let names: Vec<&str> = candidates.iter().map(|(m, _)| m.as_str()).collect();
        assert_eq!(names, vec!["a-model", "b-model"]);
    }

    #[test]
    fn fallback_candidates_are_not_dropped_when_priorities_is_short() {
        // `zip` truncated to the shorter side: a `priorities` array shorter than
        // `models` silently lost the trailing models, so the fallback target
        // could disappear with no error at all.
        let g = group(&["glm-5.1", "minimax-m3.1-flash", "third-model"], &[1]);
        let candidates = select_fallback_candidates(&g, "glm-5.1");
        let names: Vec<&str> = candidates.iter().map(|(m, _)| m.as_str()).collect();
        assert_eq!(names.len(), 2, "candidates must not be silently dropped");
        assert!(names.contains(&"minimax-m3.1-flash"));
        assert!(names.contains(&"third-model"));
        // Missing priorities default to index + 1, i.e. after the explicit ones.
        assert_eq!(candidates[0].1, 2);
        assert_eq!(candidates[1].1, 3);
    }

    #[test]
    fn fallback_report_describes_skip_reason() {
        let report = FallbackReport {
            skip_reason: Some("API key 'k1' has no model_fallback_id bound".to_string()),
            attempts: Vec::new(),
        };
        assert!(report.describe().contains("fallback skipped"));
        assert!(report.describe().contains("no model_fallback_id"));
        // The skip reason is reported to the client and to the log stream —
        // never written into the audit `routes` chain.
        assert!(!report.describe().is_empty());
    }

    #[test]
    fn fallback_report_describes_failed_attempts() {
        let report = FallbackReport {
            skip_reason: None,
            attempts: vec![(
                "minimax-m3.1-flash".to_string(),
                "Model 'minimax-m3.1-flash' not found".to_string(),
            )],
        };
        let described = report.describe();
        assert!(described.contains("fallback tried"));
        assert!(described.contains("minimax-m3.1-flash"));
        assert!(described.contains("not found"));
    }

    #[test]
    fn weighted_routing_prefers_the_heavier_channel() {
        // Channels of the same priority are ordered by weight. With a 1000:1
        // split the heavy channel must win the vast majority of draws.
        let mut heavy_first = 0;
        let trials = 500;
        for _ in 0..trials {
            let mut items = vec![("heavy", 1000i32), ("light", 1i32)];
            select_weighted_order(&mut items, |i| i.1);
            if items[0].0 == "heavy" {
                heavy_first += 1;
            }
        }
        assert!(
            heavy_first > trials * 95 / 100,
            "the heavy channel won only {} of {} draws",
            heavy_first,
            trials
        );
    }

    #[test]
    fn only_a_200_counts_as_a_served_fallback_candidate() {
        // A candidate that answers with an error is a failed attempt — the
        // chain keeps walking instead of returning the first error.
        assert!(is_served_response(StatusCode::OK));
        assert!(!is_served_response(StatusCode::BAD_REQUEST));
        assert!(!is_served_response(StatusCode::NOT_FOUND));
        assert!(!is_served_response(StatusCode::TOO_MANY_REQUESTS));
        assert!(!is_served_response(StatusCode::INTERNAL_SERVER_ERROR));
        assert!(!is_served_response(StatusCode::BAD_GATEWAY));
    }

    #[test]
    fn attempt_context_names_the_original_model_inside_a_fallback() {
        // Top-level attempt: no context, the entry is the client's own model.
        assert_eq!(attempt_context(0, "glm-5.1"), "");
        // Inside a fallback attempt the entry says which model it stands in for.
        assert_eq!(
            attempt_context(1, "glm-5.1"),
            " (fallback for 'glm-5.1')"
        );
    }

    #[test]
    fn override_reason_distinguishes_fallback_from_channel_mapping() {
        // Fallback substitution: the served model differs from what the client asked for.
        assert_eq!(
            resolve_override_reason("glm-5.1", "minimax-m3.1-flash", "minimax-m3.1-flash"),
            Some("model_fallback".to_string())
        );
        // Same model, different upstream alias → channel mapping.
        assert_eq!(
            resolve_override_reason("glm-5.1", "glm-5.1", "glm-5.1-upstream"),
            Some("channel_mapping".to_string())
        );
        // Nothing was substituted.
        assert_eq!(
            resolve_override_reason("glm-5.1", "glm-5.1", "glm-5.1"),
            None
        );
        // Case differences are not a substitution.
        assert_eq!(
            resolve_override_reason("GLM-5.1", "glm-5.1", "glm-5.1"),
            None
        );
    }
}
