use crate::types::*;
use async_trait::async_trait;
use sqlx::postgres::PgPool;
use sqlx::{Acquire, FromRow};

pub struct PostgresStorage {
    pool: PgPool,
}

impl PostgresStorage {
    pub async fn new(connection_string: &str) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        let pool = PgPool::connect(connection_string).await?;
        Ok(Self { pool })
    }

    pub fn from_pool(pool: PgPool) -> Self {
        Self { pool }
    }

    pub fn pool(&self) -> &PgPool {
        &self.pool
    }
}

// ---------------------------------------------------------------------------
// PostgreSQL row types (booleans, TIMESTAMP WITH TIME ZONE)
// ---------------------------------------------------------------------------

#[derive(FromRow)]
struct PgKeyRow {
    id: String,
    name: String,
    key_hash: String,
    key_prefix: Option<String>,
    // Postgres stores this column as INTEGER (INT4); decoding it directly
    // into `i64` trips sqlx's strict type check, so any key with a rate
    // limit set failed to load at all. Read it at its native width and
    // widen at the ApiKey boundary.
    rate_limit: Option<i32>,
    budget_monthly: Option<i64>,
    enabled: bool,
    created_by: Option<String>,
    model_fallback_id: Option<String>,
    created_at: chrono::DateTime<chrono::Utc>,
    updated_at: chrono::DateTime<chrono::Utc>,
}

impl From<PgKeyRow> for ApiKey {
    fn from(r: PgKeyRow) -> Self {
        ApiKey {
            id: r.id,
            name: r.name,
            key_hash: r.key_hash,
            key_prefix: r.key_prefix,
            rate_limit: r.rate_limit.map(|v| v as i64),
            budget_monthly: r.budget_monthly,
            enabled: r.enabled,
            created_by: r.created_by,
            model_fallback_id: r.model_fallback_id,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}

#[derive(FromRow)]
struct PgProviderRow {
    id: String,
    name: String,
    slug: String,
    #[allow(dead_code)]
    base_url: Option<String>,
    endpoints: Option<String>,
    proxy_url: Option<String>,
    enabled: bool,
    created_at: chrono::DateTime<chrono::Utc>,
    updated_at: chrono::DateTime<chrono::Utc>,
}

impl From<PgProviderRow> for Provider {
    fn from(r: PgProviderRow) -> Self {
        Provider {
            id: r.id,
            name: r.name,
            slug: r.slug,
            endpoints: r.endpoints,
            proxy_url: r.proxy_url,
            enabled: r.enabled,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}

#[derive(FromRow)]
struct PgModelRow {
    id: String,
    name: String,
    model_type: Option<String>,
    pricing_policy_id: Option<String>,
    created_at: chrono::DateTime<chrono::Utc>,
}

#[derive(FromRow)]
struct PgModelEnrichedRow {
    id: String,
    name: String,
    model_type: Option<String>,
    pp_id: Option<String>,
    pp_name: Option<String>,
    created_at: chrono::DateTime<chrono::Utc>,
    channel_ids_csv: Option<String>,
    channel_names_csv: Option<String>,
}

impl From<PgModelRow> for Model {
    fn from(r: PgModelRow) -> Self {
        Model {
            id: r.id,
            name: r.name,
            model_type: r.model_type,
            pricing_policy_id: r.pricing_policy_id,
            created_at: r.created_at,
        }
    }
}

#[derive(FromRow)]
struct PgModelWithProviderRow {
    id: String,
    name: String,
    model_type: Option<String>,
    pricing_policy_id: Option<String>,
    created_at: chrono::DateTime<chrono::Utc>,
    provider_name: String,
    #[allow(dead_code)]
    base_url: Option<String>,
    endpoints: Option<String>,
}

impl From<PgModelWithProviderRow> for ModelWithProvider {
    fn from(r: PgModelWithProviderRow) -> Self {
        ModelWithProvider {
            model: Model {
                id: r.id,
                name: r.name,
                model_type: r.model_type,
                pricing_policy_id: r.pricing_policy_id,
                created_at: r.created_at,
            },
            pricing_policy_name: None,
            channel_ids: Vec::new(),
            channel_names: Vec::new(),
        }
    }
}

#[derive(FromRow)]
struct PgUsageRow {
    id: String,
    request_id: Option<String>,
    key_id: String,
    key_name: Option<String>,
    model_name: String,
    provider_id: String,
    channel_id: Option<String>,
    protocol: String,
    input_tokens: Option<i64>,
    output_tokens: Option<i64>,
    cache_read_tokens: Option<i64>,
    cache_creation_tokens: Option<i64>,
    cost: i64,
    pricing_policy: Option<serde_json::Value>,
    weighted_tokens: i64,
    user_id: Option<String>,
    created_at: chrono::DateTime<chrono::Utc>,
}

impl From<PgUsageRow> for UsageRecord {
    fn from(r: PgUsageRow) -> Self {
        UsageRecord {
            id: r.id,
            request_id: r.request_id,
            key_id: r.key_id,
            key_name: r.key_name,
            model_name: r.model_name,
            provider_id: r.provider_id,
            channel_id: r.channel_id,
            protocol: parse_protocol(&r.protocol),
            input_tokens: r.input_tokens,
            output_tokens: r.output_tokens,
            cache_read_tokens: r.cache_read_tokens,
            cache_creation_tokens: r.cache_creation_tokens,
            cost: r.cost,
            pricing_policy: r.pricing_policy,
            weighted_tokens: r.weighted_tokens,
            user_id: r.user_id,
            created_at: r.created_at,
        }
    }
}

#[derive(FromRow)]
struct PgUsageSummaryRow {
    model_name: String,
    total_input_tokens: i64,
    total_cache_read_tokens: i64,
    total_cache_creation_tokens: i64,
    total_output_tokens: i64,
    total_cost: i64,
    request_count: i64,
}

impl From<PgUsageSummaryRow> for UsageSummaryRecord {
    fn from(r: PgUsageSummaryRow) -> Self {
        UsageSummaryRecord {
            model_name: r.model_name,
            total_input_tokens: r.total_input_tokens,
            total_cache_read_tokens: r.total_cache_read_tokens,
            total_cache_creation_tokens: r.total_cache_creation_tokens,
            total_output_tokens: r.total_output_tokens,
            total_cost: r.total_cost,
            request_count: r.request_count,
        }
    }
}

#[derive(FromRow)]
struct PgChannelUsageSummaryRow {
    channel_id: Option<String>,
    channel_name: Option<String>,
    total_requests: i64,
    total_cost: i64,
    total_input_tokens: i64,
    total_output_tokens: i64,
}

impl From<PgChannelUsageSummaryRow> for ChannelUsageSummaryRecord {
    fn from(r: PgChannelUsageSummaryRow) -> Self {
        ChannelUsageSummaryRecord {
            channel_id: r.channel_id,
            channel_name: r.channel_name,
            total_requests: r.total_requests,
            total_cost: r.total_cost,
            total_input_tokens: r.total_input_tokens,
            total_output_tokens: r.total_output_tokens,
        }
    }
}

#[derive(FromRow)]
struct PgAuditSummaryRow {
    id: String,
    request_id: Option<String>,
    key_id: String,
    key_name: Option<String>,
    model_name: String,
    provider_id: String,
    channel_id: Option<String>,
    channel_name: Option<String>,
    protocol: String,
    stream: bool,
    status_code: i32,
    latency_ms: i64,
    input_tokens: Option<i64>,
    output_tokens: Option<i64>,
    created_at: chrono::DateTime<chrono::Utc>,
    original_model: Option<String>,
    upstream_model: Option<String>,
    model_override_reason: Option<String>,
    request_path: Option<String>,
    upstream_url: Option<String>,
    request_headers: Option<String>,
    response_headers: Option<String>,
    user_id: Option<String>,
    routes: Option<serde_json::Value>,
}

impl From<PgAuditSummaryRow> for AuditLogSummary {
    fn from(r: PgAuditSummaryRow) -> Self {
        AuditLogSummary {
            id: r.id,
            request_id: r.request_id,
            key_id: r.key_id,
            key_name: r.key_name,
            model_name: r.model_name,
            provider_id: r.provider_id,
            channel_id: r.channel_id,
            channel_name: r.channel_name,
            protocol: parse_protocol(&r.protocol),
            stream: r.stream,
            status_code: r.status_code,
            latency_ms: r.latency_ms,
            input_tokens: r.input_tokens,
            output_tokens: r.output_tokens,
            created_at: r.created_at,
            original_model: r.original_model,
            upstream_model: r.upstream_model,
            model_override_reason: r.model_override_reason,
            request_path: r.request_path,
            upstream_url: r.upstream_url,
            request_headers: r.request_headers,
            response_headers: r.response_headers,
            user_id: r.user_id,
            routes: r.routes.and_then(|v| serde_json::from_value(v).ok()),
        }
    }
}

#[derive(FromRow)]
struct PgAuditRow {
    id: String,
    request_id: Option<String>,
    key_id: String,
    key_name: Option<String>,
    model_name: String,
    provider_id: String,
    channel_id: Option<String>,
    channel_name: Option<String>,
    protocol: String,
    stream: bool,
    request_body: String,
    response_body: String,
    status_code: i32,
    latency_ms: i64,
    input_tokens: Option<i64>,
    output_tokens: Option<i64>,
    created_at: chrono::DateTime<chrono::Utc>,
    original_model: Option<String>,
    upstream_model: Option<String>,
    model_override_reason: Option<String>,
    request_path: Option<String>,
    upstream_url: Option<String>,
    request_headers: Option<String>,
    response_headers: Option<String>,
    user_id: Option<String>,
    routes: Option<serde_json::Value>,
}

impl From<PgAuditRow> for AuditLog {
    fn from(r: PgAuditRow) -> Self {
        AuditLog {
            id: r.id,
            request_id: r.request_id,
            key_id: r.key_id,
            key_name: r.key_name,
            model_name: r.model_name,
            provider_id: r.provider_id,
            channel_id: r.channel_id,
            channel_name: r.channel_name,
            protocol: parse_protocol(&r.protocol),
            stream: r.stream,
            request_body: r.request_body,
            response_body: r.response_body,
            status_code: r.status_code,
            latency_ms: r.latency_ms,
            input_tokens: r.input_tokens,
            output_tokens: r.output_tokens,
            created_at: r.created_at,
            original_model: r.original_model,
            upstream_model: r.upstream_model,
            model_override_reason: r.model_override_reason,
            request_path: r.request_path,
            upstream_url: r.upstream_url,
            request_headers: r.request_headers,
            response_headers: r.response_headers,
            user_id: r.user_id,
            routes: r.routes.and_then(|v| serde_json::from_value(v).ok()),
        }
    }
}

#[derive(FromRow)]
struct PgChannelRow {
    id: String,
    provider_id: String,
    name: String,
    api_key: String,
    #[allow(dead_code)]
    base_url: Option<String>,
    priority: i32,
    pricing_policy_id: Option<String>,
    markup_ratio: i64,
    enabled: bool,
    rpm_limit: Option<i64>,
    tpm_limit: Option<i64>,
    balance: Option<i64>,
    weight: Option<i32>,
    available_hours: Option<String>,
    created_by: Option<String>,
    group_id: Option<String>,
    disabled_until: Option<chrono::DateTime<chrono::Utc>>,
    created_at: chrono::DateTime<chrono::Utc>,
    updated_at: chrono::DateTime<chrono::Utc>,
}

impl From<PgChannelRow> for Channel {
    fn from(r: PgChannelRow) -> Self {
        Channel {
            id: r.id,
            provider_id: r.provider_id,
            name: r.name,
            api_key: r.api_key,
            priority: r.priority,
            pricing_policy_id: r.pricing_policy_id,
            markup_ratio: r.markup_ratio,
            enabled: r.enabled,
            rpm_limit: r.rpm_limit,
            tpm_limit: r.tpm_limit,
            balance: r.balance,
            weight: r.weight,
            available_hours: match r.available_hours {
                Some(s) if !s.is_empty() => serde_json::from_str(&s).ok(),
                _ => None,
            },
            created_by: r.created_by,
            group_id: r.group_id,
            disabled_until: r.disabled_until,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}

#[derive(FromRow)]
struct PgUserRow {
    id: String,
    username: String,
    password: String,
    role: String,
    enabled: bool,
    refresh_token: Option<String>,
    group_id: Option<String>,
    created_at: chrono::DateTime<chrono::Utc>,
    updated_at: chrono::DateTime<chrono::Utc>,
}

impl From<PgUserRow> for User {
    fn from(r: PgUserRow) -> Self {
        User {
            id: r.id,
            username: r.username,
            password: r.password,
            role: r.role,
            enabled: r.enabled,
            refresh_token: r.refresh_token,
            group_id: r.group_id,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}

#[derive(FromRow)]
struct PgUserWithBalanceRow {
    id: String,
    username: String,
    role: String,
    enabled: bool,
    group_id: Option<String>,
    group_name: Option<String>,
    balance: Option<i64>,
    threshold: Option<i64>,
    created_at: chrono::DateTime<chrono::Utc>,
    updated_at: chrono::DateTime<chrono::Utc>,
}

impl From<PgUserWithBalanceRow> for UserWithBalance {
    fn from(r: PgUserWithBalanceRow) -> Self {
        UserWithBalance {
            id: r.id,
            username: r.username,
            role: r.role,
            enabled: r.enabled,
            group_id: r.group_id,
            group_name: r.group_name,
            balance: r.balance.unwrap_or(0),
            threshold: r.threshold.unwrap_or(100_000_000),
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}

#[derive(FromRow)]
struct PgGroupRow {
    id: String,
    name: String,
    description: Option<String>,
    created_at: chrono::DateTime<chrono::Utc>,
    updated_at: chrono::DateTime<chrono::Utc>,
}

impl From<PgGroupRow> for Group {
    fn from(r: PgGroupRow) -> Self {
        Group {
            id: r.id,
            name: r.name,
            description: r.description,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}

#[derive(FromRow)]
struct PgChannelModelRow {
    id: String,
    channel_id: String,
    model_id: String,
    upstream_model_name: Option<String>,
    priority_override: Option<i32>,
    pricing_policy_id: Option<String>,
    markup_ratio: i64,
    enabled: bool,
    extra_params: Option<String>,
    created_at: chrono::DateTime<chrono::Utc>,
    updated_at: chrono::DateTime<chrono::Utc>,
}

impl From<PgChannelModelRow> for ChannelModel {
    fn from(r: PgChannelModelRow) -> Self {
        // A malformed value in the column must not fail the query: parse it
        // once here and fall back to None with a warning. A valid JSON value
        // that is not an object is treated the same way — the request merge
        // can only apply object members, so anything else is ignored (and
        // the request goes out unmodified).
        let extra_params =
            r.extra_params
                .and_then(|raw| match serde_json::from_str::<serde_json::Value>(&raw) {
                    Ok(v) if v.is_object() => Some(v),
                    Ok(v) => {
                        tracing::warn!(
                            "[STORAGE] channel_model {} has a non-object extra_params value ({}); ignoring it",
                            r.id, v
                        );
                        None
                    }
                    Err(e) => {
                        tracing::warn!("[STORAGE] channel_model {} has malformed extra_params: {}", r.id, e);
                        None
                    }
                });

        ChannelModel {
            id: r.id,
            channel_id: r.channel_id,
            model_id: r.model_id,
            upstream_model_name: r.upstream_model_name,
            priority_override: r.priority_override,
            pricing_policy_id: r.pricing_policy_id,
            markup_ratio: r.markup_ratio,
            enabled: r.enabled,
            extra_params,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}

#[derive(FromRow)]
struct PgPricingPolicyRow {
    id: String,
    name: String,
    billing_type: String,
    config: String,
    created_at: chrono::DateTime<chrono::Utc>,
    updated_at: chrono::DateTime<chrono::Utc>,
}

impl From<PgPricingPolicyRow> for PricingPolicy {
    fn from(r: PgPricingPolicyRow) -> Self {
        PricingPolicy {
            id: r.id,
            name: r.name,
            billing_type: r.billing_type,
            config: serde_json::from_str(&r.config).unwrap_or(serde_json::Value::Null),
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}

// ── Account rows ────────────────────────────────────────────────────────────────

#[derive(FromRow)]
struct PgAccountRow {
    id: String,
    user_id: String,
    balance: i64,
    threshold: i64,
    created_at: chrono::DateTime<chrono::Utc>,
    updated_at: chrono::DateTime<chrono::Utc>,
}

impl From<PgAccountRow> for Account {
    fn from(r: PgAccountRow) -> Self {
        Account {
            id: r.id,
            user_id: r.user_id,
            balance: r.balance,
            threshold: r.threshold,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}

// ── Transaction rows ───────────────────────────────────────────────────────────

#[derive(FromRow)]
struct PgTransactionRow {
    id: String,
    account_id: String,
    transaction_type: String,
    amount: i64,
    balance_after: i64,
    description: Option<String>,
    reference_id: Option<String>,
    request_id: Option<String>,
    created_at: chrono::DateTime<chrono::Utc>,
}

impl From<PgTransactionRow> for Transaction {
    fn from(r: PgTransactionRow) -> Self {
        let tt = match r.transaction_type.as_str() {
            "credit" => TransactionType::Credit,
            "debit" => TransactionType::Debit,
            "credit_adjustment" => TransactionType::CreditAdjustment,
            "debit_refund" => TransactionType::DebitRefund,
            _ => TransactionType::Debit,
        };
        Transaction {
            id: r.id,
            account_id: r.account_id,
            transaction_type: tt,
            amount: r.amount,
            balance_after: r.balance_after,
            description: r.description,
            reference_id: r.reference_id,
            request_id: r.request_id,
            created_at: r.created_at,
        }
    }
}

#[derive(FromRow)]
struct PgModelFallbackRow {
    id: String,
    name: String,
    config: String,
    created_by: Option<String>,
    created_at: chrono::DateTime<chrono::Utc>,
}

impl From<PgModelFallbackRow> for ModelFallbackConfig {
    fn from(r: PgModelFallbackRow) -> Self {
        ModelFallbackConfig {
            id: r.id,
            name: r.name,
            config: serde_json::from_str(&r.config).unwrap_or_default(),
            created_by: r.created_by,
            created_at: r.created_at,
        }
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn parse_protocol(s: &str) -> Protocol {
    match s {
        "openai" => Protocol::Openai,
        "anthropic" => Protocol::Anthropic,
        "openai_responses" => Protocol::OpenaiResponses,
        _ => Protocol::Openai,
    }
}

fn protocol_str(p: &Protocol) -> &'static str {
    p.as_str()
}

// ---------------------------------------------------------------------------
// Storage trait implementation
// ---------------------------------------------------------------------------

type DbErr = Box<dyn std::error::Error + Send + Sync>;

#[async_trait]
impl crate::Storage for PostgresStorage {
    // ---- Migrations ----

    async fn run_migrations(&self) -> Result<(), DbErr> {
        let migrator = sqlx::migrate!("./migrations/postgres");
        migrator.run(&self.pool).await.map_err(|e: sqlx::migrate::MigrateError| -> Box<dyn std::error::Error + Send + Sync> { Box::new(e) })?;
        Ok(())
    }

    // ---- API Keys ----

    async fn create_key(&self, key: &ApiKey) -> Result<ApiKey, DbErr> {
        sqlx::query(
            "INSERT INTO api_keys (id, name, key_hash, key_prefix, rate_limit, budget_monthly, enabled, created_by, model_fallback_id, created_at, updated_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
        )
        .bind(&key.id)
        .bind(&key.name)
        .bind(&key.key_hash)
        .bind(&key.key_prefix)
        .bind(key.rate_limit)
        .bind(key.budget_monthly)
        .bind(key.enabled)
        .bind(&key.created_by)
        .bind(&key.model_fallback_id)
        .bind(key.created_at)
        .bind(key.updated_at)
        .execute(&self.pool)
        .await?;

        Ok(key.clone())
    }

    async fn get_key(&self, id: &str) -> Result<Option<ApiKey>, DbErr> {
        let row: Option<PgKeyRow> = sqlx::query_as(
            "SELECT id, name, key_hash, key_prefix, rate_limit, budget_monthly, enabled, created_by, model_fallback_id, created_at, updated_at
             FROM api_keys WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;

        Ok(row.map(ApiKey::from))
    }

    async fn get_key_by_hash(&self, hash: &str) -> Result<Option<ApiKey>, DbErr> {
        let row: Option<PgKeyRow> = sqlx::query_as(
            "SELECT id, name, key_hash, key_prefix, rate_limit, budget_monthly, enabled, created_by, model_fallback_id, created_at, updated_at
             FROM api_keys WHERE key_hash = $1",
        )
        .bind(hash)
        .fetch_optional(&self.pool)
        .await?;

        Ok(row.map(ApiKey::from))
    }

    async fn list_keys(&self) -> Result<Vec<ApiKey>, DbErr> {
        let rows: Vec<PgKeyRow> = sqlx::query_as(
            "SELECT id, name, key_hash, key_prefix, rate_limit, budget_monthly, enabled, created_by, model_fallback_id, created_at, updated_at
             FROM api_keys",
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(rows.into_iter().map(ApiKey::from).collect())
    }

    async fn list_keys_paginated(&self, page: i64, page_size: i64) -> Result<PaginatedResponse<ApiKey>, Box<dyn std::error::Error + Send + Sync>> {
        let total: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM api_keys")
            .fetch_one(&self.pool)
            .await?;
        let offset = (page - 1) * page_size;
        let rows: Vec<PgKeyRow> = sqlx::query_as(
            "SELECT id, name, key_hash, key_prefix, rate_limit, budget_monthly, enabled, created_by, model_fallback_id, created_at, updated_at
             FROM api_keys ORDER BY created_at DESC LIMIT $1 OFFSET $2",
        )
        .bind(page_size)
        .bind(offset)
        .fetch_all(&self.pool)
        .await?;
        Ok(PaginatedResponse {
            items: rows.into_iter().map(ApiKey::from).collect(),
            total: total.0,
            page,
            page_size,
        })
    }

    async fn list_keys_paginated_for_user(&self, created_by: &str, page: i64, page_size: i64) -> Result<PaginatedResponse<ApiKey>, Box<dyn std::error::Error + Send + Sync>> {
        let total: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM api_keys WHERE created_by = $1")
            .bind(created_by)
            .fetch_one(&self.pool)
            .await?;
        let offset = (page - 1) * page_size;
        let rows: Vec<PgKeyRow> = sqlx::query_as(
            "SELECT id, name, key_hash, key_prefix, rate_limit, budget_monthly, enabled, created_by, model_fallback_id, created_at, updated_at
             FROM api_keys WHERE created_by = $1 ORDER BY created_at DESC LIMIT $2 OFFSET $3",
        )
        .bind(created_by)
        .bind(page_size)
        .bind(offset)
        .fetch_all(&self.pool)
        .await?;
        Ok(PaginatedResponse {
            items: rows.into_iter().map(ApiKey::from).collect(),
            total: total.0,
            page,
            page_size,
        })
    }

    async fn update_key(&self, key: &ApiKey) -> Result<ApiKey, DbErr> {
        sqlx::query(
            "UPDATE api_keys SET name = $1, key_hash = $2, rate_limit = $3, budget_monthly = $4,
             enabled = $5, created_by = $6, model_fallback_id = $7, updated_at = $8 WHERE id = $9",
        )
        .bind(&key.name)
        .bind(&key.key_hash)
        .bind(key.rate_limit)
        .bind(key.budget_monthly)
        .bind(key.enabled)
        .bind(&key.created_by)
        .bind(&key.model_fallback_id)
        .bind(key.updated_at)
        .bind(&key.id)
        .execute(&self.pool)
        .await?;

        Ok(key.clone())
    }

    async fn delete_key(&self, id: &str) -> Result<(), DbErr> {
        sqlx::query("DELETE FROM api_keys WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    // ---- Providers ----

    async fn create_provider(&self, provider: &Provider) -> Result<Provider, DbErr> {
        sqlx::query(
            "INSERT INTO providers (id, name, slug, base_url, endpoints, proxy_url, enabled, created_at, updated_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
        )
        .bind(&provider.id)
        .bind(&provider.name)
        .bind(&provider.slug)
        .bind(None::<String>)
        .bind(&provider.endpoints)
        .bind(&provider.proxy_url)
        .bind(provider.enabled)
        .bind(provider.created_at)
        .bind(provider.updated_at)
        .execute(&self.pool)
        .await?;

        Ok(provider.clone())
    }

    async fn get_provider(&self, id: &str) -> Result<Option<Provider>, DbErr> {
        let row: Option<PgProviderRow> = sqlx::query_as(
            "SELECT id, name, slug, base_url, endpoints, proxy_url, enabled, created_at, updated_at
             FROM providers WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;

        Ok(row.map(Provider::from))
    }

    async fn list_providers(&self) -> Result<Vec<Provider>, DbErr> {
        let rows: Vec<PgProviderRow> = sqlx::query_as(
            "SELECT id, name, slug, base_url, endpoints, proxy_url, enabled, created_at, updated_at
             FROM providers",
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(rows.into_iter().map(Provider::from).collect())
    }

    async fn update_provider(&self, provider: &Provider) -> Result<Provider, DbErr> {
        sqlx::query(
            "UPDATE providers SET name = $1, slug = $2, base_url = $3, endpoints = $4,
             proxy_url = $5, enabled = $6, updated_at = $7 WHERE id = $8",
        )
        .bind(&provider.name)
        .bind(&provider.slug)
        .bind(None::<String>)
        .bind(&provider.endpoints)
        .bind(&provider.proxy_url)
        .bind(provider.enabled)
        .bind(provider.updated_at)
        .bind(&provider.id)
        .execute(&self.pool)
        .await?;

        Ok(provider.clone())
    }

    async fn delete_provider(&self, id: &str) -> Result<(), DbErr> {
        sqlx::query("DELETE FROM providers WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    // ---- Channels ----

    async fn create_channel(&self, channel: &Channel) -> Result<Channel, DbErr> {
        sqlx::query(
            "INSERT INTO channels (id, provider_id, name, api_key, base_url, priority, pricing_policy_id, markup_ratio, enabled, rpm_limit, tpm_limit, balance, weight, available_hours, created_by, group_id, created_at, updated_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18)",
        )
        .bind(&channel.id)
        .bind(&channel.provider_id)
        .bind(&channel.name)
        .bind(&channel.api_key)
        .bind(None::<String>)
        .bind(channel.priority)
        .bind(&channel.pricing_policy_id)
        .bind(channel.markup_ratio)
        .bind(channel.enabled)
        .bind(channel.rpm_limit)
        .bind(channel.tpm_limit)
        .bind(channel.balance)
        .bind(channel.weight.unwrap_or(100))
        .bind(channel.available_hours.as_ref().map(|s| serde_json::to_string(s).unwrap()))
        .bind(&channel.created_by)
        .bind(&channel.group_id)
        .bind(channel.disabled_until)
        .bind(channel.created_at)
        .bind(channel.updated_at)
        .execute(&self.pool)
        .await?;

        Ok(channel.clone())
    }

    async fn create_channel_with_models(&self, channel: &Channel, models: Vec<ChannelModel>) -> Result<Channel, DbErr> {
        let mut tx = self.pool.begin().await?;
        let channel_id = channel.id.clone();

        sqlx::query(
            "INSERT INTO channels (id, provider_id, name, api_key, base_url, priority, pricing_policy_id, markup_ratio, enabled, rpm_limit, tpm_limit, balance, weight, available_hours, created_by, group_id, disabled_until, created_at, updated_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19)",
        )
        .bind(&channel.id)
        .bind(&channel.provider_id)
        .bind(&channel.name)
        .bind(&channel.api_key)
        .bind(None::<String>)
        .bind(channel.priority)
        .bind(&channel.pricing_policy_id)
        .bind(channel.markup_ratio)
        .bind(channel.enabled)
        .bind(channel.rpm_limit)
        .bind(channel.tpm_limit)
        .bind(channel.balance)
        .bind(channel.weight.unwrap_or(100))
        .bind(channel.available_hours.as_ref().map(|s| serde_json::to_string(s).unwrap()))
        .bind(&channel.created_by)
        .bind(&channel.group_id)
        .bind(channel.disabled_until)
        .bind(channel.created_at)
        .bind(channel.updated_at)
        .execute(&mut *tx)
        .await?;

        for cm in &models {
            sqlx::query(
                "INSERT INTO channel_models (id, channel_id, model_id, upstream_model_name, priority_override, pricing_policy_id, markup_ratio, enabled, extra_params, created_at, updated_at)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
            )
            .bind(&cm.id)
            .bind(&channel_id)
            .bind(&cm.model_id)
            .bind(&cm.upstream_model_name)
            .bind(cm.priority_override)
            .bind(&cm.pricing_policy_id)
            .bind(cm.markup_ratio)
            .bind(cm.enabled)
            .bind(cm.extra_params.as_ref().map(|v| serde_json::to_string(v).unwrap()))
            .bind(cm.created_at)
            .bind(cm.updated_at)
            .execute(&mut *tx)
            .await?;
        }

        tx.commit().await?;
        Ok(channel.clone())
    }

    async fn get_channel(&self, id: &str) -> Result<Option<Channel>, DbErr> {
        let row: Option<PgChannelRow> = sqlx::query_as(
            "SELECT id, provider_id, name, api_key, base_url, priority, pricing_policy_id, markup_ratio, enabled, rpm_limit, tpm_limit, balance, weight, created_by, group_id, disabled_until, created_at, updated_at, available_hours
             FROM channels WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;

        Ok(row.map(Channel::from))
    }

    async fn list_channels(&self) -> Result<Vec<Channel>, DbErr> {
        let rows: Vec<PgChannelRow> = sqlx::query_as(
            "SELECT id, provider_id, name, api_key, base_url, priority, pricing_policy_id, markup_ratio, enabled, rpm_limit, tpm_limit, balance, weight, created_by, group_id, disabled_until, created_at, updated_at, available_hours
             FROM channels ORDER BY priority ASC",
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(rows.into_iter().map(Channel::from).collect())
    }

    async fn list_channels_by_provider(&self, provider_id: &str) -> Result<Vec<Channel>, DbErr> {
        let rows: Vec<PgChannelRow> = sqlx::query_as(
            "SELECT id, provider_id, name, api_key, base_url, priority, pricing_policy_id, markup_ratio, enabled, rpm_limit, tpm_limit, balance, weight, created_by, group_id, disabled_until, created_at, updated_at, available_hours
             FROM channels WHERE provider_id = $1 ORDER BY priority ASC",
        )
        .bind(provider_id)
        .fetch_all(&self.pool)
        .await?;

        Ok(rows.into_iter().map(Channel::from).collect())
    }

    async fn list_enabled_channels_by_provider(&self, provider_id: &str) -> Result<Vec<Channel>, DbErr> {
        let rows: Vec<PgChannelRow> = sqlx::query_as(
            "SELECT id, provider_id, name, api_key, base_url, priority, pricing_policy_id, markup_ratio, enabled, rpm_limit, tpm_limit, balance, weight, created_by, group_id, disabled_until, created_at, updated_at, available_hours
             FROM channels WHERE provider_id = $1 AND enabled = true ORDER BY priority ASC",
        )
        .bind(provider_id)
        .fetch_all(&self.pool)
        .await?;

        Ok(rows.into_iter().map(Channel::from).collect())
    }

    async fn update_channel(&self, channel: &Channel) -> Result<Channel, DbErr> {
        sqlx::query(
            "UPDATE channels SET name = $1, api_key = $2, base_url = $3, priority = $4, pricing_policy_id = $5, markup_ratio = $6,
             enabled = $7, rpm_limit = $8, tpm_limit = $9, balance = $10, weight = $11, available_hours = $12, group_id = $13, disabled_until = $14, updated_at = $15 WHERE id = $16",
        )
        .bind(&channel.name)
        .bind(&channel.api_key)
        .bind(None::<String>)
        .bind(channel.priority)
        .bind(&channel.pricing_policy_id)
        .bind(channel.markup_ratio)
        .bind(channel.enabled)
        .bind(channel.rpm_limit)
        .bind(channel.tpm_limit)
        .bind(channel.balance)
        .bind(channel.weight)
        .bind(channel.available_hours.as_ref().map(|s| serde_json::to_string(s).unwrap()))
        .bind(&channel.group_id)
        .bind(channel.disabled_until)
        .bind(channel.updated_at)
        .bind(&channel.id)
        .execute(&self.pool)
        .await?;

        Ok(channel.clone())
    }

    async fn delete_channel(&self, id: &str) -> Result<(), DbErr> {
        sqlx::query("DELETE FROM channels WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    async fn disable_channel_until(&self, id: &str, until: chrono::DateTime<chrono::Utc>) -> Result<(), DbErr> {
        sqlx::query("UPDATE channels SET disabled_until = $1, updated_at = NOW() WHERE id = $2")
            .bind(until)
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    // ---- Models ----

    async fn create_model(&self, model: &Model) -> Result<Model, DbErr> {
        sqlx::query(
            "INSERT INTO models (id, name, model_type, pricing_policy_id, created_at)
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(&model.id)
        .bind(&model.name)
        .bind(&model.model_type)
        .bind(&model.pricing_policy_id)
        .bind(model.created_at)
        .execute(&self.pool)
        .await?;

        Ok(model.clone())
    }

    async fn get_model(&self, name: &str) -> Result<Option<Model>, DbErr> {
        let row: Option<PgModelRow> = sqlx::query_as(
            "SELECT id, name, model_type, pricing_policy_id, created_at
             FROM models WHERE name = $1",
        )
        .bind(name)
        .fetch_optional(&self.pool)
        .await?;

        Ok(row.map(Model::from))
    }

    async fn get_model_by_id(&self, id: &str) -> Result<Option<Model>, DbErr> {
        let row: Option<PgModelRow> = sqlx::query_as(
            "SELECT id, name, model_type, pricing_policy_id, created_at
             FROM models WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;

        Ok(row.map(Model::from))
    }

    async fn get_model_by_provider(&self, _provider_id: &str, _name: &str) -> Result<Option<Model>, DbErr> {
        // No longer supported - models are now N:N with providers
        Ok(None)
    }

    async fn list_models(&self) -> Result<Vec<ModelWithProvider>, DbErr> {
        let rows = sqlx::query_as::<_, PgModelEnrichedRow>(
            r#"
            SELECT
                m.id,
                m.name,
                m.model_type,
                m.pricing_policy_id AS pp_id,
                pp.name AS pp_name,
                m.created_at,
                STRING_AGG(DISTINCT cm.id, ',') AS channel_ids_csv,
                STRING_AGG(DISTINCT c.name, ',') AS channel_names_csv
            FROM models m
            LEFT JOIN pricing_policies pp ON m.pricing_policy_id = pp.id
            LEFT JOIN channel_models cm ON cm.model_id = m.id
            LEFT JOIN channels c ON c.id = cm.channel_id
            GROUP BY m.id, m.name, m.model_type, m.pricing_policy_id, m.created_at, pp.name
            ORDER BY m.name
            "#
        )
        .fetch_all(&self.pool)
        .await?;

        let result: Vec<ModelWithProvider> = rows.into_iter().map(|r| {
            let channel_ids: Vec<String> = r.channel_ids_csv
                .as_ref()
                .map(|s| s.split(',').filter(|x| !x.is_empty()).map(|x| x.to_string()).collect())
                .unwrap_or_default();
            let channel_names: Vec<String> = r.channel_names_csv
                .as_ref()
                .map(|s| s.split(',').filter(|x| !x.is_empty()).map(|x| x.to_string()).collect())
                .unwrap_or_default();

            ModelWithProvider {
                model: Model {
                    id: r.id,
                    name: r.name,
                    model_type: r.model_type,
                    pricing_policy_id: r.pp_id,
                    created_at: r.created_at,
                },
                pricing_policy_name: r.pp_name,
                channel_ids,
                channel_names,
            }
        }).collect();

        Ok(result)
    }

    async fn list_models_by_provider(&self, _provider_id: &str) -> Result<Vec<Model>, DbErr> {
        // No longer supported - models are now N:N with providers
        Ok(vec![])
    }

    async fn update_model(&self, model: &Model) -> Result<Model, DbErr> {
        sqlx::query(
            "UPDATE models SET name = $1, pricing_policy_id = $2 WHERE id = $3",
        )
        .bind(&model.name)
        .bind(&model.pricing_policy_id)
        .bind(&model.id)
        .execute(&self.pool)
        .await?;

        Ok(model.clone())
    }

    async fn delete_model(&self, name: &str) -> Result<(), DbErr> {
        sqlx::query("DELETE FROM models WHERE name = $1")
            .bind(name)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    // ---- Key-Model Rate Limits ----

    async fn set_key_model_rate_limit(&self, limit: &KeyModelRateLimit) -> Result<(), DbErr> {
        sqlx::query(
            "INSERT INTO key_model_rate_limits (key_id, model_id, rpm, tpm)
             VALUES ($1, $2, $3, $4)
             ON CONFLICT(key_id, model_id) DO UPDATE SET rpm = $5, tpm = $6",
        )
        .bind(&limit.key_id)
        .bind(&limit.model_id)
        .bind(limit.rpm)
        .bind(limit.tpm)
        .bind(limit.rpm)
        .bind(limit.tpm)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn get_key_model_rate_limit(
        &self,
        key_id: &str,
        model_id: &str,
    ) -> Result<Option<KeyModelRateLimit>, DbErr> {
        let row: Option<(String, String, i64, i64)> = sqlx::query_as(
            "SELECT key_id, model_id, rpm, tpm FROM key_model_rate_limits
             WHERE key_id = $1 AND model_id = $2",
        )
        .bind(key_id)
        .bind(model_id)
        .fetch_optional(&self.pool)
        .await?;

        Ok(row.map(|r| KeyModelRateLimit {
            key_id: r.0,
            model_id: r.1,
            rpm: r.2,
            tpm: r.3,
        }))
    }

    async fn list_key_model_rate_limits(&self, key_id: &str) -> Result<Vec<KeyModelRateLimit>, DbErr> {
        let rows: Vec<(String, String, i64, i64)> = sqlx::query_as(
            "SELECT key_id, model_id, rpm, tpm FROM key_model_rate_limits WHERE key_id = $1",
        )
        .bind(key_id)
        .fetch_all(&self.pool)
        .await?;

        Ok(rows
            .into_iter()
            .map(|r| KeyModelRateLimit {
                key_id: r.0,
                model_id: r.1,
                rpm: r.2,
                tpm: r.3,
            })
            .collect())
    }

    async fn delete_key_model_rate_limit(&self, key_id: &str, model_id: &str) -> Result<(), DbErr> {
        sqlx::query(
            "DELETE FROM key_model_rate_limits WHERE key_id = $1 AND model_id = $2",
        )
        .bind(key_id)
        .bind(model_id)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    // ---- Usage ----

    async fn record_usage(&self, usage: &UsageRecord) -> Result<(), DbErr> {
        sqlx::query(
            "INSERT INTO usage_records (id, request_id, key_id, model_name, provider_id, channel_id, protocol, input_tokens, output_tokens, cache_read_tokens, cache_creation_tokens, cost, pricing_policy, weighted_tokens, user_id, created_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16)",
        )
        .bind(&usage.id)
        .bind(&usage.request_id)
        .bind(&usage.key_id)
        .bind(&usage.model_name)
        .bind(&usage.provider_id)
        .bind(&usage.channel_id)
        .bind(protocol_str(&usage.protocol))
        .bind(usage.input_tokens)
        .bind(usage.output_tokens)
        .bind(usage.cache_read_tokens)
        .bind(usage.cache_creation_tokens)
        .bind(usage.cost)
        .bind(&usage.pricing_policy)
        .bind(usage.weighted_tokens)
        .bind(usage.user_id.clone())
        .bind(usage.created_at)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn query_usage(&self, filter: &UsageFilter) -> Result<Vec<UsageRecord>, DbErr> {
        // Build query dynamically based on filter - for now, just fetch all
        let rows: Vec<PgUsageRow> = sqlx::query_as(
            "SELECT id, request_id, key_id, (SELECT name FROM api_keys WHERE id = usage_records.key_id) AS key_name, model_name, provider_id, channel_id, protocol, input_tokens, output_tokens, cache_read_tokens, cache_creation_tokens, cost, pricing_policy, weighted_tokens, user_id, created_at
             FROM usage_records ORDER BY created_at DESC",
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.into_iter().map(UsageRecord::from).collect())
    }

    async fn query_usage_paginated(&self, filter: &UsageFilter, page: i64, page_size: i64) -> Result<PaginatedResponse<UsageRecord>, Box<dyn std::error::Error + Send + Sync>> {
        let mut conditions = Vec::new();
        let mut param_idx = 1;
        let mut bind_user: Option<String> = None;
        let mut bind_key: Option<String> = None;
        let mut bind_model: Option<String> = None;
        let mut bind_channel: Option<String> = None;
        let mut bind_since: Option<chrono::DateTime<chrono::Utc>> = None;
        let mut bind_until: Option<chrono::DateTime<chrono::Utc>> = None;

        if let Some(ref user_id) = filter.user_id {
            conditions.push(format!("user_id = ${}", param_idx));
            bind_user = Some(user_id.clone());
            param_idx += 1;
        }
        if let Some(ref key_id) = filter.key_id {
            conditions.push(format!("key_id = ${}", param_idx));
            bind_key = Some(key_id.clone());
            param_idx += 1;
        }
        if let Some(ref model_name) = filter.model_name {
            conditions.push(format!("model_name = ${}", param_idx));
            bind_model = Some(model_name.clone());
            param_idx += 1;
        }
        if let Some(ref channel_id) = filter.channel_id {
            conditions.push(format!("channel_id = ${}", param_idx));
            bind_channel = Some(channel_id.clone());
            param_idx += 1;
        }
        if let Some(since) = filter.since {
            conditions.push(format!("created_at >= ${}", param_idx));
            bind_since = Some(since);
            param_idx += 1;
        }
        if let Some(until) = filter.until {
            conditions.push(format!("created_at <= ${}", param_idx));
            bind_until = Some(until);
            param_idx += 1;
        }

        let where_clause = if conditions.is_empty() {
            String::new()
        } else {
            format!(" WHERE {}", conditions.join(" AND "))
        };

        let count_sql = format!("SELECT COUNT(*) FROM usage_records{}", where_clause);
        let mut count_query = sqlx::query_as::<_, (i64,)>(&count_sql);
        if let Some(ref v) = bind_user { count_query = count_query.bind(v); }
        if let Some(ref v) = bind_key { count_query = count_query.bind(v); }
        if let Some(ref v) = bind_model { count_query = count_query.bind(v); }
        if let Some(ref v) = bind_channel { count_query = count_query.bind(v); }
        if let Some(ref v) = bind_since { count_query = count_query.bind(*v); }
        if let Some(ref v) = bind_until { count_query = count_query.bind(*v); }
        let total = count_query.fetch_one(&self.pool).await?.0;

        let offset = (page - 1) * page_size;
        let data_sql = format!(
            "SELECT id, request_id, key_id, (SELECT name FROM api_keys WHERE id = usage_records.key_id) AS key_name, model_name, provider_id, channel_id, protocol, input_tokens, output_tokens, cache_read_tokens, cache_creation_tokens, cost, pricing_policy, weighted_tokens, user_id, created_at \
             FROM usage_records{} ORDER BY created_at DESC LIMIT ${} OFFSET ${}",
            where_clause,
            param_idx,
            param_idx + 1
        );
        let mut data_query = sqlx::query_as::<_, PgUsageRow>(&data_sql);
        if let Some(v) = bind_user { data_query = data_query.bind(v); }
        if let Some(v) = bind_key { data_query = data_query.bind(v); }
        if let Some(v) = bind_model { data_query = data_query.bind(v); }
        if let Some(v) = bind_channel { data_query = data_query.bind(v); }
        if let Some(v) = bind_since { data_query = data_query.bind(v); }
        if let Some(v) = bind_until { data_query = data_query.bind(v); }
        data_query = data_query.bind(page_size).bind(offset);
        let rows = data_query.fetch_all(&self.pool).await?;

        Ok(PaginatedResponse {
            items: rows.into_iter().map(UsageRecord::from).collect(),
            total,
            page,
            page_size,
        })
    }

    async fn query_usage_summary(&self, filter: &UsageFilter) -> Result<Vec<UsageSummaryRecord>, Box<dyn std::error::Error + Send + Sync>> {
        let mut conditions = Vec::new();
        let mut param_idx = 1;
        let mut bind_user: Option<String> = None;
        let mut bind_key: Option<String> = None;
        let mut bind_model: Option<String> = None;
        let mut bind_channel: Option<String> = None;
        let mut bind_since: Option<chrono::DateTime<chrono::Utc>> = None;
        let mut bind_until: Option<chrono::DateTime<chrono::Utc>> = None;

        if let Some(ref user_id) = filter.user_id {
            conditions.push(format!("user_id = ${}", param_idx));
            bind_user = Some(user_id.clone());
            param_idx += 1;
        }
        if let Some(ref key_id) = filter.key_id {
            conditions.push(format!("key_id = ${}", param_idx));
            bind_key = Some(key_id.clone());
            param_idx += 1;
        }
        if let Some(ref model_name) = filter.model_name {
            conditions.push(format!("model_name = ${}", param_idx));
            bind_model = Some(model_name.clone());
            param_idx += 1;
        }
        if let Some(ref channel_id) = filter.channel_id {
            conditions.push(format!("channel_id = ${}", param_idx));
            bind_channel = Some(channel_id.clone());
            param_idx += 1;
        }
        if let Some(since) = filter.since {
            conditions.push(format!("created_at >= ${}", param_idx));
            bind_since = Some(since);
            param_idx += 1;
        }
        if let Some(until) = filter.until {
            conditions.push(format!("created_at <= ${}", param_idx));
            bind_until = Some(until);
            param_idx += 1;
        }

        let where_clause = if conditions.is_empty() {
            String::new()
        } else {
            format!(" WHERE {}", conditions.join(" AND "))
        };

        let sql = format!(
            "SELECT \
               model_name, \
               COALESCE(SUM(input_tokens), 0)::BIGINT AS total_input_tokens, \
               COALESCE(SUM(cache_read_tokens), 0)::BIGINT AS total_cache_read_tokens, \
               COALESCE(SUM(cache_creation_tokens), 0)::BIGINT AS total_cache_creation_tokens, \
               COALESCE(SUM(output_tokens), 0)::BIGINT AS total_output_tokens, \
               COALESCE(SUM(cost), 0)::BIGINT AS total_cost, \
               COUNT(*) AS request_count \
             FROM usage_records{} \
             GROUP BY model_name \
             ORDER BY total_cost DESC",
            where_clause
        );

        let mut query = sqlx::query_as::<_, PgUsageSummaryRow>(&sql);
        if let Some(v) = bind_user { query = query.bind(v); }
        if let Some(v) = bind_key { query = query.bind(v); }
        if let Some(v) = bind_model { query = query.bind(v); }
        if let Some(v) = bind_channel { query = query.bind(v); }
        if let Some(v) = bind_since { query = query.bind(v); }
        if let Some(v) = bind_until { query = query.bind(v); }

        let rows: Vec<PgUsageSummaryRow> = query.fetch_all(&self.pool).await?;
        Ok(rows.into_iter().map(UsageSummaryRecord::from).collect())
    }

    async fn query_channel_usage_summary(&self, filter: &UsageFilter) -> Result<Vec<ChannelUsageSummaryRecord>, Box<dyn std::error::Error + Send + Sync>> {
        let mut conditions = Vec::new();
        let mut param_idx = 1;
        let mut bind_vals: Vec<String> = Vec::new();
        let mut bind_since: Option<chrono::DateTime<chrono::Utc>> = None;
        let mut bind_until: Option<chrono::DateTime<chrono::Utc>> = None;

        if let Some(ref user_id) = filter.user_id {
            conditions.push(format!("u.user_id = ${}", param_idx));
            bind_vals.push(user_id.clone());
            param_idx += 1;
        }
        if let Some(ref key_id) = filter.key_id {
            conditions.push(format!("u.key_id = ${}", param_idx));
            bind_vals.push(key_id.clone());
            param_idx += 1;
        }
        if let Some(ref model_name) = filter.model_name {
            conditions.push(format!("u.model_name = ${}", param_idx));
            bind_vals.push(model_name.clone());
            param_idx += 1;
        }
        if let Some(ref channel_id) = filter.channel_id {
            conditions.push(format!("u.channel_id = ${}", param_idx));
            bind_vals.push(channel_id.clone());
            param_idx += 1;
        }
        if let Some(since) = filter.since {
            conditions.push(format!("u.created_at >= ${}", param_idx));
            bind_since = Some(since);
            param_idx += 1;
        }
        if let Some(until) = filter.until {
            conditions.push(format!("u.created_at <= ${}", param_idx));
            bind_until = Some(until);
            param_idx += 1;
        }

        let where_clause = if conditions.is_empty() {
            String::new()
        } else {
            format!(" WHERE {}", conditions.join(" AND "))
        };

        let sql = format!(
            "SELECT \
               u.channel_id, \
               c.name AS channel_name, \
               COUNT(*) AS total_requests, \
               COALESCE(SUM(u.cost), 0)::BIGINT AS total_cost, \
               COALESCE(SUM(u.input_tokens), 0)::BIGINT AS total_input_tokens, \
               COALESCE(SUM(u.output_tokens), 0)::BIGINT AS total_output_tokens \
             FROM usage_records u \
             LEFT JOIN channels c ON u.channel_id = c.id \
             {} \
             GROUP BY u.channel_id, c.name \
             ORDER BY total_requests DESC",
            where_clause
        );

        let mut query = sqlx::query_as::<_, PgChannelUsageSummaryRow>(&sql);
        for v in bind_vals {
            query = query.bind(v);
        }
        if let Some(v) = bind_since { query = query.bind(v); }
        if let Some(v) = bind_until { query = query.bind(v); }

        let rows: Vec<PgChannelUsageSummaryRow> = query.fetch_all(&self.pool).await?;
        Ok(rows.into_iter().map(ChannelUsageSummaryRecord::from).collect())
    }

    async fn get_usage_by_request_id(&self, request_id: &str) -> Result<Option<UsageRecord>, Box<dyn std::error::Error + Send + Sync>> {
        let row: Option<PgUsageRow> = sqlx::query_as(
            "SELECT id, request_id, key_id, (SELECT name FROM api_keys WHERE id = usage_records.key_id) AS key_name, model_name, provider_id, channel_id, protocol, input_tokens, output_tokens, cache_read_tokens, cache_creation_tokens, cost, pricing_policy, weighted_tokens, user_id, created_at
             FROM usage_records WHERE request_id = $1",
        )
        .bind(request_id)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.map(UsageRecord::from))
    }

    async fn query_daily_usage(&self, filter: &UsageFilter) -> Result<Vec<crate::types::DailyUsageRecord>, Box<dyn std::error::Error + Send + Sync>> {
        let mut where_clauses = Vec::new();
        let mut param_idx = 1u32;

        if filter.user_id.is_some() { where_clauses.push(format!("user_id = ${}", param_idx)); param_idx += 1; }
        if filter.key_id.is_some() { where_clauses.push(format!("key_id = ${}", param_idx)); param_idx += 1; }
        if filter.model_name.is_some() { where_clauses.push(format!("model_name = ${}", param_idx)); param_idx += 1; }
        if filter.channel_id.is_some() { where_clauses.push(format!("channel_id = ${}", param_idx)); param_idx += 1; }
        if filter.since.is_some() { where_clauses.push(format!("created_at >= ${}", param_idx)); param_idx += 1; }
        if filter.until.is_some() { where_clauses.push(format!("created_at < ${}", param_idx)); param_idx += 1; }

        let where_sql = if where_clauses.is_empty() { String::new() } else { format!("WHERE {}", where_clauses.join(" AND ")) };

        let tz = filter.tz.as_deref().unwrap_or("Etc/UTC");
        let sql = format!(
            "SELECT TO_CHAR((created_at AT TIME ZONE '{}')::date, 'YYYY-MM-DD') as date, \
             COALESCE(SUM(input_tokens), 0)::bigint as total_input_tokens, \
             COALESCE(SUM(output_tokens), 0)::bigint as total_output_tokens, \
             COALESCE(SUM(cache_read_tokens), 0)::bigint as total_cache_read_tokens, \
             COALESCE(SUM(cache_creation_tokens), 0)::bigint as total_cache_creation_tokens, \
             COALESCE(SUM(weighted_tokens), 0)::bigint as total_weighted_tokens, \
             COALESCE(SUM(cost), 0)::bigint as total_cost, \
             COUNT(*)::bigint as request_count \
             FROM usage_records {} \
             GROUP BY (created_at AT TIME ZONE '{}')::date \
             ORDER BY date",
            tz, where_sql, tz
        );

        let mut query = sqlx::query_as::<_, (String, i64, i64, i64, i64, i64, i64, i64)>(&sql);

        if let Some(ref v) = filter.user_id { query = query.bind(v); }
        if let Some(ref v) = filter.key_id { query = query.bind(v); }
        if let Some(ref v) = filter.model_name { query = query.bind(v); }
        if let Some(ref v) = filter.channel_id { query = query.bind(v); }
        if let Some(v) = filter.since { query = query.bind(v); }
        if let Some(v) = filter.until { query = query.bind(v); }

        let rows = query.fetch_all(&self.pool).await?;
        Ok(rows.into_iter().map(|(date, inp, out, cr, cc, wt, cost, cnt)| {
            crate::types::DailyUsageRecord {
                date, total_input_tokens: inp, total_output_tokens: out,
                total_cache_read_tokens: cr, total_cache_creation_tokens: cc,
                total_weighted_tokens: wt, total_cost: cost, request_count: cnt,
            }
        }).collect())
    }

    // ---- Audit ----

    async fn insert_log(&self, log: &AuditLog) -> Result<(), DbErr> {
        let routes_json = match log.routes.as_ref() {
            Some(r) => serde_json::to_value(r).unwrap_or(serde_json::Value::Null),
            None => serde_json::Value::Null,
        };
        sqlx::query(
            "INSERT INTO audit_logs (id, request_id, key_id, model_name, provider_id, channel_id, protocol, stream, request_body, response_body,
             status_code, latency_ms, input_tokens, output_tokens, created_at, original_model, upstream_model, model_override_reason,
             request_path, upstream_url, request_headers, response_headers, user_id, routes)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19, $20, $21, $22, $23, $24)",
        )
        .bind(&log.id)
        .bind(&log.request_id)
        .bind(&log.key_id)
        .bind(&log.model_name)
        .bind(&log.provider_id)
        .bind(&log.channel_id)
        .bind(protocol_str(&log.protocol))
        .bind(log.stream)
        .bind(&log.request_body)
        .bind(&log.response_body)
        .bind(log.status_code)
        .bind(log.latency_ms)
        .bind(log.input_tokens)
        .bind(log.output_tokens)
        .bind(log.created_at)
        .bind(&log.original_model)
        .bind(&log.upstream_model)
        .bind(&log.model_override_reason)
        .bind(&log.request_path)
        .bind(&log.upstream_url)
        .bind(&log.request_headers)
        .bind(&log.response_headers)
        .bind(log.user_id.clone())
        .bind(routes_json)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn query_logs(&self, filter: &LogFilter) -> Result<Vec<AuditLog>, DbErr> {
        let mut sql = String::from(
            "SELECT id, request_id, key_id, model_name, provider_id, channel_id, protocol, stream, request_body, response_body,
             status_code, latency_ms, input_tokens, output_tokens, created_at, original_model, upstream_model, model_override_reason,
             request_path, upstream_url, request_headers, response_headers, routes
             FROM audit_logs WHERE 1=1",
        );

        if filter.key_id.is_some() {
            sql.push_str(" AND key_id = $1");
        }
        if filter.model_name.is_some() {
            sql.push_str(" AND model_name = $2");
        }
        if filter.since.is_some() {
            sql.push_str(" AND created_at >= $3");
        }
        if filter.until.is_some() {
            sql.push_str(" AND created_at <= $4");
        }

        sql.push_str(" ORDER BY created_at DESC");

        if let Some(limit) = filter.limit {
            sql.push_str(&format!(" LIMIT {}", limit));
        }
        if let Some(offset) = filter.offset {
            sql.push_str(&format!(" OFFSET {}", offset));
        }

        let rows: Vec<PgAuditRow> = sqlx::query_as::<_, PgAuditRow>(&sql).fetch_all(&self.pool).await?;
        Ok(rows.into_iter().map(AuditLog::from).collect())
    }

    async fn query_logs_paginated(&self, filter: &LogFilter, page: i64, page_size: i64) -> Result<PaginatedResponse<AuditLogSummary>, Box<dyn std::error::Error + Send + Sync>> {
        // Bind since/until as typed DateTime<Utc> (not to_rfc3339() strings) so
        // postgres sees timestamptz, not text — otherwise `created_at >= $N`
        // fails with "operator does not exist: timestamp with time zone >= text".
        let mut conditions = Vec::new();
        let mut param_idx = 1;
        let mut bind_request_id: Option<String> = None;
        let mut bind_user_id: Option<String> = None;
        let mut bind_key_id: Option<String> = None;
        let mut bind_channel_id: Option<String> = None;
        let mut bind_model_name: Option<String> = None;
        let mut bind_since: Option<chrono::DateTime<chrono::Utc>> = None;
        let mut bind_until: Option<chrono::DateTime<chrono::Utc>> = None;

        if let Some(ref request_id) = filter.request_id {
            conditions.push(format!("a.request_id = ${}", param_idx));
            bind_request_id = Some(request_id.clone());
            param_idx += 1;
        }
        if let Some(ref user_id) = filter.user_id {
            conditions.push(format!("a.user_id = ${}", param_idx));
            bind_user_id = Some(user_id.clone());
            param_idx += 1;
        }
        if let Some(ref key_id) = filter.key_id {
            conditions.push(format!("a.key_id = ${}", param_idx));
            bind_key_id = Some(key_id.clone());
            param_idx += 1;
        }
        if let Some(ref channel_id) = filter.channel_id {
            conditions.push(format!("a.channel_id = ${}", param_idx));
            bind_channel_id = Some(channel_id.clone());
            param_idx += 1;
        }
        if let Some(ref model_name) = filter.model_name {
            conditions.push(format!("a.model_name = ${}", param_idx));
            bind_model_name = Some(model_name.clone());
            param_idx += 1;
        }
        if let Some(since) = filter.since {
            conditions.push(format!("a.created_at >= ${}", param_idx));
            bind_since = Some(since);
            param_idx += 1;
        }
        if let Some(until) = filter.until {
            conditions.push(format!("a.created_at <= ${}", param_idx));
            bind_until = Some(until);
            param_idx += 1;
        }

        let where_clause = if conditions.is_empty() {
            String::new()
        } else {
            format!(" WHERE {}", conditions.join(" AND "))
        };

        let count_sql = format!("SELECT COUNT(*) FROM audit_logs a{}", where_clause);
        let mut count_query = sqlx::query_as::<_, (i64,)>(&count_sql);
        if let Some(ref v) = bind_request_id { count_query = count_query.bind(v); }
        if let Some(ref v) = bind_user_id { count_query = count_query.bind(v); }
        if let Some(ref v) = bind_key_id { count_query = count_query.bind(v); }
        if let Some(ref v) = bind_channel_id { count_query = count_query.bind(v); }
        if let Some(ref v) = bind_model_name { count_query = count_query.bind(v); }
        if let Some(ref v) = bind_since { count_query = count_query.bind(*v); }
        if let Some(ref v) = bind_until { count_query = count_query.bind(*v); }
        let total = count_query.fetch_one(&self.pool).await?.0;

        let offset = (page - 1) * page_size;
        let data_sql = format!(
            "SELECT a.id, a.request_id, a.key_id, k.name AS key_name, a.model_name, a.provider_id, a.channel_id, c.name AS channel_name, a.protocol, a.stream,
             a.status_code, a.latency_ms, a.input_tokens, a.output_tokens, a.created_at, a.original_model, a.upstream_model, a.model_override_reason,
             a.request_path, a.upstream_url, a.request_headers, a.response_headers, a.user_id, a.routes
             FROM audit_logs a LEFT JOIN channels c ON a.channel_id = c.id LEFT JOIN api_keys k ON a.key_id = k.id{} ORDER BY a.created_at DESC LIMIT ${} OFFSET ${}",
            where_clause,
            param_idx,
            param_idx + 1
        );
        let mut data_query = sqlx::query_as::<_, PgAuditSummaryRow>(&data_sql);
        if let Some(v) = bind_request_id { data_query = data_query.bind(v); }
        if let Some(v) = bind_user_id { data_query = data_query.bind(v); }
        if let Some(v) = bind_key_id { data_query = data_query.bind(v); }
        if let Some(v) = bind_channel_id { data_query = data_query.bind(v); }
        if let Some(v) = bind_model_name { data_query = data_query.bind(v); }
        if let Some(v) = bind_since { data_query = data_query.bind(v); }
        if let Some(v) = bind_until { data_query = data_query.bind(v); }
        data_query = data_query.bind(page_size).bind(offset);
        let rows = data_query.fetch_all(&self.pool).await?;

        Ok(PaginatedResponse {
            items: rows.into_iter().map(AuditLogSummary::from).collect(),
            total,
            page,
            page_size,
        })
    }

    async fn get_log(&self, id: &str) -> Result<Option<AuditLog>, Box<dyn std::error::Error + Send + Sync>> {
        let row: Option<PgAuditRow> = sqlx::query_as(
            "SELECT a.id, a.request_id, a.key_id, k.name AS key_name, a.model_name, a.provider_id, a.channel_id, c.name AS channel_name, a.protocol, a.stream, a.request_body, a.response_body,
             a.status_code, a.latency_ms, a.input_tokens, a.output_tokens, a.created_at, a.original_model, a.upstream_model, a.model_override_reason,
             a.request_path, a.upstream_url, a.request_headers, a.response_headers, a.user_id, a.routes
             FROM audit_logs a LEFT JOIN channels c ON a.channel_id = c.id LEFT JOIN api_keys k ON a.key_id = k.id WHERE a.id = $1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.map(AuditLog::from))
    }

    async fn get_audit_by_request_id(&self, request_id: &str) -> Result<Option<AuditLog>, Box<dyn std::error::Error + Send + Sync>> {
        let row: Option<PgAuditRow> = sqlx::query_as(
            "SELECT a.id, a.request_id, a.key_id, k.name AS key_name, a.model_name, a.provider_id, a.channel_id, c.name AS channel_name, a.protocol, a.stream, a.request_body, a.response_body,
             a.status_code, a.latency_ms, a.input_tokens, a.output_tokens, a.created_at, a.original_model, a.upstream_model, a.model_override_reason,
             a.request_path, a.upstream_url, a.request_headers, a.response_headers, a.user_id, a.routes
             FROM audit_logs a LEFT JOIN channels c ON a.channel_id = c.id LEFT JOIN api_keys k ON a.key_id = k.id WHERE a.request_id = $1",
        )
        .bind(request_id)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.map(AuditLog::from))
    }

    async fn increment_rate_limit_counter(
        &self,
        key_id: &str,
        model_name: &str,
        window: &str,
    ) -> Result<i64, DbErr> {
        sqlx::query(
            "INSERT INTO rate_limit_counters (key_id, model_name, \"window\", count) VALUES ($1, $2, $3, 1)
             ON CONFLICT(key_id, model_name, \"window\") DO UPDATE SET count = count + 1",
        )
        .bind(key_id)
        .bind(model_name)
        .bind(window)
        .execute(&self.pool)
        .await?;

        let count: (i64,) = sqlx::query_as(
            "SELECT count FROM rate_limit_counters WHERE key_id = $1 AND model_name = $2 AND \"window\" = $3",
        )
        .bind(key_id)
        .bind(model_name)
        .bind(window)
        .fetch_one(&self.pool)
        .await?;

        Ok(count.0)
    }

    async fn get_rate_limit_counter(
        &self,
        key_id: &str,
        model_name: &str,
        window: &str,
    ) -> Result<i64, DbErr> {
        let row: Option<(i64,)> = sqlx::query_as(
            "SELECT count FROM rate_limit_counters WHERE key_id = $1 AND model_name = $2 AND \"window\" = $3",
        )
        .bind(key_id)
        .bind(model_name)
        .bind(window)
        .fetch_optional(&self.pool)
        .await?;

        Ok(row.map(|r| r.0).unwrap_or(0))
    }

    // ---- Users ----

    async fn create_user(&self, user: &User) -> Result<User, DbErr> {
        sqlx::query(
            "INSERT INTO users (id, username, password, role, enabled, refresh_token, group_id, created_at, updated_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
        )
        .bind(&user.id)
        .bind(&user.username)
        .bind(&user.password)
        .bind(&user.role)
        .bind(user.enabled)
        .bind(&user.refresh_token)
        .bind(&user.group_id)
        .bind(user.created_at)
        .bind(user.updated_at)
        .execute(&self.pool)
        .await?;
        Ok(user.clone())
    }

    async fn get_user(&self, id: &str) -> Result<Option<User>, DbErr> {
        let row: Option<PgUserRow> = sqlx::query_as(
            "SELECT id, username, password, role, enabled, refresh_token, group_id, created_at, updated_at FROM users WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.map(User::from))
    }

    async fn get_user_by_username(&self, username: &str) -> Result<Option<User>, DbErr> {
        let row: Option<PgUserRow> = sqlx::query_as(
            "SELECT id, username, password, role, enabled, refresh_token, group_id, created_at, updated_at FROM users WHERE username = $1",
        )
        .bind(username)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.map(User::from))
    }

    async fn list_users(&self) -> Result<Vec<User>, DbErr> {
        let rows: Vec<PgUserRow> = sqlx::query_as(
            "SELECT id, username, password, role, enabled, refresh_token, group_id, created_at, updated_at FROM users",
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.into_iter().map(User::from).collect())
    }

    async fn list_users_paginated(&self, page: i64, page_size: i64) -> Result<PaginatedResponse<UserWithBalance>, Box<dyn std::error::Error + Send + Sync>> {
        let total: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM users")
            .fetch_one(&self.pool)
            .await?;
        let offset = (page - 1) * page_size;
        let rows: Vec<PgUserWithBalanceRow> = sqlx::query_as(
            "SELECT u.id, u.username, u.role, u.enabled, u.group_id, g.name AS group_name, \
                    COALESCE(a.balance, 0) AS balance, COALESCE(a.threshold, 0) AS threshold, u.created_at, u.updated_at \
             FROM users u \
             LEFT JOIN accounts a ON a.user_id = u.id \
             LEFT JOIN groups g ON g.id = u.group_id \
             ORDER BY u.created_at DESC LIMIT $1 OFFSET $2",
        )
        .bind(page_size)
        .bind(offset)
        .fetch_all(&self.pool)
        .await?;
        Ok(PaginatedResponse {
            items: rows.into_iter().map(UserWithBalance::from).collect(),
            total: total.0,
            page,
            page_size,
        })
    }

    async fn update_user(&self, user: &User) -> Result<User, DbErr> {
        sqlx::query(
            "UPDATE users SET username = $1, password = $2, role = $3, enabled = $4, refresh_token = $5, group_id = $6, updated_at = $7 WHERE id = $8",
        )
        .bind(&user.username)
        .bind(&user.password)
        .bind(&user.role)
        .bind(user.enabled)
        .bind(&user.refresh_token)
        .bind(&user.group_id)
        .bind(user.updated_at)
        .bind(&user.id)
        .execute(&self.pool)
        .await?;
        Ok(user.clone())
    }

    async fn delete_user(&self, id: &str) -> Result<(), DbErr> {
        sqlx::query("DELETE FROM users WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    // ---- Channel Models ----

    async fn create_channel_model(&self, cm: &ChannelModel) -> Result<ChannelModel, DbErr> {
        sqlx::query(
            "INSERT INTO channel_models (id, channel_id, model_id, upstream_model_name, priority_override, pricing_policy_id, markup_ratio, enabled, extra_params, created_at, updated_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
        )
        .bind(&cm.id)
        .bind(&cm.channel_id)
        .bind(&cm.model_id)
        .bind(&cm.upstream_model_name)
        .bind(cm.priority_override)
        .bind(&cm.pricing_policy_id)
        .bind(cm.markup_ratio)
        .bind(cm.enabled)
        .bind(cm.extra_params.as_ref().map(|v| serde_json::to_string(v).unwrap()))
        .bind(cm.created_at)
        .bind(cm.updated_at)
        .execute(&self.pool)
        .await?;

        Ok(cm.clone())
    }

    async fn get_channel_model(&self, id: &str) -> Result<Option<ChannelModel>, DbErr> {
        let row: Option<PgChannelModelRow> = sqlx::query_as(
            "SELECT id, channel_id, model_id, upstream_model_name, priority_override, pricing_policy_id, markup_ratio, enabled, extra_params, created_at, updated_at
             FROM channel_models WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;

        Ok(row.map(ChannelModel::from))
    }

    async fn list_channel_models(&self) -> Result<Vec<ChannelModel>, DbErr> {
        let rows: Vec<PgChannelModelRow> = sqlx::query_as(
            "SELECT id, channel_id, model_id, upstream_model_name, priority_override, pricing_policy_id, markup_ratio, enabled, extra_params, created_at, updated_at
             FROM channel_models",
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(rows.into_iter().map(ChannelModel::from).collect())
    }

    async fn list_channel_models_by_channel(&self, channel_id: &str) -> Result<Vec<ChannelModel>, DbErr> {
        let rows: Vec<PgChannelModelRow> = sqlx::query_as(
            "SELECT id, channel_id, model_id, upstream_model_name, priority_override, pricing_policy_id, markup_ratio, enabled, extra_params, created_at, updated_at
             FROM channel_models WHERE channel_id = $1",
        )
        .bind(channel_id)
        .fetch_all(&self.pool)
        .await?;

        Ok(rows.into_iter().map(ChannelModel::from).collect())
    }

    async fn get_channel_models_for_model(&self, model_id: &str) -> Result<Vec<ChannelModel>, DbErr> {
        let rows: Vec<PgChannelModelRow> = sqlx::query_as(
            "SELECT id, channel_id, model_id, upstream_model_name, priority_override, pricing_policy_id, markup_ratio, enabled, extra_params, created_at, updated_at
             FROM channel_models WHERE model_id = $1",
        )
        .bind(model_id)
        .fetch_all(&self.pool)
        .await?;

        Ok(rows.into_iter().map(ChannelModel::from).collect())
    }

    async fn get_channels_for_model(&self, model_id: &str) -> Result<Vec<Channel>, DbErr> {
        let rows: Vec<PgChannelRow> = sqlx::query_as(
            "SELECT c.id, c.provider_id, c.name, c.api_key, c.base_url, c.priority, c.pricing_policy_id, c.markup_ratio, c.enabled, c.rpm_limit, c.tpm_limit, c.balance, c.weight, c.created_by, c.\"group\", c.disabled_until, c.created_at, c.updated_at, c.available_hours
             FROM channels c
             JOIN channel_models cm ON c.id = cm.channel_id
             WHERE cm.model_id = $1 AND c.enabled = true",
        )
        .bind(model_id)
        .fetch_all(&self.pool)
        .await?;

        Ok(rows.into_iter().map(Channel::from).collect())
    }

    async fn update_channel_model(&self, cm: &ChannelModel) -> Result<ChannelModel, DbErr> {
        sqlx::query(
            "UPDATE channel_models SET channel_id = $1, model_id = $2, upstream_model_name = $3,
             priority_override = $4, pricing_policy_id = $5, markup_ratio = $6, enabled = $7, extra_params = $8, updated_at = $9 WHERE id = $10",
        )
        .bind(&cm.channel_id)
        .bind(&cm.model_id)
        .bind(&cm.upstream_model_name)
        .bind(cm.priority_override)
        .bind(&cm.pricing_policy_id)
        .bind(cm.markup_ratio)
        .bind(cm.enabled)
        .bind(cm.extra_params.as_ref().map(|v| serde_json::to_string(v).unwrap()))
        .bind(cm.updated_at)
        .bind(&cm.id)
        .execute(&self.pool)
        .await?;

        Ok(cm.clone())
    }

    async fn delete_channel_model(&self, id: &str) -> Result<(), DbErr> {
        sqlx::query("DELETE FROM channel_models WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    async fn upsert_provider_models(&self, provider_id: &str, models: Vec<ProviderModel>) -> Result<(), DbErr> {
        for pm in models {
            sqlx::query(
                "INSERT INTO provider_models (provider_id, model_id, upstream_name, pricing_policy_id, created_at)
                 VALUES ($1, $2, $3, $4, NOW())
                 ON CONFLICT (provider_id, model_id) DO UPDATE SET upstream_name = EXCLUDED.upstream_name, pricing_policy_id = EXCLUDED.pricing_policy_id",
            )
            .bind(provider_id)
            .bind(&pm.model_id)
            .bind(&pm.upstream_name)
            .bind(&pm.pricing_policy_id)
            .execute(&self.pool)
            .await?;
        }
        Ok(())
    }

    async fn list_provider_models(&self, provider_id: &str) -> Result<Vec<ProviderModelInfo>, DbErr> {
        let rows = sqlx::query_as::<_, (String, String, Option<String>, Option<String>)>(
            "SELECT pm.model_id, m.name, pm.upstream_name, pm.pricing_policy_id
             FROM provider_models pm
             JOIN models m ON m.id = pm.model_id
             WHERE pm.provider_id = $1
             ORDER BY m.name",
        )
        .bind(provider_id)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.into_iter().map(|(model_id, model_name, upstream_name, pricing_policy_id)| ProviderModelInfo {
            model_id,
            model_name,
            upstream_name,
            pricing_policy_id,
        }).collect())
    }

    async fn set_provider_models(&self, provider_id: &str, models: Vec<ProviderModel>) -> Result<(), DbErr> {
        sqlx::query("DELETE FROM provider_models WHERE provider_id = $1")
            .bind(provider_id)
            .execute(&self.pool)
            .await?;
        for pm in models {
            sqlx::query(
                "INSERT INTO provider_models (provider_id, model_id, upstream_name, pricing_policy_id, created_at)
                 VALUES ($1, $2, $3, $4, now())",
            )
            .bind(provider_id)
            .bind(&pm.model_id)
            .bind(&pm.upstream_name)
            .bind(&pm.pricing_policy_id)
            .execute(&self.pool)
            .await?;
        }
        Ok(())
    }

    async fn count_admin_users(&self) -> Result<i64, DbErr> {
        let row: (i64,) = sqlx::query_as(
            "SELECT COUNT(*) FROM users WHERE role = 'admin' AND enabled = true",
        )
        .fetch_one(&self.pool)
        .await?;
        Ok(row.0)
    }

    async fn user_count(&self) -> Result<i64, DbErr> {
        let row: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM users")
            .fetch_one(&self.pool)
            .await?;
        Ok(row.0)
    }

    async fn rotate_refresh_token(&self, user_id: &str, old_token: &str, new_token: &str) -> Result<bool, Box<dyn std::error::Error + Send + Sync>> {
        let now = chrono::Utc::now();
        let result = sqlx::query(
            "UPDATE users SET refresh_token = $1, updated_at = $2 WHERE id = $3 AND refresh_token = $4",
        )
        .bind(new_token)
        .bind(now)
        .bind(user_id)
        .bind(old_token)
        .execute(&self.pool)
        .await?;
        Ok(result.rows_affected() > 0)
    }

    // ---- Settings ----

    async fn get_setting(&self, key: &str) -> Result<Option<String>, DbErr> {
        let row: Option<(String,)> = sqlx::query_as(
            "SELECT value FROM settings WHERE key = $1",
        )
        .bind(key)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.map(|r| r.0))
    }

    async fn set_setting(&self, key: &str, value: &str) -> Result<(), DbErr> {
        sqlx::query(
            "INSERT INTO settings (key, value) VALUES ($1, $2) ON CONFLICT(key) DO UPDATE SET value = $3",
        )
        .bind(key)
        .bind(value)
        .bind(value)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    // ─── Atomic Balance Operations ───────────────────────────────────────────────

    async fn deduct_balance(&self, req: &DeductBalance) -> Result<DeductBalanceResult, Box<dyn std::error::Error + Send + Sync>> {
        let mut conn = self.pool.acquire().await?;
        let mut tx = conn.begin().await?;

        // Lock the account row and get current balance
        let row: Option<(i64,)> = sqlx::query_as("SELECT balance FROM accounts WHERE id = $1 FOR UPDATE")
            .bind(&req.account_id)
            .fetch_optional(&mut *tx)
            .await?;

        let current_balance = match row {
            Some((b,)) => b,
            None => return Ok(DeductBalanceResult::AccountNotFound),
        };

        if current_balance < req.amount {
            return Ok(DeductBalanceResult::InsufficientBalance {
                current_balance,
                requested: req.amount,
            });
        }

        let new_balance = current_balance - req.amount;
        let now = chrono::Utc::now();

        // Update account balance
        sqlx::query("UPDATE accounts SET balance = $1, updated_at = $2 WHERE id = $3")
            .bind(new_balance)
            .bind(now)
            .bind(&req.account_id)
            .execute(&mut *tx)
            .await?;

        // Create transaction record
        let tx_id = uuid::Uuid::new_v4().to_string();
        sqlx::query(
            "INSERT INTO transactions (id, account_id, type, amount, balance_after, description, reference_id, request_id, created_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)"
        )
        .bind(&tx_id)
        .bind(&req.account_id)
        .bind(req.transaction_type.as_str())
        .bind(req.amount)
        .bind(new_balance)
        .bind(&req.description)
        .bind(&req.reference_id)
        .bind(&req.request_id)
        .bind(now)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;

        Ok(DeductBalanceResult::Success(Transaction {
            id: tx_id,
            account_id: req.account_id.clone(),
            transaction_type: req.transaction_type,
            amount: req.amount,
            balance_after: new_balance,
            description: req.description.clone(),
            reference_id: req.reference_id.clone(),
            request_id: req.request_id.clone(),
            created_at: now,
        }))
    }

    async fn add_balance(&self, req: &AddBalance) -> Result<AddBalanceResult, Box<dyn std::error::Error + Send + Sync>> {
        let mut conn = self.pool.acquire().await?;
        let mut tx = conn.begin().await?;

        // Lock the account row and get current balance
        let row: Option<(i64,)> = sqlx::query_as("SELECT balance FROM accounts WHERE id = $1 FOR UPDATE")
            .bind(&req.account_id)
            .fetch_optional(&mut *tx)
            .await?;

        let current_balance = match row {
            Some((b,)) => b,
            None => return Ok(AddBalanceResult::AccountNotFound),
        };

        let new_balance = current_balance + req.amount;
        let now = chrono::Utc::now();

        // Update account balance
        sqlx::query("UPDATE accounts SET balance = $1, updated_at = $2 WHERE id = $3")
            .bind(new_balance)
            .bind(now)
            .bind(&req.account_id)
            .execute(&mut *tx)
            .await?;

        // Create transaction record
        let tx_id = uuid::Uuid::new_v4().to_string();
        sqlx::query(
            "INSERT INTO transactions (id, account_id, type, amount, balance_after, description, reference_id, created_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)"
        )
        .bind(&tx_id)
        .bind(&req.account_id)
        .bind(req.transaction_type.as_str())
        .bind(req.amount)
        .bind(new_balance)
        .bind(&req.description)
        .bind(&req.reference_id)
        .bind(now)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;

        Ok(AddBalanceResult::Success(Transaction {
            id: tx_id,
            account_id: req.account_id.clone(),
            transaction_type: req.transaction_type,
            amount: req.amount,
            balance_after: new_balance,
            description: req.description.clone(),
            reference_id: req.reference_id.clone(),
            request_id: None,
            created_at: now,
        }))
    }

    // ---- Model Fallbacks ----

    async fn create_model_fallback(&self, config: &ModelFallbackConfig) -> Result<ModelFallbackConfig, DbErr> {
        let config_json = serde_json::to_string(&config.config).unwrap_or_default();
        sqlx::query(
            "INSERT INTO model_fallbacks (id, name, config, created_by, created_at)
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(&config.id)
        .bind(&config.name)
        .bind(&config_json)
        .bind(&config.created_by)
        .bind(config.created_at)
        .execute(&self.pool)
        .await?;

        Ok(config.clone())
    }

    async fn get_model_fallback(&self, id: &str) -> Result<Option<ModelFallbackConfig>, DbErr> {
        let row: Option<PgModelFallbackRow> = sqlx::query_as(
            "SELECT id, name, config, created_by, created_at FROM model_fallbacks WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;

        Ok(row.map(ModelFallbackConfig::from))
    }

    async fn list_model_fallbacks(&self) -> Result<Vec<ModelFallbackConfig>, DbErr> {
        let rows: Vec<PgModelFallbackRow> = sqlx::query_as(
            "SELECT id, name, config, created_by, created_at FROM model_fallbacks",
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(rows.into_iter().map(ModelFallbackConfig::from).collect())
    }

    async fn update_model_fallback(&self, config: &ModelFallbackConfig) -> Result<ModelFallbackConfig, DbErr> {
        let config_json = serde_json::to_string(&config.config).unwrap_or_default();
        sqlx::query(
            "UPDATE model_fallbacks SET name = $1, config = $2 WHERE id = $3",
        )
        .bind(&config.name)
        .bind(&config_json)
        .bind(&config.id)
        .execute(&self.pool)
        .await?;

        Ok(config.clone())
    }

    async fn delete_model_fallback(&self, id: &str) -> Result<(), DbErr> {
        sqlx::query("DELETE FROM model_fallbacks WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    // ---- Response Mappings ----

    async fn insert_response_mapping(&self, mapping: &ResponseMapping) -> Result<(), DbErr> {
        sqlx::query(
            "INSERT INTO response_mappings (response_id, channel_id, model_name, key_id)
             VALUES ($1, $2, $3, $4)
             ON CONFLICT (response_id) DO UPDATE SET
                channel_id = EXCLUDED.channel_id,
                model_name = EXCLUDED.model_name,
                key_id = EXCLUDED.key_id",
        )
        .bind(&mapping.response_id)
        .bind(&mapping.channel_id)
        .bind(&mapping.model_name)
        .bind(&mapping.key_id)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn get_response_mapping(&self, response_id: &str) -> Result<Option<ResponseMapping>, DbErr> {
        let row: Option<(String, String, Option<String>, Option<String>, chrono::DateTime<chrono::Utc>)> = sqlx::query_as(
            "SELECT response_id, channel_id, model_name, key_id, created_at
             FROM response_mappings WHERE response_id = $1",
        )
        .bind(response_id)
        .fetch_optional(&self.pool)
        .await?;

        Ok(row.map(|(response_id, channel_id, model_name, key_id, created_at)| ResponseMapping {
            response_id,
            channel_id,
            model_name,
            key_id,
            created_at: Some(created_at),
        }))
    }

    async fn delete_response_mapping(&self, response_id: &str) -> Result<(), DbErr> {
        sqlx::query("DELETE FROM response_mappings WHERE response_id = $1")
            .bind(response_id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    async fn delete_expired_response_mappings(&self, retention_days: i32) -> Result<u64, DbErr> {
        let result = sqlx::query(
            "DELETE FROM response_mappings WHERE created_at < now() - make_interval(days => $1)",
        )
        .bind(retention_days)
        .execute(&self.pool)
        .await?;
        Ok(result.rows_affected())
    }

    // ---- Groups ----

    async fn list_groups(&self) -> Result<Vec<Group>, DbErr> {
        let rows: Vec<PgGroupRow> = sqlx::query_as(
            "SELECT id, name, description, created_at, updated_at FROM groups ORDER BY name",
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.into_iter().map(Group::from).collect())
    }

    async fn list_groups_paginated(&self, page: i64, page_size: i64) -> Result<PaginatedResponse<Group>, Box<dyn std::error::Error + Send + Sync>> {
        let total: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM groups")
            .fetch_one(&self.pool)
            .await?;
        let offset = (page - 1) * page_size;
        let rows: Vec<PgGroupRow> = sqlx::query_as(
            "SELECT id, name, description, created_at, updated_at FROM groups ORDER BY name LIMIT $1 OFFSET $2",
        )
        .bind(page_size)
        .bind(offset)
        .fetch_all(&self.pool)
        .await?;
        Ok(PaginatedResponse {
            items: rows.into_iter().map(Group::from).collect(),
            total: total.0,
            page,
            page_size,
        })
    }

    async fn get_group(&self, id: &str) -> Result<Option<Group>, DbErr> {
        let row: Option<PgGroupRow> = sqlx::query_as(
            "SELECT id, name, description, created_at, updated_at FROM groups WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.map(Group::from))
    }

    async fn create_group(&self, input: &CreateGroup) -> Result<Group, DbErr> {
        let id = uuid::Uuid::new_v4().to_string();
        let row: PgGroupRow = sqlx::query_as(
            "INSERT INTO groups (id, name, description)
             VALUES ($1, $2, $3)
             RETURNING id, name, description, created_at, updated_at",
        )
        .bind(&id)
        .bind(&input.name)
        .bind(&input.description)
        .fetch_one(&self.pool)
        .await?;
        Ok(Group::from(row))
    }

    // Tri-state description: None=keep, Some(None)=clear, Some(Some(v))=set
    // Uses a flag param to distinguish "don't touch" vs "set to NULL" (cleared).
    async fn update_group(&self, id: &str, input: &UpdateGroup) -> Result<Group, DbErr> {
        let should_update_description = input.description.is_some();
        let new_description: Option<String> = match &input.description {
            Some(Some(v)) => Some(v.clone()),
            _ => None,
        };
        let row: Option<PgGroupRow> = sqlx::query_as(
            "UPDATE groups
             SET name = COALESCE($2, name),
                 description = CASE WHEN $3::boolean THEN $4 ELSE description END,
                 updated_at = NOW()
             WHERE id = $1
             RETURNING id, name, description, created_at, updated_at",
        )
        .bind(id)
        .bind(&input.name)
        .bind(should_update_description)
        .bind(&new_description)
        .fetch_optional(&self.pool)
        .await?;
        row.map(Group::from).ok_or_else(|| -> DbErr {
            Box::new(sqlx::Error::RowNotFound)
        })
    }

    async fn delete_group(&self, id: &str) -> Result<DeleteGroupResult, DbErr> {
        let cleared_users = sqlx::query("UPDATE users SET group_id = NULL WHERE group_id = $1")
            .bind(id)
            .execute(&self.pool)
            .await?
            .rows_affected() as i64;

        let cleared_channels = sqlx::query("UPDATE channels SET group_id = NULL WHERE group_id = $1")
            .bind(id)
            .execute(&self.pool)
            .await?
            .rows_affected() as i64;

        sqlx::query("DELETE FROM groups WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await?;

        Ok(DeleteGroupResult { cleared_users, cleared_channels })
    }

    async fn get_user_group_id(&self, user_id: &str) -> Result<Option<String>, DbErr> {
        let row: Option<(Option<String>,)> = sqlx::query_as(
            "SELECT group_id FROM users WHERE id = $1",
        )
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.and_then(|(g,)| g))
    }

    // ---- Seed Data ----

    async fn seed_data(&self) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        use crate::seed;

        // Seed providers if none exist (idempotent)
        let existing_providers = self.list_providers().await?;
        if existing_providers.is_empty() {
            let seed_providers = seed::get_seed_providers();
            for provider in seed_providers {
                self.create_provider(&provider).await?;
            }
        }

        // Seed pricing policies independently — check pricing_policies table
        let existing_policies = self.list_pricing_policies().await?;
        if existing_policies.is_empty() {
            let seed_policies = seed::get_seed_pricing_policies();
            let mut policy_map: std::collections::HashMap<String, String> = std::collections::HashMap::new();
            for (policy, model_name) in &seed_policies {
                let policy_id = policy.id.clone();
                self.create_pricing_policy(policy).await?;
                policy_map.insert(model_name.to_lowercase(), policy_id);
            }

            // Seed models — check models table independently
            let existing_models = self.list_models().await?;
            if existing_models.is_empty() {
                let seed_models = seed::get_seed_models(&[]);
                for mut model in seed_models {
                    if let Some(policy_id) = policy_map.get(&model.name.to_lowercase()) {
                        model.pricing_policy_id = Some(policy_id.clone());
                    }
                    self.create_model(&model).await?;
                }
            }
        }

        // Seed default settings for audit logs (idempotent - uses ON CONFLICT)
        self.set_setting("audit_log_request", "true").await?;
        self.set_setting("audit_log_response", "true").await?;

        // Seed provider_models if empty
        let providers = self.list_providers().await?;
        let models = self.list_models().await?;
        let provider_id_map = seed::build_provider_id_map(&providers);
        let model_id_map: Vec<(String, String)> = models.iter().map(|m| (m.model.name.clone(), m.model.id.clone())).collect();
        let seed_pm = seed::get_seed_provider_models(&provider_id_map, &model_id_map);
        if !seed_pm.is_empty() {
            for (provider_id, group) in &seed_pm.iter().fold(std::collections::HashMap::<String, Vec<_>>::new(), |mut acc, pm| {
                acc.entry(pm.provider_id.clone()).or_default().push(pm.clone());
                acc
            }) {
                let _ = self.upsert_provider_models(provider_id, group.clone()).await;
            }
        }

        Ok(())
    }

    // ---- Pricing Policies ----

    async fn create_pricing_policy(&self, policy: &PricingPolicy) -> Result<PricingPolicy, DbErr> {
        sqlx::query(
            "INSERT INTO pricing_policies (id, name, billing_type, config, created_at, updated_at)
             VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(&policy.id)
        .bind(&policy.name)
        .bind(&policy.billing_type)
        .bind(policy.config.to_string())
        .bind(policy.created_at)
        .bind(policy.updated_at)
        .execute(&self.pool)
        .await?;

        Ok(policy.clone())
    }

    async fn get_pricing_policy(&self, id: &str) -> Result<Option<PricingPolicy>, DbErr> {
        let row: Option<PgPricingPolicyRow> = sqlx::query_as(
            "SELECT id, name, billing_type, config, created_at, updated_at FROM pricing_policies WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;

        Ok(row.map(PricingPolicy::from))
    }

    async fn list_pricing_policies(&self) -> Result<Vec<PricingPolicy>, DbErr> {
        let rows: Vec<PgPricingPolicyRow> = sqlx::query_as(
            "SELECT id, name, billing_type, config, created_at, updated_at FROM pricing_policies",
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(rows.into_iter().map(PricingPolicy::from).collect())
    }

    async fn list_pricing_policies_with_counts(&self) -> Result<Vec<PricingPolicyWithCounts>, DbErr> {
        let rows: Vec<PgPricingPolicyRow> = sqlx::query_as(
            "SELECT id, name, billing_type, config, created_at, updated_at FROM pricing_policies",
        )
        .fetch_all(&self.pool)
        .await?;

        let mut results = Vec::new();
        for row in rows {
            let policy = PricingPolicy::from(row);
            let model_count: (i64,) = sqlx::query_as(
                "SELECT COUNT(*) FROM models WHERE pricing_policy_id = $1",
            )
            .bind(&policy.id)
            .fetch_one(&self.pool)
            .await?;
            let channel_model_count: (i64,) = sqlx::query_as(
                "SELECT COUNT(*) FROM channel_models WHERE pricing_policy_id = $1",
            )
            .bind(&policy.id)
            .fetch_one(&self.pool)
            .await?;
            results.push(PricingPolicyWithCounts {
                policy,
                model_count: model_count.0,
                channel_model_count: channel_model_count.0,
            });
        }
        Ok(results)
    }

    async fn update_pricing_policy(&self, policy: &PricingPolicy) -> Result<PricingPolicy, DbErr> {
        sqlx::query(
            "UPDATE pricing_policies SET name = $1, billing_type = $2, config = $3, updated_at = $4 WHERE id = $5",
        )
        .bind(&policy.name)
        .bind(&policy.billing_type)
        .bind(policy.config.to_string())
        .bind(policy.updated_at)
        .bind(&policy.id)
        .execute(&self.pool)
        .await?;

        Ok(policy.clone())
    }

    async fn delete_pricing_policy(&self, id: &str) -> Result<(), DbErr> {
        sqlx::query("DELETE FROM pricing_policies WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    // ─── Accounts ────────────────────────────────────────────────────────────────

    async fn create_account(&self, account: &Account) -> Result<Account, Box<dyn std::error::Error + Send + Sync>> {
        sqlx::query(
            "INSERT INTO accounts (id, user_id, balance, threshold, created_at, updated_at) VALUES ($1, $2, $3, $4, $5, $6)"
        )
        .bind(&account.id)
        .bind(&account.user_id)
        .bind(account.balance)
        .bind(account.threshold)
        .bind(account.created_at)
        .bind(account.updated_at)
        .execute(self.pool())
        .await?;
        Ok(account.clone())
    }

    async fn get_account(&self, id: &str) -> Result<Option<Account>, Box<dyn std::error::Error + Send + Sync>> {
        let row: Option<PgAccountRow> = sqlx::query_as(
            "SELECT id, user_id, balance, threshold, created_at, updated_at FROM accounts WHERE id = $1"
        )
        .bind(id)
        .fetch_optional(self.pool())
        .await?;
        Ok(row.map(Account::from))
    }

    async fn get_account_by_user_id(&self, user_id: &str) -> Result<Option<Account>, Box<dyn std::error::Error + Send + Sync>> {
        let row: Option<PgAccountRow> = sqlx::query_as(
            "SELECT id, user_id, balance, threshold, created_at, updated_at FROM accounts WHERE user_id = $1"
        )
        .bind(user_id)
        .fetch_optional(self.pool())
        .await?;
        Ok(row.map(Account::from))
    }

    async fn update_account(&self, account: &Account) -> Result<Account, Box<dyn std::error::Error + Send + Sync>> {
        sqlx::query(
            "UPDATE accounts SET balance = $1, threshold = $2, updated_at = $3 WHERE id = $4"
        )
        .bind(account.balance)
        .bind(account.threshold)
        .bind(account.updated_at)
        .bind(&account.id)
        .execute(self.pool())
        .await?;
        Ok(account.clone())
    }

    // ─── Transactions ───────────────────────────────────────────────────────────

    async fn create_transaction(&self, transaction: &Transaction) -> Result<Transaction, Box<dyn std::error::Error + Send + Sync>> {
        sqlx::query(
            "INSERT INTO transactions (id, account_id, type, amount, balance_after, description, reference_id, request_id, created_at) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)"
        )
        .bind(&transaction.id)
        .bind(&transaction.account_id)
        .bind(transaction.transaction_type.as_str())
        .bind(transaction.amount)
        .bind(transaction.balance_after)
        .bind(&transaction.description)
        .bind(&transaction.reference_id)
        .bind(&transaction.request_id)
        .bind(transaction.created_at)
        .execute(self.pool())
        .await?;
        Ok(transaction.clone())
    }

    async fn get_transaction(&self, id: &str) -> Result<Option<Transaction>, Box<dyn std::error::Error + Send + Sync>> {
        let row: Option<PgTransactionRow> = sqlx::query_as(
            "SELECT id, account_id, type AS transaction_type, amount, balance_after, description, reference_id, request_id, created_at FROM transactions WHERE id = $1"
        )
        .bind(id)
        .fetch_optional(self.pool())
        .await?;
        Ok(row.map(Transaction::from))
    }

    async fn get_transaction_by_reference(&self, account_id: &str, reference_id: &str) -> Result<Option<Transaction>, Box<dyn std::error::Error + Send + Sync>> {
        let row: Option<PgTransactionRow> = sqlx::query_as(
            "SELECT id, account_id, type AS transaction_type, amount, balance_after, description, reference_id, request_id, created_at FROM transactions WHERE account_id = $1 AND reference_id = $2"
        )
        .bind(account_id)
        .bind(reference_id)
        .fetch_optional(self.pool())
        .await?;
        Ok(row.map(Transaction::from))
    }

    async fn get_transaction_by_request_id(&self, request_id: &str) -> Result<Option<Transaction>, Box<dyn std::error::Error + Send + Sync>> {
        let row: Option<PgTransactionRow> = sqlx::query_as(
            "SELECT id, account_id, type AS transaction_type, amount, balance_after, description, reference_id, request_id, created_at FROM transactions WHERE request_id = $1"
        )
        .bind(request_id)
        .fetch_optional(self.pool())
        .await?;
        Ok(row.map(Transaction::from))
    }

    async fn list_transactions(&self, account_id: &str, page: i64, page_size: i64) -> Result<PaginatedResponse<Transaction>, Box<dyn std::error::Error + Send + Sync>> {
        let offset = (page - 1) * page_size;

        let rows: Vec<PgTransactionRow> = sqlx::query_as(
            "SELECT id, account_id, type AS transaction_type, amount, balance_after, description, reference_id, request_id, created_at FROM transactions WHERE account_id = $1 ORDER BY created_at DESC LIMIT $2 OFFSET $3"
        )
        .bind(account_id)
        .bind(page_size)
        .bind(offset)
        .fetch_all(self.pool())
        .await?;

        let count_row: (i64,) = sqlx::query_as(
            "SELECT COUNT(*) FROM transactions WHERE account_id = $1"
        )
        .bind(account_id)
        .fetch_one(self.pool())
        .await?;

        let transactions: Vec<Transaction> = rows.into_iter().map(Transaction::from).collect();
        Ok(PaginatedResponse {
            items: transactions,
            total: count_row.0,
            page,
            page_size,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Storage;

    #[test]
    fn a_malformed_extra_params_row_yields_none_instead_of_failing() {
        let row = PgChannelModelRow {
            id: "cm-1".into(),
            channel_id: "c-1".into(),
            model_id: "m-1".into(),
            upstream_model_name: None,
            priority_override: None,
            pricing_policy_id: None,
            markup_ratio: 10_000,
            enabled: true,
            extra_params: Some("{not json".into()),
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
        };
        assert!(ChannelModel::from(row).extra_params.is_none());
    }

    #[test]
    fn a_non_object_extra_params_row_yields_none_instead_of_failing() {
        // Valid JSON that is not an object carries no overrides: the merge
        // can only apply object members. It is ignored like malformed JSON,
        // so the request goes out unmodified.
        for raw in ["[1, 2]", "\"thinking\"", "42", "null"] {
            let row = PgChannelModelRow {
                id: "cm-1".into(),
                channel_id: "c-1".into(),
                model_id: "m-1".into(),
                upstream_model_name: None,
                priority_override: None,
                pricing_policy_id: None,
                markup_ratio: 10_000,
                enabled: true,
                extra_params: Some(raw.into()),
                created_at: chrono::Utc::now(),
                updated_at: chrono::Utc::now(),
            };
            assert!(
                ChannelModel::from(row).extra_params.is_none(),
                "'{}' is not an object and must be ignored",
                raw
            );
        }
    }

    #[test]
    fn a_well_formed_extra_params_row_is_parsed() {
        let row = PgChannelModelRow {
            id: "cm-1".into(),
            channel_id: "c-1".into(),
            model_id: "m-1".into(),
            upstream_model_name: None,
            priority_override: None,
            pricing_policy_id: None,
            markup_ratio: 10_000,
            enabled: true,
            extra_params: Some("{\"thinking\":{\"type\":\"adaptive\"}}".into()),
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
        };
        let cm = ChannelModel::from(row);
        assert_eq!(cm.extra_params.as_ref().unwrap()["thinking"]["type"], serde_json::json!("adaptive"));
    }

    #[tokio::test]
    async fn test_insert_log_round_trip_with_routes() {
        use crate::types::{AuditLog, Protocol, RouteAttempt};
        let url = match std::env::var("DATABASE_URL") {
            Ok(u) => u,
            Err(_) => {
                eprintln!("DATABASE_URL not set; skipping test");
                return;
            }
        };
        let storage = PostgresStorage::new(&url).await.expect("connect");
        storage.run_migrations().await.expect("migrate");

        let now = chrono::Utc::now();

        // Use a synthetic API key. Insert it if missing.
        let key_id = "test-routes-key";
        let _ = sqlx::query("INSERT INTO api_keys (id, name, key_hash, enabled, created_at, updated_at) VALUES ($1, $2, $3, true, $4, $5) ON CONFLICT (id) DO NOTHING")
            .bind(key_id)
            .bind("test-routes")
            .bind("0000000000000000000000000000000000000000000000000000000000000000")
            .bind(now)
            .bind(now)
            .execute(&storage.pool)
            .await
            .expect("seed key");

        let routes = vec![
            RouteAttempt {
                model: "glm-5.2".to_string(),
                channel_id: "ch-a".to_string(),
                channel_name: Some("Channel A".to_string()),
                provider_id: "p-a".to_string(),
                status_code: 0,
                error_message: Some("Connection refused".to_string()),
                latency_ms: 5,
                started_at: now,
            },
            RouteAttempt {
                model: "glm-5.2".to_string(),
                channel_id: "ch-b".to_string(),
                channel_name: Some("Channel B".to_string()),
                provider_id: "p-b".to_string(),
                status_code: 500,
                error_message: Some("Internal Server Error".to_string()),
                latency_ms: 150,
                started_at: now,
            },
            RouteAttempt {
                model: "minimax-3".to_string(),
                channel_id: "ch-c".to_string(),
                channel_name: Some("Channel C".to_string()),
                provider_id: "p-c".to_string(),
                status_code: 200,
                error_message: None,
                latency_ms: 320,
                started_at: now,
            },
        ];

        let log = AuditLog {
            id: format!("test-routes-{}", uuid::Uuid::new_v4()),
            request_id: Some(format!("test-req-{}", uuid::Uuid::new_v4())),
            key_id: key_id.to_string(),
            key_name: None,
            user_id: None,
            model_name: "minimax-3".to_string(),
            provider_id: "test-prov".to_string(),
            channel_id: Some("ch-c".to_string()),
            channel_name: Some("Channel C".to_string()),
            protocol: Protocol::Openai,
            stream: false,
            request_body: r#"{"model":"glm-5.2"}"#.to_string(),
            response_body: r#"{"ok":true}"#.to_string(),
            status_code: 200,
            latency_ms: 500,
            input_tokens: Some(10),
            output_tokens: Some(20),
            created_at: now,
            original_model: Some("glm-5.2".to_string()),
            upstream_model: Some("minimax-3".to_string()),
            model_override_reason: Some("channel_mapping".to_string()),
            request_path: Some("/v1/chat/completions".to_string()),
            upstream_url: Some("https://example.com/v1/chat/completions".to_string()),
            request_headers: None,
            response_headers: None,
            routes: Some(routes.clone()),
        };

        storage.insert_log(&log).await.expect("insert");

        let fetched = storage
            .get_audit_by_request_id(log.request_id.as_deref().unwrap())
            .await
            .expect("fetch")
            .expect("found");

        let fetched_routes = fetched.routes.expect("routes present");
        assert_eq!(fetched_routes.len(), 3);
        assert_eq!(fetched_routes[0].channel_id, "ch-a");
        assert_eq!(fetched_routes[0].status_code, 0);
        assert_eq!(fetched_routes[0].error_message.as_deref(), Some("Connection refused"));
        assert_eq!(fetched_routes[1].channel_id, "ch-b");
        assert_eq!(fetched_routes[1].status_code, 500);
        assert_eq!(fetched_routes[2].channel_id, "ch-c");
        assert_eq!(fetched_routes[2].status_code, 200);
        assert!(fetched_routes[2].error_message.is_none());

        // Regression: get_log (by id) must also round-trip routes.
        // Previously its SELECT missed the routes column, producing
        // sqlx ColumnNotFound("routes") at this call site.
        let by_id = storage
            .get_log(&log.id)
            .await
            .expect("get_log fetch")
            .expect("get_log found");
        let by_id_routes = by_id.routes.expect("routes present via get_log");
        assert_eq!(by_id_routes.len(), 3);
        assert_eq!(by_id_routes[0].channel_id, "ch-a");

        // Cleanup: remove the rows we inserted so the test is idempotent
        // and doesn't leave garbage in the shared test DB.
        sqlx::query("DELETE FROM audit_logs WHERE id = $1")
            .bind(&log.id)
            .execute(&storage.pool)
            .await
            .expect("cleanup audit_logs");
        sqlx::query("DELETE FROM api_keys WHERE id = $1")
            .bind(key_id)
            .execute(&storage.pool)
            .await
            .expect("cleanup api_keys");
    }
}