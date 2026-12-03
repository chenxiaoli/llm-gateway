# Per-Model Request Parameter Overrides Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Let a channel's model binding declare request-body parameters that the upstream requires, so the gateway rewrites the request instead of letting the client get a 400.

**Architecture:** `channel_models` gains an `extra_params` JSON column holding a set of request-body overrides. The merge happens in `prepare_upstream_body` — the one function that builds the upstream request — after the model rename and the `stream_options` injection, so it can also correct what those produce. Each key in the set replaces the client's value for that key, whole. The set travels with the binding, on both the database path and the registry-cache path, so fallback candidates each bring their own.

**Tech Stack:** Rust 2021, sqlx (Postgres), serde/serde_json, axum, React 18 + TypeScript + Vite, vitest

**Spec:** `docs/superpowers/specs/2026-12-01-model-request-params-design.md`

## Global Constraints

- The override set replaces the client's value for each key **whole** — not a deep merge. A configured `{"thinking": {"type": "adaptive"}}` must not leave a stale `budget_tokens` from the client's `thinking` object behind.
- The override is **forced, not defaulted**: the client's explicit `thinking: disabled` must be replaced. A key the client did not send is added.
- The set applies to **every protocol** the channel serves. There is no per-protocol bucket in this change.
- The set is **per binding** (per `channel_models` row), so a fallback candidate carries its own.
- **Malformed JSON is ignored**, logged at `warn`, and the request goes out unmodified. A broken configuration must not take the gateway down.
- Storage: `ALTER TABLE channel_models ADD COLUMN IF NOT EXISTS extra_params TEXT` — JSON text, like `providers.endpoints`. The row is parsed **once**, at the storage boundary, into `Option<serde_json::Value>`; the request path never re-parses. A parse failure yields `None` plus a warning.
- The API takes **structured JSON** (`Option<serde_json::Value>`), like `providers.endpoints`. On update it distinguishes an absent field (keep the current set) from an explicit `null` (clear it) — plain `Option<Option<Value>>` cannot: serde maps both "absent" and "null" to `None`. Use a `deserialize_with` helper; do not add a dependency.
- The admin API **rejects a non-object** value (an array or a scalar) with `400`. The malformed-JSON tolerance is a defence for values written straight into the database, not a licence to accept nonsense over the API.
- Both channel-model creation paths accept the set: `CreateChannelModelRequest` (single) and `CreateChannelModelInput` (bulk create-channel-with-models).
- The **registry cache path must carry the set**: `ChannelModelEnriched` and the registry's reload. Without it the feature applies only in the rare cache-miss case and looks broken in production.
- The **channel-model write handlers reload the registry**, so an operator's edit applies to the next request rather than after the 30-second refresh.
- The audit row keeps recording the **client's** body, not the rewritten one.

## Review Focus

Five ways this feature can look like it does nothing, or break requests that used to work.

1. **The cache path drops the set.** The registry cache (30-second refresh) synthesises a `ChannelModel` from `ChannelModelEnriched`, which today carries only `upstream_model_name`/`pricing_policy_id`/`markup_ratio`. If the set does not travel there, the override applies only when the cache misses — and the operator sees 400s that the configuration should have prevented. → Task 3, Task 6.
2. **The client's `thinking: disabled` survives.** The point of the feature is that the client cannot be trusted to send what the upstream wants. → Task 2, Task 6.
3. **A malformed set takes the gateway down.** Garbage in the column must not become a 500 on every request. → Task 1, Task 2.
4. **A partial PATCH silently wipes the operator's set.** Absent means keep, not clear. → Task 4.
5. **The operator's edit takes up to 30 seconds to apply**, which reads as "I saved it and it still 400s". → Task 4.

---

### Task 1: Storage — the column, the type, the row mapping

**Files:**
- Create: `crates/storage/migrations/postgres/20261202000000_channel_model_extra_params.sql`
- Modify: `crates/storage/src/types.rs` (`ChannelModel`)
- Modify: `crates/storage/src/postgres.rs` (`PgChannelModelRow`, the `From<PgChannelModelRow> for ChannelModel` impl, and every `channel_models` SELECT / INSERT / UPDATE)
- Test: `crates/storage/src/postgres.rs` (unit test in the same module)

**Interfaces:**
- Consumes: nothing
- Produces: `llm_gateway_storage::ChannelModel.extra_params: Option<serde_json::Value>` — the field later tasks read and write. The column is `extra_params TEXT` holding a JSON object; the row struct carries `Option<String>` and parses it in the `From` impl, so a malformed value becomes `None` (with a `tracing::warn!`) instead of failing the query.

- [ ] **Step 1: Write the failing test**

In `crates/storage/src/postgres.rs`, next to the other unit tests:

```rust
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
fn a_well_formed_extra_params_row_is_parsed() {
    let row = PgChannelModelRow { /* same as above, except */ extra_params: Some("{\"thinking\":{\"type\":\"adaptive\"}}".into()), /* ... */ };
    let cm = ChannelModel::from(row);
    assert_eq!(cm.extra_params.as_ref().unwrap()["thinking"]["type"], serde_json::json!("adaptive"));
}
```

- [ ] **Step 2: Run the test to verify it fails**

Run: `cargo test -p llm-gateway-storage --lib postgres`
Expected: FAIL — `PgChannelModelRow` has no field `extra_params`, and `ChannelModel` has no field `extra_params`.

- [ ] **Step 3: Add the migration**

`crates/storage/migrations/postgres/20261202000000_channel_model_extra_params.sql`:

```sql
-- Request-body overrides applied to every upstream request for this
-- channel-model binding: {"thinking": {"type": "adaptive"}} replaces the
-- client's value for that key. JSON text, like providers.endpoints.
ALTER TABLE channel_models ADD COLUMN IF NOT EXISTS extra_params TEXT;
```

- [ ] **Step 4: Add the field to the type and the row mapping**

In `crates/storage/src/types.rs`, `ChannelModel` gains:

```rust
    /// Request-body overrides applied to every upstream request routed
    /// through this binding. Each key replaces the client's value for that
    /// key, whole.
    pub extra_params: Option<serde_json::Value>,
```

In `crates/storage/src/postgres.rs`: `PgChannelModelRow` gains `extra_params: Option<String>`; the `From<PgChannelModelRow> for ChannelModel` impl parses it:

```rust
            extra_params: r.extra_params.and_then(|raw| match serde_json::from_str(&raw) {
                Ok(v) => Some(v),
                Err(e) => {
                    tracing::warn!("[STORAGE] channel_model {} has malformed extra_params: {}", r.id, e);
                    None
                }
            }),
```

- [ ] **Step 5: Carry the column through every channel_models query**

In `crates/storage/src/postgres.rs`: add `extra_params` to the column list of the `channel_models` SELECTs, to the INSERT in `create_channel_model`, to the INSERT in `create_channel_with_models`, and to the UPDATE in `update_channel_model` (bind the JSON as `serde_json::to_string(&cm.extra_params)` → `Option<String>`, `NULL` when absent).

- [ ] **Step 6: Run the test to verify it passes**

Run: `cargo test -p llm-gateway-storage --lib`
Expected: PASS.

- [ ] **Step 7: Commit**

```bash
git add crates/storage/src/types.rs crates/storage/src/postgres.rs crates/storage/migrations/postgres/20261202000000_channel_model_extra_params.sql
git commit -m "feat(storage): carry per-model request parameter overrides"
```

---

### Task 2: Proxy — the merge

**Files:**
- Modify: `crates/api/src/proxy.rs` (`prepare_upstream_body`, the routing loop, the unit tests)
- Test: `crates/api/src/proxy.rs` (unit tests in the existing `mod tests`)

**Interfaces:**
- Consumes: `ChannelModel.extra_params: Option<serde_json::Value>` (Task 1)
- Produces:
  - `fn apply_request_param_overrides(body: &mut serde_json::Value, extra_params: &serde_json::Value) -> Vec<String>` — applies each key of `extra_params` to `body`, replacing the value for that key whole; returns the names of the keys it replaced.
  - `fn prepare_upstream_body(protocol: ProxyProtocol, req_json: &serde_json::Value, upstream_name: &str, model_name: &str, is_stream: bool, extra_params: Option<&serde_json::Value>, fallback_body: &str) -> String` — the new `extra_params` parameter sits between `is_stream` and `fallback_body`.

- [ ] **Step 1: Write the failing tests**

In `crates/api/src/proxy.rs`, in `mod tests`:

```rust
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
```

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cargo test -p llm-gateway-api --lib proxy::tests`
Expected: FAIL — `prepare_upstream_body` takes 6 arguments, the tests pass 7.

- [ ] **Step 3: Implement the merge**

The existing test `prepare_upstream_body_openai_stream_injects_usage_option`
calls `prepare_upstream_body` with six arguments; update it to pass `None`
for the new parameter.

In `crates/api/src/proxy.rs`:

```rust
/// Apply the binding's request-parameter overrides to the upstream body.
///
/// Each key in `extra_params` replaces the client's value for that key,
/// whole — a deep merge would leave stale keys (a client's
/// `thinking.budget_tokens`) inside a replaced object. Returns the names of
/// the keys that were replaced, for logging.
fn apply_request_param_overrides(
    body: &mut serde_json::Value,
    extra_params: &serde_json::Value,
) -> Vec<String> {
    let mut replaced = Vec::new();
    let Some(overrides) = extra_params.as_object() else {
        return replaced;
    };
    let Some(target) = body.as_object_mut() else {
        return replaced;
    };
    for (key, value) in overrides {
        target.insert(key.clone(), value.clone());
        replaced.push(key.clone());
    }
    replaced
}
```

and extend `prepare_upstream_body` — after the model rename and the
`stream_options` injection, before serialising:

```rust
    if let Some(extra_params) = extra_params {
        let replaced = apply_request_param_overrides(&mut modified, extra_params);
        if !replaced.is_empty() {
            tracing::info!(
                "[PROXY] Applied request parameter overrides: {}",
                replaced.join(", ")
            );
        }
    }
```

- [ ] **Step 4: Pass the binding's set from the routing loop**

In `proxy_route_and_forward`, the call to `prepare_upstream_body` gains
`channel_model.extra_params.as_ref()`.

- [ ] **Step 5: Run the tests to verify they pass**

Run: `cargo test -p llm-gateway-api --lib`
Expected: PASS.

- [ ] **Step 6: Commit**

```bash
git add crates/api/src/proxy.rs
git commit -m "feat(proxy): apply per-model request parameter overrides"
```

---

### Task 3: The registry cache path

**Files:**
- Modify: `crates/api/src/proxy.rs` (`ChannelModelEnriched`, `do_reload`, the cache-hit branch of the routing loop)

**Interfaces:**
- Consumes: `ChannelModel.extra_params` (Task 1)
- Produces: `ChannelModelEnriched.extra_params: Option<serde_json::Value>` — carried by the registry so the cache path applies the same overrides the database path does.

- [ ] **Step 1: Write the failing test**

In `crates/api/src/proxy.rs`, in `mod tests`:

```rust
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
```

- [ ] **Step 2: Run the test to verify it fails**

Run: `cargo test -p llm-gateway-api --lib proxy::tests`
Expected: FAIL — `ChannelModelEnriched` has no field `extra_params`.

- [ ] **Step 3: Extend the enriched type, the reload and the cache-hit branch**

- `ChannelModelEnriched` gains `pub extra_params: Option<serde_json::Value>`.
- `do_reload` populates it: `extra_params: cm.extra_params.clone()`.
- The cache-hit branch of the routing loop, which synthesises a
  `ChannelModel` from the enriched data, sets `extra_params:
  enriched.extra_params.clone()`.

- [ ] **Step 4: Run the tests to verify they pass**

Run: `cargo test -p llm-gateway-api --lib`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/api/src/proxy.rs
git commit -m "feat(proxy): carry request parameter overrides through the channel registry"
```

---

### Task 4: Admin API

**Files:**
- Modify: `crates/api/src/management/channel_models.rs` (the DTOs, the update handler, the create handler)
- Modify: `crates/api/src/management/channels.rs` (`CreateChannelModelInput`, the channel-with-models handler)
- Test: `crates/api/tests/test_channel_model_params.rs` (new)

**Interfaces:**
- Consumes: `ChannelModel.extra_params` (Task 1), `ChannelRegistry::reload` (the trait method the handlers call)
- Produces:
  - `CreateChannelModelRequest.extra_params: Option<serde_json::Value>`
  - `UpdateChannelModelRequest.extra_params: Option<Option<serde_json::Value>>` with `#[serde(default, deserialize_with = "double_option")]` — absent keeps the current set, explicit `null` clears it
  - `ChannelModelResponse.extra_params: Option<serde_json::Value>`
  - `CreateChannelModelInput.extra_params: Option<serde_json::Value>`
  - a module-private helper `fn double_option<'de, T, D>(deserializer: D) -> Result<Option<Option<T>>, D::Error>` in `channel_models.rs`

- [ ] **Step 1: Write the failing tests**

In the new `crates/api/tests/test_channel_model_params.rs`, using the
existing mock storage (`crates/api/tests/common/mock_storage.rs` — extend it
with `get_channel_model` and `update_channel_model`, which the mock currently
panics on):

```rust
#[tokio::test]
async fn a_non_object_override_set_is_rejected() {
    // input.extra_params = Some(json!([1, 2]))  →  Err, status 400
}

#[tokio::test]
async fn an_update_that_omits_extra_params_keeps_the_current_set() {
    // the binding starts with {"thinking":{"type":"adaptive"}}
    // input has no extra_params field → the stored set is unchanged
}

#[tokio::test]
async fn an_update_that_sends_null_clears_the_set() {
    // input.extra_params = None explicitly → the stored set becomes None
}

#[tokio::test]
async fn an_update_that_sends_an_object_replaces_the_set() {
    // input.extra_params = Some(json!({"reasoning_split": true})) → stored
}
```

Call the handler directly: `channel_models::update_channel_model(State(state), admin_headers, Path(id), Json(input))`.

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cargo test -p llm-gateway-api --test test_channel_model_params`
Expected: FAIL — the mock storage panics on `get_channel_model`, and the
request DTO has no `extra_params` field.

- [ ] **Step 3: Add the field to the DTOs**

In `crates/api/src/management/channel_models.rs`:

- `CreateChannelModelRequest.extra_params: Option<serde_json::Value>`
- `UpdateChannelModelRequest.extra_params: Option<Option<serde_json::Value>>`
  with `#[serde(default, deserialize_with = "double_option")]`
- `ChannelModelResponse.extra_params: Option<serde_json::Value>` (and the
  `From<ChannelModel>` impl fills it)

and the helper:

```rust
/// Distinguishes an absent field (`None`) from an explicit `null`
/// (`Some(None)`). Plain `Option<Option<T>>` cannot: serde maps both to
/// `None`, so a partial update could not be told apart from a clear.
fn double_option<'de, T, D>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    T: serde::Deserialize<'de>,
    D: serde::Deserializer<'de>,
{
    serde::Deserialize::deserialize(deserializer).map(Some)
}
```

- [ ] **Step 4: Validate and apply in the handlers**

In both write handlers, reject a non-object value:

```rust
    if let Some(v) = input.extra_params.as_ref() {
        if !v.is_object() {
            return Err(ApiError::BadRequest("extra_params must be a JSON object".to_string()));
        }
    }
```

In `update_channel_model`, apply it with the absent/null distinction:

```rust
    if let Some(v) = input.extra_params {
        cm.extra_params = v;
    }
```

- [ ] **Step 5: Reload the registry after a write**

In `create_channel_model`, `create_channel_model_by_channel`,
`update_channel_model` and `delete_channel_model`, call
`state.registry.reload().await;` after the storage write succeeds, so the
change applies to the next request instead of the next 30-second refresh.

- [ ] **Step 6: Add the field to the bulk creation path**

In `crates/api/src/management/channels.rs`, `CreateChannelModelInput` gains
`extra_params: Option<serde_json::Value>`; the handler validates it the same
way and copies it onto the `ChannelModel` it builds.

- [ ] **Step 7: Run the tests to verify they pass**

Run: `cargo test -p llm-gateway-api --test test_channel_model_params`
Expected: PASS.

- [ ] **Step 8: Commit**

```bash
git add crates/api/src/management/channel_models.rs crates/api/src/management/channels.rs crates/api/tests/test_channel_model_params.rs crates/api/tests/common/mock_storage.rs
git commit -m "feat(api): let channel models carry request parameter overrides"
```

---

### Task 5: Admin UI

**Files:**
- Create: `web/src/lib/requestParams.ts`
- Create: `web/src/lib/requestParams.test.ts`
- Modify: `web/src/types/index.ts` (`ChannelModel`, `CreateChannelModelRequest`, `UpdateChannelModelRequest`)
- Modify: `web/src/pages/ProviderDetail.tsx` (the model modal, the model table)
- Modify: `web/src/i18n/en.json`, `web/src/i18n/zh.json`

**Interfaces:**
- Consumes: the API field `extra_params` (Task 4)
- Produces: `parseRequestParams(text: string): { ok: true; value: Record<string, unknown> | null } | { ok: false; error: string }` — parses the textarea content; an empty string yields `null` (clear the set), a JSON object yields the object, anything else yields an error.

- [ ] **Step 1: Write the failing test**

`web/src/lib/requestParams.test.ts`:

```ts
it('accepts a JSON object', ...)
it('treats an empty string as clearing the set', ...)
it('rejects malformed JSON', ...)
it('rejects a JSON array', ...)
```

- [ ] **Step 2: Run the test to verify it fails**

Run: `cd web && npx vitest run src/lib/requestParams.test.ts`
Expected: FAIL — the module does not exist.

- [ ] **Step 3: Implement the parser**

`web/src/lib/requestParams.ts` exports `parseRequestParams` with the
signature above: trim the text; empty → `{ ok: true, value: null }`;
`JSON.parse` → if the result is a plain object → `{ ok: true, value: it }`,
otherwise → `{ ok: false, error: 'notAnObject' }`; a parse failure →
`{ ok: false, error: 'invalidJson' }`.

- [ ] **Step 4: Run the test to verify it passes**

Run: `cd web && npx vitest run src/lib/requestParams.test.ts`
Expected: PASS.

- [ ] **Step 5: Wire it into the model modal**

In `web/src/pages/ProviderDetail.tsx`: the model modal gains a textarea
bound to a new `extraParams` state (initialised from
`cm.extra_params` as pretty-printed JSON, empty string when absent), a
validation error line shown when `parseRequestParams` fails, and the parsed
value sent as `extra_params` in both the create and the update request.
The model table shows a marker (a `Params` badge) on rows whose
`extra_params` is set.

Add the i18n keys (`en.json` and `zh.json`): the field label, the
placeholder, the validation errors (`invalidJson`, `notAnObject`), and the
table marker.

- [ ] **Step 6: Type-check and run the web tests**

Run: `cd web && npx tsc -b && npx vitest run`
Expected: no type errors, all tests pass.

- [ ] **Step 7: Commit**

```bash
git add web/src/lib/requestParams.ts web/src/lib/requestParams.test.ts web/src/types/index.ts web/src/pages/ProviderDetail.tsx web/src/i18n/en.json web/src/i18n/zh.json
git commit -m "feat(web): edit a channel model's request parameter overrides"
```

---

### Task 6: End-to-end proof

**Files:**
- Modify: `crates/api/tests/test_proxy_fallback.rs`

**Interfaces:**
- Consumes: everything above
- Produces: an integration test that asserts on the body the fake upstream received.

- [ ] **Step 1: Write the failing tests**

The fake upstream already records the model of every request it receives;
extend `RecordedRequest` with the raw body (`body: String`) so the test can
assert on the whole request.

```rust
#[tokio::test]
async fn the_override_reaches_the_upstream_instead_of_the_clients_value() {
    // The client sends {"model":"glm-5.1","thinking":{"type":"disabled"}};
    // the binding carries {"thinking":{"type":"adaptive"}}.
    // Assert on the body the upstream received:
    //   assert_eq!(received["thinking"], serde_json::json!({"type": "adaptive"}));
    // and that the client's value did not survive:
    //   assert_ne!(received["thinking"]["type"], serde_json::json!("disabled"));
}

#[tokio::test]
async fn the_override_also_applies_on_the_registry_cache_path() {
    // Same fixture, but the registry resolves the model from its cache
    // (the ResolvedChannel's model_overrides carry the set), so the
    // assertion above holds on the cache path too.
}
```

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cargo test -p llm-gateway-api --test test_proxy_fallback`
Expected: FAIL — the upstream still receives the client's `thinking: disabled`.

- [ ] **Step 3: Make them pass**

The fixture needs the binding to carry an override set (the `ChannelModel`
rows the fixture creates) and, for the cache-path test, a registry that
returns a `ResolvedChannel` whose `model_overrides` entry carries the same
set — the shape `do_reload` produces.

- [ ] **Step 4: Run the full suite**

Run: `cargo test --workspace --no-fail-fast`
Expected: every suite that does not need PostgreSQL passes. The
PostgreSQL-backed integration tests fail with a connection error in an
environment without a database — that is the pre-existing state of this
repository, not a regression.

- [ ] **Step 5: Commit**

```bash
git add crates/api/tests/test_proxy_fallback.rs
git commit -m "test(api): prove request parameter overrides reach the upstream"
```
