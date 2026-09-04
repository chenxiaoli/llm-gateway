# v1.x self-hosted editions revision — design spec

**Date:** 2026-09-04
**Branch:** `release-1.x` (follows `2026-09-04-v1-landing-page-design.md`, already implemented at commits `d237e4d..4b28f4c`)
**Status:** Draft → user review

## Goal

Rework the three marketing pages so the product / features / pricing story matches v1.x reality: **there is no SaaS. Every deployment is an independent docker instance run by the customer.** Remove the invented Cloud/waitlist tier, replace it with a support-based Team tier, and make "self-hosted docker, your data never leaves your infrastructure" a visible selling point across all three pages.

## Context

The landing-page revamp (previous spec) shipped a 3-tier pricing page: Community ($0) / Cloud (waitlist, "hosted by us") / Enterprise. The Cloud tier describes a SaaS that does not exist in v1.x — no hosted infrastructure, no billing, no multi-tenant hosting. The repo's actual deployment model is `Dockerfile` + `docker-compose.yml` at repo root: a single image `ghcr.io/chenxiaoli/llm-gateway` running three roles (gateway / usage-worker / audit-worker), with Postgres as an external dependency (documented in `docs/dev-deploy.md`).

This revision removes the false SaaS claims and repositions self-hosting as the product.

## Decisions locked (per user)

| Question | Decision | Reason |
|---|---|---|
| Tier structure | **3 tiers, all self-hosted docker**: Community / Team / Enterprise | User: "v1.x 没有 SaaS 版，都是独立部署 docker 部署实例"; keeps an upgrade path without inventing hosting |
| Team tier price display | **起步价** — zh `¥5,000/年起`, en `$699/yr (from)` | Credible anchor without locking an exact quote |
| Enterprise price display | **定制 / Custom** (unchanged) | Standard OSS-enterprise pattern |
| Scope | **All three pages** (Pricing + Product + Features) | User chose "三页全部调整" |
| Sales contact | **mailto with placeholder** `sales@tokenvis.local` | User chose "先占位后替换"; flagged as launch-blocker below |
| What differentiates tiers | **Support level only** — features identical across tiers | Honest: no code-enforced feature gating exists in v1.x |
| Brand | **Stays TokenVis** — no rename | User: "暂不改名". The tokenrouter copy doc (tokenrouter.gottao.com / 近道咨询 Gottao) is a *content source only*; rename deferred |
| tokenrouter copy integration | **Merged into this revision, executed once** | User chose "合并成一次做" — avoids editing the same i18n strings twice |
| Product problem/solution structure | **5 pain points from the copy, 1:1 solution mapping** (replaces current 3+3 cards) | User chose "按文案 5 痛点重排": 密钥散落 / 协议不统一 / 成本黑盒 / 限流稳定性 / 审计缺失 |

## Pricing page (largest change)

### Tier cards (3, replacing current Community/Cloud/Enterprise)

| | Community | Team | Enterprise |
|---|---|---|---|
| Price | **¥0** / **$0** | **¥5,000/年起** / **$699/yr (from)** | **定制** / **Custom** |
| Tagline | 自托管，功能全量。/ Self-hosted, full functionality. | 年费技术支持，同样自托管。/ Annual support plan, same self-hosted deployment. | 商业授权 + SLA。/ Commercial license + SLA. |
| Deployment | docker 自部署 / Self-hosted docker | docker 自部署 / Self-hosted docker | docker 自部署或本地部署 / Self-hosted docker or on-prem |
| License | AGPLv3 | AGPLv3 + 支持合同 / AGPLv3 + support contract | 商业授权 / Commercial license |
| Support | GitHub Issues | 邮件工单，工作日响应 / Email tickets, business-day response | 专属支持 + SLA / Dedicated support + SLA |
| CTA | View on GitHub → `https://github.com/chenxiaoli/llm-gateway` | 邮件询价 / Email us → `mailto:sales@tokenvis.local?subject=Team%20plan%20inquiry` | 邮件询价 / Email us → `mailto:sales@tokenvis.local?subject=Enterprise%20inquiry` |

Community card keeps the plain card style; Team and Enterprise get the highlighted (`border-primary/30 bg-primary/5`) style — Team becomes the middle highlighted card, Enterprise the strongest.

### Docker quick-deploy block (new, below tier cards)

A compact code block showing the real compose topology (trimmed from the repo's actual `docker-compose.yml`), with a one-line caption:

```
# docker-compose.yml (excerpt — one image, three roles)
services:
  gateway:        # API server, :8080
    image: ghcr.io/chenxiaoli/llm-gateway:latest
  usage-worker:   # usage aggregation
    image: ghcr.io/chenxiaoli/llm-gateway:latest
  audit-worker:   # async audit ingestion
    image: ghcr.io/chenxiaoli/llm-gateway:latest
```

Caption (zh): 下载即部署 —— 网关、用量、审计三个角色跑在你自己的 docker 里，数据不出你的机器。
Caption (en): Deploy in minutes — gateway, usage, and audit roles run in your own docker; your data never leaves your machines.

### Support-level matrix (replaces the feature-comparison matrix)

Rows (all contractual differentiators — no invented feature gating):

| 支持项 / Support | Community | Team | Enterprise |
|---|---|---|---|
| 全部 v1.x 功能 / All v1.x features | ✓ | ✓ | ✓ |
| docker 自部署 / Self-hosted docker | ✓ | ✓ | ✓ |
| GitHub Issues 支持 | ✓ | ✓ | ✓ |
| 邮件工单支持 / Email ticket support | — | ✓ | ✓ |
| 响应时效 / Response time | 尽力而为 / Best effort | 工作日 24h / 24h business days | SLA 定制 / Custom SLA |
| 版本升级协助 / Upgrade assistance | — | ✓ | ✓ |
| AGPLv3 豁免商业授权 / Commercial license (AGPLv3 exemption) | — | — | ✓ |
| 定制 SLA / 定制开发 / Custom SLA & development | — | — | ✓ |

The old matrix rows (5 feature groups, SSO/SAML, custom SLA, audit retention 30/90/custom) are **removed**: SSO does not exist in v1.x, and audit retention is a config value (`config.toml`), identical across tiers — claiming tiered retention would repeat the invented-paid-feature mistake.

### FAQ (4 entries, rewritten)

1. **数据存在哪里？ / Where does my data live?**
   全部在你自己的 docker 实例和数据库里。没有 SaaS、没有托管后台、没有任何数据流向我们。
   *Everything stays in your own docker instances and database. There is no SaaS, no hosted backend, and no data ever flows to us.*
2. **Team 和 Community 功能有区别吗？ / Do Team and Community differ in features?**
   没有任何区别。三个版本功能完全一致，付费档购买的是支持服务（工单渠道、响应时效、升级协助），不是功能解锁。
   *None. All three editions ship identical features — paid tiers buy support (ticket channel, response time, upgrade assistance), not feature unlocks.*
3. **Enterprise 商业授权解决什么？ / What does the Enterprise commercial license solve?**
   两件事：AGPLv3 传染豁免（无需开源你的修改），以及带 SLA 的专属支持。部署仍然在你自己的基础设施上。
   *Two things: an AGPLv3 exemption (no obligation to open-source your modifications) and dedicated support with an SLA. Deployment stays on your own infrastructure.*
4. **可以基于 AGPLv3 自托管吗？ / Can I self-host under AGPLv3?** (kept from previous spec)
   可以。Community 版基于 AGPLv3，自己部署完全免费；对外分发修改版本需保持同协议。
   *Yes. The Community edition is AGPLv3 — self-host it free of charge; modifications you distribute must remain AGPLv3.*

The waitlist question is deleted with the Cloud tier.

## Product page (medium change)

- **Hero subtitle** — reworded to the copy's positioning line, with the self-hosting sentence appended:
  - zh: 把 OpenAI、Anthropic 等多家供应商的 API 收敛到一个端点，统一管密钥、限流、计费与审计 —— 你的应用代码只和一个接口打交道。**docker 实例自部署 —— 没有 SaaS，数据不离开你的基础设施。**
  - en: Converge OpenAI, Anthropic, and other providers behind one endpoint — unified keys, rate limits, billing, and audit, so your code talks to a single API. **Self-hosted as a docker instance — no SaaS, your data never leaves your infrastructure.**
- **Problem/solution cards** — restructured per the copy: **5 problem cards** (密钥散落、风险失控 / 协议不统一，换模型要改代码 / 成本黑盒 / 限流与稳定性单点依赖 / 审计缺失) with **5 solution cards in matching order** (密钥与限流托管 / 统一端点 + 协议翻译 / 用量监控 / 负载均衡与兜底 / 全量审计日志). Grid becomes `md:grid-cols-2 lg:grid-cols-3` for 5 cards. Copy source: the tokenrouter doc's 客户在踩的坑 + 核心能力 sections.
- **Architecture section** — keep the existing client → gateway → providers flow; add a **deployment topology** row beneath it:
  - Label: 部署拓扑 / Deployment topology
  - Three role chips (from the real single image): `gateway`（API :8080）/ `usage-worker`（用量统计）/ `audit-worker`（审计落库）, plus an external-dependency chip: Postgres（外部）
  - Annotation line: 单镜像三角色，全部运行在你的 docker 里。/ One image, three roles — all running in your own docker.
- Benefits section — **removed** (post-review fix, 2026-09-04): after the 5-solution restructure it duplicated 4/6 cards (统一 API ≈ solution 2, 智能路由 ≈ solution 4, 审计留痕 ≈ solution 5, 即插即用 ≈ solution 2 body), and its only unique card claimed 多租户 — a v2.x feature that does not exist in v1.x (flat `users` table, roles `admin`/`user`, no orgs/invitations; zero grep hits for org/tenant/invite in `crates/`). The two real, unique details (月度预算 `budget_monthly`, 可充值余额 accounts/transactions tables) were folded into solution card 3's body.

## Features page (smallest change)

- **Hero subtitle** replaced:
  - zh: 全部功能，每个版本都全量包含 —— 版本之间只有支持等级不同。
  - en: Every feature, in every edition — tiers differ only in support level.
- The `multitenancy` section is **removed** (post-review fix, 2026-09-04): it claimed orgs / member roles / email invitations / platform admins — all v2.x features absent from v1.x. 4 sections remain: routing, cost, observability, compatibility (which matches the tokenrouter copy's capability table — it lists no multi-tenancy). The other sections are unchanged (verified against v1.x source in the previous round; `Model fallback chains` already corrected).

## i18n changes (en + zh, mirrored)

| Namespace | Change |
|---|---|
| `pricing.community.*` | Update tagline/support/CTA keys; keep name `$0` price |
| `pricing.cloud.*` | **Deleted entirely**, replaced by `pricing.team.*` (new name/price/tagline/license/deployment/support/cta) |
| `pricing.enterprise.*` | Update deployment/support wording to self-hosted phrasing |
| `pricing.deploy.*` | **New** — title, caption, 3 role labels, postgres label for the quick-deploy block |
| `pricing.matrix.*` | Rows replaced with the 8 support-level rows above; group/sso/customSla/audit* keys deleted |
| `pricing.faq.*` | q1–q4 rewritten per above |
| `product.hero.subtitle` | Reworded to the copy's positioning line + self-hosting sentence |
| `product.problem.card1-5*` / `product.solution.card1-5*` | **Replaced** — 5 problem cards + 5 solution cards from the tokenrouter copy (old 3+3 card keys deleted) |
| `product.architecture.*` | Add topology label + 3 role labels + postgres label + annotation |
| `product.benefits.*` | **Deleted entirely** (post-review fix — duplicated the solution cards; 多租户 claim false in v1.x); `product.solution.card3Body` gains 月度预算 / 可充值余额 |
| `features.hero.subtitle` | Replaced per above |
| `features.multitenancy.*` | **Deleted entirely** (post-review fix — orgs/roles/invitations are v2.x-only) |

## Launch blocker (must do before tagging any release that includes this)

- Replace placeholder `sales@tokenvis.local` in Pricing.tsx with the real sales inbox. Tracked here deliberately — the placeholder is a user decision, not an oversight.

## Testing

- `Pricing.test.tsx` — rewrite: 3 tier cards (Team replaces Cloud; Team shows 起步价/from-price), 3 CTAs (GitHub + 2 mailto), deploy block renders 3 role labels, matrix has the 8 support rows with correct ✓/—/text cells, FAQ has the 4 new questions.
- `Product.test.tsx` — add: deployment topology renders `gateway` / `usage-worker` / `audit-worker` role chips + Postgres label; rewrite the problem/solution tests for 5 cards each (new titles); update the hero subtitle assertion to the reworded copy; benefits tests replaced with absence assertions (`What you get` / `Multi-tenant` absent) plus a budget/balance regex on solution card 3 (post-review fix).
- `Features.test.tsx` — update hero subtitle assertion; section test now covers the 4 remaining headings and asserts `Multi-tenancy` is absent (post-review fix).
- `MarketingLayout` tests unchanged.
- Full suite + `npm run build` must pass.

## Out of scope

- Brand rename to tokenrouter (user: "暂不改名" — the tokenrouter copy doc informs wording only; site/company references in it, e.g. tokenrouter.gottao.com / 近道咨询 Gottao, are NOT added to the pages).

- Nav label changes ("价格/Pricing" stays — three priced tiers still make it a pricing page).
- Any real billing, contact form, or waitlist backend.
- SSO/SAML, tiered audit retention, or any other feature-gating claims.
- Changes to `docs/dev-deploy.md` or the compose file itself (marketing shows a trimmed excerpt; the file is the source of truth).
- v2.x pages (this revision is release-1.x only).
