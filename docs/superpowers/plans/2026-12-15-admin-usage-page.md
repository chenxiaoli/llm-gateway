# Admin Usage Page Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** An admin page at `/admin/usage` listing every usage record in the deployment, filterable by key, user, channel, model and date range.

**Architecture:** One backend change — a `channel_id` filter on `UsageFilter`, honoured by the usage queries, plus the missing `usage_records(channel_id, created_at)` index. On the frontend, the presentational parts of the user's usage page (metric cards, by-model chart, records table) move into `web/src/components/usage/` and are shared by a new admin page with its own filter bar. The user's page keeps its own filters and its `/console/usage` URL.

**Tech Stack:** Rust 2021, sqlx (Postgres), serde, axum, React 18 + TypeScript, react-query, recharts, vitest + MSW

**Spec:** `docs/superpowers/specs/2026-12-15-admin-usage-page-design.md`

## Global Constraints

- The admin page shows **all** usage: no `user_id` is sent unless the admin picks one. `/api/v1/usage` already returns everything for admins (it forces `user_id` only for non-admins).
- The override set replaces the client's value for each key **whole** — not a deep merge.
- The key and user filters are **text inputs with a datalist**, not selects: the list endpoints are paginated and the server clamps `page_size` to 100, so a select would hide every key past the first hundred. The channel and model filters are **selects** — those lists are complete.
- Records carry the key **name** (`key_name`), the user (`user_id`) and the channel (`channel_id`). The user and channel names are resolved client-side from the admin lists the page already loads — no extra join.
- The shared components keep using the existing `usage.*` translation keys. The admin page adds `adminUsage.*` only for the strings it introduces.
- `web/src/pages/Usage.test.tsx` exists and covers the key name and the deleted-key fallback. It is extended, not created, and it is the contract the extraction must preserve.
- The audit row and the usage records are read-only here; nothing about how usage is recorded or billed changes.

## Review Focus

Five ways this can look right and be wrong. Each gets a test in the task that owns the code.

1. **The channel filter is accepted by the UI but ignored by the API.** The filter must reach the storage layer — a request that carries `channel_id` must come back with only that channel's rows. → Task 1.
2. **The count query and the data query disagree.** `query_usage_paginated` binds the filter twice (count + data); a param added to one but not the other shifts the placeholders and silently filters on the wrong column. → Task 1.
3. **The admin page shows only the admin's own usage.** The user filter must be absent unless the admin picked one — the user page pins `user_id` to the viewer, the admin page must not. → Task 3.
4. **The shared table's extra columns break the user's page.** The user/channel columns and the empty-row `colSpan` are added to a table the user's page also renders; a wrong column count leaves the "no data" row spanning the wrong number of columns. → Task 2.
5. **A key or user past the first hundred cannot be filtered.** The datalist suggests names but the input still accepts any id — the filter must not depend on the list being complete. → Task 3.

---

### Task 1: The channel filter, end to end

**Files:**
- Create: `crates/storage/migrations/postgres/20261215000000_usage_channel_index.sql`
- Modify: `crates/storage/src/types.rs` (`UsageFilter`)
- Modify: `crates/storage/src/postgres.rs` (`query_usage_paginated`, `query_usage_summary`, `query_channel_usage_summary`, `query_daily_usage`)
- Modify: `web/src/types/index.ts` (`UsageFilter`)
- Modify: `web/src/api/usage.ts` (every request builder that forwards the filter)
- Test: `crates/api/tests/test_usage_channel_filter.rs` (new)

**Interfaces:**
- Consumes: nothing
- Produces: `UsageFilter.channel_id: Option<String>` (Rust, `#[serde(default)]`) and `channel_id?: string` (web). The storage queries accept it exactly like `key_id` / `user_id` / `model_name`.

- [ ] **Step 1: Write the failing test**

`crates/api/tests/test_usage_channel_filter.rs` — a Postgres-backed test that seeds two channels and two usage rows (one per channel), then asserts that filtering by one channel's id returns only that channel's row:

```rust
#[sqlx::test(migrator = "llm_gateway_storage::MIGRATOR")]
async fn test_usage_filtered_by_channel_returns_only_that_channel(pool: PgPool) {
    // seed: api_keys(key-a), channels(ch-a, ch-b) with provider prov-1,
    //        usage_records row-a (channel ch-a), row-b (channel ch-b)
    let filtered = storage.query_usage_paginated(
        &UsageFilter { channel_id: Some("ch-a".into()), ..Default::default() },
        1, 20,
    ).await.unwrap();
    assert_eq!(filtered.total, 1);
    assert_eq!(filtered.items[0].id, "row-a");
}
```

`UsageFilter` has no `Default` today — add `#[derive(Default)]` to it in this step if the test needs it, or construct the struct literally.

- [ ] **Step 2: Run the test to verify it fails**

Run: `cargo test -p llm-gateway-api --test test_usage_channel_filter`
Expected: FAIL to compile — `UsageFilter` has no field `channel_id`.

- [ ] **Step 3: Add the field and the index**

`crates/storage/src/types.rs`:

```rust
pub struct UsageFilter {
    pub key_id: Option<String>,
    pub user_id: Option<String>,
    pub model_name: Option<String>,
    /// Filter by the channel that served the request.
    #[serde(default)]
    pub channel_id: Option<String>,
    // … the existing fields unchanged
}
```

`crates/storage/migrations/postgres/20261215000000_usage_channel_index.sql`:

```sql
-- The usage table has an index per filter column (key_id, model_name,
-- user_id); channel_id had none.
CREATE INDEX IF NOT EXISTS idx_usage_channel_date ON usage_records (channel_id, created_at);
```

- [ ] **Step 4: Honour the filter in the queries**

In `crates/storage/src/postgres.rs`, in each of `query_usage_paginated`,
`query_usage_summary`, `query_channel_usage_summary` and `query_daily_usage`:
add a `channel_id` condition to the `conditions` vector and a bind, following
the pattern the other filters already use in that function — the condition
string, the `bind_channel` variable, the `param_idx` bump, and the bind call
on **both** the count query and the data query of `query_usage_paginated`.

`query_usage` (the unpaginated one) honours no filter today and has no
production caller — leave it alone.

- [ ] **Step 5: Carry the filter through the web client**

`web/src/types/index.ts`:

```ts
export interface UsageFilter {
  key_id?: string;
  user_id?: string;
  model_name?: string;
  channel_id?: string;
  since?: string;
  until?: string;
  tz?: string;
}
```

`web/src/api/usage.ts`: in `queryUsage`, `queryUsageSummary`,
`queryChannelUsageSummary` and `queryDailyUsage`, add
`if (filter.channel_id) params.channel_id = filter.channel_id;`
(the daily one uses `params.set(...)` — match that file's style).

- [ ] **Step 6: Run the test to verify it passes**

Run: `cargo test -p llm-gateway-api --test test_usage_channel_filter`
Expected: PASS.

- [ ] **Step 7: Run the web type check**

Run: `cd web && npx tsc -b`
Expected: no errors.

- [ ] **Step 8: Commit**

```bash
git add crates/storage/migrations/postgres/20261215000000_usage_channel_index.sql crates/storage/src/types.rs crates/storage/src/postgres.rs crates/api/tests/test_usage_channel_filter.rs web/src/types/index.ts web/src/api/usage.ts
git commit -m "feat(api): filter usage by channel"
```

---

### Task 2: Share the usage page's presentational parts

**Files:**
- Create: `web/src/components/usage/UsageStatCards.tsx`
- Create: `web/src/components/usage/UsageByModelChart.tsx`
- Create: `web/src/components/usage/UsageRecordsTable.tsx`
- Modify: `web/src/pages/Usage.tsx` (use the shared components)
- Test: `web/src/pages/Usage.test.tsx` (extend)

**Interfaces:**
- Consumes: nothing from Task 1
- Produces:
  - `UsageStatCards({ summary, loading }: { summary: UsageSummaryRecord[]; loading: boolean })` — the six metric cards, computed from the summary rows.
  - `UsageByModelChart({ summary, loading }: { summary: UsageSummaryRecord[]; loading: boolean })` — the stacked by-model bar chart.
  - `UsageRecordsTable({ items, total, page, pageSize, loading, onPageChange, userNames, channelNames }: { items: UsageRecord[]; total: number; page: number; pageSize: number; loading: boolean; onPageChange: (page: number) => void; userNames?: Record<string, string>; channelNames?: Record<string, string> })` — the records table and its pagination. When `userNames` / `channelNames` are passed, a **User** and a **Channel** column are rendered between the Key and Model columns; without them they are not.

- [ ] **Step 1: Pin the behaviour before moving it**

This task is a move, not a change of behaviour: the tests must pass before
the extraction and after it. `web/src/pages/Usage.test.tsx` already asserts
the key name and the deleted-key fallback ✓ — those two are the contract.
Add a case that pins the empty state, because the shared table gains two
optional columns and the empty row's `colSpan` has to follow:

```tsx
it('keeps the empty state spanning every column', async () => {
  server.use(
    http.get('*/api/v1/usage', () => HttpResponse.json({ items: [], total: 0, page: 1, page_size: 20 })),
    http.get('*/api/v1/usage/summary', () => HttpResponse.json([])),
    http.get('*/api/v1/keys', () => HttpResponse.json({ items: [], total: 0, page: 1, page_size: 20 })),
  );
  renderWithProviders(<Usage />, { route: '/console/usage' });
  await waitFor(() => {
    expect(screen.getByText(/No usage data|没有用量数据/)).toBeInTheDocument();
  });
});
```

- [ ] **Step 2: Run the tests to see them green**

Run: `cd web && npx vitest run src/pages/Usage.test.tsx`
Expected: PASS — all three cases. This is the baseline the extraction is
measured against; if a case is red here, fix it before moving any code.

- [ ] **Step 3: Extract the three components**

Move the `MetricCard` helper and the six-card grid into
`web/src/components/usage/UsageStatCards.tsx`; the chart block into
`web/src/components/usage/UsageByModelChart.tsx`; the table and its pagination
into `web/src/components/usage/UsageRecordsTable.tsx`.

Keep the existing `usage.*` translation keys and the existing class names —
the extraction is a move, not a redesign. The components read the currency
symbol from `useCurrencyStore` and the reduced-motion flag from
`useReducedMotion`, exactly as the page does today.

`UsageRecordsTable` computes the empty row's `colSpan` from the number of
rendered columns (10 without the owner columns, 12 with them) — never a
hardcoded number.

- [ ] **Step 4: Point the user's page at the shared components**

`web/src/pages/Usage.tsx` replaces the three blocks with the components and
deletes the code it moved. The page keeps its own header, its own filter bar
(date + key) and its own data fetching.

- [ ] **Step 5: Run the tests to verify they pass**

Run: `cd web && npx vitest run src/pages/Usage.test.tsx`
Expected: PASS — including the two cases that were already there.

- [ ] **Step 6: Type-check and commit**

Run: `cd web && npx tsc -b`
Expected: no errors.

```bash
git add web/src/components/usage web/src/pages/Usage.tsx web/src/pages/Usage.test.tsx
git commit -m "refactor(web): share the usage page's cards, chart and table"
```

---

### Task 3: The admin usage page

**Files:**
- Create: `web/src/pages/AdminUsage.tsx`
- Create: `web/src/pages/AdminUsage.test.tsx`
- Modify: `web/src/types/index.ts` (`UsageRecord` gains `user_id`)
- Consumes: Task 1's `channel_id` filter; Task 2's shared components

**Interfaces:**
- Consumes: `UsageStatCards`, `UsageByModelChart`, `UsageRecordsTable` (Task 2); `useUsage`, `useUsageSummary` (existing); `listAllChannels`, `listAllModels` (existing); `listKeys`, `listUsers` (existing, paginated)
- Produces: the page component `AdminUsage` (default export)

- [ ] **Step 1: Write the failing tests**

`web/src/pages/AdminUsage.test.tsx`, with MSW:

```tsx
it('lists usage without pinning it to the viewer', async () => {
  // assert the request to /api/v1/usage carries no user_id
});

it('sends each filter to the API', async () => {
  // set the channel/model/date filters, assert the request params
});

it('shows the key, user and channel names', async () => {
  // a row with key_name, user_id and channel_id renders the names
});
```

Capture the request URL with MSW's `http.get('*/api/v1/usage', ({ request }) => { seen = new URL(request.url).searchParams; ... })`.

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cd web && npx vitest run src/pages/AdminUsage.test.tsx`
Expected: FAIL — the page does not exist.

- [ ] **Step 3: Declare `user_id` on the web usage record**

`web/src/types/index.ts`:

```ts
export interface UsageRecord {
  …
  /** The user the key belongs to; null for keys without an owner. */
  user_id: string | null;
  …
}
```

- [ ] **Step 4: Build the page**

`web/src/pages/AdminUsage.tsx`:

- the header (title, total record count) — the same shape as the user's page
  ✓;
- the filter bar — from / to (date inputs), key (a text input with a
  `<datalist>` of the loaded key names), user (the same shape, over the loaded
  usernames), channel (a select over `listAllChannels()`), model (a select over
  `listAllModels()`), and a clear button — following the Logs page's filter
  bar (`web/src/pages/Logs.tsx:107`);
- the key datalist is built from `listKeys(1, 100)` and the user datalist
  from `listUsers(1, 100)`; both inputs accept any id, whether or not it is
  in the list ✓;
- `userNames` and `channelNames` for the table: `Record<id, name>` maps built
  from the users list and `listAllChannels()` ✓;
- the filter sent to the API carries `user_id` **only** when the admin picked
  one ✓;
- the shared components for the cards, the chart and the table ✓.

- [ ] **Step 5: Run the tests to verify they pass**

Run: `cd web && npx vitest run src/pages/AdminUsage.test.tsx src/pages/Usage.test.tsx`
Expected: PASS.

- [ ] **Step 6: Type-check and commit**

Run: `cd web && npx tsc -b`
Expected: no errors.

```bash
git add web/src/pages/AdminUsage.tsx web/src/pages/AdminUsage.test.tsx web/src/types/index.ts
git commit -m "feat(web): add the admin usage page"
```

---

### Task 4: Wire it up — route, menu, copy, docs

**Files:**
- Modify: `web/src/App.tsx` (the admin route tree)
- Modify: `web/src/components/Layout.tsx` (`adminItems`)
- Modify: `web/src/i18n/en.json`, `web/src/i18n/zh.json`
- Create: `web/src/docs/admin/usage.mdx` (+ the zh counterpart, if the docs tree has one)
- Modify: `web/src/pages/DocsLayout.tsx`, `web/src/pages/DocsPage.tsx` (register the page, if that is how the other admin docs are registered)

**Interfaces:**
- Consumes: Task 3's `AdminUsage` page
- Produces: the route `/admin/usage` and the menu entry

- [ ] **Step 1: Add the route**

`web/src/App.tsx`, inside the `/admin` → `RequireAdmin` block, next to the
other admin routes:

```tsx
<Route path="usage" element={<AdminUsage />} />
```

with `import AdminUsage from './pages/AdminUsage';` at the top.

- [ ] **Step 2: Add the menu entry**

`web/src/components/Layout.tsx`, in the `adminItems` array:

```tsx
{ key: '/admin/usage', icon: BarChart3, label: t('sidebar.usage') },
```

(place it after the logs entry; import `BarChart3` from `lucide-react` if it
is not imported yet).

- [ ] **Step 3: Add the copy**

`web/src/i18n/en.json`: `sidebar.usage` = "Usage"; `adminUsage.*` — title,
description, records, filters, clear, from, to, apiKey, allApiKeys, user,
allUsers, channel, allChannels, model, allModels, and the two new table
headers (`adminUsage.table.user`, `adminUsage.table.channel`).

`web/src/i18n/zh.json`: the same key paths, in Chinese — "用量", "全部用量",
"密钥", "所有密钥", "用户", "所有用户", "渠道", "所有渠道", "模型", "所有模型".

The shared components keep using `usage.*` ✓ — the admin page adds no
translated text of its own beyond the list above.

- [ ] **Step 4: Write the docs page**

`web/src/docs/admin/usage.mdx` — what the page shows and what each filter
does. Register it the way the other admin docs are registered (check
`web/src/pages/DocsLayout.tsx` and `web/src/pages/DocsPage.tsx` for the
pattern, and whether each page has a zh counterpart).

- [ ] **Step 5: Verify the whole frontend**

Run: `cd web && npx tsc -b && npx vitest run`
Expected: no type errors, every test passes.

- [ ] **Step 6: Commit**

```bash
git add web/src/App.tsx web/src/components/Layout.tsx web/src/i18n/en.json web/src/i18n/zh.json web/src/docs web/src/pages/DocsLayout.tsx web/src/pages/DocsPage.tsx
git commit -m "feat(web): add the admin usage entry, copy and docs"
```
