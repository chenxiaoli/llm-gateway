# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [1.9.7] - 2026-12-15

### Added
- The admin group menu gains an **All Usage** entry (`/admin/usage`) — a page that lists every usage record in the deployment and can be narrowed by key, user, channel, model and date range. The user's own `/console/usage` page is unchanged and keeps meaning "my usage". The key and user filters accept a name (suggested from the loaded lists) or a raw id, so a key or user beyond the first hundred — the list endpoints are paginated and the server caps a page at 100 — can still be filtered on.
- The usage API accepts a `channel_id` filter, honoured by the records list and by every summary endpoint, so the page's charts and its table always agree. A `(channel_id, created_at)` index backs it, matching the index the table already had per filter column.

## [1.9.6] - 2026-12-09

### Added
- `[nats] credentials_file` — authenticate the NATS connection with a credentials file (JWT + NKey seed) instead of a token. The v2 line has had this since v2.0.0; the 1.x line only supported `url` + `token`, so it could not connect to a NATS server that issues JWT credentials. When set, the credentials file takes precedence over `token`. `*.creds` and `nats.creds` are gitignored.

## [1.9.5] - 2026-12-07

### Added
- The admin usage list shows the API key's name instead of a truncated id, the same way the logs list now does. The name is resolved when the row is read — usage rows carry a foreign key to `api_keys`, so the key is always there to look up.

## [1.9.4] - 2026-12-07

### Added
- The admin logs list shows the API key's name instead of a truncated id, so an operator can tell which key made a request without looking the id up. The name is resolved by joining `api_keys` in the logs query — the same way the channel name already is. When the key has been deleted since the request, the id prefix is shown as before.

## [1.9.3] - 2026-12-03

### Fixed
- The admin "test channel" action no longer hangs on a stalled upstream. It built its HTTP client with `reqwest::Client::new()` — no timeout at all — and each request carried its own hardcoded 30-second timeout, so an upstream that never answered kept the admin request waiting forever. It now uses the configured `[upstream] timeout_secs`, and the error it reports names the root cause ("operation timed out") instead of reqwest's "error sending request for url (...)".
- The `/v1/responses/{id}` auxiliary endpoints (fetch or cancel a stored response) now use the configured `[upstream] timeout_secs` instead of a hardcoded 30 seconds.

### Changed
- The channel detail page's model dialogs (add and edit) now carry the request-parameter overrides, so a channel model can be given its override set in one place — instead of adding the model on the channel page and editing it again on the provider page.

## [1.9.2] - 2026-12-03

### Fixed
- Streaming responses are no longer truncated by the upstream timeout. The configured `[upstream] timeout_secs` was applied as reqwest's *total* request deadline — "from when the request starts connecting until the response body has finished" — so every generation longer than the timeout (30 s by default) was severed mid-flight while the client still received HTTP 200 and a half-written SSE body with no terminal event (Anthropic clients report "empty or malformed response"). A streaming request now uses a per-read deadline, which resets after every chunk, so a stream that keeps producing stays open for as long as it produces; a genuinely stalled upstream is still cut off. Buffered responses keep the total deadline — the whole response is one read, so there the total deadline is correct. When the upstream stream *is* severed, the gateway now emits an SSE `error` event and the audit row records 502 instead of a fake 200, so a client can tell "the generation failed" from "the generation finished" and the audit log reflects it. (issue #14)

### Removed
- The v2 (SaaS / multi-tenant) line is retired. v2 was released once (`v2.0.0`, 2026-07-07) and never deployed, and the multi-tenant machinery it carried — orgs, members, email invitations, platform-admin impersonation, per-org budgets and rate limits — is not part of the product: the gateway is self-hosted, one deployment per customer, and the site says so ("There is no SaaS, no hosted backend"). The v2 history is kept on the `archive/v2-saas` branch. Deployments still running a v2 image should move to v1.9.1 or later, which carries the whole 1.8.x line that v2.0.0 never had: per-key rate limits, per-channel provider routing, the configured upstream timeout, and the fixed model-fallback chain.

## [1.9.1] - 2026-11-28

### Fixed
- The 1.8.7–1.8.15 proxy work is now part of the 1.9.x line. It was developed on `release-1.x` in parallel with the 1.9.0 work and had never been merged into it, so a build of 1.9.0 was missing all of it: the per-key rate limit (`api_keys.rate_limit`) is enforced on the proxy path, the rate limiter's window expires, the provider is resolved per channel instead of once for the first candidate, the configured upstream timeout is applied, a model's channels are exhausted before the fallback chain is entered, the fallback chain continues past a 4xx, and the routing failures are audited.

## [1.9.0] - 2026-11-28

### Added
- OpenAI Responses API proxying. `POST /v1/responses` is proxied through a new `openai_responses` protocol variant, alongside the aux endpoints `GET /v1/responses/{id}`, `DELETE /v1/responses/{id}` and `POST /v1/responses/{id}/cancel`. Response ids returned by the upstream are captured into a new `response_mappings` table so a follow-up aux call can be routed to the same channel that produced the response.
- `PATCH /api/v1/admin/users/{id}/password` — an admin can reset the password of a managed user. The new password is validated for strength and re-hashed with bcrypt, and the target user's refresh token is cleared so previously issued sessions cannot mint new access tokens. Exposed in the Users page drawer as a "Change Password" action with a new-password / confirm modal.

### Changed
- Web console rebranded from TokenVis to tokenrouter, with a rebuilt landing page plus new Product, Features and Pricing pages on a shared marketing layout (header / footer / nav).
- `POST /v1/responses` no longer injects `stream_options.include_usage` — the Responses API rejects that parameter. Usage is parsed from the response payload instead, with saturating subtraction when the reported cache-read tokens exceed the input tokens.

### Fixed
- Routing failures no longer vanish from the audit log. A request that could not be routed (model not in the registry, no enabled channel, all channels circuit-broken, missing provider) returned an error before any audit task was dispatched, so a 404 left nothing to debug against. A routing-failure audit row is now written carrying the status, the requested model and the accumulated route attempts that explain *why* routing failed. It is dispatched only for the outermost call, after the model-fallback chain was given its chance, so fallback attempts do not produce duplicate rows.
- `GET /v1/models` now lists fallback aliases — models that have no channel of their own but are served by another model in the same fallback group of the calling key's fallback config. Such a model was previously invisible to clients, so it could not be requested at all even though the proxy would have served it.
- SSE error payloads that arrive without an `event: error` line (z.ai style `data: {"error":{"code":"1302",...}}`) are now detected and recorded as 502 instead of a fake 200.
- A fallback model that answers 4xx no longer ends the chain: the proxy continues with the next model in the fallback chain instead of returning that 4xx to the client.
- Aux-endpoint calls only reach a response mapping owned by the caller's key, preventing cross-tenant access. Upstream body read failures are propagated as 502 instead of silently returning an empty body.
## [1.8.15] - 2026-11-17

### Fixed
- An API key with a rate limit set could not be loaded at all. `api_keys.rate_limit` is a Postgres `INTEGER`, but the row was decoded into `Option<i64>`, which sqlx rejects ("mismatched types; Rust type `i64` is not compatible with SQL type `INT4`"). Every request with such a key failed with a 500 — and the limit itself was never enforced anyway. The column is now read at its native width and widened at the `ApiKey` boundary.
- The rate limiter's counters never expired. The window size was stored but never used, so a key that reached its limit stayed blocked until the gateway restarted. The counters now reset when their window is over.

### Changed
- The per-key rate limit (`api_keys.rate_limit`, RPM) is now enforced on the proxy path. It never was: the limiter was built and put into the app state, but nothing ever called it. Over the limit the request is rejected with `429` and a `Retry-After` header set to the configured rate-limit window (`[rate_limit] window_size_secs`). The limiter is in-memory and per gateway process, so the effective limit is `rate_limit × number of gateway replicas`.

## [1.8.14] - 2026-11-17

### Added
- The proxy integration tests now cover billing: the token counts of an OpenAI response (cache tokens excluded from the input count, as OpenAI includes them in `prompt_tokens`), of an Anthropic response (its `input_tokens` already exclude the cache), of a streamed response, the cost computed from the model's pricing policy, the markup ratio applied to that cost, the weighted token count, and the fact that a model without a pricing policy is not charged.
- Unit tests for the usage parsing (`crates/api/src/workers.rs`): OpenAI's cache handling, Anthropic's cache handling, streaming usage extraction, the per-token cost formula and the markup ratio.

## [1.8.13] - 2026-11-17

### Fixed
- A channel whose provider does not expose the endpoint for the requested protocol is now skipped with a readable error (`Provider 'p-1' has no 'anthropic' endpoint for channel 'c-1'`). The URL used to be built without a base, which failed later inside reqwest with `builder error (relative URL without a base)` — an error that says nothing about the cause. The channel is now recorded in the audit row's `routes` chain like any other unusable candidate.

### Added
- The proxy integration tests now cover the Anthropic protocol (`/v1/messages`): the request is forwarded to the upstream's `/v1/messages` endpoint with the gateway's credentials and the `anthropic-version` header, the audit row is marked as `anthropic`, and an Anthropic request for an unregistered model is served by the fallback chain.
- The proxy integration tests now cover the channel filters: a channel restricted to another user group is not used, a channel outside its availability window is not used, a disabled channel is not used, and a channel whose model binding is disabled is not used. The fake upstream now records the request path and headers, not just the model.

## [1.8.12] - 2026-11-17

### Added
- The proxy integration tests now cover the streaming (SSE) path: a streamed response is forwarded to the client and audited as a stream (with the accumulated events in the audit row), an SSE `error` event circuit-breaks the (channel, model) pair so the next request skips that channel, a stream whose upstream answers 5xx fails over to the next channel of the same model, and a stream whose every channel fails is served by the fallback chain. The fake upstream can now answer with `text/event-stream`.

## [1.8.11] - 2026-11-17

### Fixed
- The database routing path sent every candidate to the **first** channel's provider. When the in-memory channel registry had no entry for a model (a cache miss — right after startup, or for a model added a moment ago), the proxy resolved the provider once, from the first available channel, and reused its endpoints and credentials for every other channel. A model served by channels on two different providers therefore sent all of its requests — the fallback models included — to the first provider, with the first channel's API key. The provider is now resolved per channel.
- The configured upstream timeout (`[upstream] timeout_secs`) was never applied to the upstream request. A hanging upstream hung the request forever, and the fallback chain — which exists for exactly that case — never got a chance to run. The timeout is now applied to the upstream client.
- `audit_log.provider_id` now records the provider of the channel that actually served the request, instead of the provider of the first candidate.
- Connection errors now carry their root cause. reqwest's own message is only "error sending request for url (...)", which does not say whether the upstream refused the connection or the request timed out — two situations that need different reactions. The audit row now reads `Connection error on channel 'x': error sending request for url (...) (operation timed out)`.

### Added
- The proxy integration tests now cover the failover paths as well: 5xx failover between the channels of a model, 429 circuit breaking (the next request skips the rate-limited channel), connection errors, upstream timeouts, and the weighted routing of same-priority channels. Each channel gets its own fake upstream, so a test can make one channel fail while the other succeeds.

## [1.8.10] - 2026-11-17

### Added
- Integration tests for the model-fallback chain (`crates/api/tests/test_proxy_fallback.rs`). The proxy is now exercised end to end without PostgreSQL or NATS: the upstream is a real HTTP server on localhost, the storage is an in-memory double (`crates/api/tests/common/mock_storage.rs`), and the event publisher is a recorder. The tests pin down the routing order (every channel of the requested model first, then the fallback chain), the error the client receives when the chain fails, and that a request produces exactly one audit event carrying the whole chain.

### Changed
- `AppState.nats_publisher` is now an `Arc<dyn EventPublisher>` instead of an `Arc<NatsPublisher>`. Behaviour is unchanged — the gateway still publishes to NATS — but the proxy can be tested without a NATS server.

## [1.8.9] - 2026-11-17

### Changed
- An upstream 4xx no longer ends the request on the first channel that produces one. A 4xx means "this channel cannot serve this model", not "this model is unavailable": every channel of the requested model is now tried first, and only when they are all exhausted is the model considered unavailable and the fallback chain (if the key has one) entered. 1.8.8 entered the fallback chain on the first 4xx, skipping the remaining channels of the same model.
- When the requested model turns out to be unavailable and the fallback chain fails too, the client still receives the upstream's status code and body verbatim — but from the last 4xx attempt rather than the first, matching the "last error" convention the 5xx path already used.
- The audit row of a failed request now carries the request headers and the upstream's response headers (previously empty for the "all channels failed" path).

## [1.8.8] - 2026-11-17

### Fixed
- An upstream 4xx now triggers the model-fallback chain instead of ending the request. The upstream rejected the request (400, 401, 403, 404, 422, …) was treated as terminal: the error body was returned to the client immediately, the fallback chain never ran, and no other model could serve the request. When a fallback is configured for the key, the chain now runs first and the upstream 4xx is returned only if the whole chain fails too — which is what `docs/superpowers/specs/2026-04-27-model-fallback-design.md` has always specified ("If the request fails for any reason (model not found, no channels, upstream 5xx, upstream 4xx, connection error)"). The upstream error body and status code are still passed through to the client verbatim when the chain fails, so nothing changes for clients that read the upstream error.
- A fallback candidate that answers with an error status is now a failed attempt rather than a success. The first candidate to return 4xx/5xx used to end the chain and hand its error to the client; the chain now keeps walking through the remaining candidates in priority order and only the last failure surfaces.
- A fallback attempt no longer emits its own audit row. The audit row for a failed fallback attempt is now dispatched once, by whichever level of the chain ends up serving (or failing) the request, so a request that walks N candidates produces one row with the full chain in `routes` instead of one row per candidate.

## [1.8.7] - 2026-11-17

### Fixed
- Routing-level failures (unknown model, no enabled channel) now produce an **audit log row**. Previously those paths returned a bare 404 without dispatching an `AuditTask`, so nothing was written to `audit_logs` — and because the `routes` accumulator (which *did* contain every routing miss and every fallback attempt) was dropped along with the error, the model-fallback chain was completely invisible. The new row carries the full `routes` chain, so "the fallback chain did not fire" and "the fallback chain fired and every candidate failed" are now distinguishable in the admin Logs page.
- The model-fallback chain no longer fails silently. `try_model_fallback` now returns a structured report (skipped / which candidates failed) instead of `Option<Response>`. Every skip reason is logged at `info` instead of `debug` (the old `debug!` lines were invisible at the default log level, so a fallback config that was never bound to the API key looked exactly like a fallback config that was working), and the client-facing error message now carries the outcome: `Model 'glm-5.1' not found [fallback skipped: API key 'k1' has no model_fallback_id bound]` or `... [fallback tried: minimax-m3.1-flash → Model 'minimax-m3.1-flash' not found]`. The original message is kept as the prefix so existing client-side matching still works.
- The audit `routes` chain stays a pure attempt log: it lists what was actually tried, and nothing else — no synthetic "fallback skipped" / "fallback failed" entry is appended. An entry recorded while serving a fallback attempt now names the model the client originally asked for (`Model 'minimax-m3.1-flash' not in registry (fallback for 'glm-5.1')`), so the chain reads as a story: a chain that stops at the routing miss means the fallback chain was never entered.
- Fallback groups no longer lose their target models. `priorities` is positional (it pairs with `models` by index) and the candidate list was built with `models.iter().zip(priorities.iter())`; `zip` truncates to the shorter side, so a group whose `priorities` array was shorter than its `models` array silently dropped the trailing models — the fallback target could disappear with no error and no log line. Missing priorities now default to `index + 1` (tried after every explicitly prioritized model).
- Fallback group matching now trims whitespace around model names, on both sides. A config saved as `"glm-5.1 "` (trailing space) never matched the requested model, which disabled the whole chain. The admin UI now trims names on save; the backend trims on match for configs created through the Management API.
- The Model Fallbacks admin form no longer desynchronizes `models` and `priorities`. Empty model rows were filtered out of `models` but left in place in `priorities`, so every model after the gap was paired with the wrong priority. Both arrays are now filtered together.
- `audit_log.model_override_reason` now records `model_fallback` when the request was served by a different model than the client asked for (previously it always said `channel_mapping`, or nothing at all). `channel_mapping` is still used for channel-level upstream aliases.


## [1.8.6] - 2026-07-14

### Fixed
- `/api/v1/admin/logs` time filter (`since`/`until`) now accepts date-only `YYYY-MM-DD` input, not just RFC3339. The HTML `<input type="date">` picker (used by the Logs page) produces `YYYY-MM-DD`; the deserializer previously called `DateTime::parse_from_rfc3339` which rejected this with "Failed to deserialize query string: premature end of input" — a bug that predated v1.8.5 but was masked by the more dramatic postgres type-binding error fixed in v1.8.5. The deserializer is now split into `deserialize_since_opt` (date-only → UTC midnight) and `deserialize_until_opt` (date-only → end-of-day UTC) so the existing SQL `created_at <= $N` comparison includes all logs from the `until` date. RFC3339 inputs are still passed through unchanged. Same fix applies to `UsageFilter`.

## [1.8.5] - 2026-07-13

### Fixed
- `/api/v1/admin/logs` time filter (`since`/`until`) no longer returns 400 with `operator does not exist: timestamp with time zone >= text`. `query_logs_paginated` was binding `since`/`until` as RFC3339 strings via a homogeneous `Vec<String>`, so sqlx sent them as postgres `text` and the `audit_logs.created_at >= $N` comparison failed. The filter values are now bound as typed `DateTime<Utc>` (matching the `query_usage_paginated` pattern), so postgres receives `timestamptz`.

## [1.8.4] - 2026-07-04

### Changed
- `proxy_inner` split: once-only work (auth via `get_key_by_hash`, balance check via `get_account_by_user_id`, user role via `get_user`, body parse, `request_id` generation) now runs in `proxy_inner` proper, which is not recursive. Routing, failover, fallback, and audit dispatch live in a new `proxy_route_and_forward` which is safe to recurse into. `try_model_fallback` now recurses into `proxy_route_and_forward` instead of `proxy_inner`.

### Fixed
- Each fallback attempt no longer re-runs `get_key_by_hash`, `get_account_by_user_id`, and `get_user`. A request that fans out across N fallback models used to make (N+1)× auth/balance/role DB calls; now it is 1× each per HTTP request.
- `audit_log.routes` now records the full fallback chain in a single row. Previously each `proxy_route_and_forward` call had its own local `routes` Vec, and silent early-returns (model not in registry, no enabled channels) recorded nothing — a request that fell back across N models produced either one row whose `routes` contained only the last fallback's channel attempts, or N partial rows. The `routes` Vec is now threaded through the recursion via `&mut`, silent exits push pseudo `RouteAttempt` entries (so e.g. "no enabled channels" is visible), and the all-channels-failed dispatch is gated by `fallback_depth == 0` so deeper fallback attempts don't produce duplicate rows.
- `RouteAttempt` now carries a `provider_id` field (populated for every real upstream attempt, empty string for pseudo entries that mark silent routing exits).

### Removed
- The `client_model: Option<String>` parameter on `proxy_inner` (added in 1.8.3 as a band-aid) is gone. `client_requested_model` is now a `String` threaded from `proxy_inner`.

## [1.8.3] - 2026-07-04

### Fixed
- `audit_log.original_model` was still wrong when a request hit the model-fallback path. The 1.8.2 fix captured `model_name` after `try_model_fallback` had rewritten the body's `model` field, so fallback-resolved requests recorded the substituted model under `original_model`. The proxy now threads an explicit `client_model: Option<String>` parameter through `proxy_inner`: HTTP handlers pass `None` (the body is unmodified and `model_name` is the client's verbatim request), and `try_model_fallback` passes `Some(original_model)` into the recursive call so fallback substitution doesn't poison the audit record. Verified live: a client request for an unmapped model that fell back to `glm-5.1` now correctly records `original_model=<client's model>`, `model_name=glm-5.1`.

## [1.8.2] - 2026-07-03

### Fixed
- `audit_log.original_model` was effectively `NULL` for every real request despite being declared in 1.8.0. The proxy captured the client's request model in an unused underscore-prefixed variable and then reassigned `model_name` to the channel's canonical name on the next line; the audit task picked up `model_name` (now the channel's name) under the label `original_model` only when an upstream mapping existed. The field is now always populated with the client's original request.

### Changed
- `/admin/logs` table replaces the `Input` and `Output` token columns with an `Original Model` column showing the client-requested model directly. When the client-requested model differs from the routed channel model, the cell renders `original → channel` (with the channel model in primary color) so the override is visible at a glance. Token counts are still available in the log-detail drawer.

## [1.8.1] - 2026-07-03

### Fixed
- `GET /api/v1/admin/logs/{id}` returned 500 with `"no column found for name: routes"` because the `get_log` SELECT in `crates/storage/src/postgres.rs` was not updated alongside `get_audit_by_request_id` in v1.8.0. The `routes` column is now read on both code paths.

## [1.8.0] - 2026-07-01

### Changed (BREAKING for custom SQL on audit_logs)
- One audit row per **client request** instead of per upstream attempt. A request that fans out across N channels via failover produces one row whose new `routes` JSONB array contains all N attempts. The previous per-attempt row design (added in 1.7.2) is gone.
- Top-level `audit_logs.model_name`, `channel_id`, `channel_name`, `status_code`, `request_body`, `response_body`, `input_tokens`, `output_tokens`, `latency_ms` now reflect the **final** attempt (success, or last failure if all routes failed). Use the `routes` array to inspect the full attempt history.
- Previously, the all-failed case (every channel returned an error) produced no audit row at all. It now produces exactly one row with `routes` containing every attempt.

### Added
- `audit_logs.routes` JSONB column. Each entry has: `model`, `channel_id`, `channel_name`, `status_code` (0 = connection error), `error_message`, `latency_ms`, `started_at`.
- New `/admin/logs` "Routes" column with click-to-expand modal showing each attempt's model, channel, status, latency, started-at, and error message. Status is color-coded (green/amber/red) and `CONN` indicates a connection error.
- `AuditEvent.routes` field on the NATS audit event (with `#[serde(default)]` for forward/backward compatibility with the 1.7.x worker during rolling deploys).
- Null-byte (U+0000 / U+FFFD) sanitization in `routes[*].error_message` (parity with the 1.7.2 `response_body` fix).

## [1.7.2] - 2026-06-24

### Fixed
- Audit log now records every upstream attempt, including 5xx server errors and connection failures. Previously only successful and 4xx responses were audited, so a single client request that fanned out across multiple upstream channels via failover would leave failures invisible. One client request may now produce multiple audit rows sharing the same `request_id`, one per upstream attempt.
- `AuditLogger::log_request` now sanitizes U+0000 and U+FFFD characters from the response body before writing to Postgres. The audit-worker was Nak-retrying legacy events containing null bytes indefinitely because Postgres TEXT columns reject U+0000.

### Added
- Users admin page now shows a `Group` column. Backend already returned `user.group_name` since 1.7.0; this exposes it in the table (was previously drawer-only).

## [1.7.1] - 2026-06-24

### Fixed
- `GET /api/v1/admin/groups` now returns a paginated response (`{ items, total, page, page_size }`) matching the spec and the `list_users` pattern. The previous raw-array response caused the Groups admin page to crash with `groups.map is not a function` when the response object was treated as an array.

## [1.7.0] - 2026-06-24

### Added
- User and channel groups for access control. Admins can create groups and assign users and channels. A user in group X can only access channels in group X (or channels with no group). Users with no group remain unrestricted.
- New `Groups` admin page and `/api/v1/admin/groups` CRUD endpoints.

### Changed
- `channels.group` column refactored from free-form TEXT to `channels.group_id` foreign key to a new `groups` table. Existing channel-group values are migrated automatically.
- `Channel` API responses use `group_id` and `group_name` (replaces `group`).
- `User` API responses include `group_id` and `group_name`.
- Routing now filters candidate channels by the requesting user's group (admin role bypasses).

## [1.6.2] - 2026-06-24

### Fixed
- Registration and login failures now surface the actual backend error message (e.g. "Username already exists", "Account locked") instead of always showing the generic i18n fallback. Two-layer fix: `authStore` re-throws the original Axios error instead of wrapping it in a generic `Error`, and `getErrorMessage` now reads the correct path (`data.error.message`) matching the backend's `{ error: { message, type } }` shape. As a side effect, all other error toasts that use the shared helper (model fallbacks, accounts, pricing, models, channel models, change password) also show real reasons instead of generic fallbacks.

## [1.6.1] - 2026-06-24

### Fixed
- Settings page About tab test: replace stale `/GitHub/i` assertion (GitHub link card was removed in v1.6.0) with section-title check on "GATEWAY INFORMATION"

## [1.6.0] - 2026-06-24

### Changed
- Rebrand frontend UI from "LLM Gateway" to "TokenVis" across home/docs/login/register headers, console sidebar and footer, browser tab title, and the brand logo mark
- Remove open-source references from UI: GitHub links in home, settings, and sidebar; "Open Source" footer text; "Star on GitHub" CTA

## [1.5.2] - 2026-06-04

### Changed
- Docker Compose: use `:${IMAGE_TAG:-latest}` image tag (was hardcoded `:develop`) and relative `./config.toml` volume path (was absolute `/opt/dev/...`)

## [1.5.1] - 2026-05-29

### Fixed
- Remove duplicate language toggle button from landing page header

## [1.5.0] - 2026-05-28

### Added
- Documentation site (`/docs`) with bilingual (Chinese/English) support, route-based language switching, and MDX content rendering
- Language toggle on landing page header
- Midnight-crossing time range support for channel available hours (e.g. 00:00–09:00 UTC+8)

### Fixed
- Handle midnight-crossing available hours in both backend routing and frontend status indicator — ranges where start > end now use OR logic instead of AND
- Add missing circuit breaker trait methods to MockChannelRegistry for test compilation

## [1.4.7] - 2026-05-27

### Added
- Channel-model level circuit breaker: 429/SSE error disables specific (channel, model) combination in memory, not entire channel. Immediate effect, auto-recovery via `Instant` expiry
- Optional token authentication for NATS connections (`[nats] token = "..."` in config.toml)
- Audit logging for upstream 429 rate limit responses
- Timezone-aware available hours: display and edit in browser timezone with utility functions and tests

### Changed
- Usage worker skips recording when cost is 0 (reduces noise for free requests)

### Fixed
- Filter forwarded headers (`x-forwarded-*`, `content-type`, `sec-*`, etc.) to prevent duplicate headers causing upstream 400 errors
- Handle `hour12: false` returning 24 at midnight in available hours check
- Use plain local time for new available hours slot defaults, convert in useEffect

## [1.4.6] - 2026-05-23

### Fixed
- Remove broken chart-render unit test (SVG rendering not supported in jsdom)

## [1.4.5] - 2026-05-23

### Added
- Request ID column on /console/usage table (first 8 chars) with copy-to-clipboard button
- Request ID column on /admin/logs table (first 8 chars) with copy-to-clipboard button
- Request ID exact-match filter on /admin/logs page
- Shared `CopyButton` UI component with visual feedback (copy → check icon toggle)
- i18n keys for request ID labels and copy toast (English + Chinese)

### Changed
- `request_id` included in usage API response (`UsageRecordResponse`)
- `request_id` fields in `UsageRecord`, `PgUsageRow`, `UsageRecordResponse` changed to `Option<String>` for legacy data compatibility

### Fixed
- Backend logs query supports filtering by `request_id` (exact match via `WHERE request_id = $1`)
- `CopyButton` uses project `cn()` utility for className composition

## [1.4.4] - 2026-05-21

### Added
- SSE error auto-recovery: when upstream returns `event: error` in SSE stream, channel is automatically disabled until recovery time
- `disabled_until` column on channels table with `disable_channel_until()` storage method
- `parse_recovery_timestamp()` extracts reset time from error messages (supports Chinese pattern `将在 YYYY-MM-DD HH:MM:SS 重置` and ISO 8601)
- ChannelRegistry skips channels where `disabled_until > now()` during reload

### Changed
- `SseAuditParams` now includes `disable_duration_secs` (default 5 minutes)
- Added `regex-lite` dependency for timestamp parsing

### Fixed
- All channel SELECT queries now include `disabled_until` column
- `Channel` struct initialization in management API includes new `disabled_until` field

## [1.4.3] - 2026-05-17

### Added
- Daily usage chart respects browser timezone — frontend sends IANA timezone (e.g. `Asia/Shanghai`), SQL groups by local date via `AT TIME ZONE`

### Fixed
- Daily usage chart date grouping uses explicit `AT TIME ZONE` instead of relying on PostgreSQL session timezone
- Backfill script parses JSONB config field from string to dict (psycopg2 returns JSONB as str)

## [1.4.2] - 2026-05-17

### Changed
- `usage_records.pricing_policy` now stores the complete PricingPolicy object (id, name, billing_type, config) instead of only the config JSON — historical usage data is self-contained for cost analysis

### Fixed
- Channel test handlers updated for `ChannelTestResult[]` API return type (was accessing `.success` on array)

### Added
- Python backfill script (`scripts/backfill_pricing_policy.py`) to populate pricing_policy and weighted_tokens for existing rows

## [1.4.0] - 2026-05-17

### Added
- OpenAI `/v1/responses` transparent proxy endpoint (passes requests through to upstream provider)
- Daily token usage line chart on dashboard with 7/30 day toggle (weighted tokens, theme-aware colors)
- `pricing_policy` and `weighted_tokens` columns on usage records (migration, types, API, storage)
- `calculate_weighted_tokens` function in billing crate for normalized token cost calculation
- `GET /usage/daily` endpoint aggregating daily token counts with all token type breakdowns

### Fixed
- Channel test SSE mode detects `error` in SSE data lines (not just event type)
- Channel test endpoint iteration compile error
- Strip `/v1` prefix for all OpenAI protocol endpoints (prevents doubled paths)
- Preserve `/v1` prefix for non-chat-completions OpenAI endpoints
- Daily usage chart rendering — replaced ResponsiveContainer with explicit dimensions for reliable display

## [1.3.20] - 2026-05-15

### Added
- Channel test supports SSE mode (`stream` query parameter) with streaming request and SSE preview

## [1.3.19] - 2026-05-15

### Fixed
- Channel test detects top-level `error` field in HTTP 200 JSON responses and marks as failed
- Channel test detail shows in Modal instead of inline

### Added
- Channel filter on `/admin/logs` audit log page
- `response_data` field in `ChannelTestResult` returned from backend
- Test result detail in Modal with latency, model, error, and formatted JSON response body

## [1.3.18] - 2026-05-14

### Fixed
- Cache-miss routing path now checks channel available_hours — channels outside scheduled hours trigger model fallback instead of being selected as candidates
- Model fallback triggers correctly when all channels for the primary model are outside their available hours

### Added
- Enable/disable toggle button on channel rows in admin Channels page (replaces static ACTIVE/OFF badge)

## [1.3.17] - 2026-05-13

### Fixed
- Model fallback now logs the specific reason when skipped (missing config on key, config not found in DB, no matching group, body parse failure) instead of silently returning None

## [1.3.16] - 2026-05-13

### Fixed
- Resolve duplicate migration version `20260508000000` causing CI test failures (renamed `drop_account_currency` to `20260509000000`)

## [1.3.15] - 2026-05-13

### Fixed
- Model fallback no longer causes infinite recursion when both models in a fallback group fail (was stack overflowing via A→B→A→B→… loop)

## [1.3.14] - 2026-05-10

### Fixed
- Usage page (`/console/usage`) now always filters by current logged-in user (admins previously saw all users' data)
- Key filter on usage page now works correctly alongside user filter (was ignored due to `else if` logic)
- Added index on `usage_records(user_id, created_at)` for query performance

## [1.3.13] - 2026-05-08

### Added
- Multi-currency display support (USD/CNY) as a system-level setting
- Currency selector in Settings > General for admins
- `currency` field in `/auth/config` and settings API responses
- Frontend currency store (Zustand) with symbol-aware formatting across all pages

### Changed
- Removed per-account `currency` field in favor of global system currency
- All monetary amounts now display using the configured currency symbol

## [1.3.12] - 2026-05-07

### Added
- Retry next available channel when upstream returns 429 rate limit

## [1.3.11] - 2026-05-05

### Fixed
- NATS stream pending messages now shows stream message count when no consumers exist (was incorrectly 0)

## [1.3.10] - 2026-05-05

### Fixed
- Channel test now uses the same URL construction logic as proxy, fixing 404 on providers with non-standard version segments (e.g. /v4)

## [1.3.9] - 2026-05-05

### Changed
- Refactor integration tests to use `sqlx::test` pattern with per-test isolated databases

## [1.3.4] - 2026-05-05

### Added
- NATS stream status pills on admin dashboard showing USAGE and AUDIT pending message counts

## [1.3.3] - 2026-05-05

### Changed
- Remove estimated pending bytes from NATS stream status, keep only exact pending message count

## [1.3.2] - 2026-05-05

### Added
- Show pending message size (estimated bytes) alongside pending count in NATS stream status

## [1.3.1] - 2026-05-05

### Added
- Show unconsumed (pending) message count in NATS stream status cards

## [1.3.0] - 2026-05-04

### Added
- Channel group field for logical grouping of channels (backend migration, API, frontend forms/display)
- Per-endpoint test buttons on channel detail page with Anthropic protocol support
- NATS JetStream status endpoint (`GET /api/v1/admin/nats/status`) showing real-time stream stats
- NATS stream status cards in Settings System tab (messages, size, consumers, retention)

## [1.2.2] - 2026-05-05

### Fixed
- OpenAI-compatible providers with versioned base URLs (e.g. `/v4`, `/v1`) no longer produce doubled paths
- Anthropic-compatible providers on non-standard hosts correctly append `/v1/messages`

## [1.2.1] - 2026-05-05

### Fixed
- Show API key ID on audit log table rows and detail drawer
- Fix Register test placeholder capitalization after i18n migration

## [1.2.0] - 2026-05-04

### Added
- Per-request balance deduction replaces batch settlement — usage worker deducts immediately after recording each request
- Shared `request_id` across `usage_records`, `audit_logs`, and `transactions` for 1:1:1 traceability
- `GET /api/v1/admin/requests/:request_id` endpoint to look up usage record, audit log, and transaction by request_id
- Frontend transaction drill-down — click a debit transaction to see usage details (model, tokens, cost, latency)
- Gateway auto-injects `stream_options: { include_usage: true }` for OpenAI streaming requests missing the field

### Changed
- Batch settlement worker (`crates/api/src/settlement.rs`) removed — no more 60s interval aggregation

### Fixed
- OpenAI-compatible streaming requests without `stream_options` in the body no longer silently skip billing

## [1.1.0] - 2026-05-03

### Added
- Frontend internationalization (i18n) with English and Simplified Chinese support
- Language toggle (Globe icon) in sidebar header — instant switch, persists to localStorage
- Browser language auto-detection (falls back to English)
- 850 translation keys across 25 sections covering all pages, components, hooks, and toast messages
- `react-i18next` + `i18next` with bundled JSON translation files

### Changed
- **SQLite removed** — PostgreSQL is now the only database driver
- NATS JetStream is required (no mpsc fallback) — gateway fails to start without `[nats]` config
- NATS streams renamed from `GATEWAY_*` to `LLM_GATEWAY_*` (`LLM_GATEWAY_USAGE`, `LLM_GATEWAY_AUDIT`)
- Audit and usage workers extracted into independent binaries (`llm-gateway-usage-worker`, `llm-gateway-audit-worker`)
- Docker builds now produce 3 binaries with `entrypoint` override for worker services
- Production docker-compose includes NATS service with JetStream
- Integration tests use PostgreSQL service container instead of SQLite

### Fixed
- ResolveJsonModule added to tsconfig for JSON imports
- ConfirmDialog i18n defaults resolve at render time (not module load)
- Test render helper imports i18n for component test compatibility

## [1.0.0] - 2026-05-03

### Added
- NATS JetStream integration for decoupled audit and usage event processing
- `nats-publisher` crate with `UsageEvent` and `AuditEvent` types, stream management, and push consumers
- Two separate JetStream streams: `GATEWAY_USAGE` (7d retention) and `GATEWAY_AUDIT` (30d retention)
- In-process NATS consumers write to DB; external consumers can attach independently
- Backward compatible — when `[nats]` config is absent, falls back to in-process mpsc channel
- Console Models page — read-only model listing for all authenticated users with search, pricing display (per_token and context_tiered)
- `GET /api/v1/user/models` endpoint for console model data
- Channel Test button on admin Channels page — tests upstream connectivity with inline status feedback
- `POST /api/v1/admin/channels/{id}/test` endpoint for channel testing

### Fixed
- Normalize request model name to database canonical form for consistent usage/audit records
- Console Models page only shows live (available) models
- Price conversion (subunits → USD) for all billing types on console model cards
- Channel test endpoint upstream URL missing /v1 prefix
- Removed /v1 from seed provider endpoints to prevent URL path doubling

## [0.14.1] - 2026-05-03

### Fixed
- Normalize request model name to database canonical form for consistent usage/audit records regardless of request casing
- Console Models page now only shows live (available) models
- Add context_tiered pricing display with tier-by-tier breakdown on model cards
- Fix price conversion (subunits → USD) for all billing types on console model cards
- Channel test endpoint upstream URL was missing /v1 prefix
- Removed /v1 from seed provider endpoints to prevent URL path doubling

## [0.14.0] - 2026-05-03

### Added
- Console Models page — read-only model listing visible to all authenticated users, showing name, type, pricing, and availability status
- `GET /api/v1/user/models` endpoint for console model data (admin-only details excluded)
- Channel Test button on admin Channels page — sends a minimal chat completion request through the channel's upstream provider and reports success/failure with latency
- `POST /api/v1/admin/channels/{id}/test` endpoint for channel connectivity testing
- `ChannelTestResult` type (backend + frontend)

### Fixed
- Channel test endpoint upstream URL was missing `/v1` prefix, causing 404 errors on OpenAI-compatible providers
- Removed `/v1` from seed provider endpoints (OpenAI, MiniMax, Alibaba) to prevent URL path doubling
- Console Models page now handles non-array API responses gracefully

## [0.13.5] - 2026-05-02

### Fixed
- `apiClient` (used by keys, model-fallbacks, usage, accounts) was not attaching Bearer token to requests — all non-`/admin/*` authenticated endpoints returned 401

## [0.13.4] - 2026-05-02

### Fixed
- Channel usage summary query now groups by both `channel_id` and channel name (PostgreSQL GROUP BY requirement)

## [0.13.3] - 2026-05-02

### Fixed
- Add placeholder migration for `20260424000000` — fixes `VersionMissing` crash on startup for databases that already had this migration applied

## [0.13.2] - 2026-05-02

### Added
- `created_by` column on channels table — tracks which admin user created each channel
- `created_by` field in channel API responses

## [0.13.1] - 2026-05-02

### Added
- Channel usage summary API endpoint (`GET /api/v1/usage/channel-summary`) — server-side aggregation of usage_records by channel_id with channel names
- `ChannelUsageSummaryRecord` storage type and `query_channel_usage_summary` method for SQLite and PostgreSQL
- Frontend `useChannelUsageSummary` hook and API client

### Changed
- Admin dashboard channel usage section now uses server-side aggregation instead of client-side aggregation from 200 audit log entries

## [0.13.0] - 2026-05-02

### Added
- Admin dashboard — system status, metrics, top models, channel usage breakdown, recent requests
- Provider models management — add/edit/remove models per provider via modals (pricing policy, upstream name)
- `PUT /api/v1/admin/providers/{id}/models` endpoint for updating provider model assignments
- Pricing policy column in provider_models table (migration: `20260505000000_provider_models_pricing`)
- Channel usage section on admin dashboard showing per-channel request distribution, latency, and error rate
- Dashboard nav item in admin sidebar

### Changed
- Provider cards now show models as clickable badges (click to edit) with pricing indicator dots
- ChannelDetail crash on non-array API responses fixed with `Array.isArray()` guard

## [0.12.0] - 2026-05-02

### Added
- Provider models catalog — new `provider_models` table records which models each provider supports
- Model dropdown in "Add Channel Model" modal now filters by channel's provider
- Upstream model name auto-filled from provider catalog when selecting a model
- `GET /api/v1/admin/providers/{id}/models` endpoint for provider's model catalog
- Seed data populates provider_models for all built-in providers

## [0.11.0] - 2026-05-01

### Added
- Weighted round-robin channel routing — channels at the same priority tier distribute traffic proportionally by weight (default 100)
- Weight configuration on channel create/edit forms
- Weight display on channel list and detail pages

## [0.10.7] - 2026-05-01

### Added
- Real-time availability indicator on channel list page — shows "Available" (green) or "Outside Hours" (gray) based on current UTC time against channel schedule

## [0.10.6] - 2026-05-01

### Fixed
- Channel list API now includes `available_hours` in response (was missing from `ChannelWithModels`, causing list to always show "24/7")
- Improved model badge and day abbreviation font sizes on channel list page for readability

## [0.10.5] - 2026-05-01

### Fixed
- Channel list page now shows detailed available hours (time ranges and days) instead of schedule count

## [0.10.4] - 2026-05-01

### Added
- Show available hours indicator on channel list page (schedule count or 24/7)

## [0.10.3] - 2026-05-01

### Added
- Show channel name on audit log list page and detail drawer (LEFT JOIN channels instead of showing truncated UUIDs)

### Fixed
- Model card pricing now correctly converts from subunits to USD
- Channel detail page refreshes after editing available hours

## [0.10.2] - 2026-05-01

### Fixed
- Home page curl example now correctly displays full URL with configured server host

## [0.10.1] - 2026-05-01

### Fixed
- Validate database driver at startup — unknown values now fail with clear error instead of silently falling back to SQLite
- About tab no longer hardcodes "SQLite", reads actual driver from config

## [0.10.0] - 2026-05-01

### Added
- Channel Available Hours — restrict channels to specific days and time ranges (UTC), with routing automatically filtering out channels outside their scheduled hours
- Frontend Available Hours card on Channel Detail page with day toggles and time inputs

### Fixed
- Clear schedule now works correctly (send `[]` to clear — `Option<Option<Vec<TimeSlot>>>` bug fixed to single Option)

## [0.9.7] - 2026-04-30

### Fixed
- Seed pricing policies deserialization — camelCase JSON keys now match `#[serde(rename_all = "camelCase")]`
- Pricing policy seeding decoupled from model seeding (independent table check)
- Reduced seed pricing policies to glm-5.1, minimax-m2.7, minimax-m2.7-highspeed only

## [0.9.6] - 2026-04-30

### Fixed
- Seed models loaded independently from providers (N:N model-provider architecture)

## [0.9.5] - 2026-04-30

### Fixed
- Version passed explicitly via build arg in Dockerfile
- Settings test updated for version-agnostic matching

## [0.9.4] - 2026-04-30

### Added
- Monetary integer subunits — all money values stored as integer microdollars (1 USD = 1,000,000 units) to eliminate floating-point errors
- `money` module with `usd_to_units` / `units_to_usd` / `bps_to_ratio` / `ratio_to_bps` conversion helpers
- SQLite and PostgreSQL migrations to convert existing monetary columns to INTEGER/BIGINT
- API boundary conversion: management handlers accept/return USD floats, storage layer uses i64 integers
- Billing, settlement, and workers updated to integer arithmetic throughout

### Fixed
- PostgreSQL type compatibility (BIGINT for SUM aggregates, TIMESTAMPTZ for timestamps)
- PostgreSQL migrations made idempotent for existing databases
- Context-tiered billing support in frontend pricing display

## [0.9.3] - 2026-04-29

### Fixed
- Quote reserved keyword `window` in PostgreSQL rate_limit_counters query

## [0.9.2] - 2026-04-29

### Fixed
- Correct PostgreSQL 18 data path in production docker-compose
- Use list form for `depends_on` in docker-compose

## [0.9.1] - 2026-04-29

### Fixed
- Add version field to all docker-compose files

## [0.9.0] - 2026-04-29

### Added
- Cache creation pricing support
- Key prefix display in API key list
- Sidebar improvements and font switch (Outfit + JetBrains Mono)

## [0.8.3] - 2026-04-28

### Changed
- Redesigned Audit Logs page with consistent design patterns: animated header, section cards, improved filter bar with active count badge, proper table styling, and detail drawer with structured sections

## [0.8.2] - 2026-04-28

### Added
- Admin Settings page rebuilt with tabbed layout (General, Security & Audit, System Info, About)
- System Info tab showing infrastructure configuration reference
- About tab with version and GitHub link

### Fixed
- Version display showing "vv0.8.0" instead of "v0.8.0" in sidebar, header footer, home page, and settings

## [0.8.0] - 2026-04-27

### Added
- `user_id` column on `usage_records` and `audit_logs` tables (denormalized from `api_keys.created_by`)
- Account balance card on Dashboard with low-balance warning
- User-scoped audit log queries (non-admin users can now view their own logs)
- `query_usage_cost_by_user` storage method for efficient settlement

### Changed
- Usage API (`/api/v1/usage`, `/api/v1/usage/summary`) now properly scopes data to the current user for non-admin requests (was returning all users' data)
- Settlement worker replaced N+1 key-lookup loop with single `GROUP BY user_id` query
- Usage page key filter dropdown now only shows keys belonging to the current user

## [0.7.0] - 2026-04-27

### Added
- Runtime database driver selection (PostgreSQL or SQLite via `config.toml`)
- Docker image build and push on CI release (GHCR with semver tags)
- Production docker-compose with PostgreSQL 18
- `useReducedMotion` hook — respects `prefers-reduced-motion` system preference
- Global CSS reduced-motion media query
- GLM seed data with Anthropic and OpenAI endpoint URLs
- Keyboard navigation and focus-visible rings on model cards

### Changed
- **Home page redesign**: fixed nav, value-driven hero, 3-step flow, terminal-style quick start, CTA section
- **Dashboard redesign**: animated metric cards, server-side usage summary (replaces client-side aggregation), loading skeletons, status pills
- **Models page**: active card redesign — clean neutral styling, emerald status badge, clickable cards with keyboard support, form label accessibility
- Body text across Home/Dashboard/Models bumped to 16px for readability

### Fixed
- PostgreSQL storage module synced with current data model (removed stale fields)
- Removed background glow animations that bypassed reduced-motion

## [0.6.1] - 2026-04-26

### Fixed
- Update EndpointsEditor test to expect `default` as first protocol

## [0.6.0] - 2026-04-26

### Added
- Provider proxy URL — route upstream requests through configurable HTTP proxy (`proxy_url` field on providers)
- Audit log detail endpoint (`GET /api/v1/admin/logs/{id}`) for fetching full request/response bodies on demand
- Git flow workflow documented in CLAUDE.md

### Changed
- Audit log list API now returns `AuditLogSummary` (excludes `request_body` and `response_body`) for performance
- EndpointsEditor protocol options: `default`, `openai`, `anthropic` (removed azure, google, custom)
- Token storage normalized across protocols (see CLAUDE.md "Token Storage Convention")

### Fixed
- Return `ProviderWithEndpoints` from create/update provider handlers (endpoints were blank after save)
- Add `default` endpoint key to provider forms
- Proxy `/v1` routes in Vite dev server
- SQLite compatibility and font scaling improvements

## [0.5.1] - 2026-04-24

### Fixed
- Use `type` column name in transactions SQL for SQLite compat

## [0.5.0] - 2026-04-22

### Added
- Initial release with OpenAI and Anthropic compatible endpoints
- API key management, provider/channel configuration, billing, rate limiting
- React frontend with dashboard, logs, usage tracking
## [1.3.8] - 2026-05-05

### Fixed
- Fix compilation errors in integration tests (stale AppState fields)

## [1.3.7] - 2026-05-05

### Changed
- Language switch now shows current language code (EN/中) instead of bare icon

## [1.3.6] - 2026-05-05

### Fixed
- Admin pages no longer redirect to console dashboard on page refresh

## [1.3.5] - 2026-05-05

### Fixed
- Move NATS status pills from user dashboard to admin dashboard
