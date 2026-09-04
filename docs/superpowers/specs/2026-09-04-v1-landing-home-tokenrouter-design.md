# v1.x landing home — full narrative + tokenrouter rename — design spec

**Date:** 2026-09-04
**Branch:** `release-1.x`
**Status:** Draft → user review
**Follows:** `2026-09-04-v1-self-hosted-editions-design.md` (shipped at `af8e4dd..c0fe35d`)

## Goal

Rebuild the `/` home page as the full tokenrouter-copy narrative (positioning → pain → capabilities → value → audiences → quick start → CTA), and rename the product brand from **TokenVis** to **tokenrouter** across the v1.x web app. Home tells the story at summary altitude; `/product` and `/features` remain the deep dives, cross-linked from home.

## Decisions locked (per user)

| Question | Decision | Notes |
|---|---|---|
| Brand | **Rename to tokenrouter now** | Supersedes the previous round's 暂不改名. Applies to all web app brand surfaces |
| External references | **No external links** — no tokenrouter.gottao.com, no 近道咨询/Gottao | CTAs stay on-site (console / pricing / docs / GitHub) |
| Home content scope | **完整叙事** — all doc sections on home, condensed | Pain points as compact rows (not full cards) to avoid same-altitude duplication with `/product` |
| CTA | **On-site** | Primary 进入控制台, secondary 查看价格 → `/pricing` |
| Placeholder mailbox | `sales@tokenvis.local` → **`sales@tokenrouter.local`** | Launch blocker continues to be tracked |

## Part 1 — Rename (TokenVis → tokenrouter)

Exact occurrences (verified by grep on this branch):

| File | Change |
|---|---|
| `web/src/components/MarketingLayout.tsx:52` | header brand `<span>` TokenVis → tokenrouter |
| `web/src/components/MarketingLayout.tsx:94` | footer mono brand → tokenrouter |
| `web/src/components/Layout.tsx:153,221,406` | console sidebar / mobile header / version footer → tokenrouter |
| `web/src/pages/Login.tsx:47` | login brand → tokenrouter |
| `web/src/i18n/en.json` + `zh.json` | `home.brand`, `home.footer.brand` → `tokenrouter`; `marketing.tagline` → `tokenrouter — unified LLM gateway for OpenAI and Anthropic.` / `tokenrouter —— OpenAI 与 Anthropic 的统一 LLM 网关。`; `product.solution.title` → `How tokenrouter solves it` / `tokenrouter 怎么解决`; `product.architecture.gateway` → `tokenrouter` |
| `web/src/pages/Pricing.tsx:9-10` | both `TIER_CTA_HREF` mailtos → `sales@tokenrouter.local` |

Not renamed (repo reality, out of scope): GitHub repo URL `github.com/chenxiaoli/llm-gateway`, image `ghcr.io/chenxiaoli/llm-gateway`, `README.md` (0 mentions), `docs/` content, historical specs under `docs/superpowers/`, backend, v2.x tree.

## Part 2 — Home page structure (7 sections, top to bottom)

Existing skeleton (hero / 3 steps / quick start / CTA) is kept and extended; all copy is replaced per the tokenrouter doc.

### 2.1 Hero — 一句话定位

- Small badge above title: zh `自托管 · 数据不出域` / en `Self-hosted · your data never leaves` (bordered pill, `text-xs uppercase tracking-widest`).
- Two-line title, line 2 highlighted (`text-primary`):
  - zh: `一个端点` / `接入所有大模型`
  - en: `One endpoint` / `Every LLM provider`
- Description (doc header quote):
  - zh: `自托管的统一 LLM 网关。把 OpenAI、Anthropic 等多家供应商的 API 收敛到一个端点，统一管密钥、限流、计费与审计 —— 你的应用代码只和一个接口打交道。`
  - en: `The self-hosted unified LLM gateway. Converge OpenAI, Anthropic, and other providers behind one endpoint — unified keys, rate limits, billing, and audit — so your code talks to a single API.`
- CTAs unchanged in behavior: 开始使用 / Get Started (→ console login or dashboard), 快速开始 / Quick start (scroll to `#quickstart`).

### 2.2 客户在踩的坑 — compact pain rows

Single-column list (max-w-4xl), 5 rows: mono number `01–05` + bold title + one-liner. Not full cards — `/product` keeps the expanded 5+5.

| # | zh title — line | en title — line |
|---|---|---|
| 1 | 密钥散落、风险失控 — 每个模型一套 key，轮换靠人记，泄露靠人发现。 | Keys scattered, risk unmanaged — one key per model; rotation by memory, leaks by luck. |
| 2 | 协议不统一，换模型就要改代码 — 从 GPT 切到 Claude，得重写适配层。 | Fragmented protocols — switching from GPT to Claude means rewriting adapters. |
| 3 | 成本黑盒 — 哪个 key 在烧钱，月底才知道。 | Cost black box — which key is burning money surfaces at month-end. |
| 4 | 限流与稳定性单点依赖 — 单一供应商宕机，没有兜底。 | Single-vendor fragility — one provider outage and there is no fallback. |
| 5 | 审计缺失 — 出事故无法回溯，合规拿不出证据。 | No audit trail — incidents can't be traced; compliance can't be answered. |

Section footer link: `了解完整方案 →` / `See the full story →` → `/product`.

### 2.3 核心能力 — 7 compact cards

Grid `md:grid-cols-2 lg:grid-cols-3`, card = icon + title + one-liner (doc capability table, trimmed):

| Capability | zh | en |
|---|---|---|
| 统一端点 | 一个 /v1 端点代理所有上游模型。 | One /v1 endpoint proxies every upstream model. |
| 供应商与渠道管理 | 新增模型 = 加一条渠道，不碰业务代码。 | Adding a model means adding a channel — no code changes. |
| 协议翻译 + 负载均衡 | 网关做协议转换与流量分发，多家供应商互为兜底。 | The gateway translates and distributes; providers back each other up. |
| 密钥与限流托管 | 统一签发下游 key，泄露可即时吊销。 | Issue downstream keys centrally; revoke leaks in seconds. |
| 用量监控 | 按 key 统计成本、延迟、token 用量。 | Per-key cost, latency, and token stats. |
| 全量审计日志 | 每一次请求都留痕。 | Every request recorded. |
| 自托管 | 部署在你自己的环境，数据不出域。 | Runs in your own environment; data never leaves. |

Section footer link: `查看全部功能 →` / `Explore all features →` → `/features`.

### 2.4 客户得到的价值 — 5 value rows

Grid `md:grid-cols-2`, borderless rows (icon + bold label + one-liner), lighter than capability cards:

| zh | en |
|---|---|
| 研发提效 — 试新模型、做比价，从天级降到分钟级。 | Ship faster — try models and compare prices in minutes, not days. |
| 成本可控 — 按 key、按模型看清钱花在哪。 | Cost under control — see spend per key and per model. |
| 更稳 — 单一供应商故障时自动兜底。 | More resilient — automatic fallback when a vendor fails. |
| 安全合规 — 密钥集中托管，请求全留痕。 | Secure & compliant — keys centralized, requests recorded. |
| 自主可控 — 选型、数据、扩容都掌握在自己手里。 | Sovereign — model choice, data, and scaling stay in your hands. |

### 2.5 适用谁 — 4 audience pills

Centered `flex flex-wrap justify-center gap-3` pills (rounded-full border):

- zh: `在多个大模型间切换、比价、做 fallback 的 AI 团队` / `统一管理内部 API key 与成本的平台 · 中台团队` / `对数据驻留与调用审计有要求的企业（金融、政企、医疗）` / `对外提供 AI 能力的 SaaS / 应用开发商`
- en: `AI teams switching, price-comparing, and failing over across models` / `Platform teams unifying internal API keys and costs` / `Enterprises with data-residency and audit requirements (finance, government, healthcare)` / `SaaS and app vendors shipping AI features`

### 2.6 三步跑起来 + 快速开始

- How-it-works 3-step section kept (numbered cards + chevrons); copy realigned to the doc's 三步:
  1. zh `配置上游与渠道` — `后台配置上游供应商、模型与路由规则。` / en `Configure providers` — `Set up upstream providers, models, and routing rules in the console.`
  2. zh `统一端点发请求` — `网关做协议翻译与负载均衡，业务代码零改造。` / en `Route requests` — `The gateway translates protocols and load-balances — zero app changes.`
  3. zh `监控用量` — `按 key 监控成本、延迟与 token 用量。` / en `Monitor usage` — `Track cost, latency, and tokens per key.`
- Quick Start component kept as-is (OpenAI/Anthropic tabs, window chrome, cURL + SDK blocks, `dropIn` caption). Only the SDK examples gain comments:
  - `apiKey: 'sk-xxxx',` → line comment `// tokenrouter-issued key`
  - `baseURL: 'http://localhost:8080/v1',` → line comment `// your tokenrouter gateway`

### 2.7 CTA — 行动号召

- Title: zh `把「调模型」变成「用一个 API」` / en `From "calling models" to "one API"`
- Description: zh `自托管，分钟级部署，数据不出域。` / en `Self-hosted, deployed in minutes, data never leaves your machines.`
- Buttons: 进入控制台 / Go to Console (primary, same navigate logic) + 查看价格 / See pricing (ghost → `/pricing`).

### 2.8 Icon assignments (lucide-react)

- Capability cards (7, in order): `Globe`, `Layers`, `Shuffle`, `KeyRound`, `BarChart3`, `ScrollText`, `Server`
- Value rows (5, in order): `Zap`, `Wallet`, `ShieldCheck`, `Lock`, `Compass`
- Pain rows use mono numbers (`01`–`05`), no icons; audience pills have no icons; hero badge has no icon.

## Part 3 — i18n changes (en + zh mirrored)

| Namespace | Change |
|---|---|
| `home.hero.*` | **New keys** `badge`; title1/title2/description replaced per §2.1; `seeHowItWorks` value → 快速开始 / Quick start |
| `home.pain.*` | **New** — title, 5 × {title, line}, moreLabel |
| `home.capability.*` | **New** — title, 7 × {title, line}, moreLabel |
| `home.value.*` | **New** — title, 5 × {label, line} |
| `home.audience.*` | **New** — title, 4 pills |
| `home.howItWorks.*` | step titles/descs realigned per §2.6 (title key unchanged) |
| `home.quickStart.*` | unchanged (dropIn caption kept) |
| `home.cta.*` | title/description replaced; **new** `seePricing`; `goToDashboard` value → 进入控制台 / Go to Console |
| `home.brand`, `home.footer.brand`, `marketing.tagline`, `product.solution.title`, `product.architecture.gateway` | TokenVis → tokenrouter (both locales) |

## Part 4 — Testing

- `Home.test.tsx` — rewrite: hero (badge + both title lines + description regex `/talks to a single API/`), 5 pain rows, 7 capability titles, 5 value labels, 4 audience pills, 3 steps, quick-start tabs, CTA title + both buttons (pricing link href `/pricing`).
- `MarketingLayout.test.tsx` — brand assertions → `tokenrouter` (header span + footer tagline regex `/tokenrouter — unified LLM gateway/`).
- `Login.test.tsx` — brand assertion → `tokenrouter`.
- `Product.test.tsx` — `How tokenrouter solves it`.
- `Pricing.test.tsx` — both mailto hrefs → `sales@tokenrouter.local`.
- Full suite + `npm run build` must pass.

## Launch blocker

- Replace placeholder `sales@tokenrouter.local` (Pricing.tsx, both tiers) with the real sales inbox before tagging any release that includes this revision. (Renamed from `sales@tokenvis.local` — the blocker carries over.)

## Out of scope

- GitHub repo / docker image rename (`ghcr.io/chenxiaoli/llm-gateway` stays).
- README, `docs/` content, historical specs (records, not rewritten).
- v2.x (develop) pages and backend.
- Real external site (tokenrouter.gottao.com) or company contact wiring.
- Analytics/A-B testing infrastructure.
