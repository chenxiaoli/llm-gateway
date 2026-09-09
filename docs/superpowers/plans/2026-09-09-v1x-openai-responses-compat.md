# v1.x OpenAI /v1/responses Compat Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Make `POST /v1/responses` fully functional on `release-1.x` (streaming, usage/billing, audit labeling) and add DB-routed auxiliary endpoints (`GET /v1/responses/:id`, cancel, DELETE).

**Architecture:** A new protocol variant (`OpenaiResponses`) is added to both the api-internal `ProxyProtocol` and the storage `Protocol` enums so every match site discriminates Responses traffic explicitly. Usage parsing gets a new arm for the Responses wire format. A new `response_mappings` table (response_id → channel_id, 30-day TTL) lets body-less auxiliary requests route back to the upstream that created the response.

**Tech Stack:** Rust workspace (axum 0.8, reqwest, sqlx 0.8 + Postgres migrations, NATS), React/TS frontend (Vitest). Integration tests use `#[sqlx::test]` (requires reachable Postgres via `DATABASE_URL`) plus a local axum mock upstream.

**Working directory:** `release-1.x` branch directly (no worktree, matching this repo's convention for v1.x work). Spec: `docs/superpowers/specs/2026-09-09-v1x-openai-responses-compat-design.md`.

**Commits:** after every task, `git add` only the files that task touched. Never commit `nats.creds`.

---

## File structure

| File | Action | Purpose |
|---|---|---|
| `crates/storage/src/types.rs` | modify | `Protocol::OpenaiResponses` + `as_str()` + `ResponseMapping` struct |
| `crates/storage/src/postgres.rs` | modify | `parse_protocol`/`protocol_str` arms; 4 mapping-table trait methods |
| `crates/storage/src/lib.rs` | modify | 4 trait methods on `Storage` |
| `crates/storage/migrations/postgres/20260909000000_response_mappings.sql` | create | New table + index |
| `crates/audit-worker/src/main.rs` | modify | Protocol string parse arm |
| `crates/usage-worker/src/main.rs` | modify | Protocol string parse arm |
| `crates/api/src/workers.rs` | modify | `parse_usage` Responses arm + tests |
| `crates/api/src/proxy.rs` | modify | `ProxyProtocol::OpenaiResponses`, `prepare_upstream_body`, ID capture, aux handlers, tests |
| `crates/api/src/management/channels.rs` | modify | One match arm for the new variant |
| `crates/gateway/src/main.rs` | modify | Aux routes + hourly mapping cleanup task |
| `crates/api/tests/common/mod.rs` | modify | `StaticRegistry`, `spawn_mock_upstream`, `make_state_with_registry` |
| `crates/api/tests/test_response_mappings.rs` | create | Storage round-trip tests |
| `crates/api/tests/test_responses.rs` | create | POST capture + aux endpoint integration tests |
| `web/src/lib/protocol.ts` | create | `protocolBadgeVariant` helper |
| `web/src/lib/protocol.test.ts` | create | Helper test |
| `web/src/types/index.ts` | modify | Protocol unions + shared type |
| `web/src/pages/{Logs,Usage,Users,AdminDashboard,Dashboard}.tsx` | modify | Badge color via helper |

---

### Task 1: `Protocol::OpenaiResponses` storage variant + string mappings + `parse_usage` arm

**Files:**
- Modify: `crates/storage/src/types.rs` (enum at line 541-546)
- Modify: `crates/storage/src/postgres.rs` (`parse_protocol`/`protocol_str` at lines 638-651)
- Modify: `crates/audit-worker/src/main.rs` (lines 75-76), `crates/usage-worker/src/main.rs` (lines 78-79)
- Modify: `crates/api/src/workers.rs` (`parse_usage` at lines 7-76)
- Test: `crates/storage/src/types.rs`, `crates/api/src/workers.rs` (inline `#[cfg(test)]` mods)

- [ ] **Step 1: Write failing tests in `crates/storage/src/types.rs`**

Append at end of file:

```rust
#[cfg(test)]
mod protocol_tests {
    use super::Protocol;

    #[test]
    fn openai_responses_serde_roundtrip() {
        let p = Protocol::OpenaiResponses;
        let s = serde_json::to_value(&p).unwrap();
        assert_eq!(s, serde_json::json!("openai_responses"));
        let back: Protocol = serde_json::from_value(s).unwrap();
        assert_eq!(back, p);
    }

    #[test]
    fn protocol_as_str() {
        assert_eq!(Protocol::Openai.as_str(), "openai");
        assert_eq!(Protocol::Anthropic.as_str(), "anthropic");
        assert_eq!(Protocol::OpenaiResponses.as_str(), "openai_responses");
    }
}
```

- [ ] **Step 2: Write failing tests in `crates/api/src/workers.rs`**

Append at end of file:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_usage_responses_non_stream() {
        let body = br#"{"id":"resp_1","usage":{"input_tokens":100,"output_tokens":50,"input_tokens_details":{"cached_tokens":20},"output_tokens_details":{"reasoning_tokens":10}}}"#;
        let (input, output, cache_read, cache_creation) =
            parse_usage(body, false, Protocol::OpenaiResponses);
        assert_eq!(input, Some(80));
        assert_eq!(output, Some(50));
        assert_eq!(cache_read, Some(20));
        assert_eq!(cache_creation, None);
    }

    #[test]
    fn parse_usage_responses_stream_nested_usage() {
        let body = br#"event: response.created
data: {"type":"response.created","response":{"id":"resp_1"}}

event: response.completed
data: {"type":"response.completed","response":{"id":"resp_1","usage":{"input_tokens":100,"output_tokens":50,"input_tokens_details":{"cached_tokens":20}}}}

"#;
        let (input, output, cache_read, _) = parse_usage(body, true, Protocol::OpenaiResponses);
        assert_eq!(input, Some(80));
        assert_eq!(output, Some(50));
        assert_eq!(cache_read, Some(20));
    }

    #[test]
    fn parse_usage_responses_stream_top_level_usage() {
        let body = br#"data: {"type":"response.completed","usage":{"input_tokens":30,"output_tokens":10,"input_tokens_details":{"cached_tokens":0}}}

"#;
        let (input, output, cache_read, _) = parse_usage(body, true, Protocol::OpenaiResponses);
        assert_eq!(input, Some(30));
        assert_eq!(output, Some(10));
        assert_eq!(cache_read, Some(0));
    }

    #[test]
    fn parse_usage_responses_missing_usage() {
        let body = br#"{"id":"resp_1"}"#;
        let (input, output, _, _) = parse_usage(body, false, Protocol::OpenaiResponses);
        assert_eq!(input, Some(0));
        assert_eq!(output, None);
    }
}
```

- [ ] **Step 3: Run tests to verify they fail**

Run: `cargo test -p llm-gateway-storage protocol_as_str && cargo test -p llm-gateway-api parse_usage_responses`
Expected: FAIL — `no variant named OpenaiResponses` (compile error).

- [ ] **Step 4: Implement the storage variant**

In `crates/storage/src/types.rs`, replace the `Protocol` enum (line 541-546) with:

```rust
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Protocol {
    Openai,
    Anthropic,
    OpenaiResponses,
}

impl Protocol {
    pub fn as_str(&self) -> &'static str {
        match self {
            Protocol::Openai => "openai",
            Protocol::Anthropic => "anthropic",
            Protocol::OpenaiResponses => "openai_responses",
        }
    }
}
```

In `crates/storage/src/postgres.rs`, replace `parse_protocol`/`protocol_str` (lines 638-651) with:

```rust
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
```

In `crates/audit-worker/src/main.rs` (line 75) add an arm to the protocol match:

```rust
            "anthropic" => Protocol::Anthropic,
            "openai_responses" => Protocol::OpenaiResponses,
            _ => Protocol::Openai,
```

Same change in `crates/usage-worker/src/main.rs` (line 78).

- [ ] **Step 5: Implement the `parse_usage` arm**

In `crates/api/src/workers.rs`, add a third arm inside `parse_value`'s match (after the `Protocol::Anthropic` arm, line 25-36):

```rust
            Protocol::OpenaiResponses => {
                let input_total = usage.and_then(|u| u.get("input_tokens")).and_then(|t| t.as_i64());
                let output = usage.and_then(|u| u.get("output_tokens")).and_then(|t| t.as_i64());
                let cached = usage
                    .and_then(|u| u.get("input_tokens_details"))
                    .and_then(|d| d.get("cached_tokens"))
                    .and_then(|t| t.as_i64());
                // Responses API input_tokens includes cached tokens; store non-cache input only
                let input = input_total.unwrap_or(0) - cached.unwrap_or(0);
                (Some(input), output, cached, None)
            }
```

Then replace the stream extraction (lines 59-63):

```rust
        if let Some(json_str) = last_usage {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(json_str) {
                let usage = v
                    .get("usage")
                    .or_else(|| v.get("response").and_then(|r| r.get("usage")));
                return parse_value(usage);
            }
        }
```

- [ ] **Step 6: Run tests to verify they pass**

Run: `cargo test -p llm-gateway-storage && cargo test -p llm-gateway-api --lib`
Expected: PASS (all, including pre-existing).

- [ ] **Step 7: Commit**

```bash
git add crates/storage/src/types.rs crates/storage/src/postgres.rs \
  crates/audit-worker/src/main.rs crates/usage-worker/src/main.rs crates/api/src/workers.rs
git commit -m "feat(storage,api): openai_responses protocol variant with usage parsing"
```

---

### Task 2: `ProxyProtocol::OpenaiResponses` + `prepare_upstream_body` extraction

**Files:**
- Modify: `crates/api/src/proxy.rs` (enum line 93-97, `build_upstream_url` line 60-68, `upstream_url` line 72-79, body rewrite line 1273-1289, header match line 1349-1359, protocol mappings at lines 1517-1520, 1628-1631, 1730-1733, 1796-1799, handler line 1872-1879)
- Modify: `crates/api/src/management/channels.rs` (match at line 628-631)
- Test: `crates/api/src/proxy.rs` inline tests mod (exists at line 1881)

- [ ] **Step 1: Write failing tests in `crates/api/src/proxy.rs` tests mod**

Add inside `mod tests` (at the end, before the closing brace):

```rust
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
            "{}",
        );
        let v: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["model"], serde_json::json!("gpt-4o-2024-11-20"));
        assert_eq!(v["input"], serde_json::json!("hi"));
    }
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test -p llm-gateway-api --lib prepare_upstream_body`
Expected: FAIL — compile error, `prepare_upstream_body` not found / no variant `OpenaiResponses`.

- [ ] **Step 3: Implement the variant and all match arms**

In `crates/api/src/proxy.rs`:

1. Enum (line 93-97):

```rust
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ProxyProtocol {
    OpenAI,
    Anthropic,
    OpenaiResponses,
}
```

2. `build_upstream_url` (line 62-66) — strip `/v1` for Responses too:

```rust
    let suffix = match protocol {
        // Strip /v1 prefix - endpoints already include /v1
        ProxyProtocol::OpenAI | ProxyProtocol::OpenaiResponses => {
            request_path.strip_prefix("/v1").unwrap_or(request_path)
        }
        ProxyProtocol::Anthropic => request_path,
    };
```

3. `upstream_url` (line 73-76) — Responses uses the OpenAI endpoint:

```rust
        let base = match protocol {
            ProxyProtocol::OpenAI | ProxyProtocol::OpenaiResponses => self.endpoint_openai.as_deref(),
            ProxyProtocol::Anthropic => self.endpoint_anthropic.as_deref(),
        };
```

4. Add `prepare_upstream_body` as a new free function (place it directly above `proxy_route_and_forward`, and delete the inline `modified_body` block at lines 1273-1289):

```rust
fn prepare_upstream_body(
    protocol: ProxyProtocol,
    req_json: &serde_json::Value,
    upstream_name: &str,
    model_name: &str,
    is_stream: bool,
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
    serde_json::to_string(&modified).unwrap_or_else(|_| fallback_body.to_string())
}
```

At the old call site (line ~1273) the loop body now starts with:

```rust
        let modified_body = prepare_upstream_body(
            protocol,
            &req_json,
            upstream_name,
            &model_name,
            is_stream,
            &body,
        );
```

5. Header match (line 1349-1359):

```rust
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
```

6. Protocol→storage mapping — at **all four** sites (lines 1517-1520, 1628-1631, 1730-1733, 1796-1799) extend to:

```rust
            let proto = match protocol {
                ProxyProtocol::OpenAI => Protocol::Openai,
                ProxyProtocol::Anthropic => Protocol::Anthropic,
                ProxyProtocol::OpenaiResponses => Protocol::OpenaiResponses,
            };
```

(Two sites use the full path `llm_gateway_storage::Protocol::Openai` — extend those identically.)

7. Handler (line 1872-1879):

```rust
/// Wrapper for /v1/responses - uses OpenAI Responses protocol, passthrough all fields
pub async fn responses(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: String,
) -> Result<axum::response::Response, ApiError> {
    proxy_inner(state, headers, body, ProxyProtocol::OpenaiResponses, "/v1/responses".to_string()).await
}
```

In `crates/api/src/management/channels.rs` (line 628-631) add the missing arm:

```rust
        let request_path = match protocol {
            crate::proxy::ProxyProtocol::OpenAI => "/v1/chat/completions",
            crate::proxy::ProxyProtocol::Anthropic => "/v1/messages",
            crate::proxy::ProxyProtocol::OpenaiResponses => "/v1/responses",
        };
```

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test -p llm-gateway-api --lib`
Expected: PASS (compiler will have flagged any missed match arm at build time).

- [ ] **Step 5: Commit**

```bash
git add crates/api/src/proxy.rs crates/api/src/management/channels.rs
git commit -m "feat(api): openai_responses proxy protocol, no stream_options injection"
```

---

### Task 3: NATS event protocol strings via `as_str()`

**Files:**
- Modify: `crates/api/src/proxy.rs` (`publish_audit_events`, lines 437 and 464)

- [ ] **Step 1: Replace both format! call sites**

Line 437 (usage event) and line 464 (audit event) both contain:

```rust
        protocol: format!("{:?}", task.protocol).to_lowercase(),
```

Replace **both** with:

```rust
        protocol: task.protocol.as_str().to_string(),
```

Without this, `OpenaiResponses` would serialize as `"openairesponses"`.

- [ ] **Step 2: Build and run tests**

Run: `cargo test -p llm-gateway-api --lib`
Expected: PASS (string correctness itself is covered by Task 1's `protocol_as_str` test).

- [ ] **Step 3: Commit**

```bash
git add crates/api/src/proxy.rs
git commit -m "fix(api): serialize event protocol via as_str for openai_responses"
```

---

### Task 4: `response_mappings` migration + Storage trait methods

**Files:**
- Create: `crates/storage/migrations/postgres/20260909000000_response_mappings.sql`
- Modify: `crates/storage/src/types.rs`, `crates/storage/src/lib.rs`, `crates/storage/src/postgres.rs`
- Test: `crates/api/tests/test_response_mappings.rs` (new), `crates/api/tests/common/mod.rs` (unchanged this task)

- [ ] **Step 1: Create the migration file**

`crates/storage/migrations/postgres/20260909000000_response_mappings.sql`:

```sql
-- Maps OpenAI Responses API response ids to the channel that created them,
-- so GET/cancel/delete auxiliary requests route back to the same upstream.
CREATE TABLE IF NOT EXISTS response_mappings (
    response_id TEXT PRIMARY KEY,
    channel_id  TEXT NOT NULL,
    model_name  TEXT,
    key_id      TEXT,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_response_mappings_created_at
    ON response_mappings (created_at);
```

- [ ] **Step 2: Add the `ResponseMapping` type in `crates/storage/src/types.rs`**

Append after the `Protocol` enum + impl block:

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResponseMapping {
    pub response_id: String,
    pub channel_id: String,
    pub model_name: Option<String>,
    pub key_id: Option<String>,
    pub created_at: Option<DateTime<Utc>>,
}
```

- [ ] **Step 3: Write the failing test `crates/api/tests/test_response_mappings.rs`**

```rust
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
```

- [ ] **Step 4: Run test to verify it fails**

Run: `cargo test -p llm-gateway-api --test test_response_mappings`
Expected: FAIL — no method `insert_response_mapping` on `dyn Storage`.

- [ ] **Step 5: Add trait methods in `crates/storage/src/lib.rs`**

In the `Storage` trait (e.g. after `get_model_fallback` at line 156), also importing `ResponseMapping` wherever the file lists type imports:

```rust
    async fn insert_response_mapping(&self, mapping: &ResponseMapping) -> Result<(), Box<dyn std::error::Error + Send + Sync>>;
    async fn get_response_mapping(&self, response_id: &str) -> Result<Option<ResponseMapping>, Box<dyn std::error::Error + Send + Sync>>;
    async fn delete_response_mapping(&self, response_id: &str) -> Result<(), Box<dyn std::error::Error + Send + Sync>>;
    async fn delete_expired_response_mappings(&self, retention_days: i32) -> Result<u64, Box<dyn std::error::Error + Send + Sync>>;
```

- [ ] **Step 6: Implement in `crates/storage/src/postgres.rs`**

Inside `impl crate::Storage for PostgresStorage` (e.g. at the end, before the closing brace — after the migrations block is fine, but keep it grouped with other data-access methods):

```rust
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
```

Also import `ResponseMapping` in the `use super::types::{...}` list at the top of postgres.rs (it imports from `crate::types` / `super::types` — follow the existing import list).

- [ ] **Step 7: Run test to verify it passes**

Run: `cargo test -p llm-gateway-api --test test_response_mappings`
Expected: PASS (2 tests).

- [ ] **Step 8: Commit**

```bash
git add crates/storage/migrations/postgres/20260909000000_response_mappings.sql \
  crates/storage/src/types.rs crates/storage/src/lib.rs crates/storage/src/postgres.rs \
  crates/api/tests/test_response_mappings.rs
git commit -m "feat(storage): response_mappings table with upsert/get/delete/expiry"
```

---

### Task 5: Response-ID capture on POST + test helpers

**Files:**
- Modify: `crates/api/src/proxy.rs` (`process_sse_stream` line 582-740, non-stream success path line ~1715)
- Modify: `crates/api/tests/common/mod.rs`
- Test: `crates/api/src/proxy.rs` (unit), `crates/api/tests/test_responses.rs` (new)

- [ ] **Step 1: Write failing unit tests in `crates/api/src/proxy.rs` tests mod**

```rust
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
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test -p llm-gateway-api --lib valid_response_id`
Expected: FAIL — functions not defined.

- [ ] **Step 3: Implement helpers in `crates/api/src/proxy.rs`**

Add as free functions near `parse_recovery_timestamp` (before `process_sse_stream`):

```rust
fn valid_response_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 256
        && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn extract_streamed_response_id(data: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(data).ok()?;
    let id = v.get("response")?.get("id")?.as_str()?;
    if id.is_empty() { None } else { Some(id.to_string()) }
}

fn extract_body_response_id(bytes: &[u8]) -> Option<String> {
    let v: serde_json::Value = serde_json::from_slice(bytes).ok()?;
    let id = v.get("id")?.as_str()?;
    if id.is_empty() { None } else { Some(id.to_string()) }
}
```

- [ ] **Step 4: Wire capture into the non-stream success path**

In `proxy_route_and_forward`, after `let response_bytes = resp.bytes().await.unwrap_or_default().to_vec();` (line ~1715), insert:

```rust
        if matches!(protocol, ProxyProtocol::OpenaiResponses) {
            if let Some(rid) = extract_body_response_id(&response_bytes) {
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
```

- [ ] **Step 5: Wire capture into `process_sse_stream`**

At the top of the function body (after `let mut accumulated = String::new();` line 591) add:

```rust
    let mut captured_response_id: Option<String> = None;
```

Inside the event loop, immediately after `let data = data_parts.join("\n");` (line 629) add:

```rust
                            if captured_response_id.is_none()
                                && matches!(audit_params.protocol, llm_gateway_storage::Protocol::OpenaiResponses)
                            {
                                captured_response_id = extract_streamed_response_id(&data);
                            }
```

After the loop ends (after `drop(tx);`, before the latency lines — or right after, anywhere before `dispatch_audit_task`), add:

```rust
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
```

- [ ] **Step 6: Add test helpers to `crates/api/tests/common/mod.rs`**

Add imports at top (merge into existing `use` lines):

```rust
use llm_gateway_api::proxy::{ChannelModelEnriched, ResolvedChannel as Resolved};
use std::collections::HashMap;
```

Replace the existing `make_state` with a parameterized version (existing callers keep working):

```rust
pub fn make_state_with_registry(
    pool: PgPool,
    registry: Arc<dyn ChannelRegistry>,
) -> Arc<AppState> {
    let db = PostgresStorage::from_pool(pool);
    Arc::new(AppState {
        storage: Arc::new(db) as Arc<dyn Storage>,
        rate_limiter: Arc::new(RateLimiter::new(60)),
        jwt_secret: TEST_JWT_SECRET.to_string(),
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

pub fn make_state(pool: PgPool) -> Arc<AppState> {
    make_state_with_registry(pool, Arc::new(MockChannelRegistry))
}
```

Append the static registry and mock upstream:

```rust
/// Registry that resolves channels from a fixed list (by id and by model override).
pub struct StaticRegistry(pub Vec<Resolved>);

#[async_trait::async_trait]
impl ChannelRegistry for StaticRegistry {
    async fn resolve(&self, channel_id: &str) -> Option<Resolved> {
        self.0.iter().find(|c| c.channel_id.to_string() == channel_id).cloned()
    }
    async fn resolve_by_model(&self, model: &str) -> Vec<Resolved> {
        self.0
            .iter()
            .filter(|c| c.model_overrides.contains_key(&model.to_lowercase()))
            .cloned()
            .collect()
    }
    async fn reload(&self) {}
    fn disable_channel_model(&self, _channel_id: &str, _model_name: &str, _until: std::time::Instant) {}
    fn is_circuit_broken(&self, _channel_id: &str, _model_name: &str) -> bool { false }
}

/// Spawns a local axum server mimicking an OpenAI-compatible /v1/responses upstream.
/// Returns the base URL (e.g. http://127.0.0.1:PORT) — endpoints live under /v1.
pub async fn spawn_mock_upstream() -> String {
    use axum::routing::{get, post};

    let app = axum::Router::new()
        .route(
            "/v1/responses",
            post(|body: axum::body::Bytes| async move {
                let is_stream = String::from_utf8_lossy(&body).contains("\"stream\"");
                if is_stream {
                    let sse = "event: response.created\n\
                               data: {\"type\":\"response.created\",\"response\":{\"id\":\"resp_mock_stream\"}}\n\n\
                               event: response.completed\n\
                               data: {\"type\":\"response.completed\",\"response\":{\"id\":\"resp_mock_stream\",\"usage\":{\"input_tokens\":100,\"output_tokens\":50,\"input_tokens_details\":{\"cached_tokens\":20}}}}\n\n";
                    axum::http::Response::builder()
                        .status(200)
                        .header("content-type", "text/event-stream")
                        .body(axum::body::Body::from(sse))
                        .unwrap()
                } else {
                    axum::Json(serde_json::json!({
                        "id": "resp_mock_123",
                        "object": "response",
                        "model": "gpt-4o",
                        "usage": {
                            "input_tokens": 100,
                            "input_tokens_details": {"cached_tokens": 20},
                            "output_tokens": 50,
                            "total_tokens": 150
                        }
                    }))
                    .into_response()
                }
            }),
        )
        .route(
            "/v1/responses/{id}",
            get(|axum::extract::Path(id): axum::extract::Path<String>| async move {
                axum::Json(serde_json::json!({"id": id, "object": "response", "status": "completed"}))
            })
            .delete(|| async move { axum::StatusCode::NO_CONTENT }),
        )
        .route(
            "/v1/responses/{id}/cancel",
            post(|axum::extract::Path(id): axum::extract::Path<String>| async move {
                axum::Json(serde_json::json!({"id": id, "object": "response", "status": "cancelled"}))
            }),
        );

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    format!("http://{}", addr)
}
```

(`axum::response::IntoResponse` needs to be in scope in this file — add `use axum::response::IntoResponse as _;` if the compiler asks.)

- [ ] **Step 7: Write failing integration test `crates/api/tests/test_responses.rs`**

```rust
mod common;

use axum::body::{to_bytes, Body};
use axum::http::{Request, StatusCode};
use axum::routing::post;
use common::{make_state_with_registry, spawn_mock_upstream, StaticRegistry};
use llm_gateway_auth::hash_api_key;
use llm_gateway_api::proxy;
use llm_gateway_storage::{ApiKey, Model, Storage};
use sqlx::PgPool;
use std::collections::HashMap;
use std::sync::Arc;
use tower::ServiceExt;
use uuid::Uuid;

fn build_app(state: Arc<llm_gateway_api::AppState>) -> axum::Router {
    axum::Router::new()
        .route("/v1/responses", post(proxy::responses))
        .with_state(state)
}

async fn seed(pool: &PgPool) -> (Arc<llm_gateway_api::AppState>, String) {
    let base_url = spawn_mock_upstream().await;
    let channel_id = Uuid::new_v4();
    let channel = llm_gateway_api::ResolvedChannel {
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
        key_prefix: "sk-test".into(),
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
```

- [ ] **Step 8: Run tests to verify they pass**

Run: `cargo test -p llm-gateway-api --test test_responses`
Expected: PASS (2 tests). If the model-name assertion differs (`upstream_name` equals model name here — `Some("gpt-4o")`), adjust expectation only if the actual stored value is a genuinely correct alternative.

- [ ] **Step 9: Commit**

```bash
git add crates/api/src/proxy.rs crates/api/tests/common/mod.rs crates/api/tests/test_responses.rs
git commit -m "feat(api): capture response ids into response_mappings on POST /v1/responses"
```

---

### Task 6: Auxiliary endpoints (GET / cancel / DELETE) + hourly cleanup

**Files:**
- Modify: `crates/api/src/proxy.rs` (new handlers after `responses()`)
- Modify: `crates/gateway/src/main.rs` (routes at line 101-115, cleanup spawn after state creation line 98)
- Test: `crates/api/tests/test_responses.rs` (extend)

- [ ] **Step 1: Write failing integration tests (append to `crates/api/tests/test_responses.rs`)**

Update `build_app` to register the aux routes:

```rust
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
```

Append tests:

```rust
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
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test -p llm-gateway-api --test test_responses`
Expected: FAIL — `responses_detail` / `responses_cancel` / `responses_delete` not found (compile error).

- [ ] **Step 3: Implement handlers in `crates/api/src/proxy.rs`**

Add `use axum::extract::{Path, State};` (merge with the existing State import) and append after the `responses()` handler:

```rust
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

    let channel = state
        .registry
        .resolve(&mapping.channel_id)
        .await
        .ok_or(ApiError::NotFound(format!("Response '{}' not found", response_id)))?;

    let request_path = format!("/v1/responses/{}{}", response_id, path_suffix);
    let upstream_url = channel.upstream_url(&request_path, ProxyProtocol::OpenaiResponses);

    let client: reqwest::Client = match &channel.proxy_url {
        Some(proxy_url) => {
            let proxy = reqwest::Proxy::all(proxy_url)
                .map_err(|e| ApiError::UpstreamError(502, format!("Invalid proxy URL: {}", e)))?;
            reqwest::Client::builder()
                .proxy(proxy)
                .build()
                .map_err(|e| ApiError::UpstreamError(502, format!("Proxy client error: {}", e)))?
        }
        None => reqwest::Client::new(),
    };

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
    let body = resp.bytes().await.unwrap_or_default();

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
```

- [ ] **Step 4: Register routes + cleanup task in `crates/gateway/src/main.rs`**

In the router (after the existing `/v1/responses` route, line 108):

```rust
        .route("/v1/responses", post(api::proxy::responses))
        .route(
            "/v1/responses/{id}",
            get(api::proxy::responses_detail).delete(api::proxy::responses_delete),
        )
        .route("/v1/responses/{id}/cancel", post(api::proxy::responses_cancel))
```

(`get` is already imported at the top of main.rs.)

After `let state = Arc::new(AppState {...});` (line 98), add:

```rust
    // Purge expired response mappings hourly (30-day retention, aligned with
    // OpenAI's stored-response retention).
    {
        let storage_for_cleanup = state.storage.clone();
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(std::time::Duration::from_secs(3600));
            loop {
                interval.tick().await;
                match storage_for_cleanup.delete_expired_response_mappings(30).await {
                    Ok(n) if n > 0 => tracing::info!("[RESPONSE-MAPPINGS] purged {} expired rows", n),
                    Ok(_) => {}
                    Err(e) => tracing::warn!("[RESPONSE-MAPPINGS] cleanup failed: {}", e),
                }
            }
        });
    }
```

- [ ] **Step 5: Run tests to verify they pass**

Run: `cargo test -p llm-gateway-api --test test_responses && cargo build --workspace`
Expected: PASS (8 tests in file), build succeeds.

- [ ] **Step 6: Commit**

```bash
git add crates/api/src/proxy.rs crates/gateway/src/main.rs crates/api/tests/test_responses.rs
git commit -m "feat(api,gateway): /v1/responses aux endpoints with mapping cleanup"
```

---

### Task 7: Web UI protocol type + badge helper

**Files:**
- Create: `web/src/lib/protocol.ts`, `web/src/lib/protocol.test.ts`
- Modify: `web/src/types/index.ts` (lines 112, 180)
- Modify: `web/src/pages/Logs.tsx` (264, 395), `Usage.tsx` (295), `Users.tsx` (432), `AdminDashboard.tsx` (328), `Dashboard.tsx` (338)

- [ ] **Step 1: Write failing test `web/src/lib/protocol.test.ts`**

```typescript
import { describe, expect, it } from 'vitest';
import { protocolBadgeVariant } from './protocol';

describe('protocolBadgeVariant', () => {
  it('maps known protocols', () => {
    expect(protocolBadgeVariant('openai')).toBe('blue');
    expect(protocolBadgeVariant('anthropic')).toBe('purple');
    expect(protocolBadgeVariant('openai_responses')).toBe('green');
  });

  it('falls back to neutral', () => {
    expect(protocolBadgeVariant('whatever')).toBe('neutral');
  });
});
```

- [ ] **Step 2: Run test to verify it fails**

Run: `source ~/.nvm/nvm.sh && cd /workspace/llm-gateway/web && npm test -- src/lib/protocol.test.ts`
Expected: FAIL — cannot resolve `./protocol`.

- [ ] **Step 3: Implement `web/src/lib/protocol.ts`**

```typescript
export type ProtocolName = 'openai' | 'anthropic' | 'openai_responses';

export function protocolBadgeVariant(protocol: string): 'green' | 'blue' | 'purple' | 'neutral' {
  switch (protocol) {
    case 'openai':
      return 'blue';
    case 'anthropic':
      return 'purple';
    case 'openai_responses':
      return 'green';
    default:
      return 'neutral';
  }
}
```

- [ ] **Step 4: Run test to verify it passes**

Run: `npm test -- src/lib/protocol.test.ts`
Expected: PASS.

- [ ] **Step 5: Update types and call sites**

In `web/src/types/index.ts`, add near the top (after existing imports/type defs):

```typescript
import type { ProtocolName } from '../lib/protocol';
```

Replace both `protocol: 'openai' | 'anthropic';` (lines 112 and 180) with:

```typescript
  protocol: ProtocolName;
```

At each of the six Badge call sites, replace the ternary with the helper. Example for `Logs.tsx:264`:

```tsx
<Badge variant={protocolBadgeVariant(log.protocol)}>
```

Apply the same to: `Logs.tsx:395` (`selectedLog.protocol`), `Usage.tsx:295` (`item.protocol`), `Users.tsx:432` (`item.protocol`), `AdminDashboard.tsx:328` (`log.protocol`), `Dashboard.tsx:338` (`log.protocol`). Add `import { protocolBadgeVariant } from '../lib/protocol';` to each file.

- [ ] **Step 6: Run frontend checks**

Run: `npm test && npm run build`
Expected: all tests PASS, TypeScript build succeeds.

- [ ] **Step 7: Commit**

```bash
git add web/src/lib/protocol.ts web/src/lib/protocol.test.ts web/src/types/index.ts \
  web/src/pages/Logs.tsx web/src/pages/Usage.tsx web/src/pages/Users.tsx \
  web/src/pages/AdminDashboard.tsx web/src/pages/Dashboard.tsx
git commit -m "feat(web): display openai_responses protocol with badge mapping"
```

---

### Task 8: Full verification

- [ ] **Step 1: Backend workspace tests**

Run: `cd /workspace/llm-gateway && cargo test --workspace`
Expected: all PASS. (Integration tests need a reachable Postgres via `DATABASE_URL` — same environment the existing `#[sqlx::test]` suites use.)

- [ ] **Step 2: Release build**

Run: `cargo build --release`
Expected: succeeds with no warnings about unreachable/non-exhaustive matches.

- [ ] **Step 3: Frontend tests + build**

Run: `source ~/.nvm/nvm.sh && cd web && npm test && npm run build`
Expected: PASS.

- [ ] **Step 4: Manual smoke (optional but recommended if a dev DB is available)**

```bash
cargo run
# in another shell:
curl -s http://localhost:8080/v1/responses \
  -H "Authorization: Bearer <gateway-key>" -H "Content-Type: application/json" \
  -d '{"model":"<configured-model>","input":"Hello"}'
# note the id, then:
curl -s http://localhost:8080/v1/responses/<id> -H "Authorization: Bearer <gateway-key>"
```

Expected: retrieve returns the stored response from the same upstream that created it.

---

## Self-review notes

- Spec §1–2 (variant, stream_options) → Task 1, 2. Spec §3 (parse_usage) → Task 1. Spec §4 (SSE error handling unchanged) → no code change needed. Spec §5 (ID capture) → Task 5. Spec §6 (migration/table/TTL) → Task 4 + Task 6 cleanup. Spec §7 (aux endpoints, validation, audit) → Task 6. Spec §8 (prepare_upstream_body) → Task 2. Spec §9 (tests) → Tasks 1–7. Spec §10 (frontend) → Task 7.
- Type consistency: `Protocol::as_str`, `prepare_upstream_body(protocol, req_json, upstream_name, model_name, is_stream, fallback_body)`, `valid_response_id`, `extract_streamed_response_id`, `extract_body_response_id`, `responses_aux_forward(state, headers, method, response_id, path_suffix)`, `StaticRegistry`, `spawn_mock_upstream`, `make_state_with_registry`, `protocolBadgeVariant` — used identically in all tasks.
- Adding enum variants is compile-safe: every exhaustive match in the workspace fails the build until updated (Tasks 1–2 cover all sites; Task 8 Step 2 confirms).
