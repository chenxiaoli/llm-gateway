# Admin Usage Page — Design

## Goal

Add a **Usage** entry to the admin group menu that shows *all* usage, filterable
by key, user, channel, model, and date range.

## What exists today

- `GET /api/v1/usage` already returns everything for admins — the handler only
  forces `user_id = claims.sub` for non-admins (`crates/api/src/management/usage.rs:101`).
  So "show all usage" needs **no backend change**.
- The filter dimensions key / user / model / date already exist end to end:
  `UsageFilter` (`crates/storage/src/types.rs:667`) → the storage queries →
  the web client (`web/src/api/usage.ts`) → the web type.
- The summary endpoints (`/usage/summary`, `/usage/channel-summary`,
  `/usage/daily`) take the same filter ✓.
- The admin menu is the `adminItems` array in `web/src/components/Layout.tsx:62`
  — used by both the desktop and the mobile navigation ✓, so one entry lands
  in both.
- The user's own usage page `web/src/pages/Usage.tsx` (338 lines) has the
  layout this page should mirror: metric cards, a by-model chart, a records
  table, pagination, and date + key filters.

## Gaps

1. **No channel filter on usage.** `UsageFilter` has no `channel_id`, even though
   `usage_records.channel_id` exists. The admin page needs it.
2. **No admin usage page / menu entry.**

## Approaches

### 1. A separate admin page at `/admin/usage` (chosen)

A new page, its own route under the admin tree, its own menu entry. It shows
all usage (no `user_id` filter) with the five filters.

- The admin tree already reads as "one route per admin concern"
  (`/admin/logs`, `/admin/users`, `/admin/groups`, …), so `/admin/usage`
  fits the shape.
- The user's `/console/usage` keeps meaning "my usage" and does not have to
  bend for the admin case.

### 2. An admin mode on the existing `/console/usage`

One component switching on `isAdmin`. No duplication, but one URL expresses two
different views, and the filter set differs between modes.

Rejected in favour of (1): the URL no longer says which view you are in.

### Sharing the UI between the two pages

Both pages show the same metric cards, the same by-model chart, and the same
records table. The presentational parts move into `web/src/components/usage/`
and both pages assemble them; the pages keep their own filter bar (the user's
has date + key, the admin's has date + key + user + channel + model).

The shared components keep using the existing `usage.*` translation keys ✓ (no
namespace prop ✓); the admin page adds `adminUsage.*` only for the strings it
introduces (title, filters, the two new columns) ✓.

`web/src/pages/Usage.test.tsx` already exists and covers the key name and the
deleted-key fallback ✓ — it is extended, not created ✓, and it is the
contract the extraction has to preserve ✓.

## The design

### Backend — add the channel filter

- `UsageFilter` gains `channel_id: Option<String>` (`#[serde(default)]`).
- The queries that already honour `key_id` / `user_id` / `model_name` honour
  `channel_id` the same way: `query_usage_paginated` (count query and data
  query), `query_usage_summary`, `query_channel_usage_summary`,
  `query_daily_usage`.
  - `query_usage` (the unpaginated one) honours **no** filter today and has no
    production caller ✗ — it is left as it is, out of scope ✓.
- A migration adds `usage_records(channel_id, created_at)` — the usage table
  has an index per filter column (`key_id`, `model_name`, `user_id`) ✓ and
  `channel_id` had none ✗.
- The web `UsageFilter` type and `web/src/api/usage.ts` gain `channel_id`, and
  the web `UsageRecord` type declares `user_id` ✓.

Everything else about the usage API stays as it is.

**Scale.** An unfiltered admin query scans the whole `usage_records` table and
sorts it — the summaries aggregate over everything. That is the price of "all
usage" ✓ and the reason for the channel index ✓. The admin page does not
default to a date window (the ask is all usage ✓); a deployment with a large
history can still narrow by date ✓.

### Frontend — the page

`web/src/pages/AdminUsage.tsx`:

- **Header** — title, and the total record count (the user's page has the same
  block ✓).
- **Filter bar** — date range (from / to), key, user, channel, model, and a
  "clear" button, following the Logs page's filter bar (`web/src/pages/Logs.tsx:107`).
  - channel ← a **select** over `listAllChannels()` (complete ✓)
  - model ← a **select** over `listAllModels()` (complete ✓)
  - key ← a **text input with a datalist** of the loaded key names
    (`listKeys(1, 100)`). The keys endpoint is paginated and the server clamps
    `page_size` to 100, so a select would silently hide every key past the
    first hundred; a datalist suggests the names but still accepts any id ✓.
  - user ← the same shape, over `listUsers(1, 100)`.
  - The values sent to the API are the ids; the labels are the names ✓.
- **Metric cards** — cost, requests, input / output / cache tokens (the user's
  page computes these from the summary endpoint ✓ — the same numbers, over all
  usage ✓).
- **By-model chart** — the same chart as the user's page, over the filtered
  set ✓.
- **Records table** — the user's page's columns (time, key, model, protocol,
  tokens, cost) ✓, with the key column showing the key **name** ✓ (the API
  already returns `key_name` ✓), plus:
  - a **user** column — the username when the users list knows it, else the
    raw `user_id` (the API returns it ✓; the web type does not declare it yet
    ✗ → it gets declared ✓). Keys created without an owner have no user ✓ and
    show as "—".
  - a **channel** column — the channel name from `listAllChannels()` ✓, else
    the raw `channel_id`. Usage records carry the id ✓; the name is resolved
    client-side from the list the page already loads ✓ (no extra join ✓).
- **Pagination** ✓.

Route: `<Route path="usage" element={<AdminUsage />} />` inside the existing
`/admin` → `RequireAdmin` block ✓.
Menu: one entry in `adminItems` ✓ with a chart icon and an i18n label.

### i18n

New keys under `adminUsage.*` (en + zh ✓) — the page has its own namespace
because its filters and its wording differ from the user's page ✓.

## Goals

- An admin can see every usage record in the deployment and narrow it down by
  key, user, channel, model, and date.
- The user's own usage page keeps its current behaviour and URL.
- The channel filter works on the records and on every summary.

## Non-goals

- Exporting to CSV.
- A per-user drill-down page, or changing how the user's own page works.
- Changing how usage is recorded or billed — this is a read-only view.
- Changing the admin menu's structure; the new entry is added to the existing
  group.

## Anti-goals

- **The admin page silently showing only the admin's own usage.** The filter
  must not carry a `user_id` unless the admin picked one.
- **A filter that is accepted by the UI but ignored by the API.** The channel
  filter has to reach the storage layer, not just the request builder.
- **The channel filter working on the records but not on the summaries** — the
  charts must agree with the table.

## Constraints

- The usage API forces `user_id` for non-admins ✓ — the admin page is admin
  only (it lives under `RequireAdmin` ✓), so it sees everything ✓.
- The admin page's key and user lists are paginated endpoints; the page
  requests the first 200 rows ✓.
- The usage records carry `channel_id` ✓ but the filter does not exist yet —
  that is the one backend change.

## What the builder does

1. **Storage** — `UsageFilter.channel_id` + the five queries; the web type and
   the api client.
2. **Shared UI** — extract the metric cards, the chart, the records table and
   the pagination from `web/src/pages/Usage.tsx` into
   `web/src/components/usage/`; the user's page keeps its own filter bar.
3. **The admin page** — `web/src/pages/AdminUsage.tsx` with the five filters.
4. **Wiring** — the route, the menu entry, the i18n keys (en + zh).
5. **Docs** — a short page under `web/src/docs/admin/` (the admin features
   are documented there ✓), registered like the others ✓, and a `CHANGELOG.md`
   entry at release time ✓.
6. **Tests**
   - storage / API: `query_usage_paginated` filtered by `channel_id` returns
     only that channel's rows (Postgres-backed).
   - web: `Usage.test.tsx` keeps covering the key name and the deleted-key
     fallback through the extraction ✓; a new `AdminUsage.test.tsx` covers the
     admin page — the rows render, each filter reaches the API, and no
     `user_id` is sent unless the admin picked one ✓.
