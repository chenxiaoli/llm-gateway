# Landing Home Full Narrative + tokenrouter Rename — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Rebuild `/` as the full tokenrouter-copy narrative (hero → 5 pain rows → 7 capability cards → 5 values → 4 audience pills → 3 steps + quick start → CTA) and rename the brand TokenVis → tokenrouter across the v1.x web app.

**Architecture:** Two independent chunks: (1) a mechanical brand rename touching 4 components, 3 i18n keys, 2 mailto placeholders, and 4 test files; (2) a home-page rebuild driven by a full `home.*` i18n namespace replacement (en+zh) and a rewritten `Home.tsx` + `Home.test.tsx`. A final verification task runs the whole suite, build, and cleanliness greps.

**Tech Stack:** React 18 + TypeScript, react-i18next (en/zh), Tailwind + daisyUI classes, Vitest + Testing Library.

**Spec:** `docs/superpowers/specs/2026-09-04-v1-landing-home-tokenrouter-design.md` (commit 9a30ab6)

---

## Baseline facts (verified on `release-1.x` at 9a30ab6)

- Current `/` renders `web/src/pages/Home.tsx` (243 lines): hero (title1/title2 + description + 2 buttons) → How it works (3 steps) → Quick Start (OpenAI/Anthropic tabs, cURL + SDK blocks with window chrome, `dropIn` caption via dangerouslySetInnerHTML) → CTA card.
- Brand string "TokenVis" appears in: `MarketingLayout.tsx:52,94` (hardcoded), `Layout.tsx:153,221,406` (hardcoded), `Login.tsx:47` (hardcoded), i18n `home.brand`, `home.footer.brand`, `marketing.tagline`, `product.solution.title`, `product.architecture.gateway` (en+zh), `Pricing.tsx:9-10` (`sales@tokenvis.local` ×2).
- `home.*` keys consumed outside Home.tsx: `home.brand`, `home.dashboard`, `home.docs.*` (DocsLayout), `home.footer.brand` (footer). MarketingLayout header/footer brand spans are **hardcoded**, not i18n.
- README/docs/backend have zero TokenVis mentions; nothing to touch there.
- Tests asserting the brand: `MarketingLayout.test.tsx:36,74`, `Login.test.tsx:30`, `Product.test.tsx:48`, `Pricing.test.tsx` (2 mailto hrefs).
- Tests run in **en** locale. `source ~/.nvm/nvm.sh` before every npm command. Run git from repo root `/workspace/llm-gateway`.

## Hard rules for implementers

1. Template literals in JSX need `${}` for interpolation — never bare `{n}` inside backticks.
2. Copy unicode EXACTLY as written in this plan (— · 「」 · ……). Do not "normalize" punctuation.
3. Use `within()` scoping when asserting text inside repeated card structures.
4. JSON strings containing double quotes are written with `\"` escapes — keep them.
5. Never commit untracked `nats.creds` or `docs/superpowers/plans/*`.

---

### Task 1: Brand rename — TokenVis → tokenrouter

**Files:**
- Modify: `web/src/components/MarketingLayout.tsx:52,94`
- Modify: `web/src/components/Layout.tsx:153,221,406`
- Modify: `web/src/pages/Login.tsx:47`
- Modify: `web/src/pages/Pricing.tsx:9-10`
- Modify: `web/src/i18n/en.json` + `web/src/i18n/zh.json` (3 keys each: `marketing.tagline`, `product.solution.title`, `product.architecture.gateway`)
- Test: `web/src/components/MarketingLayout.test.tsx:36,74`, `web/src/pages/Login.test.tsx:30`, `web/src/pages/Product.test.tsx:48`, `web/src/pages/Pricing.test.tsx` (2 hrefs)

- [ ] **Step 1: Update the 4 test files (failing tests first)**

`web/src/components/MarketingLayout.test.tsx` line 36:

```tsx
    expect(within(header).getByText('tokenrouter', { selector: 'span' })).toBeInTheDocument();
```

line 74:

```tsx
    expect(screen.getByText(/tokenrouter — unified LLM gateway/)).toBeInTheDocument();
```

`web/src/pages/Login.test.tsx` line 30:

```tsx
    expect(screen.getByText('tokenrouter')).toBeInTheDocument();
```

`web/src/pages/Product.test.tsx` line 48:

```tsx
    expect(screen.getByText('How tokenrouter solves it')).toBeInTheDocument();
```

`web/src/pages/Pricing.test.tsx` — both mailto assertions:

```tsx
    ).toHaveAttribute('href', 'mailto:sales@tokenrouter.local?subject=Team%20plan%20inquiry');
```

```tsx
    ).toHaveAttribute('href', 'mailto:sales@tokenrouter.local?subject=Enterprise%20inquiry');
```

- [ ] **Step 2: Run to verify failures**

Run: `source ~/.nvm/nvm.sh && cd web && npm test -- --run src/components/MarketingLayout.test.tsx src/pages/Login.test.tsx src/pages/Product.test.tsx src/pages/Pricing.test.tsx`
Expected: FAIL (brand still TokenVis in all four).

- [ ] **Step 3: Rename in components**

`web/src/components/MarketingLayout.tsx` line 52:

```tsx
            <span className="font-semibold text-lg">tokenrouter</span>
```

line 94:

```tsx
          <span className="text-sm text-base-content/50 font-mono">tokenrouter</span>
```

`web/src/components/Layout.tsx` line 153: `TokenVis` → `tokenrouter` (sidebar brand block). Line 221:

```tsx
                <span className="font-semibold text-lg">tokenrouter</span>
```

Line 406:

```tsx
                    tokenrouter{version ? ` ${version}` : ''}
```

`web/src/pages/Login.tsx` line 47:

```tsx
            <span className="font-bold text-xl">tokenrouter</span>
```

- [ ] **Step 4: Rename mailto placeholders in Pricing**

`web/src/pages/Pricing.tsx` lines 9-10:

```tsx
const TIER_CTA_HREF: Record<Tier, string> = {
  community: 'https://github.com/chenxiaoli/llm-gateway',
  team: 'mailto:sales@tokenrouter.local?subject=Team%20plan%20inquiry',
  enterprise: 'mailto:sales@tokenrouter.local?subject=Enterprise%20inquiry',
};
```

- [ ] **Step 5: Rename the 3 i18n keys (en + zh)**

`web/src/i18n/en.json`:

```json
      "tagline": "tokenrouter — unified LLM gateway for OpenAI and Anthropic."
```

```json
      "title": "How tokenrouter solves it"
```

```json
      "gateway": "tokenrouter",
```

(both occurrences of `"gateway": "TokenVis",` — only one exists, inside `product.architecture`.)

`web/src/i18n/zh.json`:

```json
      "tagline": "tokenrouter —— OpenAI 与 Anthropic 的统一 LLM 网关。"
```

```json
      "title": "tokenrouter 怎么解决"
```

```json
      "gateway": "tokenrouter",
```

- [ ] **Step 6: Run tests to verify pass**

Run: `source ~/.nvm/nvm.sh && cd web && npm test -- --run src/components/MarketingLayout.test.tsx src/pages/Login.test.tsx src/pages/Product.test.tsx src/pages/Pricing.test.tsx`
Expected: PASS (4 files).

- [ ] **Step 7: Commit**

```bash
cd /workspace/llm-gateway && git add web/src/components/MarketingLayout.tsx web/src/components/MarketingLayout.test.tsx web/src/components/Layout.tsx web/src/pages/Login.tsx web/src/pages/Login.test.tsx web/src/pages/Product.test.tsx web/src/pages/Pricing.tsx web/src/pages/Pricing.test.tsx web/src/i18n/en.json web/src/i18n/zh.json && git commit -m "feat(web): rename brand TokenVis to tokenrouter"
```

---

### Task 2: Home page rebuild — full narrative

**Files:**
- Modify: `web/src/i18n/en.json` (replace entire `home` object)
- Modify: `web/src/i18n/zh.json` (replace entire `home` object)
- Modify: `web/src/pages/Home.tsx` (full rebuild)
- Test: `web/src/pages/Home.test.tsx` (full rewrite)

- [ ] **Step 1: Rewrite Home.test.tsx (failing tests first)**

Replace the entire file:

```tsx
import { describe, it, expect, vi, beforeEach } from 'vitest';
import { screen } from '@testing-library/react';
import { renderWithProviders } from '../test/render';
import { Routes, Route } from 'react-router-dom';
import MarketingLayout from '../components/MarketingLayout';
import Home from './Home';

vi.mock('../api/client', async () => {
  const actual = await vi.importActual('../api/client');
  return { ...actual, getToken: () => null };
});

vi.mock('axios', () => {
  const get = vi.fn().mockResolvedValue({ data: { version: '1.8.6' } });
  return {
    default: {
      create: () => ({ get, interceptors: { request: { use: () => {} }, response: { use: () => {} } } }),
      get,
    },
  };
});

beforeEach(() => {
  localStorage.removeItem('theme');
});

function renderHome() {
  return renderWithProviders(
    <Routes>
      <Route element={<MarketingLayout />}>
        <Route path="/" element={<Home />} />
      </Route>
    </Routes>,
    { route: '/' },
  );
}

describe('Home page', () => {
  it('renders hero with badge, title lines and positioning description', () => {
    renderHome();
    expect(screen.getByText('Self-hosted · your data never leaves')).toBeInTheDocument();
    expect(screen.getByText('One endpoint')).toBeInTheDocument();
    expect(screen.getByText('Every LLM provider')).toBeInTheDocument();
    expect(screen.getByText(/talks to a single API/)).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Get Started' })).toBeInTheDocument();
  });

  it('renders 5 pain rows', () => {
    renderHome();
    expect(screen.getByText('The pitfalls teams hit')).toBeInTheDocument();
    expect(screen.getByText('Keys scattered, risk unmanaged')).toBeInTheDocument();
    expect(screen.getByText('Fragmented protocols')).toBeInTheDocument();
    expect(screen.getByText('Cost black box')).toBeInTheDocument();
    expect(screen.getByText('Single-vendor fragility')).toBeInTheDocument();
    expect(screen.getByText('No audit trail')).toBeInTheDocument();
  });

  it('links to /product from the pain section', () => {
    renderHome();
    expect(screen.getByRole('link', { name: /See the full story/ })).toHaveAttribute('href', '/product');
  });

  it('renders 7 capability cards and links to /features', () => {
    renderHome();
    expect(screen.getByText('Core capabilities')).toBeInTheDocument();
    expect(screen.getByText('Unified endpoint')).toBeInTheDocument();
    expect(screen.getByText('Provider & channel management')).toBeInTheDocument();
    expect(screen.getByText('Protocol translation + load balancing')).toBeInTheDocument();
    expect(screen.getByText('Managed keys & rate limits')).toBeInTheDocument();
    expect(screen.getByText('Usage monitoring')).toBeInTheDocument();
    expect(screen.getByText('Full audit logs')).toBeInTheDocument();
    expect(screen.getByText('Self-hosted')).toBeInTheDocument();
    expect(screen.getByRole('link', { name: /Explore all features/ })).toHaveAttribute('href', '/features');
  });

  it('renders 5 value rows and 4 audience pills', () => {
    renderHome();
    expect(screen.getByText('The value you get')).toBeInTheDocument();
    expect(screen.getByText('Ship faster')).toBeInTheDocument();
    expect(screen.getByText('Cost under control')).toBeInTheDocument();
    expect(screen.getByText('More resilient')).toBeInTheDocument();
    expect(screen.getByText('Secure & compliant')).toBeInTheDocument();
    expect(screen.getByText('Sovereign')).toBeInTheDocument();
    expect(screen.getByText("Who it's for")).toBeInTheDocument();
    expect(
      screen.getByText('AI teams switching, price-comparing, and failing over across models'),
    ).toBeInTheDocument();
    expect(screen.getByText('SaaS and app vendors shipping AI features')).toBeInTheDocument();
  });

  it('renders 3 steps and Quick Start tabs', () => {
    renderHome();
    expect(screen.getByText('Configure providers')).toBeInTheDocument();
    expect(screen.getByText('Route requests')).toBeInTheDocument();
    expect(screen.getByText('Monitor usage')).toBeInTheDocument();
    expect(screen.getByText('Quick Start')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'OpenAI SDK' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Anthropic SDK' })).toBeInTheDocument();
  });

  it('renders CTA with console and pricing actions', () => {
    renderHome();
    expect(screen.getByText('From "calling models" to "one API"')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Go to Console' })).toBeInTheDocument();
    expect(screen.getByRole('link', { name: 'See pricing' })).toHaveAttribute('href', '/pricing');
  });
});
```

- [ ] **Step 2: Run to verify failures**

Run: `source ~/.nvm/nvm.sh && cd web && npm test -- --run src/pages/Home.test.tsx`
Expected: FAIL — all 7 tests (old Home renders old hero/steps/CTA; new sections absent).

- [ ] **Step 3: Replace the entire `home` object in en.json**

Locate `"home": {` and replace through its matching closing `},` (the object containing `brand`, `dashboard`, `docs`, `hero`, `howItWorks`, `quickStart`, `cta`, `footer`) with:

```json
  "home": {
    "brand": "tokenrouter",
    "dashboard": "Dashboard",
    "hero": {
      "badge": "Self-hosted · your data never leaves",
      "title1": "One endpoint",
      "title2": "Every LLM provider",
      "description": "The self-hosted unified LLM gateway. Converge OpenAI, Anthropic, and other providers behind one endpoint — unified keys, rate limits, billing, and audit — so your code talks to a single API.",
      "getStarted": "Get Started",
      "seeHowItWorks": "Quick start"
    },
    "pain": {
      "title": "The pitfalls teams hit",
      "item1Title": "Keys scattered, risk unmanaged",
      "item1Line": "One key per model; rotation by memory, leaks by luck.",
      "item2Title": "Fragmented protocols",
      "item2Line": "Switching from GPT to Claude means rewriting adapters.",
      "item3Title": "Cost black box",
      "item3Line": "Which key is burning money surfaces at month-end.",
      "item4Title": "Single-vendor fragility",
      "item4Line": "One provider outage and there is no fallback.",
      "item5Title": "No audit trail",
      "item5Line": "Incidents can't be traced; compliance can't be answered.",
      "moreLabel": "See the full story"
    },
    "capability": {
      "title": "Core capabilities",
      "c1Title": "Unified endpoint",
      "c1Line": "One /v1 endpoint proxies every upstream model.",
      "c2Title": "Provider & channel management",
      "c2Line": "Adding a model means adding a channel — no code changes.",
      "c3Title": "Protocol translation + load balancing",
      "c3Line": "The gateway translates and distributes; providers back each other up.",
      "c4Title": "Managed keys & rate limits",
      "c4Line": "Issue downstream keys centrally; revoke leaks in seconds.",
      "c5Title": "Usage monitoring",
      "c5Line": "Per-key cost, latency, and token stats.",
      "c6Title": "Full audit logs",
      "c6Line": "Every request recorded.",
      "c7Title": "Self-hosted",
      "c7Line": "Runs in your own environment; data never leaves.",
      "moreLabel": "Explore all features"
    },
    "value": {
      "title": "The value you get",
      "v1Label": "Ship faster",
      "v1Line": "Try models and compare prices in minutes, not days.",
      "v2Label": "Cost under control",
      "v2Line": "See spend per key and per model.",
      "v3Label": "More resilient",
      "v3Line": "Automatic fallback when a vendor fails.",
      "v4Label": "Secure & compliant",
      "v4Line": "Keys centralized, requests recorded.",
      "v5Label": "Sovereign",
      "v5Line": "Model choice, data, and scaling stay in your hands."
    },
    "audience": {
      "title": "Who it's for",
      "a1": "AI teams switching, price-comparing, and failing over across models",
      "a2": "Platform teams unifying internal API keys and costs",
      "a3": "Enterprises with data-residency and audit requirements (finance, government, healthcare)",
      "a4": "SaaS and app vendors shipping AI features"
    },
    "howItWorks": {
      "title": "Up and running in three steps",
      "step1Title": "Configure providers",
      "step1Desc": "Set up upstream providers, models, and routing rules in the console.",
      "step2Title": "Route requests",
      "step2Desc": "The gateway translates protocols and load-balances — zero app changes.",
      "step3Title": "Monitor usage",
      "step3Desc": "Track cost, latency, and tokens per key."
    },
    "docs": {
      "userGuide": "User Guide",
      "adminGuide": "Admin Guide"
    },
    "quickStart": {
      "title": "Quick Start",
      "openaiSdk": "OpenAI SDK",
      "anthropicSdk": "Anthropic SDK",
      "curl": "cURL",
      "sdkLabel": "{{sdk}} SDK",
      "dropIn": "Drop in your existing SDK — just change the <code>baseURL</code>"
    },
    "cta": {
      "title": "From \"calling models\" to \"one API\"",
      "description": "Self-hosted, deployed in minutes, data never leaves your machines.",
      "goToDashboard": "Go to Console",
      "seePricing": "See pricing"
    },
    "footer": {
      "brand": "tokenrouter"
    }
  },
```

- [ ] **Step 4: Replace the entire `home` object in zh.json**

Same bounds (`"home": {` … matching `},`), replace with:

```json
  "home": {
    "brand": "tokenrouter",
    "dashboard": "控制台",
    "hero": {
      "badge": "自托管 · 数据不出域",
      "title1": "一个端点",
      "title2": "接入所有大模型",
      "description": "自托管的统一 LLM 网关。把 OpenAI、Anthropic 等多家供应商的 API 收敛到一个端点，统一管密钥、限流、计费与审计 —— 你的应用代码只和一个接口打交道。",
      "getStarted": "开始使用",
      "seeHowItWorks": "快速开始"
    },
    "pain": {
      "title": "客户在踩的坑",
      "item1Title": "密钥散落、风险失控",
      "item1Line": "每个模型一套 key，轮换靠人记，泄露靠人发现。",
      "item2Title": "协议不统一，换模型就要改代码",
      "item2Line": "从 GPT 切到 Claude，得重写适配层。",
      "item3Title": "成本黑盒",
      "item3Line": "哪个 key 在烧钱，月底才知道。",
      "item4Title": "限流与稳定性单点依赖",
      "item4Line": "单一供应商宕机，没有兜底。",
      "item5Title": "审计缺失",
      "item5Line": "出事故无法回溯，合规拿不出证据。",
      "moreLabel": "了解完整方案"
    },
    "capability": {
      "title": "核心能力",
      "c1Title": "统一端点",
      "c1Line": "一个 /v1 端点代理所有上游模型。",
      "c2Title": "供应商与渠道管理",
      "c2Line": "新增模型 = 加一条渠道，不碰业务代码。",
      "c3Title": "协议翻译 + 负载均衡",
      "c3Line": "网关做协议转换与流量分发，多家供应商互为兜底。",
      "c4Title": "密钥与限流托管",
      "c4Line": "统一签发下游 key，泄露可即时吊销。",
      "c5Title": "用量监控",
      "c5Line": "按 key 统计成本、延迟、token 用量。",
      "c6Title": "全量审计日志",
      "c6Line": "每一次请求都留痕。",
      "c7Title": "自托管",
      "c7Line": "部署在你自己的环境，数据不出域。",
      "moreLabel": "查看全部功能"
    },
    "value": {
      "title": "客户得到的价值",
      "v1Label": "研发提效",
      "v1Line": "试新模型、做比价，从天级降到分钟级。",
      "v2Label": "成本可控",
      "v2Line": "按 key、按模型看清钱花在哪。",
      "v3Label": "更稳",
      "v3Line": "单一供应商故障时自动兜底。",
      "v4Label": "安全合规",
      "v4Line": "密钥集中托管，请求全留痕。",
      "v5Label": "自主可控",
      "v5Line": "选型、数据、扩容都掌握在自己手里。"
    },
    "audience": {
      "title": "适用谁",
      "a1": "在多个大模型间切换、比价、做 fallback 的 AI 团队",
      "a2": "统一管理内部 API key 与成本的平台 · 中台团队",
      "a3": "对数据驻留与调用审计有要求的企业（金融、政企、医疗）",
      "a4": "对外提供 AI 能力的 SaaS / 应用开发商"
    },
    "howItWorks": {
      "title": "三步跑起来",
      "step1Title": "配置上游与渠道",
      "step1Desc": "后台配置上游供应商、模型与路由规则。",
      "step2Title": "统一端点发请求",
      "step2Desc": "网关做协议翻译与负载均衡，业务代码零改造。",
      "step3Title": "监控用量",
      "step3Desc": "按 key 监控成本、延迟与 token 用量。"
    },
    "docs": {
      "userGuide": "用户指南",
      "adminGuide": "管理指南"
    },
    "quickStart": {
      "title": "快速开始",
      "openaiSdk": "OpenAI SDK",
      "anthropicSdk": "Anthropic SDK",
      "curl": "cURL",
      "sdkLabel": "{{sdk}} SDK",
      "dropIn": "直接使用现有 SDK — 只需更改 <code>baseURL</code>"
    },
    "cta": {
      "title": "把「调模型」变成「用一个 API」",
      "description": "自托管，分钟级部署，数据不出域。",
      "goToDashboard": "进入控制台",
      "seePricing": "查看价格"
    },
    "footer": {
      "brand": "tokenrouter"
    }
  },
```

- [ ] **Step 5: Rebuild Home.tsx**

Replace the entire file:

```tsx
import { useState } from 'react';
import { useNavigate, Link } from 'react-router-dom';
import {
  ArrowRight,
  Terminal,
  Zap,
  BarChart3,
  ChevronRight,
  Layers,
  Shield,
  Globe,
  Shuffle,
  KeyRound,
  ScrollText,
  Server,
  Wallet,
  ShieldCheck,
  Lock,
  Compass,
} from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Button } from '../components/ui/Button';
import { getToken } from '../api/client';
import { useSettings } from '../hooks/useSettings';

type Protocol = 'openai' | 'anthropic';

const codeExamples: Record<Protocol, { curl: { lines: string[]; prompt: string }[]; sdk: string }> = {
  openai: {
    curl: [
      { lines: ['curl -X POST /v1/chat/completions \\', '  -H "Authorization: Bearer sk-xxxx" \\', '  -H "Content-Type: application/json" \\', '  -d \'{"model":"gpt-4o","messages":[{"role":"user","content":"Hello"}]}\''], prompt: '$' },
    ],
    sdk: `import OpenAI from 'openai';

const client = new OpenAI({
  apiKey: 'sk-xxxx',                        // tokenrouter-issued key
  baseURL: 'http://localhost:8080/v1',      // your tokenrouter gateway
});

const chat = await client.chat.completions.create({
  model: 'gpt-4o',
  messages: [{ role: 'user', content: 'Hello' }],
});`,
  },
  anthropic: {
    curl: [
      { lines: ['curl -X POST /v1/messages \\', '  -H "Authorization: Bearer sk-xxxx" \\', '  -H "anthropic-version: 2023-06-01" \\', '  -H "Content-Type: application/json" \\', '  -d \'{"model":"claude-3-5-sonnet-20241022","max_tokens":100,"messages":[{"role":"user","content":"Hello"}]}\''], prompt: '$' },
    ],
    sdk: `import Anthropic from '@anthropic-ai/sdk';

const client = new Anthropic({
  apiKey: 'sk-xxxx',                        // tokenrouter-issued key
  baseURL: 'http://localhost:8080/v1',      // your tokenrouter gateway
});

const message = await client.messages.create({
  model: 'claude-3-5-sonnet-20241022',
  max_tokens: 100,
  messages: [{ role: 'user', content: 'Hello' }],
});`,
  },
};

const PAIN_ITEMS = [1, 2, 3, 4, 5] as const;

const CAPABILITIES = [
  { icon: Globe, titleKey: 'home.capability.c1Title', lineKey: 'home.capability.c1Line' },
  { icon: Layers, titleKey: 'home.capability.c2Title', lineKey: 'home.capability.c2Line' },
  { icon: Shuffle, titleKey: 'home.capability.c3Title', lineKey: 'home.capability.c3Line' },
  { icon: KeyRound, titleKey: 'home.capability.c4Title', lineKey: 'home.capability.c4Line' },
  { icon: BarChart3, titleKey: 'home.capability.c5Title', lineKey: 'home.capability.c5Line' },
  { icon: ScrollText, titleKey: 'home.capability.c6Title', lineKey: 'home.capability.c6Line' },
  { icon: Server, titleKey: 'home.capability.c7Title', lineKey: 'home.capability.c7Line' },
];

const VALUES = [
  { icon: Zap, labelKey: 'home.value.v1Label', lineKey: 'home.value.v1Line' },
  { icon: Wallet, labelKey: 'home.value.v2Label', lineKey: 'home.value.v2Line' },
  { icon: ShieldCheck, labelKey: 'home.value.v3Label', lineKey: 'home.value.v3Line' },
  { icon: Lock, labelKey: 'home.value.v4Label', lineKey: 'home.value.v4Line' },
  { icon: Compass, labelKey: 'home.value.v5Label', lineKey: 'home.value.v5Line' },
];

const AUDIENCES = ['home.audience.a1', 'home.audience.a2', 'home.audience.a3', 'home.audience.a4'] as const;

export default function Home() {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const [activeProtocol, setActiveProtocol] = useState<Protocol>('openai');
  const { data: settings } = useSettings();
  const serverHost = settings?.server_host || 'http://localhost:8080';

  const steps = [
    {
      icon: Layers,
      title: t('home.howItWorks.step1Title'),
      desc: t('home.howItWorks.step1Desc'),
    },
    {
      icon: Zap,
      title: t('home.howItWorks.step2Title'),
      desc: t('home.howItWorks.step2Desc'),
    },
    {
      icon: BarChart3,
      title: t('home.howItWorks.step3Title'),
      desc: t('home.howItWorks.step3Desc'),
    },
  ];

  return (
    <>
      {/* Hero */}
      <section className="pt-16 pb-20 px-6">
        <div className="max-w-6xl mx-auto">
          <div className="max-w-2xl">
            <div className="inline-flex items-center rounded-full border border-base-300/50 px-3.5 py-1.5 mb-6 text-xs font-medium uppercase tracking-widest text-base-content/60">
              {t('home.hero.badge')}
            </div>
            <h1 className="text-5xl sm:text-6xl font-bold tracking-tight leading-[1.1] mb-6">
              {t('home.hero.title1')}
              <br />
              <span className="text-primary">{t('home.hero.title2')}</span>
            </h1>
            <p className="text-lg text-base-content/55 leading-relaxed mb-8 max-w-lg">
              {t('home.hero.description')}
            </p>
            <div className="flex items-center gap-3">
              <Button
                variant="primary"
                size="lg"
                icon={<ArrowRight className="h-4 w-4" />}
                onClick={() => navigate(getToken() ? '/console/dashboard' : '/console/login')}
              >
                {t('home.hero.getStarted')}
              </Button>
              <Button
                variant="ghost"
                size="lg"
                onClick={() => document.getElementById('quickstart')?.scrollIntoView({ behavior: 'smooth' })}
              >
                {t('home.hero.seeHowItWorks')}
              </Button>
            </div>
          </div>
        </div>
      </section>

      {/* Pain points */}
      <section className="py-20 px-6">
        <div className="max-w-4xl mx-auto">
          <h2 className="text-base font-semibold uppercase tracking-widest text-base-content/40 text-center mb-16">
            {t('home.pain.title')}
          </h2>
          <ul className="space-y-5 mb-12">
            {PAIN_ITEMS.map((n) => (
              <li key={n} className="flex items-baseline gap-4">
                <span className="text-xs font-mono text-base-content/30 shrink-0 w-6">
                  {String(n).padStart(2, '0')}
                </span>
                <p className="text-base leading-relaxed">
                  <span className="font-semibold">{t(`home.pain.item${n}Title`)}</span>
                  <span className="text-base-content/55"> — {t(`home.pain.item${n}Line`)}</span>
                </p>
              </li>
            ))}
          </ul>
          <div className="text-center">
            <Link
              to="/product"
              className="inline-flex items-center gap-1.5 text-sm font-medium text-primary hover:underline"
            >
              {t('home.pain.moreLabel')}
              <ArrowRight className="h-3.5 w-3.5" aria-hidden="true" />
            </Link>
          </div>
        </div>
      </section>

      {/* Capabilities */}
      <section className="py-20 px-6">
        <div className="max-w-6xl mx-auto">
          <h2 className="text-base font-semibold uppercase tracking-widest text-base-content/40 text-center mb-16">
            {t('home.capability.title')}
          </h2>
          <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-6 mb-12">
            {CAPABILITIES.map((c) => {
              const Icon = c.icon;
              return (
                <div key={c.titleKey} className="rounded-2xl border border-base-300/50 bg-base-100 p-6">
                  <Icon className="h-5 w-5 text-primary mb-3" aria-hidden="true" />
                  <h3 className="text-base font-semibold mb-1.5">{t(c.titleKey)}</h3>
                  <p className="text-sm text-base-content/55 leading-relaxed">{t(c.lineKey)}</p>
                </div>
              );
            })}
          </div>
          <div className="text-center">
            <Link
              to="/features"
              className="inline-flex items-center gap-1.5 text-sm font-medium text-primary hover:underline"
            >
              {t('home.capability.moreLabel')}
              <ArrowRight className="h-3.5 w-3.5" aria-hidden="true" />
            </Link>
          </div>
        </div>
      </section>

      {/* Values */}
      <section className="py-20 px-6">
        <div className="max-w-6xl mx-auto">
          <h2 className="text-base font-semibold uppercase tracking-widest text-base-content/40 text-center mb-16">
            {t('home.value.title')}
          </h2>
          <div className="grid grid-cols-1 md:grid-cols-2 gap-x-12 gap-y-8 max-w-4xl mx-auto">
            {VALUES.map((v) => {
              const Icon = v.icon;
              return (
                <div key={v.labelKey} className="flex items-start gap-4">
                  <div className="w-10 h-10 rounded-xl bg-primary/10 flex items-center justify-center shrink-0">
                    <Icon className="h-5 w-5 text-primary" aria-hidden="true" />
                  </div>
                  <div>
                    <h3 className="text-base font-semibold">{t(v.labelKey)}</h3>
                    <p className="text-sm text-base-content/55 leading-relaxed">{t(v.lineKey)}</p>
                  </div>
                </div>
              );
            })}
          </div>
        </div>
      </section>

      {/* Audiences */}
      <section className="py-20 px-6">
        <div className="max-w-4xl mx-auto text-center">
          <h2 className="text-base font-semibold uppercase tracking-widest text-base-content/40 text-center mb-12">
            {t('home.audience.title')}
          </h2>
          <div className="flex flex-wrap justify-center gap-3">
            {AUDIENCES.map((key) => (
              <span
                key={key}
                className="rounded-full border border-base-300/50 bg-base-100 px-4 py-2 text-sm text-base-content/70"
              >
                {t(key)}
              </span>
            ))}
          </div>
        </div>
      </section>

      {/* How it works */}
      <section className="py-20 px-6">
        <div className="max-w-6xl mx-auto">
          <h2 className="text-base font-semibold uppercase tracking-widest text-base-content/40 text-center mb-16">
            {t('home.howItWorks.title')}
          </h2>
          <div className="grid grid-cols-1 md:grid-cols-3 gap-8">
            {steps.map((step, i) => {
              const Icon = step.icon;
              return (
                <div key={step.title} className="relative">
                  <div className="flex items-center gap-3 mb-4">
                    <div className="w-10 h-10 rounded-xl bg-primary/10 flex items-center justify-center shrink-0">
                      <Icon className="h-5 w-5 text-primary" />
                    </div>
                    <div className="flex items-center gap-2">
                      <span className="text-xs font-mono text-base-content/30">{String(i + 1).padStart(2, '0')}</span>
                      <h3 className="text-lg font-semibold">{step.title}</h3>
                    </div>
                  </div>
                  <p className="text-base text-base-content/55 leading-relaxed pl-[52px]">{step.desc}</p>
                  {i < steps.length - 1 && (
                    <div className="hidden md:block absolute top-5 -right-4 w-8">
                      <ChevronRight className="h-4 w-4 text-base-content/20" />
                    </div>
                  )}
                </div>
              );
            })}
          </div>
        </div>
      </section>

      {/* Quick Start */}
      <section id="quickstart" className="py-20 px-6">
        <div className="max-w-6xl mx-auto">
          <h2 className="text-base font-semibold uppercase tracking-widest text-base-content/40 text-center mb-16">
            {t('home.quickStart.title')}
          </h2>
          <div className="max-w-3xl mx-auto">
            {/* Protocol tabs */}
            <div className="flex items-center gap-1 mb-4">
              {(['openai', 'anthropic'] as Protocol[]).map((p) => (
                <button
                  key={p}
                  onClick={() => setActiveProtocol(p)}
                  className={`px-4 py-2 rounded-lg text-base font-medium transition-all cursor-pointer ${
                    activeProtocol === p
                      ? 'bg-base-100 text-base-content shadow-sm border border-base-300/50'
                      : 'text-base-content/50 hover:text-base-content/70'
                  }`}
                >
                  {p === 'openai' ? t('home.quickStart.openaiSdk') : t('home.quickStart.anthropicSdk')}
                </button>
              ))}
            </div>

            {/* Code block */}
            <div className="rounded-2xl border border-base-300/50 bg-base-100 overflow-hidden">
              {/* Window chrome */}
              <div className="flex items-center gap-3 px-5 py-3 border-b border-base-300/40 bg-base-200/30">
                <div className="flex gap-1.5">
                  <div className="w-3 h-3 rounded-full bg-base-300/60" />
                  <div className="w-3 h-3 rounded-full bg-base-300/60" />
                  <div className="w-3 h-3 rounded-full bg-base-300/60" />
                </div>
                <span className="text-xs font-mono text-base-content/40">
                  {activeProtocol === 'openai' ? 'openai-client.ts' : 'anthropic-client.ts'}
                </span>
              </div>

              {/* cURL */}
              <div className="px-5 py-4 border-b border-base-300/30">
                <div className="flex items-center gap-2 mb-3">
                  <Terminal className="h-3.5 w-3.5 text-base-content/30" />
                  <span className="text-xs font-mono text-base-content/40 uppercase tracking-wider">{t('home.quickStart.curl')}</span>
                </div>
                <div className="font-mono text-sm leading-relaxed">
                  {codeExamples[activeProtocol].curl.map((block, i) => (
                    <div key={i}>
                      {block.prompt && <span className="text-primary mr-2 select-none">{block.prompt}</span>}
                      <span>{block.lines[0].replace('curl -X POST /', `curl -X POST ${serverHost}/`)}</span>
                      {block.lines.slice(1).map((line, j) => (
                        <div key={j}>{line}</div>
                      ))}
                    </div>
                  ))}
                </div>
              </div>

              {/* SDK */}
              <div className="px-5 py-4">
                <div className="flex items-center gap-2 mb-3">
                  <Shield className="h-3.5 w-3.5 text-base-content/30" />
                  <span className="text-xs font-mono text-base-content/40 uppercase tracking-wider">
                    {activeProtocol === 'openai' ? t('home.quickStart.sdkLabel', { sdk: 'OpenAI' }) : t('home.quickStart.sdkLabel', { sdk: 'Anthropic' })}
                  </span>
                </div>
                <pre className="font-mono text-sm leading-relaxed text-base-content/60 overflow-x-auto">
                  <code>{codeExamples[activeProtocol].sdk}</code>
                </pre>
              </div>
            </div>

            <p
              className="mt-6 text-center text-base text-base-content/50"
              dangerouslySetInnerHTML={{ __html: t('home.quickStart.dropIn') }}
            />
          </div>
        </div>
      </section>

      {/* CTA */}
      <section className="py-20 px-6">
        <div className="max-w-6xl mx-auto text-center">
          <div className="rounded-2xl border border-base-300/50 bg-base-100 p-12">
            <h2 className="text-3xl font-bold mb-4">{t('home.cta.title')}</h2>
            <p className="text-base text-base-content/55 mb-8 max-w-md mx-auto">
              {t('home.cta.description')}
            </p>
            <div className="flex items-center justify-center gap-3">
              <Button
                variant="primary"
                size="lg"
                icon={<ArrowRight className="h-4 w-4" />}
                onClick={() => navigate(getToken() ? '/console/dashboard' : '/console/login')}
              >
                {t('home.cta.goToDashboard')}
              </Button>
              <Link to="/pricing" className="btn btn-lg">
                {t('home.cta.seePricing')}
              </Link>
            </div>
          </div>
        </div>
      </section>
    </>
  );
}
```

- [ ] **Step 6: Run Home tests to verify pass**

Run: `source ~/.nvm/nvm.sh && cd web && npm test -- --run src/pages/Home.test.tsx`
Expected: PASS — 7 tests.

- [ ] **Step 7: Commit**

```bash
cd /workspace/llm-gateway && git add web/src/pages/Home.tsx web/src/pages/Home.test.tsx web/src/i18n/en.json web/src/i18n/zh.json && git commit -m "feat(web): rebuild home page as full tokenrouter narrative"
```

---

### Task 3: Full verification

- [ ] **Step 1: Full test suite**

Run: `source ~/.nvm/nvm.sh && cd web && npm test -- --run`
Expected: PASS — 19 files, 111 tests (Home went 4 → 7; no other count changes).

- [ ] **Step 2: Build**

Run: `source ~/.nvm/nvm.sh && cd web && npm run build`
Expected: builds clean (pre-existing >500 kB chunk warning is fine).

- [ ] **Step 3: Cleanliness greps**

Run from repo root:

```bash
grep -rin 'tokenvis' web/src --include='*.tsx' --include='*.ts' --include='*.json'
grep -rin 'gottao\|近道' web/src
```

Expected: **zero matches** for both.

- [ ] **Step 4: Route smoke test (dev servers already running)**

```bash
python3 -c "
import urllib.request
for path in ['/', '/product', '/features', '/pricing']:
    r = urllib.request.urlopen(f'http://localhost:5173{path}')
    print(path, r.status)
"
```

Expected: all four print 200.

- [ ] **Step 5: Spec checklist**

- [ ] Brand renamed in MarketingLayout (×2), Layout (×3), Login (×1), i18n (5 keys en+zh via Task 1 + home object), Pricing mailtos (×2)
- [ ] Hero: badge + 两行标题 + 定位副文案 + 2 CTA
- [ ] 5 pain rows + /product link
- [ ] 7 capability cards + /features link
- [ ] 5 value rows, 4 audience pills
- [ ] 3 steps realigned + quick start tabs kept + SDK comments mention tokenrouter
- [ ] CTA: title 把「调模型」变成「用一个 API」/ From "calling models" to "one API", console + pricing buttons
- [ ] No external links (no gottao, no 近道咨询)
- [ ] Launch blocker: `sales@tokenrouter.local` still a placeholder (tracked in spec)

No commit in this task (verification only) unless a fix was required.
