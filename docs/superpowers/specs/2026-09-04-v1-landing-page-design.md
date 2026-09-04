# Marketing landing-page revamp for v1.x — design spec

**Date:** 2026-09-04
**Branch:** `release-1.x` (v1.8.6)
**Status:** Draft → user review

## Goal

Add a top-nav with **Product / Features / Pricing** menu items to the existing `Home.tsx` landing page on v1.x, plus build out the three corresponding pages. Replace the inline header/footer inside `Home.tsx` with a shared `MarketingLayout` so all four pages have a coherent nav, footer, language/theme toggle, and sign-in CTA.

## Context

v1.x ships with a single landing page (`web/src/pages/Home.tsx`, route `/`) that already has its own ad-hoc header (brand + Docs link + theme/lang toggles + Dashboard button), a hero, "How it works" 3-step section, quick-start code samples (OpenAI/Anthropic), a CTA, and a tiny footer. There is no navigation menu between sections, no product-overview page, no feature catalog, and no pricing page. Anyone evaluating the gateway has nothing to read past the hero.

This change is the minimum coherent marketing surface for v1.x.

## Decisions locked (per product-owner delegation)

| Question | Decision | Reason |
|---|---|---|
| Multi-page routes vs single-page anchors | **Multi-page routes** (`/product`, `/features`, `/pricing`) | SEO + per-page content depth; the existing Home can be the hero-driven summary |
| Pricing tiers | **Community / Cloud / Enterprise** (honest, no invented paid features) | v1.x is AGPLv3 self-hosted. There is no hosted cloud tier in code yet. Pricing reflects what is true |
| Pricing copy for "Cloud" | "Hosted SaaS — waitlist" | Honest, avoids overpromising; sets up a lead-capture surface |
| Pricing copy for "Enterprise" | "Commercial license + SSO + SLA + on-prem" | Standard OSS-enterprise pattern (Redis, Mongo, Kong) |
| Header component | New `MarketingLayout` shared across the 4 marketing pages | One source of truth for nav/footer/theme toggle |
| Refactor existing `Home.tsx` header? | **Yes** — strip the inline header + footer, use `MarketingLayout` | Otherwise the four pages look different and the nav lives in two places |
| Existing `DocsLayout.tsx` | **Leave alone** | Docs is its own visual surface (sidebar + TOC); merging it would muddy the diff |
| New visual style | None — keep current `bg-base-200` / `bg-base-100` cards, `text-primary` accents, dark+light theme aware, same icons (`lucide-react`), same i18n keys layout | Coherent with the existing app aesthetic; zero visual debt introduced |
| i18n | New top-level keys `marketing.*`, `product.*`, `features.*`, `pricing.*` in en + zh | Mirrors the existing `home.*` namespace pattern |

## Architecture

### Routes (added to `web/src/App.tsx`)

```
/              → Home            (MarketingLayout + hero + value props + CTA)
/product       → Product         (MarketingLayout + deep-dive)
/features      → Features        (MarketingLayout + categorized catalog)
/pricing       → Pricing         (MarketingLayout + tier matrix + FAQ)
/docs/*        → unchanged       (existing DocsLayout)
/console/*     → unchanged       (existing console)
```

The four marketing routes are siblings at top level. `MarketingLayout` wraps the Outlet; it has no `<Layout>` (no sidebar), it's just a sticky top-nav + footer + `<Outlet />`.

### New files

| Path | Purpose |
|---|---|
| `web/src/components/MarketingLayout.tsx` | Sticky header (logo + nav links + toggles + Dashboard CTA) + footer + `<Outlet />`. Renders nothing else. |
| `web/src/pages/Product.tsx` | Marketing page: hero + problem + solution + architecture diagram + key benefits |
| `web/src/pages/Features.tsx` | Marketing page: 5 feature sections with icons |
| `web/src/pages/Pricing.tsx` | Marketing page: 3-tier table + feature comparison matrix + FAQ |
| `web/src/pages/MarketingLayout.test.tsx` | Header renders nav links, footer renders, theme/lang toggles wired |
| `web/src/pages/Product.test.tsx` | Smoke test — renders hero + sections |
| `web/src/pages/Features.test.tsx` | Smoke test — renders all 5 sections with their icons |
| `web/src/pages/Pricing.test.tsx` | Smoke test — renders all 3 tier cards + FAQ |

### Files modified

- `web/src/App.tsx` — register the 4 marketing routes (the existing `/` route moves to use `MarketingLayout` via the layout-as-wrapper pattern).
- `web/src/pages/Home.tsx` — strip the inline `<header>` and `<footer>`; render only the hero/How/Quick-start/CTA sections inside `<MarketingLayout>`-equivalent markup. The visible content does **not** change — only the wrapper.
- `web/src/i18n/en.json`, `web/src/i18n/zh.json` — add `marketing.*`, `product.*`, `features.*`, `pricing.*` keys.

## MarketingLayout component

The wrapper looks like this (no extra logic — same structure as the existing inline header in `Home.tsx`, lifted out):

```
<>
  <header fixed top-0 inset-x-0 z-50 border-b bg-base-200/80 backdrop-blur-md>
    <div max-w-6xl h-14 flex items-center justify-between>
      <Logo + brand>          [click → /]
      <nav flex gap-1>
        <Link /product>Product</Link>
        <Link /features>Features</Link>
        <Link /pricing>Pricing</Link>
        <Link /docs>Docs</Link>
      </nav>
      <div flex gap-2>
        <Lang toggle>
        <Theme toggle>
        <Button>Sign in</Button>   (or "Dashboard" if getToken() truthy)
      </div>
    </div>
  </header>
  <main pt-14>   (header is fixed h-14)
    <Outlet />
  </main>
  <footer>
    <div max-w-6xl flex justify-between>
      <span>{brand} {version}</span>
      <nav flex gap-6>
        <Link /product>Product</Link>
        <Link /features>Features</Link>
        <Link /pricing>Pricing</Link>
        <Link /docs>Docs</Link>
      </nav>
    </div>
  </footer>
</>
```

Reuses existing hooks (`useTheme`, `useSettings`, `useTranslation`) so theme switch persists across all four pages.

Active-state styling — a nav link gets `text-primary font-medium` when `useLocation().pathname.startsWith(linkPath)` (or `pathname === '/'` for logo). This mirrors the Linear/Vercel pattern.

## Page content (per page, what the user sees)

### Home (`/`) — content unchanged, just lifted into layout

Existing content stays: hero ("Drop-in compatible — OpenAI and Anthropic SDKs"), 3-step "How it works", quick-start code samples, CTA. Just remove the inline `<header>` and `<footer>`.

### Product (`/product`)

| Section | Content |
|---|---|
| Hero | `h1: "One gateway. Every LLM provider."`, sub: "TokenVis unifies OpenAI and Anthropic behind a single endpoint. Swap providers, manage keys, control costs, and observe every request — without touching application code." |
| Problem | "Why teams adopt a gateway" — 3 cards: (a) provider lock-in, (b) cost sprawl, (c) ops complexity. Real pain points, not marketing fluff. |
| Solution | "How TokenVis fits in" — 3 cards mapping to the three pain points: (a) drop-in replacement, (b) per-key budgets, (c) audit logs. |
| Architecture | A simple 4-step flow diagram (client SDK → gateway → provider A/B/C → response) drawn in SVG/Tailwind, not a raster. Shows the gateway in the middle. |
| Key benefits | 6-card grid: Unified API, Smart Routing, Cost Control, Audit Trail, Multi-tenant, Drop-in compatible. Same content as Features but presented as value statements rather than feature list. |

### Features (`/features`)

| Section | Features (each gets icon + 2-line description + 3-4 sub-bullets) |
|---|---|
| **Routing & Failover** (icon: GitFork / Shuffle) | Model Fallback (auto-failover to alternate models on 5xx/429/connection error), Weighted Channel Routing (priority + load distribution across providers), `model=auto` capability-aware routing (vision/tools introspection — present in v1.x branch?) |
| **Cost Control** (icon: DollarSign / Wallet) | Per-key rate limits (RPM), Monthly budgets ($), Balance accounts (rechargeable), Pricing policies (per-token cost calculation) |
| **Observability** (icon: Activity / BarChart3) | Audit logs (every request + full chain on fallback), Usage dashboard (today/month/cost/tokens/latency), Real-time recent requests, Per-key cost attribution |
| **Multi-tenancy** (icon: Users / Building) | Organizations (isolated tenants), Member roles (owner/admin / viewer), Email invitations, Platform admin separation |
| **API Compatibility** (icon: Plug / Code) | OpenAI-compatible (`/v1/chat/completions`), Anthropic-compatible (`/v1/messages`), Drop-in baseURL swap, Streaming SSE |

(Capability-aware routing is only confirmed for v2.x in the codebase; if it's not in v1.x, drop that sub-bullet.)

### Pricing (`/pricing`)

**3-tier card row:**

| | Community | Cloud | Enterprise |
|---|---|---|---|
| Price | **$0** | **Waitlist** | **Custom** |
| Tagline | "Self-hosted, full functionality" | "Hosted SaaS — coming soon" | "Commercial license + SLA" |
| Primary CTA | "View on GitHub" → external | "Join waitlist" → mailto: or `/contact` (placeholder) | "Contact sales" → mailto: |
| License | AGPLv3 | Proprietary | Commercial |
| Deployment | Self-host | Hosted (us) | Self-host or on-prem |
| All v1.x features | ✓ | ✓ | ✓ |
| Support | GitHub issues | Email | Dedicated CSM |
| SSO / SAML | — | — | ✓ |
| Custom SLA | — | — | ✓ |
| Audit retention | 30 days default | 90 days | Custom |

Below the tier cards: a **feature-comparison matrix** (rows = the 5 feature groups × their sub-features, columns = the 3 tiers, checkmarks / em-dashes / "Custom" cells). Lets technical evaluators scan the full feature matrix without leaving the page.

Below the matrix: **FAQ** (4 entries: "Can I self-host under AGPLv3?", "What does the waitlist mean?", "How is Enterprise priced?", "Do you offer a free trial of paid tiers?").

## i18n keys (sketch — full values written in the implementation plan)

`marketing.*` — nav labels, footer, CTA shared across all 4 pages
`product.*` — only on Product page
`features.*` — only on Features page
`pricing.*` — only on Pricing page

All keys have en + zh pairs. The existing `home.*` keys stay (Home page keeps its current strings).

## Testing

- `MarketingLayout.test.tsx` — header renders 4 nav links, footer renders 4 links, active state class on `/pricing`, theme toggle wired.
- `Product.test.tsx` — renders hero h1 + 3 problem cards + 3 solution cards + architecture block + 6 benefit cards. (No visual snapshot.)
- `Features.test.tsx` — renders all 5 section headers + each section's icon + each sub-bullet.
- `Pricing.test.tsx` — renders 3 tier cards with correct prices + feature-comparison matrix has 5 group rows × 3 tier columns + FAQ has 4 entries.
- `Home.test.tsx` (new) — render check: hero h1 + 3-step How + code block + CTA + footer.

Manual smoke:
- Navigate `/` → `/product` → `/features` → `/pricing`; each loads, footer shows on all four, header shows active state on the matching link.
- Switch language to Chinese; nav labels + page content + footer all flip.
- Switch theme to dark; cards remain readable (contrast ≥ 4.5:1).
- From `/console/dashboard`, log out → header still says "Sign in".

## Out of scope (deliberate non-goals)

- Visual redesign — same aesthetic as existing app, no new colors or fonts.
- Animation/transition polish — no scroll-fade, no parallax. Keep it minimal.
- Search / sitemap / SEO meta tags — out of scope; the four pages render fine, that's enough for v1.
- Marketing analytics / cookie banner — out of scope; can add later.
- Dark/light marketing images — none; everything is text + Tailwind.
- Cloud tier signup form — waitlist is a mailto for now.
- Migrating `DocsLayout` to use `MarketingLayout` — leaves docs as a separate visual surface.
- Pricing-page contact form — out of scope.
- A "Customers" / "Case studies" page — out of scope; not invented without real customers.

## Verification (after implementation)

1. `npm run build` passes.
2. `npx vitest run src/pages/{Home,Product,Features,Pricing,MarketingLayout}.test.tsx` — all pass.
3. Manual: open `/product`, `/features`, `/pricing`; switch zh ↔ en; switch dark ↔ light; verify nav active state and footer links.
4. From a fresh incognito, click each nav item from `/`; expected page loads in under 500ms (no SPA-jank).

## Open questions for user

None. Per the user instruction "你要自己通过专业的,有经验的角色,自行决定价格,产品,功能的所有方案" (you decide all of pricing, product, and features as the experienced product owner), every product/pricing/feature decision in this spec is my call. If the user wants to revise any of it after reading, we revise; otherwise the writing-plans skill proceeds.