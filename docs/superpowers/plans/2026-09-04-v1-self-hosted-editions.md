# v1.x Self-Hosted Editions Revision — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Rework the three marketing pages (Pricing / Product / Features) so the tier story matches v1.x reality: no SaaS, every edition is a self-hosted docker instance; paid tiers buy support, not features.

**Architecture:** Pure frontend revision on branch `release-1.x`. i18n-first: replace the `pricing.*` namespace in `web/src/i18n/en.json` + `zh.json` (delete `pricing.cloud.*`, add `pricing.team.*` + `pricing.deploy.*`, swap the feature matrix for a support-level matrix, rewrite the FAQ), then rewrite `Pricing.tsx` around the new keys; on Product, reword the hero to the tokenrouter copy's positioning, restructure problem/solution into the copy's 5 pain points with 5 matching solutions, and add a deployment-topology block; reword the Features hero. No backend, no router, no `docker-compose.yml` changes. Brand stays **TokenVis** (user: 暂不改名).

**Tech Stack:** React 18 + TypeScript, react-i18next (en/zh mirrored), Tailwind + daisyUI, vitest + @testing-library/react via `renderWithProviders` (`web/src/test/render`).

**Spec:** `docs/superpowers/specs/2026-09-04-v1-self-hosted-editions-design.md` (commit `f07aa44`) — source of truth for all copy.

---

## Baseline facts (verified 2026-09-04)

- Branch `release-1.x`; landing pages already shipped at `d237e4d..4b28f4c`. Working directly on the branch (no worktree).
- `web/src/pages/Pricing.tsx` (173 lines): `TIERS = ['community', 'cloud', 'enterprise']`, `TIER_CTA_HREF` uses `sales@tokenvis.example`, 8-row feature matrix, FAQ q1–q4.
- `web/src/pages/Pricing.test.tsx` (124 lines): 8 tests, will be **fully rewritten**.
- `web/src/pages/Product.tsx` (121 lines): architecture grid is the 3-block `client → gateway → providers` flow; the grid's closing `</div>` is immediately followed by the container's closing `</div>` (insertion point for the topology block).
- `web/src/pages/Product.test.tsx` (88 lines): 5 tests, inline `renderWithProviders` per test (no helper function) — **fully rewritten** by this task (hero assertion changes because the subtitle is reworded, problem/solution tests change to 5 cards each, topology test is new).
- `web/src/pages/Features.tsx`: needs **no code change** (hero subtitle is i18n-only). Only `Features.test.tsx` line 28 (`/No upsells/`) changes.
- i18n: the whole `pricing` namespace is the **last top-level key** in both `en.json` (lines 1297–1358) and `zh.json` (lines 1297–1359). `product.architecture` is at en.json:1230–1235 / zh.json:1230–1235. `features.hero` at en.json:1252–1256 / zh.json:1252–1256. Tests run in the **en** locale.
- Grep confirms `cloud`/`waitlist`/`tokenvis.example` appear ONLY in `Pricing.tsx`, `Pricing.test.tsx`, and the i18n pricing sections — all rewritten by this plan.
- **Spec-consistency fix (deliberate):** the spec's i18n table omits `pricing.hero.subtitle`, but the current value "Self-host for free. Hosted and Enterprise are coming." claims a SaaS that will not exist. Task 1 rewrites it — required by the spec's own Goal section.
- Launch blocker (tracked in spec, NOT fixed by this plan): `sales@tokenvis.local` is a placeholder — must be replaced before tagging any release that includes this revision.

## Hard rules for implementers (lessons from the landing-page plan)

1. Template literals MUST interpolate with `${...}` — e.g. `` t(`pricing.${tier}.name`) ``, never `` t(`pricing.{tier}.name`) ``.
2. Use `===` / `!==` only. Never `=== ===` or dangling `== ?`.
3. Test queries: tier names appear in cards AND matrix headers — always scope with `within(screen.getByRole('article', { name: '...' }))`. Text cells contain sr-only text ("Included"/"Not included"), so assert cells with `toHaveTextContent(...)`, not `getByText`.
4. Every `npm`/`node` command starts with `source ~/.nvm/nvm.sh` (system Node is v12 and breaks things). Run `git` from `/workspace/llm-gateway`, never from `web/`.
5. JSX in i18n values: none — all new values are plain strings. Em dashes (`—`) are literal characters, copy them exactly.

---

### Task 1: Pricing page — Team tier, support matrix, docker deploy block

**Files:**
- Modify: `web/src/pages/Pricing.test.tsx` (full rewrite)
- Modify: `web/src/i18n/en.json` (replace whole `pricing` namespace, lines 1297–1358)
- Modify: `web/src/i18n/zh.json` (replace whole `pricing` namespace, lines 1297–1359)
- Modify: `web/src/pages/Pricing.tsx` (full rewrite)

- [ ] **Step 1: Rewrite the test file (failing first)**

Replace the ENTIRE contents of `web/src/pages/Pricing.test.tsx` with:

```tsx
import { describe, it, expect, vi, beforeEach } from 'vitest';
import { screen, within } from '@testing-library/react';
import { renderWithProviders } from '../test/render';
import { Routes, Route } from 'react-router-dom';
import MarketingLayout from '../components/MarketingLayout';
import Pricing from './Pricing';

vi.mock('../api/client', async () => {
  const actual = await vi.importActual('../api/client');
  return { ...actual, getToken: () => null };
});

beforeEach(() => {
  localStorage.removeItem('theme');
});

function renderPricing() {
  return renderWithProviders(
    <Routes>
      <Route element={<MarketingLayout />}>
        <Route path="/pricing" element={<Pricing />} />
      </Route>
    </Routes>,
    { route: '/pricing' },
  );
}

describe('Pricing page', () => {
  it('renders hero title and subtitle', () => {
    renderPricing();
    expect(screen.getByRole('heading', { level: 1, name: 'Pricing' })).toBeInTheDocument();
    expect(
      screen.getByText('All editions are self-hosted docker. Start free, pay only for support.'),
    ).toBeInTheDocument();
  });

  it('renders 3 tier cards with correct names, taglines and prices', () => {
    renderPricing();

    const community = screen.getByRole('article', { name: 'Community' });
    expect(within(community).getByText('Self-hosted, full functionality.')).toBeInTheDocument();
    expect(within(community).getByText('$0')).toBeInTheDocument();

    const team = screen.getByRole('article', { name: 'Team' });
    expect(within(team).getByText('Annual support plan, same self-hosted deployment.')).toBeInTheDocument();
    expect(within(team).getByText('from $699')).toBeInTheDocument();
    expect(within(team).getByText('/ yr')).toBeInTheDocument();

    const enterprise = screen.getByRole('article', { name: 'Enterprise' });
    expect(within(enterprise).getByText('Commercial license + SLA.')).toBeInTheDocument();
    expect(within(enterprise).getByText('Custom')).toBeInTheDocument();
  });

  it('renders per-tier license / deployment / support rows', () => {
    renderPricing();

    const community = screen.getByRole('article', { name: 'Community' });
    expect(within(community).getByText('License: AGPLv3')).toBeInTheDocument();
    expect(within(community).getByText('Deployment: Self-hosted docker')).toBeInTheDocument();
    expect(within(community).getByText('Support: GitHub Issues')).toBeInTheDocument();

    const team = screen.getByRole('article', { name: 'Team' });
    expect(within(team).getByText('License: AGPLv3 + support contract')).toBeInTheDocument();
    expect(within(team).getByText('Deployment: Self-hosted docker')).toBeInTheDocument();
    expect(within(team).getByText('Support: Email tickets, business-day response')).toBeInTheDocument();

    const enterprise = screen.getByRole('article', { name: 'Enterprise' });
    expect(within(enterprise).getByText('License: Commercial')).toBeInTheDocument();
    expect(within(enterprise).getByText('Deployment: Self-hosted docker or on-prem')).toBeInTheDocument();
    expect(within(enterprise).getByText('Support: Dedicated support + SLA')).toBeInTheDocument();
  });

  it('renders 3 tier CTAs pointing at the right destinations', () => {
    renderPricing();

    expect(screen.getByRole('link', { name: 'View on GitHub' })).toHaveAttribute(
      'href',
      'https://github.com/chenxiaoli/llm-gateway',
    );
    expect(
      within(screen.getByRole('article', { name: 'Team' })).getByRole('link', { name: 'Email us' }),
    ).toHaveAttribute('href', 'mailto:sales@tokenvis.local?subject=Team%20plan%20inquiry');
    expect(
      within(screen.getByRole('article', { name: 'Enterprise' })).getByRole('link', { name: 'Email us' }),
    ).toHaveAttribute('href', 'mailto:sales@tokenvis.local?subject=Enterprise%20inquiry');
  });

  it('renders docker quick-deploy block with the compose topology', () => {
    renderPricing();

    expect(screen.getByText('Quick deploy')).toBeInTheDocument();
    expect(screen.getByText(/# docker-compose\.yml — one image, three roles/)).toBeInTheDocument();
    expect(screen.getByText(/gateway:\s+# API server, :8080/)).toBeInTheDocument();
    expect(screen.getByText(/usage-worker:\s+# usage aggregation/)).toBeInTheDocument();
    expect(screen.getByText(/audit-worker:\s+# async audit ingestion/)).toBeInTheDocument();
    expect(screen.getByText(/# Postgres: external/)).toBeInTheDocument();
    expect(
      screen.getByText(
        'Deploy in minutes — gateway, usage, and audit roles run in your own docker; your data never leaves your machines.',
      ),
    ).toBeInTheDocument();
  });

  it('renders support-level matrix with 8 rows', () => {
    renderPricing();

    expect(screen.getByText('Support levels')).toBeInTheDocument();
    expect(screen.getAllByRole('row')).toHaveLength(9); // 1 header + 8 support rows

    const emailRow = screen.getByText('Email ticket support').closest('tr');
    const emailCells = within(emailRow as HTMLElement).getAllByRole('cell');
    expect(emailCells[1]).toHaveTextContent('Not included');
    expect(emailCells[2]).toHaveTextContent('Included');
    expect(emailCells[3]).toHaveTextContent('Included');

    const responseRow = screen.getByText('Response time').closest('tr');
    const responseCells = within(responseRow as HTMLElement).getAllByRole('cell');
    expect(responseCells[1]).toHaveTextContent('Best effort');
    expect(responseCells[2]).toHaveTextContent('24h business days');
    expect(responseCells[3]).toHaveTextContent('Custom SLA');

    const upgradeRow = screen.getByText('Upgrade assistance').closest('tr');
    const upgradeCells = within(upgradeRow as HTMLElement).getAllByRole('cell');
    expect(upgradeCells[1]).toHaveTextContent('Not included');
    expect(upgradeCells[2]).toHaveTextContent('Included');
    expect(upgradeCells[3]).toHaveTextContent('Included');

    const licenseRow = screen.getByText('Commercial license (AGPLv3 exemption)').closest('tr');
    const licenseCells = within(licenseRow as HTMLElement).getAllByRole('cell');
    expect(licenseCells[1]).toHaveTextContent('Not included');
    expect(licenseCells[2]).toHaveTextContent('Not included');
    expect(licenseCells[3]).toHaveTextContent('Included');
  });

  it('renders FAQ with 4 questions and answers', () => {
    renderPricing();
    expect(screen.getByText('Frequently asked questions')).toBeInTheDocument();
    expect(screen.getByText('Where does my data live?')).toBeInTheDocument();
    expect(screen.getByText('Do Team and Community differ in features?')).toBeInTheDocument();
    expect(screen.getByText('What does the Enterprise commercial license solve?')).toBeInTheDocument();
    expect(screen.getByText('Can I self-host under AGPLv3?')).toBeInTheDocument();
    expect(screen.getByText(/no data ever flows to us/)).toBeInTheDocument();
    expect(screen.getByText(/not feature unlocks/)).toBeInTheDocument();
    expect(screen.getByText(/Deployment stays on your own infrastructure/)).toBeInTheDocument();
  });
});
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `source ~/.nvm/nvm.sh && cd /workspace/llm-gateway/web && npm test -- --run src/pages/Pricing.test.tsx`
Expected: FAIL — first failures like "Unable to find an article with the name 'Team'" and "Unable to find an element with the text 'All editions are self-hosted docker...'" (component still renders Cloud tier). All 8 tests may not run; at least the tier-card and hero tests must fail.

- [ ] **Step 3: Replace the `pricing` namespace in `en.json`**

In `web/src/i18n/en.json`, replace the ENTIRE `"pricing": { ... }` object (currently lines 1297–1358 — everything from the line `  "pricing": {` through its closing `  }` just before the file's final `}`) with:

```json
  "pricing": {
    "hero": {
      "title": "Pricing",
      "subtitle": "All editions are self-hosted docker. Start free, pay only for support."
    },
    "community": {
      "name": "Community",
      "price": "$0",
      "period": "forever",
      "tagline": "Self-hosted, full functionality.",
      "cta": "View on GitHub",
      "license": "AGPLv3",
      "deployment": "Self-hosted docker",
      "support": "GitHub Issues"
    },
    "team": {
      "name": "Team",
      "price": "from $699",
      "period": "yr",
      "tagline": "Annual support plan, same self-hosted deployment.",
      "cta": "Email us",
      "license": "AGPLv3 + support contract",
      "deployment": "Self-hosted docker",
      "support": "Email tickets, business-day response"
    },
    "enterprise": {
      "name": "Enterprise",
      "price": "Custom",
      "period": "",
      "tagline": "Commercial license + SLA.",
      "cta": "Email us",
      "license": "Commercial",
      "deployment": "Self-hosted docker or on-prem",
      "support": "Dedicated support + SLA"
    },
    "deploy": {
      "title": "Quick deploy",
      "gatewayRole": "API server, :8080",
      "usageRole": "usage aggregation",
      "auditRole": "async audit ingestion",
      "postgres": "Postgres: external",
      "caption": "Deploy in minutes — gateway, usage, and audit roles run in your own docker; your data never leaves your machines."
    },
    "matrix": {
      "title": "Support levels",
      "groups": "Support",
      "allFeatures": "All v1.x features",
      "selfHosted": "Self-hosted docker",
      "githubSupport": "GitHub Issues support",
      "emailSupport": "Email ticket support",
      "responseTime": "Response time",
      "responseBestEffort": "Best effort",
      "response24h": "24h business days",
      "responseSla": "Custom SLA",
      "upgrade": "Upgrade assistance",
      "commercialLicense": "Commercial license (AGPLv3 exemption)",
      "customDev": "Custom SLA & development"
    },
    "faq": {
      "title": "Frequently asked questions",
      "q1": "Where does my data live?",
      "a1": "Everything stays in your own docker instances and database. There is no SaaS, no hosted backend, and no data ever flows to us.",
      "q2": "Do Team and Community differ in features?",
      "a2": "None. All three editions ship identical features — paid tiers buy support (ticket channel, response time, upgrade assistance), not feature unlocks.",
      "q3": "What does the Enterprise commercial license solve?",
      "a3": "Two things: an AGPLv3 exemption (no obligation to open-source your modifications) and dedicated support with an SLA. Deployment stays on your own infrastructure.",
      "q4": "Can I self-host under AGPLv3?",
      "a4": "Yes. The Community edition is AGPLv3 — self-host it free of charge; modifications you distribute must remain AGPLv3."
    }
  }
```

Note: the old keys `cloud.*`, `matrix.groupRouting/groupCost/groupObservability/groupMultitenancy/groupCompatibility/sso/customSla/auditRetention/audit30/audit90/auditCustom` are all deleted — they must NOT survive this edit.

- [ ] **Step 4: Replace the `pricing` namespace in `zh.json`**

In `web/src/i18n/zh.json`, replace the ENTIRE `"pricing": { ... }` object (currently lines 1297–1359, same boundaries as en.json) with the exact zh mirror:

```json
  "pricing": {
    "hero": {
      "title": "价格",
      "subtitle": "所有版本均为 docker 自部署。从免费开始，付费只买支持。"
    },
    "community": {
      "name": "Community",
      "price": "¥0",
      "period": "永久",
      "tagline": "自托管，功能全量。",
      "cta": "在 GitHub 上查看",
      "license": "AGPLv3",
      "deployment": "docker 自部署",
      "support": "GitHub Issues"
    },
    "team": {
      "name": "Team",
      "price": "¥5,000",
      "period": "年起",
      "tagline": "年费技术支持，同样自托管。",
      "cta": "邮件询价",
      "license": "AGPLv3 + 支持合同",
      "deployment": "docker 自部署",
      "support": "邮件工单，工作日响应"
    },
    "enterprise": {
      "name": "Enterprise",
      "price": "定制",
      "period": "",
      "tagline": "商业授权 + SLA。",
      "cta": "邮件询价",
      "license": "商业",
      "deployment": "docker 自部署或本地部署",
      "support": "专属支持 + SLA"
    },
    "deploy": {
      "title": "快速部署",
      "gatewayRole": "API 服务，:8080",
      "usageRole": "用量统计",
      "auditRole": "审计落库",
      "postgres": "Postgres：外部依赖",
      "caption": "下载即部署 —— 网关、用量、审计三个角色跑在你自己的 docker 里，数据不出你的机器。"
    },
    "matrix": {
      "title": "支持等级",
      "groups": "支持项",
      "allFeatures": "全部 v1.x 功能",
      "selfHosted": "docker 自部署",
      "githubSupport": "GitHub Issues 支持",
      "emailSupport": "邮件工单支持",
      "responseTime": "响应时效",
      "responseBestEffort": "尽力而为",
      "response24h": "工作日 24h",
      "responseSla": "SLA 定制",
      "upgrade": "版本升级协助",
      "commercialLicense": "AGPLv3 豁免商业授权",
      "customDev": "定制 SLA / 定制开发"
    },
    "faq": {
      "title": "常见问题",
      "q1": "数据存在哪里？",
      "a1": "全部在你自己的 docker 实例和数据库里。没有 SaaS、没有托管后台、没有任何数据流向我们。",
      "q2": "Team 和 Community 功能有区别吗？",
      "a2": "没有任何区别。三个版本功能完全一致，付费档购买的是支持服务（工单渠道、响应时效、升级协助），不是功能解锁。",
      "q3": "Enterprise 商业授权解决什么？",
      "a3": "两件事：AGPLv3 传染豁免（无需开源你的修改），以及带 SLA 的专属支持。部署仍然在你自己的基础设施上。",
      "q4": "可以基于 AGPLv3 自托管吗？",
      "a4": "可以。Community 版基于 AGPLv3，自己部署完全免费；对外分发修改版本需保持同协议。"
    }
  }
```

- [ ] **Step 5: Validate both JSON files parse**

Run: `source ~/.nvm/nvm.sh && cd /workspace/llm-gateway/web && node -e "['en','zh'].forEach(l=>{JSON.parse(require('fs').readFileSync('src/i18n/'+l+'.json','utf8'))});console.log('i18n JSON valid')"`
Expected: `i18n JSON valid`

- [ ] **Step 6: Rewrite `Pricing.tsx`**

Replace the ENTIRE contents of `web/src/pages/Pricing.tsx` with:

```tsx
import { Check, Minus } from 'lucide-react';
import { useTranslation } from 'react-i18next';

const TIERS = ['community', 'team', 'enterprise'] as const;
type Tier = (typeof TIERS)[number];

const TIER_CTA_HREF: Record<Tier, string> = {
  community: 'https://github.com/chenxiaoli/llm-gateway',
  team: 'mailto:sales@tokenvis.local?subject=Team%20plan%20inquiry',
  enterprise: 'mailto:sales@tokenvis.local?subject=Enterprise%20inquiry',
};

const TIER_CARD_STYLE: Record<Tier, string> = {
  community: 'border-base-300/50 bg-base-100',
  team: 'border-primary/30 bg-primary/5',
  enterprise: 'border-primary/50 bg-primary/10',
};

const TIER_DETAILS = [
  { label: 'License', field: 'license' },
  { label: 'Deployment', field: 'deployment' },
  { label: 'Support', field: 'support' },
] as const;

const MATRIX_ROWS = [
  { labelKey: 'pricing.matrix.allFeatures', cells: ['✓', '✓', '✓'] },
  { labelKey: 'pricing.matrix.selfHosted', cells: ['✓', '✓', '✓'] },
  { labelKey: 'pricing.matrix.githubSupport', cells: ['✓', '✓', '✓'] },
  { labelKey: 'pricing.matrix.emailSupport', cells: ['—', '✓', '✓'] },
  {
    labelKey: 'pricing.matrix.responseTime',
    cells: ['pricing.matrix.responseBestEffort', 'pricing.matrix.response24h', 'pricing.matrix.responseSla'],
  },
  { labelKey: 'pricing.matrix.upgrade', cells: ['—', '✓', '✓'] },
  { labelKey: 'pricing.matrix.commercialLicense', cells: ['—', '—', '✓'] },
  { labelKey: 'pricing.matrix.customDev', cells: ['—', '—', '✓'] },
] as const;

const FAQ_KEYS = ['1', '2', '3', '4'] as const;

export default function Pricing() {
  const { t } = useTranslation();

  const deployCode = [
    '# docker-compose.yml — one image, three roles',
    'services:',
    `  gateway:        # ${t('pricing.deploy.gatewayRole')}`,
    '    image: ghcr.io/chenxiaoli/llm-gateway:latest',
    `  usage-worker:   # ${t('pricing.deploy.usageRole')}`,
    '    image: ghcr.io/chenxiaoli/llm-gateway:latest',
    `  audit-worker:   # ${t('pricing.deploy.auditRole')}`,
    '    image: ghcr.io/chenxiaoli/llm-gateway:latest',
    `  # ${t('pricing.deploy.postgres')}`,
  ].join('\n');

  return (
    <>
      <section className="pt-16 pb-12 px-6">
        <div className="max-w-6xl mx-auto">
          <div className="max-w-3xl">
            <h1 className="text-5xl sm:text-6xl font-bold tracking-tight leading-[1.1] mb-6">
              {t('pricing.hero.title')}
            </h1>
            <p className="text-lg text-base-content/55 leading-relaxed max-w-2xl">
              {t('pricing.hero.subtitle')}
            </p>
          </div>
        </div>
      </section>

      {/* Tier cards */}
      <section className="py-12 px-6">
        <div className="max-w-6xl mx-auto">
          <div className="grid grid-cols-1 md:grid-cols-3 gap-6">
            {TIERS.map((tier) => {
              const period = t(`pricing.${tier}.period`);
              return (
                <article
                  key={tier}
                  aria-labelledby={`tier-${tier}-name`}
                  className={`rounded-2xl border p-8 ${TIER_CARD_STYLE[tier]}`}
                >
                  <h2 id={`tier-${tier}-name`} className="text-2xl font-bold mb-2">
                    {t(`pricing.${tier}.name`)}
                  </h2>
                  <p className="text-sm text-base-content/55 mb-6">{t(`pricing.${tier}.tagline`)}</p>
                  <div className="mb-6">
                    <span className="text-4xl font-bold">{t(`pricing.${tier}.price`)}</span>
                    {period && <span className="ml-2 text-base-content/50 text-sm">/ {period}</span>}
                  </div>
                  <ul className="space-y-2 mb-8 text-sm">
                    {TIER_DETAILS.map((detail) => (
                      <li key={detail.field} className="flex items-start gap-2">
                        <Check className="h-4 w-4 text-primary mt-0.5 shrink-0" aria-hidden="true" />
                        <span>
                          {detail.label}: {t(`pricing.${tier}.${detail.field}`)}
                        </span>
                      </li>
                    ))}
                  </ul>
                  <a
                    href={TIER_CTA_HREF[tier]}
                    className={`btn btn-block ${tier === 'community' ? 'btn-ghost' : 'btn-primary'}`}
                    {...(tier === 'community' ? { target: '_blank', rel: 'noreferrer' } : {})}
                  >
                    {t(`pricing.${tier}.cta`)}
                  </a>
                </article>
              );
            })}
          </div>
        </div>
      </section>

      {/* Docker quick deploy */}
      <section className="py-12 px-6">
        <div className="max-w-3xl mx-auto">
          <h2 className="text-base font-semibold uppercase tracking-widest text-base-content/40 text-center mb-12">
            {t('pricing.deploy.title')}
          </h2>
          <div className="rounded-2xl border border-base-300/50 bg-base-100 overflow-hidden">
            <pre className="p-6 overflow-x-auto text-sm font-mono leading-relaxed text-base-content/80">
              <code>{deployCode}</code>
            </pre>
          </div>
          <p className="mt-4 text-sm text-base-content/55 text-center leading-relaxed">
            {t('pricing.deploy.caption')}
          </p>
        </div>
      </section>

      {/* Support-level matrix */}
      <section className="py-12 px-6">
        <div className="max-w-6xl mx-auto">
          <h2 className="text-base font-semibold uppercase tracking-widest text-base-content/40 text-center mb-12">
            {t('pricing.matrix.title')}
          </h2>
          <div className="rounded-2xl border border-base-300/50 bg-base-100 overflow-hidden">
            <table className="table">
              <thead>
                <tr>
                  <th className="text-base-content/50 font-medium">{t('pricing.matrix.groups')}</th>
                  {TIERS.map((tier) => (
                    <th key={tier} className="text-center">
                      {t(`pricing.${tier}.name`)}
                    </th>
                  ))}
                </tr>
              </thead>
              <tbody>
                {MATRIX_ROWS.map((row) => (
                  <tr key={row.labelKey}>
                    <td className="font-medium">{t(row.labelKey)}</td>
                    {row.cells.map((cell, i) => (
                      <td key={i} className="text-center">
                        {cell === '✓' ? (
                          <>
                            <Check className="h-4 w-4 text-primary mx-auto" aria-hidden="true" />
                            <span className="sr-only">Included</span>
                          </>
                        ) : cell === '—' ? (
                          <>
                            <Minus
                              className="h-4 w-4 text-base-content/20 mx-auto"
                              aria-hidden="true"
                            />
                            <span className="sr-only">Not included</span>
                          </>
                        ) : (
                          <span className="text-sm">{t(cell)}</span>
                        )}
                      </td>
                    ))}
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      </section>

      {/* FAQ */}
      <section className="py-12 px-6">
        <div className="max-w-3xl mx-auto">
          <h2 className="text-base font-semibold uppercase tracking-widest text-base-content/40 text-center mb-12">
            {t('pricing.faq.title')}
          </h2>
          <div className="space-y-4">
            {FAQ_KEYS.map((n) => (
              <details key={n} className="rounded-2xl border border-base-300/50 bg-base-100 p-6">
                <summary className="cursor-pointer font-semibold text-base">
                  {t(`pricing.faq.q${n}`)}
                </summary>
                <p className="mt-3 text-base text-base-content/55 leading-relaxed">
                  {t(`pricing.faq.a${n}`)}
                </p>
              </details>
            ))}
          </div>
        </div>
      </section>
    </>
  );
}
```

- [ ] **Step 7: Run Pricing tests to verify they pass**

Run: `source ~/.nvm/nvm.sh && cd /workspace/llm-gateway/web && npm test -- --run src/pages/Pricing.test.tsx`
Expected: PASS — 8 tests.

- [ ] **Step 8: Commit**

```bash
cd /workspace/llm-gateway && git add web/src/pages/Pricing.tsx web/src/pages/Pricing.test.tsx web/src/i18n/en.json web/src/i18n/zh.json && git commit -m "feat(web): replace Cloud tier with self-hosted Team plan, support matrix, docker deploy block"
```

---

### Task 2: Product page — copy-aligned hero, 5 pain points + 5 solutions, deployment topology

**Files:**
- Modify: `web/src/pages/Product.test.tsx` (full rewrite — 6 tests)
- Modify: `web/src/i18n/en.json` (`product.hero.subtitle`, `product.problem`, `product.solution`, `product.architecture`)
- Modify: `web/src/i18n/zh.json` (same keys)
- Modify: `web/src/pages/Product.tsx` (5+5 card arrays, grid classes, topology block)

- [ ] **Step 1: Rewrite the test file (failing first)**

Replace the ENTIRE contents of `web/src/pages/Product.test.tsx` with:

```tsx
import { describe, it, expect, vi, beforeEach } from 'vitest';
import { screen } from '@testing-library/react';
import { renderWithProviders } from '../test/render';
import { Routes, Route } from 'react-router-dom';
import MarketingLayout from '../components/MarketingLayout';
import Product from './Product';

vi.mock('../api/client', async () => {
  const actual = await vi.importActual('../api/client');
  return { ...actual, getToken: () => null };
});

beforeEach(() => {
  localStorage.removeItem('theme');
});

function renderProduct() {
  return renderWithProviders(
    <Routes>
      <Route element={<MarketingLayout />}>
        <Route path="/product" element={<Product />} />
      </Route>
    </Routes>,
    { route: '/product' },
  );
}

describe('Product page', () => {
  it('renders hero title and subtitle', () => {
    renderProduct();
    expect(screen.getByRole('heading', { level: 1, name: 'One gateway. Every LLM provider.' })).toBeInTheDocument();
    expect(screen.getByText(/unified keys, rate limits, billing, and audit/)).toBeInTheDocument();
    expect(screen.getByText(/no SaaS, your data never leaves your infrastructure/)).toBeInTheDocument();
  });

  it('renders 5 problem cards from the positioning copy', () => {
    renderProduct();
    expect(screen.getByText('The pitfalls teams hit')).toBeInTheDocument();
    expect(screen.getByText('Keys scattered, risk unmanaged')).toBeInTheDocument();
    expect(screen.getByText('Fragmented protocols, forced rewrites')).toBeInTheDocument();
    expect(screen.getByText('Cost black box')).toBeInTheDocument();
    expect(screen.getByText('Single-vendor fragility')).toBeInTheDocument();
    expect(screen.getByText('No audit trail')).toBeInTheDocument();
  });

  it('renders 5 solution cards matching the pain points', () => {
    renderProduct();
    expect(screen.getByText('How TokenVis solves it')).toBeInTheDocument();
    expect(screen.getByText('Managed keys & rate limits')).toBeInTheDocument();
    expect(screen.getByText('One endpoint, protocol translation')).toBeInTheDocument();
    expect(screen.getByText('Usage visibility')).toBeInTheDocument();
    expect(screen.getByText('Load balancing & fallback')).toBeInTheDocument();
    expect(screen.getByText('Full audit logs')).toBeInTheDocument();
  });

  it('renders 6 benefits', () => {
    renderProduct();
    expect(screen.getByText('Unified API')).toBeInTheDocument();
    expect(screen.getByText('Smart routing')).toBeInTheDocument();
    expect(screen.getByText('Cost control')).toBeInTheDocument();
    expect(screen.getByText('Audit trail')).toBeInTheDocument();
    expect(screen.getByText('Multi-tenant')).toBeInTheDocument();
    expect(screen.getByText('Drop-in')).toBeInTheDocument();
  });

  it('renders architecture diagram labels', () => {
    renderProduct();
    expect(screen.getByText('Your app')).toBeInTheDocument();
    expect(screen.getByText('Upstream LLMs')).toBeInTheDocument();
  });

  it('renders deployment topology with three roles and external Postgres', () => {
    renderProduct();
    expect(screen.getByText('Deployment topology')).toBeInTheDocument();
    expect(screen.getByText('gateway')).toBeInTheDocument();
    expect(screen.getByText('usage-worker')).toBeInTheDocument();
    expect(screen.getByText('audit-worker')).toBeInTheDocument();
    expect(screen.getByText('Postgres')).toBeInTheDocument();
    expect(screen.getByText('external')).toBeInTheDocument();
    expect(
      screen.getByText('One image, three roles — all running in your own docker.'),
    ).toBeInTheDocument();
  });
});
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `source ~/.nvm/nvm.sh && cd /workspace/llm-gateway/web && npm test -- --run src/pages/Product.test.tsx`
Expected: FAIL — hero regex `/unified keys, .../` not found (subtitle not reworded yet), problem titles like 'Keys scattered, risk unmanaged' not found (still 3 old cards), 'Deployment topology' not found.

- [ ] **Step 3: Update `product.hero.subtitle` in en.json**

In `web/src/i18n/en.json`, replace:

```json
      "subtitle": "TokenVis unifies OpenAI and Anthropic behind a single endpoint. Swap providers, manage keys, control costs, and observe every request — without touching application code."
```

with:

```json
      "subtitle": "Converge OpenAI, Anthropic, and other providers behind one endpoint — unified keys, rate limits, billing, and audit, so your code talks to a single API. Self-hosted as a docker instance — no SaaS, your data never leaves your infrastructure."
```

- [ ] **Step 4: Replace `product.problem` in en.json (3 cards → 5 cards)**

In `web/src/i18n/en.json`, replace the whole problem object:

```json
    "problem": {
      "title": "Why teams adopt a gateway",
      "card1Title": "Provider lock-in",
      "card1Body": "Switching providers means rewriting clients, retraining teams, and re-validating output. The cost of moving keeps you on the wrong vendor.",
      "card2Title": "Cost sprawl",
      "card2Body": "Per-team API keys, hidden per-model spend, and surprise overage bills. Without per-key budgets, finance has no way to attribute or cap cost.",
      "card3Title": "Operational complexity",
      "card3Body": "Five endpoints, five sets of rate limits, five dashboards to check when something breaks. Incident response takes longer than the fix itself."
    },
```

with:

```json
    "problem": {
      "title": "The pitfalls teams hit",
      "card1Title": "Keys scattered, risk unmanaged",
      "card1Body": "Every model ships its own API key, scattered across local configs, CI variables, and config files. Rotation relies on memory and leaks on luck — one stale key breaks every feature that depends on it.",
      "card2Title": "Fragmented protocols, forced rewrites",
      "card2Body": "OpenAI and Anthropic use different request and response formats. Switching from GPT to Claude, or A/B testing prices, means rewriting adapters and call logic — expensive to build, harder to roll back.",
      "card3Title": "Cost black box",
      "card3Body": "Who called which model, which key is burning money, which product line costs most — finance can't see it and teams can't explain it. Month-end bills surface the problem too late.",
      "card4Title": "Single-vendor fragility",
      "card4Body": "When your one provider rate-limits or goes down there is no fallback. Production AI features take the hit directly, and both diagnosis and recovery are reactive.",
      "card5Title": "No audit trail",
      "card5Body": "Who used which model when, with what payload — nothing is recorded uniformly. Incidents can't be traced back, and compliance requests can't be answered with evidence."
    },
```

- [ ] **Step 5: Replace `product.solution` in en.json (3 cards → 5 cards)**

In `web/src/i18n/en.json`, replace the whole solution object:

```json
    "solution": {
      "title": "How TokenVis fits in",
      "card1Title": "Drop-in replacement",
      "card1Body": "Point your existing OpenAI or Anthropic client at the gateway. Change one URL. The rest of your stack stays untouched.",
      "card2Title": "Per-key budgets",
      "card2Body": "Issue each team its own API key with its own rate limit and monthly budget. Recharge, deduct, audit — all from one place.",
      "card3Title": "One audit trail",
      "card3Body": "Every request, every upstream attempt, every fallback decision. One place to debug, attribute cost, and prove compliance."
    },
```

with (order matches the 5 pain points 1:1):

```json
    "solution": {
      "title": "How TokenVis solves it",
      "card1Title": "Managed keys & rate limits",
      "card1Body": "Issue downstream keys centrally and set per-key rate limits. Keys stop scattering across teams — a leaked one is revoked in seconds.",
      "card2Title": "One endpoint, protocol translation",
      "card2Body": "A single /v1 endpoint proxies every upstream model. Point your OpenAI or Anthropic SDK's baseURL at the gateway — zero application changes.",
      "card3Title": "Usage visibility",
      "card3Body": "Per-key cost, latency, and token stats. Spend becomes visible, attributable, and controllable for the first time.",
      "card4Title": "Load balancing & fallback",
      "card4Body": "The gateway translates protocols and distributes traffic across providers. When one vendor limits or fails, requests fall back automatically.",
      "card5Title": "Full audit logs",
      "card5Body": "Every request is recorded — incident forensics and compliance audits are both covered."
    },
```

- [ ] **Step 6: Update `product.architecture` in en.json**

In `web/src/i18n/en.json`, replace the whole architecture object:

```json
    "architecture": {
      "title": "How a request gets routed",
      "client": "Your app",
      "gateway": "TokenVis",
      "providers": "Upstream LLMs"
    },
```

with:

```json
    "architecture": {
      "title": "How a request gets routed",
      "client": "Your app",
      "gateway": "TokenVis",
      "providers": "Upstream LLMs",
      "topology": "Deployment topology",
      "roleGateway": "API :8080",
      "roleUsage": "usage aggregation",
      "roleAudit": "audit ingestion",
      "postgres": "external",
      "annotation": "One image, three roles — all running in your own docker."
    },
```

- [ ] **Step 7: Mirror all four edits in zh.json**

In `web/src/i18n/zh.json`:

**7a.** Replace the hero subtitle:

```json
      "subtitle": "TokenVis 将 OpenAI 与 Anthropic 统一在一个端点之后。无需修改应用代码，即可切换提供商、管理密钥、控制成本并观察每次请求。"
```

with:

```json
      "subtitle": "把 OpenAI、Anthropic 等多家供应商的 API 收敛到一个端点，统一管密钥、限流、计费与审计 —— 你的应用代码只和一个接口打交道。docker 实例自部署 —— 没有 SaaS，数据不离开你的基础设施。"
```

**7b.** Replace the whole problem object:

```json
    "problem": {
      "title": "为什么团队需要网关",
      "card1Title": "提供商锁定",
      "card1Body": "切换提供商意味着重写客户端、培训团队、重新验证输出。迁移成本让你留在错误的厂商。",
      "card2Title": "成本失控",
      "card2Body": "每个团队各自持钥、模型开销不透明、账单突然超额。缺乏按密钥的预算，财务无法归因或封顶。",
      "card3Title": "运维复杂",
      "card3Body": "五个端点、五套速率限制、五个仪表盘。故障响应比修复本身耗时。"
    },
```

with:

```json
    "problem": {
      "title": "客户在踩的坑",
      "card1Title": "密钥散落，风险失控",
      "card1Body": "每个模型一套 API key，散落在工程师本地配置、CI 变量和配置文件里。轮换靠人记、泄露靠人发现，一处出问题，依赖它的功能全线中断。",
      "card2Title": "协议不统一，换模型要改代码",
      "card2Body": "OpenAI、Anthropic 各家请求/响应格式不同。想从 GPT 切到 Claude，或做 A/B 比价，就得改适配层、重写调用逻辑，工程成本高、回退难。",
      "card3Title": "成本黑盒",
      "card3Body": "谁调了哪个模型、花了多少 token、哪个 key 在烧钱、哪条业务线最贵——财务看不清，业务也说不清。月底账单才发现问题，已经晚了。",
      "card4Title": "限流与稳定性单点依赖",
      "card4Body": "单一供应商限流、宕机时没有兜底，生产环境的 AI 功能直接受影响，排查和恢复都被动。",
      "card5Title": "审计缺失",
      "card5Body": "谁在什么时候用了哪个模型、传了什么请求——没有统一留痕。出事故时无法回溯，有合规要求时拿不出证据。"
    },
```

**7c.** Replace the whole solution object:

```json
    "solution": {
      "title": "TokenVis 如何融入",
      "card1Title": "即插即用",
      "card1Body": "将现有的 OpenAI 或 Anthropic 客户端指向网关即可，只改一个 URL。",
      "card2Title": "按密钥预算",
      "card2Body": "为每个团队签发独立的 API 密钥，配套速率限制和月度预算。充值、扣费、审计一站完成。",
      "card3Title": "统一审计",
      "card3Body": "每个请求、每次上游尝试、每次降级决策，调试与归因都在同一处。"
    },
```

with:

```json
    "solution": {
      "title": "TokenVis 怎么解决",
      "card1Title": "密钥与限流托管",
      "card1Body": "统一签发下游 key，按 key 设限流策略。密钥不再散落各团队，泄露可即时吊销。",
      "card2Title": "统一端点 + 协议翻译",
      "card2Body": "一个 /v1 端点代理所有上游模型。OpenAI / Anthropic SDK 只需把 baseURL 指向网关，业务代码零改造。",
      "card3Title": "用量监控",
      "card3Body": "按 key 统计成本、延迟与 token 用量——成本第一次变得可看清、可分配、可管控。",
      "card4Title": "负载均衡与兜底",
      "card4Body": "网关在多家供应商之间做协议转换与流量分发，单一供应商限流或故障时自动兜底。",
      "card5Title": "全量审计日志",
      "card5Body": "每一次请求都留痕，满足排障回溯与合规审计要求。"
    },
```

**7d.** Replace the whole architecture object:

```json
    "architecture": {
      "title": "请求是如何路由的",
      "client": "你的应用",
      "gateway": "TokenVis",
      "providers": "上游 LLMs"
    },
```

with:

```json
    "architecture": {
      "title": "请求是如何路由的",
      "client": "你的应用",
      "gateway": "TokenVis",
      "providers": "上游 LLMs",
      "topology": "部署拓扑",
      "roleGateway": "API :8080",
      "roleUsage": "用量统计",
      "roleAudit": "审计落库",
      "postgres": "外部",
      "annotation": "单镜像三角色，全部运行在你的 docker 里。"
    },
```

- [ ] **Step 8: Extend the card arrays and grids in `Product.tsx`**

In `web/src/pages/Product.tsx`:

**8a.** Replace:

```tsx
const PROBLEM_CARDS = [
  { titleKey: 'product.problem.card1Title', bodyKey: 'product.problem.card1Body' },
  { titleKey: 'product.problem.card2Title', bodyKey: 'product.problem.card2Body' },
  { titleKey: 'product.problem.card3Title', bodyKey: 'product.problem.card3Body' },
];
```

with:

```tsx
const PROBLEM_CARDS = [
  { titleKey: 'product.problem.card1Title', bodyKey: 'product.problem.card1Body' },
  { titleKey: 'product.problem.card2Title', bodyKey: 'product.problem.card2Body' },
  { titleKey: 'product.problem.card3Title', bodyKey: 'product.problem.card3Body' },
  { titleKey: 'product.problem.card4Title', bodyKey: 'product.problem.card4Body' },
  { titleKey: 'product.problem.card5Title', bodyKey: 'product.problem.card5Body' },
];
```

**8b.** Replace:

```tsx
const SOLUTION_CARDS = [
  { titleKey: 'product.solution.card1Title', bodyKey: 'product.solution.card1Body' },
  { titleKey: 'product.solution.card2Title', bodyKey: 'product.solution.card2Body' },
  { titleKey: 'product.solution.card3Title', bodyKey: 'product.solution.card3Body' },
];
```

with:

```tsx
const SOLUTION_CARDS = [
  { titleKey: 'product.solution.card1Title', bodyKey: 'product.solution.card1Body' },
  { titleKey: 'product.solution.card2Title', bodyKey: 'product.solution.card2Body' },
  { titleKey: 'product.solution.card3Title', bodyKey: 'product.solution.card3Body' },
  { titleKey: 'product.solution.card4Title', bodyKey: 'product.solution.card4Body' },
  { titleKey: 'product.solution.card5Title', bodyKey: 'product.solution.card5Body' },
];
```

**8c.** The Problem and Solution section grids both use `<div className="grid grid-cols-1 md:grid-cols-3 gap-6">`. Replace BOTH occurrences (replace_all) with:

```tsx
<div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-6">
```

(The Benefits grid already uses `md:grid-cols-2 lg:grid-cols-3` and is not touched.)

- [ ] **Step 9: Insert the topology block in `Product.tsx`**

In `web/src/pages/Product.tsx`, inside the Architecture section, use the Edit tool to replace:

```tsx
            <div className="rounded-2xl border border-base-300/50 bg-base-100 p-6 text-center">
              <span className="text-sm font-mono text-base-content/40 uppercase tracking-wider">{t('product.architecture.providers')}</span>
            </div>
          </div>
```

with:

```tsx
            <div className="rounded-2xl border border-base-300/50 bg-base-100 p-6 text-center">
              <span className="text-sm font-mono text-base-content/40 uppercase tracking-wider">{t('product.architecture.providers')}</span>
            </div>
          </div>

          <div className="mt-12">
            <p className="text-center text-sm font-semibold uppercase tracking-widest text-base-content/40 mb-6">
              {t('product.architecture.topology')}
            </p>
            <div className="flex flex-wrap items-center justify-center gap-3">
              <div className="rounded-xl border border-base-300/50 bg-base-100 px-4 py-2.5 flex items-baseline gap-2">
                <span className="font-mono text-sm font-semibold">gateway</span>
                <span className="text-xs text-base-content/50">{t('product.architecture.roleGateway')}</span>
              </div>
              <div className="rounded-xl border border-base-300/50 bg-base-100 px-4 py-2.5 flex items-baseline gap-2">
                <span className="font-mono text-sm font-semibold">usage-worker</span>
                <span className="text-xs text-base-content/50">{t('product.architecture.roleUsage')}</span>
              </div>
              <div className="rounded-xl border border-base-300/50 bg-base-100 px-4 py-2.5 flex items-baseline gap-2">
                <span className="font-mono text-sm font-semibold">audit-worker</span>
                <span className="text-xs text-base-content/50">{t('product.architecture.roleAudit')}</span>
              </div>
              <div className="rounded-xl border border-dashed border-base-300/50 bg-base-100 px-4 py-2.5 flex items-baseline gap-2">
                <span className="font-mono text-sm font-semibold">Postgres</span>
                <span className="text-xs text-base-content/50">{t('product.architecture.postgres')}</span>
              </div>
            </div>
            <p className="mt-6 text-center text-sm text-base-content/50">
              {t('product.architecture.annotation')}
            </p>
          </div>
```

(The anchor is unique — the `providers` span appears exactly once. The new block goes inside the `max-w-6xl` container, directly below the 3-block flow grid.)

- [ ] **Step 10: Run Product tests to verify they pass**

Run: `source ~/.nvm/nvm.sh && cd /workspace/llm-gateway/web && npm test -- --run src/pages/Product.test.tsx`
Expected: PASS — 6 tests.

- [ ] **Step 11: Commit**

```bash
cd /workspace/llm-gateway && git add web/src/pages/Product.tsx web/src/pages/Product.test.tsx web/src/i18n/en.json web/src/i18n/zh.json && git commit -m "feat(web): align Product page with positioning copy - 5 pain points, topology, self-hosted hero"
```

---

### Task 3: Features page — hero subtitle rewording

**Files:**
- Modify: `web/src/pages/Features.test.tsx` (1 assertion swap)
- Modify: `web/src/i18n/en.json` (`features.hero.subtitle`)
- Modify: `web/src/i18n/zh.json` (`features.hero.subtitle`)

(`Features.tsx` itself needs NO change — the subtitle is pure i18n.)

- [ ] **Step 1: Update the failing assertion**

In `web/src/pages/Features.test.tsx`, in the `renders hero` test, replace:

```tsx
    expect(screen.getByText(/No upsells/)).toBeInTheDocument();
```

with:

```tsx
    expect(
      screen.getByText('Every feature, in every edition — tiers differ only in support level.'),
    ).toBeInTheDocument();
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `source ~/.nvm/nvm.sh && cd /workspace/llm-gateway/web && npm test -- --run src/pages/Features.test.tsx`
Expected: FAIL — "Unable to find an element with the text 'Every feature, in every edition...'".

- [ ] **Step 3: Update `features.hero.subtitle` in both locale files**

In `web/src/i18n/en.json`, replace:

```json
      "subtitle": "Every feature ships in the Community edition. No upsells, no module gating, no surprise paywalls."
```

with:

```json
      "subtitle": "Every feature, in every edition — tiers differ only in support level."
```

In `web/src/i18n/zh.json`, replace:

```json
      "subtitle": "Community 版包含全部功能，没有 upsell、没有模块门控、没有意外付费墙。"
```

with:

```json
      "subtitle": "全部功能，每个版本都全量包含 —— 版本之间只有支持等级不同。"
```

- [ ] **Step 4: Run Features tests to verify they pass**

Run: `source ~/.nvm/nvm.sh && cd /workspace/llm-gateway/web && npm test -- --run src/pages/Features.test.tsx`
Expected: PASS — 4 tests.

- [ ] **Step 5: Commit**

```bash
cd /workspace/llm-gateway && git add web/src/pages/Features.test.tsx web/src/i18n/en.json web/src/i18n/zh.json && git commit -m "feat(web): reword Features hero to editions-differ-by-support-only"
```

---

### Task 4: Full verification

**Files:** none modified (verification only; fix + re-run if anything fails)

- [ ] **Step 1: Run the full frontend test suite**

Run: `source ~/.nvm/nvm.sh && cd /workspace/llm-gateway/web && npm test -- --run`
Expected: PASS — entire suite (this revision touches Pricing/Product/Features tests; everything else must stay green).

- [ ] **Step 2: Run the production build (TypeScript check + Vite)**

Run: `source ~/.nvm/nvm.sh && cd /workspace/llm-gateway/web && npm run build`
Expected: exits 0, no TS errors, dist/ emitted.

- [ ] **Step 3: Confirm no SaaS/waitlist leftovers**

Run: `cd /workspace/llm-gateway && grep -rn -e "cloud" -e "waitlist" -e "tokenvis\.example" -e "tokenrouter" -e "gottao" web/src --include="*.tsx" --include="*.ts" --include="*.json" || echo "clean"`
Expected: `clean` (zero matches anywhere in web/src — no SaaS leftovers, and no brand-rename strings).

- [ ] **Step 4: Spec coverage checklist (self-review)**

Verify each spec item against the implementation, fix and re-run if any is missing:

1. 3 tier cards: Community $0/¥0 · Team `from $699` `/ yr` / `¥5,000` `/ 年起` · Enterprise Custom/定制 — Team card highlighted (`border-primary/30 bg-primary/5`), Enterprise strongest (`border-primary/50 bg-primary/10`), Community plain.
2. CTAs: GitHub link + 2 mailtos to `sales@tokenvis.local` with `Team%20plan%20inquiry` / `Enterprise%20inquiry` subjects.
3. Docker quick-deploy block below tier cards: compose excerpt + one-line caption, in both locales.
4. Support-level matrix: exactly 8 rows, response-time row has text cells (Best effort / 24h business days / Custom SLA), no SSO/SAML or audit-retention rows anywhere.
5. FAQ: 4 rewritten entries; no waitlist question.
6. Product: hero subtitle = copy positioning line + self-hosting sentence; **5 problem cards + 5 solution cards** (1:1 order); topology block with gateway/usage-worker/audit-worker chips + dashed Postgres chip + annotation. Benefits section untouched.
7. Features: new hero subtitle; the 5 feature sections untouched.
8. `pricing.cloud.*` deleted from BOTH locale files; old matrix keys deleted; old 3-card `product.problem`/`product.solution` keys fully replaced by 5-card versions (no orphan keys left).
9. No changes to nav labels, `docs/dev-deploy.md`, `docker-compose.yml`, or `MarketingLayout`.
10. Brand stays **TokenVis** everywhere — no tokenrouter/gottao strings anywhere in `web/src` (the copy informed wording only).

- [ ] **Step 5: Report launch blocker**

The placeholder `sales@tokenvis.local` remains in `web/src/pages/Pricing.tsx` (`TIER_CTA_HREF`) — deliberate per spec. Remind the user: **replace with the real sales inbox before tagging any release that includes this revision.**

---

## Out of scope (do not do)

- Nav label changes ("Pricing" stays).
- Real billing, contact form, or waitlist backend.
- SSO/SAML, tiered audit retention, or any feature-gating claims.
- Changes to `docs/dev-deploy.md`, `Dockerfile`, or `docker-compose.yml` (the marketing block shows a trimmed excerpt; the file is the source of truth).
- v2.x pages, backend, router, or `MarketingLayout` changes.
