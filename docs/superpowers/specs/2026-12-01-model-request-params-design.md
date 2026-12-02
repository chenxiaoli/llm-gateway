# Per-Model Request Parameter Overrides — Design

## Goal

Let a channel's model binding declare request-body parameters that the
upstream requires, so the gateway can absorb provider quirks instead of
letting the client fail.

The driving case: `minimax-m3.1-flash` (provider `minimax`) answers `400`
unless `thinking` is `adaptive`. Clients — agents like Claude Code — routinely
send `thinking: disabled` for models they believe are non-reasoning, so the
request dies at the upstream with an error the client cannot act on. The same
applies under the Anthropic-compatible protocol.

The gateway must therefore be able to say "for this upstream model, this
parameter is always this value", and rewrite the request on the way out.

## Goals

- A channel-model binding can carry a set of request-body overrides.
- The gateway applies them to the upstream request, replacing whatever the
  client sent, for every protocol.
- The override is visible: the gateway logs which keys it replaced.
- An operator can set it from the admin UI, next to the other per-model
  settings, and the API accepts it as structured JSON.

## Non-goals

- **Protocol-specific overrides.** The override set applies to every
  protocol the channel serves. A provider whose OpenAI-compatible and
  Responses endpoints take different parameter names (Qwen: `enable_thinking`
  vs `reasoning.effort`) cannot be expressed yet. The merge lives in
  `prepare_upstream_body`, so adding a per-protocol bucket later is a
  contained change.
- **Semantic thinking configuration.** The gateway does not model "thinking
  mode / effort / budget" as a concept. It moves the exact JSON the upstream
  wants; it does not translate between dialects.
- **Rewriting responses.** `reasoning_split` and friends change how the
  upstream formats its answer; the gateway forwards bytes and does not parse
  or reshape them.
- **Validating the client's request against the upstream's rules.** The
  gateway rewrites, it does not reject locally. (An adapter that rejects
  impossible combinations locally is a good idea; it is not this change.)

## Anti-goals

- A request that reaches the upstream without the configured parameters. If
  the override set fails to apply, the upstream 400s and the symptom looks
  exactly like the bug this change fixes — so the merge must be covered by a
  test that asserts on the body the upstream actually received.
- A configuration that changes the client's request for models that do not
  need it. The override set is per binding and empty by default.
- A malformed override set breaking requests. It is ignored, logged, and the
  request goes out unmodified.
- The audit row showing what the upstream received instead of what the
  client sent. `request_body` keeps recording the client's body.

## Constraints

- `prepare_upstream_body` (`crates/api/src/proxy.rs`) is the single place
  where the upstream request body is built. It already rewrites the model
  name and injects `stream_options` for OpenAI streams. The override merge
  belongs there, after both, so it can also correct what those two produce.
- The routing path loads the `ChannelModel` for every candidate
  (`get_channel_models_for_model`), so on the database path the override set
  travels with the binding at no extra cost — including for fallback
  candidates, each of which carries its own binding and therefore its own
  override set.
- **The cache path is the production path.** When the in-memory channel
  registry has an entry for the model (it refreshes every 30 seconds), the
  proxy does not use the `ChannelModel` row: it synthesises one from
  `ChannelModelEnriched`, which today carries only `upstream_model_name`,
  `pricing_policy_id` and `markup_ratio`. The override set has to travel
  there too, or it would apply only in the rare cache-miss case.
- **Admin writes do not reload the registry.** A channel-model edit takes
  effect on the next 30-second refresh, which reads as "I saved it and it
  still 400s". The channel-model write handlers reload the registry.
- The storage layer keeps structured JSON as `TEXT` and parses it at the
  boundary (`providers.endpoints` is the precedent). `ChannelModel` will hold
  a parsed `Option<serde_json::Value>` so the request path never re-parses.
- The web UI edits channel models on the provider detail page
  (`web/src/pages/ProviderDetail.tsx`), in the add/edit model modal. There is
  no separate channel-models page.
- The admin API takes structured JSON for comparable fields
  (`providers.endpoints` is a `Record<string, string>` in the API and `TEXT`
  in the database).

## Approaches

### 1. A per-binding override set on `channel_models` (chosen)

`channel_models.extra_params` holds a JSON object of request-body overrides:

```json
{ "thinking": { "type": "adaptive" } }
```

Every key in it replaces the client's value for that key (whole-value
replace, not a deep merge), and a key the client did not send is added.

- The grain is the upstream model, which is exactly where the quirk lives:
  the same logical model can be served by two providers with different
  requirements, and the same provider can serve models with different
  requirements.
- It costs nothing at request time — the binding is already loaded.
- It sits next to `upstream_model_name`, which the operator already edits in
  the same place for the same reason (the upstream wants something different
  from what the client sent).

### 2. A per-provider override set

On `providers` (next to `endpoints`), applying to every model of that
provider.

- Fewer places to configure when a provider needs the same thing for all its
  models.
- Too coarse: one provider can host models with different requirements, and
  a parameter sent to a model that does not accept it can be rejected just as
  loudly as a missing one. It would need a per-model escape hatch anyway,
  which means two places to look.

### 3. A per-provider-model override set on `provider_models`

The catalog table already has exactly the right grain (provider × model) and
already holds `upstream_name` — the same kind of "the upstream wants
something different" setting.

- Right grain, no repetition across the channels of one provider.
- `provider_models` is not in the request path today: it is read only by the
  admin API. Using it would add a lookup (or a cache) to every request, and
  revive a table the 1.x line otherwise does not use for routing.

### 4. Built-in knowledge of known providers

The gateway ships a table of quirks (`minimax` → `thinking: adaptive`) and
applies it from the model ID.

- Works with no configuration, so a newly added channel cannot be forgotten.
- Every new quirk is a code change and a release, and provider behaviour
  moves with model versions, so the table would need maintenance and would
  go stale silently. The same research that says "the gateway must not send
  the same JSON to every compatible service" also says the dialect has to be
  derived from a known model ID, not guessed from a prefix.

Rejected in favour of (1), with the gap it leaves named: an operator who
adds a new channel for a quirky provider and forgets the override gets 400s
from the upstream. The admin UI shows the override set in the channel model's
row, so it is visible rather than buried in a row's JSON.

## The decisions

- **Approach 1.** `channel_models.extra_params`, a JSON object of overrides,
  empty by default.
- **Merge semantics.** For each key in the override set, the upstream
  request body gets that value, replacing the client's value for that key
  whole. A key the client did not send is added. There is no deep merge: a
  configured `{"thinking": {"type": "adaptive"}}` must not leave a stale
  `budget_tokens` behind from the client's `thinking` object.
- **The override is forced, not defaulted.** The client's explicit
  `thinking: disabled` must be replaced — otherwise the request still 400s,
  which is the whole problem.
- **Applies to every protocol** the channel serves. See non-goals for the
  provider-dialect case this cannot express yet.
- **Per binding, so fallback candidates each bring their own.** A fallback
  model with a different upstream requirement carries a different override
  set, applied when that candidate is tried.
- **Malformed JSON is ignored**, logged at warn, and the request goes out
  unmodified — a broken configuration must not take the gateway down.
- **Storage**: `ALTER TABLE channel_models ADD COLUMN IF NOT EXISTS
  extra_params TEXT;` (JSON text, like `providers.endpoints`). The row is
  parsed once when it is mapped into `ChannelModel`; a parse failure yields
  `None` and a warning.
- **API**: `extra_params` is a JSON object (`Option<serde_json::Value>`) on
  create, update, and the response — structured, like `providers.endpoints`.
  On update it distinguishes an absent field (keep the current set) from an
  explicit `null` (clear it), so a partial PATCH cannot silently wipe an
  override the operator did not touch. Plain `Option<Option<Value>>` cannot
  make that distinction — serde maps both "absent" and "null" to `None` —
  so the field uses a small `deserialize_with` helper instead of a new
  dependency.
- **API validation**: the admin handler rejects a value that is not a JSON
  object (an array or a scalar) with `400`. The malformed-JSON tolerance
  described above is a defence for values written straight into the
  database, not a licence to accept nonsense over the API.
- **Both creation paths**: the bulk "create a channel with its models" flow
  (`CreateChannelModelInput`) accepts the override set as well, so the two
  ways of creating a channel model do not differ in what they can express.
- **Admin UI**: a JSON textarea in the add/edit model modal on the provider
  detail page, with the JSON validated before submit and a hint showing the
  expected shape. The channel model's row in the provider's model table shows
  a marker when an override set is present.
- **Observability**: the gateway logs the keys it replaced at info level,
  naming the client value it overrode. The audit row keeps recording the
  client's original body.

## What the builder does

- **Schema**: a migration adding `extra_params TEXT` to `channel_models`
  (JSON text, like `providers.endpoints`). The repository's migrations are
  forward-only — no down migration.
- **Storage**: `ChannelModel.extra_params: Option<serde_json::Value>`; the
  row struct carries `Option<String>`, parsed in the `From` impl with a
  warning on malformed JSON; every `channel_models` SELECT, INSERT and
  UPDATE updated.
- **Proxy**: `prepare_upstream_body` gains a parameter carrying the
  override set for the binding being tried, and applies it after the model
  rename and the `stream_options` injection. The routing loop passes
  `channel_model.extra_params` for each candidate.
- **Registry**: `ChannelModelEnriched` and the registry's reload carry the
  override set, so the cache path applies it too.
- **Admin API**: the create/update/response DTOs for channel models carry
  `extra_params`; the channel-model write handlers reload the registry so
  the change applies to the next request rather than the next refresh.
- **Web UI**: the model modal on the provider detail page gains the field;
  the model table shows whether an override set is set.
- **Tests**:
  - proxy unit tests: the client's value is replaced; a missing key is added;
    no override set leaves the body untouched; the model rename and the
    override apply together.
  - storage unit test: malformed `extra_params` JSON yields `None`, not a
    panic.
  - API unit test: a non-object `extra_params` is rejected with `400`; an
    update that omits the field keeps the current set; an update that sends
    `null` clears it.
  - proxy integration test: a channel model with an override set reaches the
    upstream with the overridden body — asserted on the body the fake
    upstream received, not on the response. The test must cover the cache
    path as well as the database path, because they build the request
    differently.
