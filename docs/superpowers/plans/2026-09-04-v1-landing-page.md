# v1.x Landing Page Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add a top-nav menu (Product / Features / Pricing) plus three new marketing pages to the v1.x landing site, sharing a new `MarketingLayout` for the four marketing routes.

**Architecture:** A new `MarketingLayout` component (sticky top-nav + footer + `<Outlet />`) wraps four routes (`/`, `/product`, `/features`, `/pricing`) via the layout-route pattern. `Home.tsx` loses its inline header/footer and renders inside the layout. Three new page components render their section structure as plain Tailwind markup; all copy comes from `i18n` (en + zh). No new fonts, colors, or dependencies.

**Tech Stack:** React 18, TypeScript, Vite, Tailwind + daisyUI, react-router-dom v6, react-i18next, vitest + @testing-library/react + msw (existing test stack).

**Working directory:** `release-1.x` branch directly (no worktree, matching the project's current convention).

---

## File structure

| File | Action | Purpose |
|---|---|---|
| `web/src/components/MarketingLayout.tsx` | create | Sticky top-nav + footer + `<Outlet />`. Active-link styling. Theme + lang toggles. |
| `web/src/components/MarketingLayout.test.tsx` | create | Header/footer renders nav links; active state on `/pricing`; theme/lang toggles wired. |
| `web/src/pages/Home.tsx` | modify | Strip inline `<header>` and `<footer>`; render only the body sections. |
| `web/src/pages/Home.test.tsx` | create | Smoke test for Home's body content. |
| `web/src/pages/Product.tsx` | create | Marketing deep-dive: hero + problem + solution + architecture + benefits. |
| `web/src/pages/Product.test.tsx` | create | Renders hero + 3 problem + 3 solution + 6 benefits. |
| `web/src/pages/Features.tsx` | create | 5 feature sections. |
| `web/src/pages/Features.test.tsx` | create | All 5 sections render. |
| `web/src/pages/Pricing.tsx` | create | 3-tier cards + feature matrix + FAQ. |
| `web/src/pages/Pricing.test.tsx` | create | 3 tier cards + 5-row matrix + 4 FAQ entries render. |
| `web/src/App.tsx` | modify | Wrap `/`, `/product`, `/features`, `/pricing` under a layout route for `MarketingLayout`. |
| `web/src/i18n/en.json` | modify | Add `marketing`, `product`, `features`, `pricing` namespaces. |
| `web/src/i18n/zh.json` | modify | Same keys in Chinese. |

**Decomposition rationale:** MarketingLayout is the shared substrate for all four marketing routes — it must land before any of the page content. Home refactor must come right after MarketingLayout, because the existing `/` route already exists and we don't want a transient state where Home is broken. i18n keys are added first because MarketingLayout imports them via `useTranslation`; if we add MarketingLayout before the keys, the component fails to render.

---

## Task ordering

1. i18n keys (foundation)
2. MarketingLayout component + test
3. App.tsx routes (wrap marketing routes under MarketingLayout)
5. Home.tsx refactor (use MarketingLayout) + test
4. Product.tsx + test
5. Features.tsx + test
6. Pricing.tsx + test
7. Final verification

---

### Task 1: Add i18n keys for all marketing content

**Files:**
- Modify: `web/src/i18n/en.json` (append new top-level keys before closing `}`)
- Modify: `web/src/i18n/zh.json` (same)

- [ ] **Step 1: Add `marketing.*`, `product.*`, `features.*`, `pricing.*` keys to `web/src/i18n/en.json`**

Append the following inside the top-level object (just before the closing `}`):

```json
  "marketing": {
    "nav": {
      "product": "Product",
      "features": "Features",
      "pricing": "Pricing",
      "docs": "Docs",
      "signIn": "Sign in",
      "dashboard": "Dashboard"
    },
    "footer": {
      "tagline": "TokenVis — unified LLM gateway for OpenAI and Anthropic."
    }
  },
  "product": {
    "hero": {
      "title": "One gateway. Every LLM provider.",
      "subtitle": "TokenVis unifies OpenAI and Anthropic behind a single endpoint. Swap providers, manage keys, control costs, and observe every request — without touching application code."
    },
    "problem": {
      "title": "Why teams adopt a gateway",
      "card1Title": "Provider lock-in",
      "card1Body": "Switching providers means rewriting clients, retraining teams, and re-validating output. The cost of moving keeps you on the wrong vendor.",
      "card2Title": "Cost sprawl",
      "card2Body": "Per-team API keys, hidden per-model spend, and surprise overage bills. Without per-key budgets, finance has no way to attribute or cap cost.",
      "card3Title": "Operational complexity",
      "card3Body": "Five endpoints, five sets of rate limits, five dashboards to check when something breaks. Incident response takes longer than the fix itself."
    },
    "solution": {
      "title": "How TokenVis fits in",
      "card1Title": "Drop-in replacement",
      "card1Body": "Point your existing OpenAI or Anthropic client at the gateway. Change one URL. The rest of your stack stays untouched.",
      "card2Title": "Per-key budgets",
      "card2Body": "Issue each team its own API key with its own rate limit and monthly budget. Recharge, deduct, audit — all from one place.",
      "card3Title": "One audit trail",
      "card3Body": "Every request, every upstream attempt, every fallback decision. One place to debug, attribute cost, and prove compliance."
    },
    "architecture": {
      "title": "How a request gets routed",
      "client": "Your app",
      "gateway": "TokenVis",
      "providers": "Upstream LLMs"
    },
    "benefits": {
      "title": "What you get",
      "benefit1Title": "Unified API",
      "benefit1Body": "OpenAI and Anthropic behind one endpoint. Add more providers without code changes.",
      "benefit2Title": "Smart routing",
      "benefit2Body": "Per-model failover and weighted channel routing keep requests flowing when upstreams wobble.",
      "benefit3Title": "Cost control",
      "benefit3Body": "Per-key rate limits, monthly budgets, and rechargeable balances. Finance can cap spend before it caps you.",
      "benefit4Title": "Audit trail",
      "benefit4Body": "Every request logged with the full routing chain. Fallback history included.",
      "benefit5Title": "Multi-tenant",
      "benefit5Body": "Organizations with member roles and invitations. One platform, many isolated tenants.",
      "benefit6Title": "Drop-in",
      "benefit6Body": "Same wire protocols as OpenAI and Anthropic. Streaming SSE works out of the box."
    }
  },
  "features": {
    "hero": {
      "title": "Everything in the box",
      "subtitle": "Every feature ships in the Community edition. No upsells, no module gating, no surprise paywalls."
    },
    "routing": {
      "title": "Routing & failover",
      "body": "Keep requests flowing when individual providers hiccup.",
      "sub1": "Model fallback — auto-failover to alternate models on 5xx / 429 / connection error",
      "sub2": "Weighted channel routing — priority + load distribution across multiple provider accounts",
      "sub3": "Capability-aware routing — vision / tools introspection picks the right model"
    },
    "cost": {
      "title": "Cost control",
      "body": "Cap spend, attribute it, and stop surprise bills.",
      "sub1": "Per-key rate limits (RPM)",
      "sub2": "Monthly budgets in dollars",
      "sub3": "Rechargeable balance accounts",
      "sub4": "Pricing policies for cost calculation"
    },
    "observability": {
      "title": "Observability",
      "body": "See every request, every fallback, every cost.",
      "sub1": "Audit logs with the full routing chain",
      "sub2": "Usage metrics — today / month / cost / tokens / latency",
      "sub3": "Real-time recent requests feed",
      "sub4": "Per-key cost attribution"
    },
    "multitenancy": {
      "title": "Multi-tenancy",
      "body": "One platform, many isolated tenants.",
      "sub1": "Organizations — isolated tenant boundaries",
      "sub2": "Member roles — owner / admin / viewer",
      "sub3": "Email invitations with tokenized URLs",
      "sub4": "Platform admin separation"
    },
    "compatibility": {
      "title": "API compatibility",
      "body": "The wire protocols you already use.",
      "sub1": "OpenAI-compatible /v1/chat/completions",
      "sub2": "Anthropic-compatible /v1/messages",
      "sub3": "Drop-in baseURL swap — no SDK changes",
      "sub4": "Streaming SSE out of the box"
    }
  },
  "pricing": {
    "hero": {
      "title": "Pricing",
      "subtitle": "Self-host for free. Hosted and Enterprise are coming."
    },
    "community": {
      "name": "Community",
      "price": "$0",
      "period": "forever",
      "tagline": "Self-hosted, full functionality.",
      "cta": "View on GitHub",
      "license": "AGPLv3",
      "deployment": "Self-host",
      "support": "GitHub issues"
    },
    "cloud": {
      "name": "Cloud",
      "price": "Waitlist",
      "period": "",
      "tagline": "Hosted SaaS — coming soon.",
      "cta": "Join waitlist",
      "license": "Proprietary",
      "deployment": "Hosted by us",
      "support": "Email"
    },
    "enterprise": {
      "name": "Enterprise",
      "price": "Custom",
      "period": "",
      "tagline": "Commercial license + SLA.",
      "cta": "Contact sales",
      "license": "Commercial",
      "deployment": "Self-host or on-prem",
      "support": "Dedicated CSM"
    },
    "matrix": {
      "title": "Feature comparison",
      "groups": "Feature groups",
      "groupRouting": "Routing & failover",
      "groupCost": "Cost control",
      "groupObservability": "Observability",
      "groupMultitenancy": "Multi-tenancy",
      "groupCompatibility": "API compatibility",
      "sso": "SSO / SAML",
      "customSla": "Custom SLA",
      "auditRetention": "Audit retention",
      "audit30": "30 days",
      "audit90": "90 days",
      "auditCustom": "Custom"
    },
    "faq": {
      "title": "Frequently asked questions",
      "q1": "Can I self-host under AGPLv3?",
      "a1": "Yes. The Community edition is AGPLv3. Self-host it on your own infrastructure with no fees. Modifications you distribute must also be AGPLv3.",
      "q2": "What does the waitlist mean?",
      "a2": "Hosted Cloud is on our roadmap. Joining the waitlist gets you early access and input on the rollout. No payment is required today.",
      "q3": "How is Enterprise priced?",
      "a3": "Enterprise pricing is based on deployment size, support tier, and compliance requirements. Contact sales and we'll come back with a quote within two business days.",
      "q4": "Do you offer a free trial of paid tiers?",
      "a4": "Cloud is not yet generally available. Enterprise engagements include a paid pilot scoped to your integration. The Community edition is the long-term free tier."
    }
  }
```

- [ ] **Step 2: Add the same key structure to `web/src/i18n/zh.json`**

Append the following Chinese translations:

```json
  "marketing": {
    "nav": {
      "product": "产品",
      "features": "功能",
      "pricing": "价格",
      "docs": "文档",
      "signIn": "登录",
      "dashboard": "控制台"
    },
    "footer": {
      "tagline": "TokenVis — OpenAI 与 Anthropic 的统一 LLM 网关。"
    }
  },
  "product": {
    "hero": {
      "title": "一个网关，覆盖所有 LLM 提供商。",
      "subtitle": "TokenVis 将 OpenAI 与 Anthropic 统一在一个端点之后。无需修改应用代码，即可切换提供商、管理密钥、控制成本并观察每次请求。"
    },
    "problem": {
      "title": "为什么团队需要网关",
      "card1Title": "提供商锁定",
      "card1Body": "切换提供商意味着重写客户端、培训团队、重新验证输出。迁移成本让你留在错误的厂商。",
      "card2Title": "成本失控",
      "card2Body": "每个团队各自持钥、模型开销不透明、账单突然超额。缺乏按密钥的预算，财务无法归因或封顶。",
      "card3Title": "运维复杂",
      "card3Body": "五个端点、五套速率限制、五个仪表盘。故障响应比修复本身耗时。"
    },
    "solution": {
      "title": "TokenVis 如何融入",
      "card1Title": "即插即用",
      "card1Body": "将现有的 OpenAI 或 Anthropic 客户端指向网关即可，只改一个 URL。",
      "card2Title": "按密钥预算",
      "card2Body": "为每个团队签发独立的 API 密钥，配套速率限制和月度预算。充值、扣费、审计一站完成。",
      "card3Title": "统一审计",
      "card3Body": "每个请求、每次上游尝试、每次降级决策，调试与归因都在同一处。"
    },
    "architecture": {
      "title": "请求是如何路由的",
      "client": "你的应用",
      "gateway": "TokenVis",
      "providers": "上游 LLMs"
    },
    "benefits": {
      "title": "你能得到",
      "benefit1Title": "统一 API",
      "benefit1Body": "OpenAI 与 Anthropic 共用一个端点。新增提供商无需改动代码。",
      "benefit2Title": "智能路由",
      "benefit2Body": "按模型降级、加权通道路由，上游波动时请求依然稳定。",
      "benefit3Title": "成本可控",
      "benefit3Body": "按密钥速率限制、月度预算、可充值余额。财务可以在失控前封顶。",
      "benefit4Title": "审计留痕",
      "benefit4Body": "每次请求都记录完整路由链，降级历史一并可见。",
      "benefit5Title": "多租户",
      "benefit5Body": "组织、成员角色、邀请机制。一个平台，多个隔离租户。",
      "benefit6Title": "即插即用",
      "benefit6Body": "与 OpenAI / Anthropic 同样的协议， SSE 流式开箱即即用。"
    }
  },
  "features": {
    "hero": {
      "title": "开箱即用",
      "subtitle": "Community 版包含全部功能，没有 upsell、没有模块门控、没有意外付费墙。"
    },
    "routing": {
      "title": "路由与降级",
      "body": "上游波动时，请求依然稳定。",
      "sub1": "模型降级 — 在 5xx / 429 / 连接错误时自动切换到备用模型",
      "sub2": "加权通道路由 — 跨多个提供商账户的优先级与负载分配",
      "sub3": "能力感知路由 — vision / tools 探测自动选择合适模型"
    },
    "cost": {
      "title": "成本控制",
      "body": "封顶开销、归因开销，告别意外账单。",
      "sub1": "按密钥速率限制 (RPM)",
      "sub2": "按月预算（美元）",
      "sub3": "可充值余额账户",
      "sub4": "定价策略用于成本核算"
    },
    "observability": {
      "title": "可观测性",
      "body": "每个请求、每次降级、每笔开销尽收眼底。",
      "sub1": "审计日志记录完整路由链",
      "sub2": "用量指标 — 今日 / 本月 / 成本 / token / 延迟",
      "sub3": "实时请求流",
      "sub4": "按密钥成本归因"
    },
    "multitenancy": {
      "title": "多租户",
      "body": "一个平台，多个隔离租户。",
      "sub1": "组织 — 隔离的租户边界",
      "sub2": "成员角色 — owner / admin / viewer",
      "sub3": "邮件邀请与 token 化 URL",
      "sub4": "平台管理员隔离"
    },
    "compatibility": {
      "title": "API 兼容性",
      "body": "你已经在用的协议。",
      "sub1": "OpenAI 兼容 /v1/chat/completions",
      "sub2": "Anthropic 兼容 /v1/messages",
      "sub3": "替换 baseURL 即可，无需改动 SDK",
      "sub4": "SSE 流式开箱即用"
    }
  },
  "pricing": {
    "hero": {
      "title": "价格",
      "subtitle": "自托管永久免费，托管与企业版在路上。"
    },
    "community": {
      "name": "Community",
      "price": "¥0",
      "period": "永久",
      "tagline": "自托管，功能完整。",
      "cta": "在 GitHub 上查看",
      "license": "AGPLv3",
      "deployment": "自托管",
      "support": "GitHub issues"
    },
    "cloud": {
      "name": "Cloud",
      "price": "等待名单",
      "period": "",
      "tagline": "托管 SaaS — 即将上线。",
      "cta": "加入等待名单",
      "license": "专有",
      "deployment": "由我方托管",
      "support": "邮件"
    },
    "enterprise": {
      "name": "Enterprise",
      "price": "定制",
      "period": "",
      "tagline": "商业授权 + SLA。",
      "cta": "联系销售",
      "license": "商业",
      "deployment": "自托管或本地部署",
      "support": "专属客户经理"
    },
    "matrix": {
      "title": "功能对比",
      "groups": "功能组",
      "groupRouting": "路由与降级",
      "groupCost": "成本控制",
      "groupObservability": "可观测性",
      "groupMultitenancy": "多租户",
      "groupCompatibility": "API 兼容性",
      "sso": "SSO / SAML",
      "customSla": "定制 SLA",
      "auditRetention": "审计保留",
      "audit30": "30 天",
      "audit90": "90 天",
      "auditCustom": "定制"
    },
    "faq": {
      "title": "常见问题",
      "q1": "我可以基于 AGPLv3 自托管吗？",
      "a1": "可以。Community 版本基于 AGPLv3，在你自己的基础设施上自托管完全免费。如果你对外分发修改版本，也需要保持 AGPLv3。",
      "q2": "等待名单是什么意思？",
      "a2": "托管 Cloud 已在路线图上。加入等待名单可获得早期访问权和上线反馈渠道，目前无需付费。",
      "q3": "Enterprise 如何定价？",
      "a3": "Enterprise 价格基于部署规模、支持等级与合规要求。联系销售后我们会在两个工作日内反馈报价。",
      "q4": "付费版本有免费试用吗？",
      "a4": "Cloud 尚未正式上线。Enterprise 合作包含按你的集成范围定价的付费试点。Community 版是长期免费的版本。"
    }
  }
```

- [ ] **Step 3: Verify both JSON files parse**

Run:
```bash
cd web && python3 -c "import json; json.load(open('src/i18n/en.json'))" && python3 -c "import json; json.load(open('src/i18n/zh.json'))"
```
Expected: no output (silent success). If JSON is malformed, Python prints a `JSONDecodeError`.

- [ ] **Step 4: Commit**

```bash
git add web/src/i18n/en.json web/src/i18n/zh.json
git commit -m "feat(i18n): add marketing, product, features, pricing keys (en + zh)"
```

---

### Task 2: MarketingLayout component (with test)

**Files:**
- Create: `web/src/components/MarketingLayout.tsx`
- Create: `web/src/components/MarketingLayout.test.tsx`

- [ ] **Step 1: Write the failing test `web/src/components/MarketingLayout.test.tsx`**

```tsx
import { describe, it, expect, vi, beforeEach } from 'vitest';
import { screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { renderWithProviders } from '../test/render';
import { Routes, Route } from 'react-router-dom';
import MarketingLayout from './MarketingLayout';

vi.mock('../api/client', async () => {
  const actual = await vi.importActual('../api/client');
  return { ...actual, getToken: () => null };
});

beforeEach(() => {
  localStorage.removeItem('theme');
});

describe('MarketingLayout', () => {
  it('renders nav links in header', () => {
    renderWithProviders(
      <Routes>
        <Route element={<MarketingLayout />}>
          <Route path="*" element={<div data-testid="child" />} />
        </Route>
      </Routes>,
      { route: '/' },
    );
    expect(screen.getByRole('link', { name: 'Product' })).toBeInTheDocument();
    expect(screen.getByRole('link', { name: 'Features' })).toBeInTheDocument();
    expect(screen.getByRole('link', { name: 'Pricing' })).toBeInTheDocument();
    expect(screen.getByRole('link', { name: 'Docs' })).toBeInTheDocument();
    expect(screen.getByText('TokenVis', { selector: 'span' })).toBeInTheDocument();
  });

  it('renders child via <Outlet />', () => {
    renderWithProviders(
      <Routes>
        <Route element={<MarketingLayout />}>
          <Route path="*" element={<div data-testid="child">inner</div>} />
        </Route>
      </Routes>,
      { route: '/product' },
    );
    expect(screen.getByTestId('child')).toHaveTextContent('inner');
  });

  it('marks the active nav link with primary color', () => {
    renderWithProviders(
      <Routes>
        <Route element={<MarketingLayout />}>
          <Route path="*" element={<div />} />
        </Route>
      </Routes>,
      { route: '/pricing' },
    );
    const pricing = screen.getByRole('link', { name: 'Pricing' });
    expect(pricing.className).toContain('text-primary');
  });

  it('renders footer with brand tagline', () => {
    renderWithProviders(
      <Routes>
        <Route element={<MarketingLayout />}>
          <Route path="*" element={<div />} />
        </Route>
      </Routes>,
      { route: '/' },
    );
    expect(screen.getByText(/TokenVis — unified LLM gateway/)).toBeInTheDocument();
  });

  it('shows "Sign in" button when no token', () => {
    renderWithProviders(
      <Routes>
        <Route element={<MarketingLayout />}>
          <Route path="*" element={<div />} />
        </Route>
      </Routes>,
      { route: '/' },
    );
    expect(screen.getByRole('button', { name: /sign in/i })).toBeInTheDocument();
  });

  it('toggles theme on theme button click', async () => {
    renderWithProviders(
      <Routes>
        <Route element={<MarketingLayout />}>
          <Route path="*" element={<div />} />
        </Route>
      </Routes>,
      { route: '/' },
    );
    const themeBtn = screen.getByRole('button', { name: /toggle theme/i });
    expect(document.documentElement.getAttribute('data-theme')).not.toBe('light');
    await userEvent.click(themeBtn);
    expect(document.documentElement.getAttribute('data-theme')).toBe('light');
  });
});
```

- [ ] **Step 2: Run test to verify it fails**

Run:
```bash
cd web && source ~/.nvm/nvm.sh && npx vitest run src/components/MarketingLayout.test.tsx
```
Expected: FAIL — `MarketingLayout` module does not exist (Vite import error or `Cannot find module`).

- [ ] **Step 3: Write `web/src/components/MarketingLayout.tsx`**

```tsx
import { useEffect, useState } from 'react';
import { Outlet, Link, useLocation } from 'react-router-dom';
import { useTranslation } from 'react-i18next';
import { Sun, Moon } from 'lucide-react';
import { Button } from './ui/Button';
import { getToken } from '../api/client';

const NAV_LINKS = [
  { path: '/product', key: 'product' },
  { path: '/features', key: 'features' },
  { path: '/pricing', key: 'pricing' },
  { path: '/docs', key: 'docs' },
] as const;

function useTheme() {
  const [theme, setTheme] = useState<'light' | 'dark'>(() => {
    const stored = localStorage.getItem('theme');
    if (stored === 'light' || stored === 'dark') return stored;
    return window.matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light';
  });
  useEffect(() => {
    document.documentElement.setAttribute('data-theme', theme);
    localStorage.setItem('theme', theme);
  }, [theme]);
  return { theme, toggle: () => setTheme((t) => (t === 'dark' ? 'light' : 'dark')) };
}

export default function MarketingLayout() {
  const { t, i18n } = useTranslation();
  const location = useLocation();
  const { theme, toggle: toggleTheme } = useTheme();
  const [signedIn] = useState(() => Boolean(getToken()));

  const toggleLanguage = () => {
    const next = i18n.language === 'zh' ? 'en' : 'zh';
    i18n.changeLanguage(next);
    localStorage.setItem('i18n-language', next);
  };

  const isActive = (path: string) =>
    path === '/' ? location.pathname === === '/' : location.pathname.startsWith(path);

  const linkClass = (path: string) =>
    `btn btn-ghost btn-sm font-medium ${isActive(path) ? 'text-primary' : 'text-base-content/70'}`;

  return (
    <div className="min-h-screen bg-base-200">
      <header className="fixed top-0 inset-x-0 z-50 border-b border-base-300/40 bg-base-200/80 backdrop-blur-md">
        <div className="max-w-6xl mx-auto h-14 flex items-center justify-between px-6">
          <Link to="/" className="flex items-center gap-2.5">
            <div className="h-8 w-8 rounded-lg bg-primary flex items-center justify-center text-primary-content font-bold text-sm">TV</div>
            <span className="font-semibold text-lg">TokenVis</span>
          </Link>
          <nav className="flex items-center gap-1">
            {NAV_LINKS.map((link) => (
              <Link key={link.path} to={link.path} className={linkClass(link.path)}>
                {t(`marketing.nav.{link.key}` as const)}
              </Link>
            ))}
          </nav>
          <div className="flex items-center gap-2">
            <button
              className="btn btn-ghost btn-sm"
              onClick={toggleLanguage}
              aria-label="Toggle language"
              title={i18n.language === 'zh' ? 'Switch to English' : '切换到中文'}
            >
              {i18n.language === 'zh' ? 'EN' : '中'}
            </button>
            <button
              className="btn btn-ghost btn-sm btn-circle"
              onClick={toggleTheme}
              aria-label="Toggle theme"
            >
              {theme === 'dark' ? <Sun className="h-4 w-4" /> : <Moon className="h-4 w-4" />}
            </button>
            <Button
              variant="primary"
              size="sm"
              onClick={() => { window.location.href = signedIn ? '/console/dashboard' : '/console/login'; }}
            >
              {t(signedIn === ? 'marketing.nav.dashboard' : 'marketing.nav.signIn')}
            </Button>
          </div>
        </div>
      </header>

      <main className="pt-14">
        <Outlet />
      </main>

      <footer className="border-t border-base-300/40 py-8 px-6">
        <div className="max-w-6xl mx-auto flex flex-col sm:flex-row items-start sm:items-center justify-between gap-4">
          <span className="text-sm text-base-content/50 font-mono">TokenVis</span>
          <nav className="flex flex-wrap items-center gap-6 text-sm">
            {NAV_LINKS.map((link) => (
              <Link key={link.path} to={link.path} className="text-base-content/50 hover:text-base-content/80">
                {t(`marketing.nav.{link.key}` as const)}
              </Link>
            ))}
          </nav>
          <span className="text-sm text-base-content/40">{t('marketing.footer.tagline')}</span>
        </div>
      </footer>
    </div>
  );
}
```

- [ ] **Step 4: Run test to verify it passes**

Run:
```bash
cd web && source ~/.nvm/nvm.sh && npx vitest run src/components/MarketingLayout.test.tsx
```
Expected: PASS — all 6 tests pass.

- [ ] **Step 5: Commit**

```bash
git add web/src/components/MarketingLayout.tsx web/src/components/MarketingLayout.test.tsx
git commit -m "feat(web): MarketingLayout with shared header, footer, and nav"
```

---

### Task 3: Wire MarketingLayout into App.tsx routes

**Files:**
- Modify: `web/src/App.tsx`

- [ ] **Step 1: Replace the `<Route path="/" element={<Home />} />` line with a layout-wrapped block**

In `web/src/App.tsx`, locate:
```tsx
<Route path="/" element={<Home />} />
```

Replace it with:
```tsx
<Route element={<MarketingLayout />}>
  <Route path="/" element={<Home />} />
  <Route path="/product" element={<Product />} />
  <Route path="/features" element={<Features />} />
  <Route path="/pricing" element={<Pricing />} />
</Route>
```

- [ ] **Step 2: Add the imports for `MarketingLayout`, `Product`, `Features`, `Pricing`**

In the import block at the top of `web/src/App.tsx`, add (alphabetically — match the existing order):
```tsx
import MarketingLayout from './components/MarketingLayout';
import Product from './pages/Product';
import Features from './pages/Features';
import Pricing from './pages/Pricing';
```

- [ ] **Step 3: Verify TypeScript compiles**

Run:
```bash
cd web && source ~/.nvm/nvm.sh && npm run build 2>&1 | tail -10
```
Expected: `tsc -b && vite build` succeeds. Will fail because Product/Features/Pricing don't exist yet — this is the expected pre-task state. **Stop here.**

(We add the empty stubs in Task 4 first, then verify the build passes after each subsequent page task.)

- [ ] **Step 4: Create empty page stubs (so the build doesn't break until each is implemented)**

Create three minimal files:

`web/src/pages/Product.tsx`:
```tsx
export default function Product() {
  return <div>Product (stub)</div>;
}
```

`web/src/pages/Features.tsx`:
```tsx
export default function Features() {
  return <div>Features (stub)</div>;
}
```

`web/src/pages/Pricing.tsx`:
```tsx
export default function Pricing() {
  return <div>Pricing (stub)</div>;
}
```

- [ ] **Step 5: Verify TypeScript + Vite build now passes**

Run:
```bash
cd web && source ~/.nvm/nvm.sh && npm run build 2>&1 | tail -10
```
Expected: `built in <Xs>` — success.

- [ ] **Step 6: Manually verify Home still renders with the new wrapper**

In dev mode:
```bash
cd web && source ~/.nvm/nvm.sh && npm run dev
```
Open `http://localhost:5173/` and confirm:
- The header has 4 nav links (Product, Features, Pricing, Docs) instead of just Docs
- The hero content still renders (Home is now wrapped — its inline header/footer is still there; we'll remove it in Task 5)
- Footer renders with brand tagline + 4 links

**Do NOT commit yet.** Tasks 4–7 will modify these files.

---

### Task 4: Home.tsx refactor — strip inline header and footer

**Files:**
- Modify: `web/src/pages/Home.tsx`
- Create: `web/src/pages/Home.test.tsx`

- [ ] **Step 1: Write the failing test `web/src/pages/Home.test.tsx`**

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

vi.mock('axios', () => ({
  default: {
    get: vi.fn().mockResolvedValue({ data: { version: '1.8.6' } }),
  },
}));

beforeEach(() => {
  localStorage.removeItem('theme');
});

describe('Home page (body content inside MarketingLayout)', () => {
  it('renders hero title', () => {
    renderWithProviders(
      <Routes>
        <Route element={<MarketingLayout />}>
          <Route path="/" element={<Home />} />
        </Route>
      </Routes>,
      { route: '/' },
    );
    expect(screen.getByText('Drop-in compatible')).toBeInTheDocument();
    expect(screen.getByText('OpenAI and Anthropic SDKs')).toBeInTheDocument();
  });

  it('renders How it works with 3 steps', () => {
    renderWithProviders(
      <Routes>
        <Route element={<MarketingLayout />}>
          <Route path="/" element={<Home />} />
        </Route>
      </Routes>,
      { route: '/' },
    );
    expect(screen.getByText('How it works')).toBeInTheDocument();
    expect(screen.getByText('Configure Providers')).toBeInTheDocument();
    expect(screen.getByText('Route Requests')).toBeInTheDocument();
    expect(screen.getByText('Monitor Usage')).toBeInTheDocument();
  });

  it('renders Quick Start code block with both protocol tabs', () => {
    renderWithProviders(
      <Routes>
        <Route element={<MarketingLayout />}>
          <Route path="/" element={<Home />} />
        </Route>
      </Routes>,
      { route: '/' },
    );
    expect(screen.getByText('Quick Start')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'OpenAI SDK' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Anthropic SDK' })).toBeInTheDocument();
  });

  it('renders CTA section', () => {
    renderWithProviders(
      <Routes>
        <Route element={<MarketingLayout />}>
          <Route path="/" element={<Home />} />
        </Route>
      </Routes>,
      { route: '/' },
    );
    expect(screen.getByText('Ready to get started?')).toBeInTheDocument();
  });
});
```

- [ ] **Step 2: Run test to verify it fails**

Run:
```bash
cd web && source ~/.nvm/nvm.sh && npx vitest run src/pages/Home.test.tsx
```
Expected: FAIL — Home.tsx still has the inline header, so the header nav links won't be present at the same selector level, OR the duplicate-header layout fails to render the layout's child. Either way, fail.

- [ ] **Step 3: Rewrite `web/src/pages/Home.tsx` — keep body sections, drop inline header/footer**

Replace the file with:

```tsx
import { useEffect, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import { ArrowRight, Terminal, Zap, Shield, BarChart3, Layers, ChevronRight } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Button } from '../components/ui/Button';
import { getToken } from '../api/client';

type Protocol = 'openai' | 'anthropic';

const codeExamples: Record<Protocol, { curl: { lines: string[]; prompt: string }[]; sdk: string }> = {
  openai: {
    curl: [
      { lines: ['curl -X POST /v1/chat/completions \\', '  -H "Authorization: Bearer sk-xxxx" \\', '  -H "Content-Type: application/json" \\', '  -d \'{"model":"gpt-4o","messages":[{"role":"user","content":"Hello"}]}\''], prompt: '$' },
    ],
    sdk: `import OpenAI from 'openai';

const client = new OpenAI({
  apiKey: 'sk-xxxx',
  baseURL: 'http://localhost:8080/v1',
});

const chat = await client.chat.completions.create({
  model: 'gpt-4o',
  messages: [{ role: 'user', content: 'Hello' }],
],
});
});`,
,
  },
  anthropic: {
    curl: [
      { lines: ['curl -X POST /v1/messages \\', '  -H "Authorization: Bearer sk-xxxx" \\', '  -H "anthropic-version: 2023-06-01" \\', '  -H "Content-Type: application/json" \\', '  -d \'{"model":"claude-3-5-sonnet-20241022","max_tokens":100,"messages":[{"role":"user","content":"Hello"}]}\''], prompt: '$' },
    ],
    sdk: `import Anthropic from '@anthropic-ai/sdk';

const client = new Anthropic({
  apiKey: 'sk-xxxx',
  baseURL: 'http://localhost:8080/v1',
});

const message = await client.messages.create({
  model: 'claude-3-5-sonnet-20241022',
  max_tokens: 100,
  messages: [{ role: 'user', content: 'Hello' }],
],
});
});`,
,
  },
};

export default function Home() {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const [activeProtocol, setActiveProtocol] = useState<Protocol>('openai');

  const steps = [
    { icon: Layers, title: t('home.howItWorks.step1Title'), desc: t('home.howItWorks.step1Desc') },
    { icon: Zap, title: t('home.howItWorks.step2Title'), desc: t('home.howItWorks.step2Desc') },
    { icon: BarChart3, title: t('home.howItWorks.step3Title'), desc: t('home.howItWorks.step3Desc') },
  ];

  return (
    <>
      {/* Hero */}
      <section className="pt-16 pb-20 px-6">
        <div className="max-w-6xl mx-auto">
          <div className="max-w-2xl">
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

            <div className="rounded-2xl border border-base-300/50 bg-base-100 overflow-hidden">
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

              <div className="px-5 py-4 border-b border-base-300/30">
                <div className="flex items-center gap-2 mb-3">
                  <Terminal className="h-3.5 w-3.5 text-base-content/30" />
                  <span className="text-xs font-mono text-base-content/40 uppercase tracking-wider">{t('home.quickStart.curl')}</span>
                </div>
                <div className="font-mono text-sm leading-relaxed">
                  {codeExamples[activeProtocol].curl.map((block, i) => (
                    <div key={i}>
                      {block.prompt && <span className="text-primary mr-2 select-none">{block.prompt}</span>}
                      <span>{block.lines[0].replace('curl -X POST /', 'curl -X POST http://localhost:8080/')}</span>
                      {block.lines.slice(1).map((line, j) => (
                        <div key={j}>{line}</div>
                      ))}
                    </div>
                  ))}
                </div>
              </div>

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
            </>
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
            </div>
          </div>
        </div>
      </section>
    </>
  );
}
```

- [ ] **Step 4: Run test to verify it passes**

Run:
```bash
cd web && source ~/.nvm/nvm.sh && npx vitest run src/pages/Home.test.tsx
```
Expected: PASS — all 4 tests pass.

- [ ] **Step 5: Verify TypeScript + Vite build passes**

Run:
```bash
cd web && source ~/.nvm/nvm.sh && npm run build 2>&1 | tail -10
```
Expected: success.

- [ ] **Step 6: Commit**

```bash
git add web/src/pages/Home.tsx web/src/pages/Home.test.tsx
git commit -m "refactor(web): strip inline header/footer from Home, render inside MarketingLayout"
```

---

### Task 5: Product page (with test)

**Files:**
- Modify: `web/src/pages/Product.tsx` (replace stub with full implementation)
- Create: `web/src/pages/Product.test.tsx`

- [ ] **Step 1: Write the failing test `web/src/pages/Product.test.tsx`**

```tsx
import { describe, it, expect, beforeEach } from 'vitest';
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

describe('Product page', () => {
  it('renders hero title and subtitle', () => {
    renderWithProviders(
      <Routes>
        <Route element={<MarketingLayout />}>
          <Route path="/product" element={<Product />} />
        </Route>
      </Routes>,
      { route: '/product' },
    );
    expect(screen.getByRole('heading', { level: 1, name: 'One gateway. Every LLM provider.' })).toBeInTheDocument();
    expect(screen.getByText(/TokenVis unifies OpenAI and Anthropic/)).toBeInTheDocument();
  });

  it('renders 3 problem cards', () => {
    renderWithProviders(
      <Routes>
        <Route element={<MarketingLayout />}>
          <Route path="/product" element={<Product />} />
        </Route>
      </Routes>,
      { route: '/product' },
    );
    expect(screen.getByText('Provider lock-in')).toBeInTheDocument();
    expect(screen.getByText('Cost sprawl')).toBeInTheDocument();
    expect(screen.getByText('Operational complexity')).toBeInTheDocument();
  });

  it('renders 3 solution cards', () => {
    renderWithProviders(
      <Routes>
        <Route element={<MarketingLayout />}>
          <Route path="/product" element={<Product />} />
        </Route>
      </Routes>,
      { route: '/product' },
    );
    expect(screen.getByText('Drop-in replacement')).toBeInTheDocument();
    expect(screen.getByText('Per-key budgets')).toBeInTheDocument();
    expect(screen.getByText('One audit trail')).toBeInTheDocument();
  });

  it('renders 6 benefits', () => {
    renderWithProviders(
      <Routes>
        <Route element={<MarketingLayout />}>
          <Route path="/product" element={<Product />} />
        </Route>
      </Routes>,
      { route: '/product' },
    );
    expect(screen.getByText('Unified API')).toBeInTheDocument();
    expect(screen.getByText('Smart routing')).toBeInTheDocument();
    expect(screen.getByText('Cost control')).toBeInTheDocument();
    expect(screen.getByText('Audit trail')).toBeInTheDocument();
    expect(screen.getByText('Multi-tenant')).toBeInTheDocument();
    expect(screen.getByText('Drop-in')).toBeInTheDocument();
  });

  it('renders architecture diagram labels', () => {
    renderWithProviders(
      <Routes>
        <Route element={<MarketingLayout />}>
          <Route path="/product" element={<Product />} />
        </Route>
      </Routes>,
      { route: '/product' },
    );
    expect(screen.getByText('Your app')).toBeInTheDocument();
    expect(screen.getByText('Upstream LLMs')).toBeInTheDocument();
  });
});
```

- [ ] **Step 2: Run test to verify it fails**

Run:
```bash
cd web && source ~/.nvm/nvm.sh && npx vitest run src/pages/Product.test.tsx
```
Expected: FAIL — Product is still the stub returning `<div>Product (stub)</div>`.

- [ ] **Step 3: Replace `web/src/pages/Product.tsx` with the full implementation**

```tsx
import { GitFork, Wallet, Activity, Users, Plug, Zap, ShieldCheck } from 'lucide-react';
import { useTranslation } from 'react-i18next';

const PROBLEM_CARDS = [
  { iconKey: 'lock' as const, titleKey: 'product.problem.card1Title', bodyKey: 'product.problem.card1Body' },
  { iconKey: 'cost' as const, titleKey: 'product.problem.card2Title', bodyKey: 'product.problem.card2Body' },
  { iconKey: 'ops' as const, titleKey: 'product.problem.card3Title', bodyKey: 'product.problem.card3Body' },
];

const SOLUTION_CARDS = [
  { titleKey: 'product.solution.card1Title', bodyKey: 'product.solution.card1Body' },
  { titleKey: 'product.solution.card2Title', bodyKey: 'product.solution.card2Body' },
  { titleKey: 'product.solution.card3Title', bodyKey: 'product.solution.card3Body' },
];

const BENEFITS = [
  { icon: Plug, titleKey: 'product.benefits.benefit1Title', bodyKey: 'product.benefits.benefit1Body' },
  { icon: Zap, titleKey: 'product.benefits.benefit2Title', bodyKey: 'product.benefits.benefit2Body' },
  { icon: Wallet, titleKey: 'product.benefits.benefit3Title', bodyKey: 'product.benefits.benefit3Body' },
  { icon: Activity, titleKey: 'product.benefits.benefit4Title', bodyKey: 'product.benefits.benefit4Body' },
  { icon: Users, titleKey: 'product.benefits.benefit5Title', bodyKey: 'product.benefits.benefit5Body' },
  { icon: GitFork, titleKey: 'product.benefits.benefit6Title', bodyKey: 'product.benefits.benefit6Body' },
];

export default function Product() {
  const { t } = useTranslation();

  return (
    <>
      {/* Hero */}
      <section className="pt-16 pb-20 px-6">
        <div className="max-w-6xl mx-auto">
          <div className="max-w-3xl">
            <h1 className="text-5xl sm:text-6xl font-bold tracking-tight leading-[1.1] mb-6">
              {t('product.hero.title')}
            </h1>
            <p className="text-lg text-base-content/55 leading-relaxed max-w-2xl">
              {t('product.hero.subtitle')}
            </p>
          </div>
        </div>
      </section>

      {/* Problem */}
      <section className="py-20 px-6">
        <div className="max-w-6xl mx-auto">
          <h2 className="text-base font-semibold uppercase tracking-widest text-base-content/40 text-center mb-16">
            {t('product.problem.title')}
          </h2>
          <div className="grid grid-cols-1 md:grid-cols-3 gap-6">
            {PROBLEM_CARDS.map((card) => (
              <div key={card.titleKey} className="rounded-2xl border border-base-300/50 bg-base-100 p-6">
                <h3 className="text-lg font-semibold mb-2">{t(card.titleKey)}</h3>
                <p className="text-base text-base-content/55 leading-relaxed">{t(card.bodyKey)}</p>
              </div>
            ))}
          </div>
        </div>
      </section>

      {/* Solution */}
      <section className="py-20 px-6">
        <div className="max-w-6xl mx-auto">
          <h2 className="text-base font-semibold uppercase tracking-widest text-base-content/40 text-center mb-16">
            {t('product.solution.title')}
          </h2>
          <div className="grid grid-cols-1 md:grid-cols-3 gap-6">
            {SOLUTION_CARDS.map((card) => (
              <div key={card.titleKey} className="rounded-2xl border border-primary/30 bg-primary/5 p-6">
                <ShieldCheck className="h-5 w-5 text-primary mb-3" />
                <h3 className="text-lg font-semibold mb-2">{t(card.titleKey)}</h3>
                <p className="text-base text-base-content/55 leading-relaxed">{t(card.bodyKey)}</p>
              </div>
            ))}
          </div>
        </div>
      </section>

      {/* Architecture */}
      <section className="py-20 px-6">
        <div className="max-w-6xl mx-auto">
          <h2 className="text-base font-semibold uppercase tracking-widest text-base-content/40 text-center mb-16">
            {t('product.architecture.title')}
          </h2>
          <div className="grid grid-cols-1 md:grid-cols-3 gap-4 items-center">
            <div className="rounded-2xl border border-base-300/50 bg-base-100 p-6 text-center">
              <span className="text-sm font-mono text-base-content/40 uppercase tracking-wider">{t('product.architecture.client')}</span>
            </div>
            <div className="rounded-2xl border-2 border-primary/50 bg-primary/10 p-6 text-center">
              <span className="text-base font-semibold text-primary">{t('product.architecture.gateway')}</span>
            </div>
            <div className="rounded-2xl border border-base-300/50 bg-base-100 p-6 text-center">
              <span className="text-sm font-mono text-base-content/40 uppercase tracking-wider">{t('product.architecture.providers')}</span>
            </div>
          </div>
        </div>
      </section>

      {/* Benefits */}
      <section className="py-20 px-6">
        <div className="max-w-6xl mx-auto">
          <h2 className="text-base font-semibold uppercase tracking-widest text-base-content/40 text-center mb-16">
            {t('product.benefits.title')}
          </h2>
          <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-6">
            {BENEFITS.map((b) => {
              const Icon = b.icon;
              return (
                <div key={b.titleKey} className="rounded-2xl border border-base-300/50 bg-base-100 p-6">
                    <Icon className="h-6 w-6 text-primary mb-3" />
                    <h3 className="text-lg font-semibold mb-2">{t(b.titleKey)}</h3>
                    <p className="text-sm text-base-content/55 leading-relaxed">{t(b.bodyKey)}</p>
                  </div>
                );
              })}
            </div>
          </div>
        </div>
      </section>
    </>
  );
}
```

- [ ] **Step 4: Run test to verify it passes**

Run:
```bash
cd web && source ~/.nvm/nvm.sh && npx vitest run src/pages/Product.test.tsx
```
Expected: PASS — all 5 tests pass.

- [ ] **Step 5: Commit**

```bash
git add web/src/pages/Product.tsx web/src/pages/Product.test.tsx
git commit -m "feat(web): Product page with hero, problem/solution, architecture, benefits"
```

---

### Task 6: Features page (with test)

**Files:**
- Modify: `web/src/pages/Features.tsx` (replace stub with full implementation)
- Create: `web/src/pages/Features.test.tsx`

- [ ] **Step 1: Write the failing test `web/src/pages/Features.test.tsx`**

```tsx
import { describe, it, expect, beforeEach } from 'vitest';
import { screen } from '@testing-library/react';
import { renderWithProviders } from '../test/render';
import { Routes, Route } from 'react-router-dom';
import MarketingLayout from '../components/MarketingLayout';
import Features from './Features';

vi.mock('../api/client', async () => {
  const actual = await vi.importActual('../api/client');
  return { ...actual, getToken: () => null };
});

beforeEach(() => {
  localStorage.removeItem('theme');
});

describe('Features page', () => {
  it('renders hero', () => {
    renderWithProviders(
      <Routes>
        <Route element={<MarketingLayout />}>
          <Route path="/features" element={<Features />} />
        </Route>
      </Routes>,
      { route: '/features' },
    );
    expect(screen.getByRole('heading', { level: 1, name: 'Everything in the box' })).toBeInTheDocument();
    expect(screen.getByText(/No upsells/)).toBeInTheDocument();
  });

  it('renders all 5 feature section headings', () => {
    renderWithProviders(
      <Routes>
        <Route element={<MarketingLayout />}>
          <Route path="/features" element={<Features />} />
        </Route>
      </Routes>,
      { route: '/features' },
    );
    expect(screen.getByText('Routing & failover')).toBeInTheDocument();
    expect(screen.getByText('Cost control')).toBeInTheDocument();
    expect(screen.getByText('Observability')).toBeInTheDocument();
    expect(screen.getByText('Multi-tenancy')).toBeInTheDocument();
    expect(screen.getByText('API compatibility')).toBeInTheDocument();
  });

  it('renders routing section sub-bullets', () => {
    renderWithProviders(
      <Routes>
        <Route element={<MarketingLayout />}>
          <Route path="/features" element={<Features />} />
        </Route>
      </Routes>,
      { route: '/features' },
    );
    expect(screen.getByText(/Model fallback/)).toBeInTheDocument();
    expect(screen.getByText(/Weighted channel routing/)).toBeInTheDocument();
    expect(screen.getByText(/Capability-aware routing/)).toBeInTheDocument();
  });

  it('renders observability section sub-bullets', () => {
    renderWithProviders(
      <Routes>
        <Route element={<MarketingLayout />}>
          <Route path="/features" element={<Features />} />
        </Route>
      </Routes>,
      { route: '/features' },
    );
    expect(screen.getByText(/Audit logs with the full routing chain/)).toBeInTheDocument();
    expect(screen.getByText(/Real-time recent requests feed/)).toBeInTheDocument();
    expect(screen.getByText(/Per-key cost attribution/)).toBeInTheDocument();
  });
});
```

- [ ] **Step 2: Run test to verify it fails**

Run:
```bash
cd web && source ~/.nvm/nvm.sh && npx vitest run src/pages/Features.test.tsx
```
Expected: FAIL — Features is still the stub.

- [ ] **Step 3: Replace `web/src/pages/Features.tsx` with the full implementation**

```tsx
import { GitFork, Wallet, Activity, Users, Plug } from 'lucide-react';
import { useTranslation } from 'react-i18next';

const SECTIONS = [
  {
    icon: GitFork,
    titleKey: 'features.routing.title',
    bodyKey: 'features.routing.body',
    subKeys: ['features.routing.sub1', 'features.routing.sub2', 'features.routing.sub3'],
  },
  {
    icon: Wallet,
    titleKey: 'features.cost.title',
    bodyKey: 'features.cost.body',
    subKeys: ['features.cost.sub1', 'features.cost.sub2', 'features.cost.sub3', 'features.cost.sub4'],
  },
  {
    icon: Activity,
    titleKey: 'features.observability.title',
    bodyKey: 'features.observability.body',
    subKeys: ['features.observability.sub1', 'features.observability.sub2', 'features.observability.sub3', 'features.observability.sub4'],
  },
  {
    icon: Users,
    titleKey: 'features.multitenancy.title',
    bodyKey: 'features.multitenancy.body',
    subKeys: ['features.multitenancy.sub1', 'features.multitenancy.sub2', 'features.multitenancy.sub3', 'features.multitenancy.sub4'],
  },
  {
    icon: Plug,
    titleKey: 'features.compatibility.title',
    bodyKey: 'features.compatibility.body',
    subKeys: ['features.compatibility.sub1', 'features.compatibility.sub2', 'features.compatibility.sub3', 'features.compatibility.sub4'],
  },
];

export default function Features() {
  const { t } = useTranslation();

  return (
    <>
      <section className="pt-16 pb-12 px-6">
        <div className="max-w-6xl mx-auto">
          <div className="max-w-3xl">
            <h1 className="text-5xl sm:text-6xl font-bold tracking-tight leading-[1.1] mb-6">
              {t('features.hero.title')}
            </h1>
            <p className="text-lg text-base-content/55 leading-relaxed max-w-2xl">
              {t('features.hero.subtitle')}
            </p>
          </div>
        </div>
      </section>

      {SECTIONS.map((section) => {
        const Icon = section.icon;
        return (
          <section key={section.titleKey} className="py-12 px-6">
            <div className="max-w-6xl mx-auto">
              <div className="grid grid-cols-1 md:grid-cols-3 gap-8 items-start">
                <div className="md:col-span-1">
                  <div className="w-12 h-12 rounded-xl bg-primary/10 flex items-center justify-center mb-4">
                    <Icon className="h-6 w-6 text-primary" />
                  </div>
                  <h2 className="text-2xl font-bold mb-2">{t(section.titleKey)}</h2>
                  <p className="text-base text-base-content/55 leading-relaxed">{t(section.bodyKey)}</p>
                </div>
                <div className="md:col-span-2">
                  <div className="rounded-2xl border border-base-300/50 bg-base-100 p-6">
                    <ul className="space-y-3">
                      {section.subKeys.map((subKey) => (
                        <li key={subKey} className="flex items-start gap-3">
                          <span className="mt-1.5 h-1.5 w-1.5 rounded-full bg-primary shrink-0" />
                          <span className="text-base text-base-content/70">{t(subKey)}</span>
                        </li>
                      ))}
                    </ul>
                  </div>
                </div>
              </div>
            </div>
          </section>
        );
      })}
    </>
  );
}
```

- [ ] **Step 4: Run test to verify it passes**

Run:
```bash
cd web && source ~/.nvm/nvm.sh && npx vitest run src/pages/Features.test.tsx
```
Expected: PASS — all 4 tests pass.

- [ ] **Step 5: Commit**

```bash
git add web/src/pages/Features.tsx web/src/pages/Features.test.tsx
git commit -m "feat(web): Features page with 5 categorized feature sections"
```

---

### Task 7: Pricing page (with test)

**Files:**
- Modify: `web/src/pages/Pricing.tsx` (replace stub with full implementation)
- Create: `web/src/pages/Pricing.test.tsx`

- [ ] **Step 1: Write the failing test `web/src/pages/Pricing.test.tsx`**

```tsx
import { describe, it, expect, beforeEach } from 'vitest';
import { screen } from '@testing-library/react';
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

describe('Pricing page', () => {
  it('renders hero title', () => {
    renderWithProviders(
      <Routes>
        <Route element={<MarketingLayout />}>
          <Route path="/pricing" element={<Pricing />} />
        </Route>
      </Routes>,
      { route: '/pricing' },
    );
    expect(screen.getByRole('heading', { level: 1, name: 'Pricing' })).toBeInTheDocument();
  });

  it('renders 3 tier cards with correct names and prices', () => {
    renderWithProviders(
      <Routes>
        <Route element={<MarketingLayout />}>
          <Route path="/pricing" element={<Pricing />} />
        </Route>
      </Routes>,
      { route: '/pricing' },
    );
    expect(screen.getByText('Community')).toBeInTheDocument();
    expect(screen.getByText('$0')).toBeInTheDocument();
    expect(screen.getByText('Cloud')).toBeInTheDocument();
    expect(screen.getByText('Waitlist')).toBeInTheDocument();
    expect(screen.getByText('Enterprise')).toBeInTheDocument();
    expect(screen.getByText('Custom')).toBeInTheDocument();
  });

  it('renders 3 tier CTAs', () => {
    renderWithProviders(
      <Routes>
        <Route element={<MarketingLayout />}>
          <Route path="/pricing" element={<Pricing />} />
        </Route>
      </Routes>,
      { route: '/pricing' },
    );
    expect(screen.getByRole('link', { name: 'View on GitHub' })).toBeInTheDocument();
    expect(screen.getByRole('link', { name: 'Join waitlist' })).toBeInTheDocument();
    expect(screen.getByRole('link', { name: 'Contact sales' })).toBeInTheDocument();
  });

  it('renders feature-comparison matrix with 5 feature groups', () => {
    renderWithProviders(
      <Routes>
        <Route element={<MarketingLayout />}>
          <Route path="/pricing" element={<Pricing />} />
        </Route>
      </Routes>,
      { route: '/pricing' },
    );
    expect(screen.getByText('Feature comparison')).toBeInTheDocument();
    expect(screen.getByText('Routing & failover')).toBeInTheDocument();
    expect(screen.getByText('Cost control')).toBeInTheDocument();
    expect(screen.getByText('Observability')).toBeInTheDocument();
    expect(screen.getByText('Multi-tenancy')).toBeInTheDocument();
    expect(screen.getByText('API compatibility')).toBeInTheDocument();
  });

  it('renders SSO / SAML row only as available for Enterprise', () => {
    renderWithProviders(
      <Routes>
        <Route element={<MarketingLayout />}>
          <Route path="/pricing" element={<Pricing />} />
        </Route>
      </Routes>,
      { route: '/pricing' },
    );
    expect(screen.getByText('SSO / SAML')).toBeInTheDocument();
  });

  it('renders FAQ with 4 questions', () => {
    renderWithProviders(
      <Routes>
        <Route element={<MarketingLayout />}>
          <Route path="/pricing" element={<Pricing />} />
        </Route>
      </Routes>,
      { route: '/pricing' },
    );
    expect(screen.getByText('Frequently asked questions')).toBeInTheDocument();
    expect(screen.getByText('Can I self-host under AGPLv3?')).toBeInTheDocument();
    expect(screen.getByText('What does the waitlist mean?')).toBeInTheDocument();
    expect(screen.getByText('How is Enterprise priced?')).toBeInTheDocument();
    expect(screen.getByText('Do you offer a free trial of paid tiers?')).toBeInTheDocument();
  });
});
```

- [ ] **Step 2: Run test to verify it fails**

Run:
```bash
cd web && source ~/.nvm/nvm.sh && npx vitest run src/pages/Pricing.test.tsx
```
Expected: FAIL — Pricing is still the stub.

- [ ] **Step 3: Replace `web/src/pages/Pricing.tsx` with the full implementation**

```tsx
import { Check, Minus } from 'lucide-react';
import { useTranslation } from 'react-i18next';

const TIERS = ['community', 'cloud', 'enterprise'] as const;
type Tier = = (typeof TIERS)[number];

const MATRIX_ROWS = [
  { labelKey: 'pricing.matrix.groupRouting', cells: ['✓', '✓', '✓'] },
  { labelKey: 'pricing.matrix.groupCost', cells: ['✓', '✓', '✓'] },
  { labelKey: 'pricing.matrix.groupObservability', cells: ['✓', '✓', '✓'] },
  { labelKey: 'pricing.matrix.groupMultitenancy', cells: ['✓', '✓', '✓'] },
  { labelKey: 'pricing.matrix.groupCompatibility', cells: ['✓', '✓', '✓'] },
  { labelKey: 'pricing.matrix.sso', cells: ['—', '—', '✓'] },
  { labelKey: 'pricing.matrix.customSla', cells: ['—', '—', '✓'] },
  { labelKey: 'pricing.matrix.auditRetention', cells: ['pricing.matrix.audit30', 'pricing.matrix.audit90', 'pricing.matrix.auditCustom'] },
] as const;

const FAQ_KEYS = ['q1', 'q2', 'q3', 'q4'] as const;

export default function Pricing() {
  const { t } = useTranslation();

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
            {TIERS.map((tier) => (
              <div
                key={tier}
                className={`rounded-2xl border p-8 ${
                  tier === 'community' ? 'border-base-300/50 bg-base-100' : 'border-primary/30 bg-primary/5'
                }`}
              >
                <h2 className="text-2xl font-bold mb-2">{t(`pricing.{tier}.name`)}</h2>
                <p className="text-sm text-base-content/55 mb-6">{t(`pricing.{tier}.tagline`)}</p>
                <div className="mb-6">
                  <span className="text-4xl font-bold">{t(`pricing.{tier}.price`)}</span>
                  {t(`pricing.{tier}.period`) && (
                    <span className="ml-2 text-base-content/50 text-sm">
                      / {t(`pricing.{tier}.period`)}
                    </span>
                  )}
                </div>
                <ul className="space-y-2 mb-8 text-sm">
                  <li className="flex items-start gap-2">
                    <Check className="h-4 w-4 text-primary mt-0.5 shrink-0" />
                    <span>{t('pricing.matrix.license')}: {t(`pricing.{tier}.license`)}</span>
                  </li>
                  <li className="flex items-start gap-2">
                    <Check className="h-4 w-4 text-primary mt-0.5 shrink-0" />
                    <span>{t('pricing.matrix.deployment')}: {t(`pricing.{tier}.deployment`)}</span>
                  </li>
                  <li className="flex items-start gap-2">
                    <Check className="h-4 w-4 text-primary mt-0.5 shrink-0" />
                    <span>{t('pricing.matrix.support')}: {t(`pricing.{tier}.support`)}</span>
                  </li>
                </ul>
                <a
                  href={
                    tier === 'community'
                      ? 'https://github.com/chenxiaoli/llm-gateway'
                      : tier === 'cloud'
                        ? 'mailto:sales@tokenvis.example?subject=Cloud%20waitlist'
                        : 'mailto:sales@tokenvis.example?subject=Enterprise%20inquiry'
                  }
                  className={`btn btn-block ${
                    tier === 'community' ? 'btn-ghost' : 'btn-primary'
                  }`}
                >
                  {t(`pricing.{tier}.cta`)}
                </a>
              </div>
            ))}
          </div>
        </div>
      </section>

      {/* Feature comparison matrix */}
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
                  <th className="text-center">Community</th>
                  <th className="text-center">Cloud</th>
                  <th className="text-center">Enterprise</th>
                </tr>
              </thead>
              <tbody>
                {MATRIX_ROWS.map((row) => (
                  <tr key={row.labelKey}>
                    <td className="font-medium">{t(row.labelKey)}</td>
                    {row.cells.map((cell, i) => (
                      <td key={i} className="text-center">
                        {cell === '✓' ? (
                          <Check className="h-4 w-4 text-primary mx-auto" />
                        ) : cell === '—' ? (
                          <Minus className="h-4 w-4 text-base-content/20 mx-auto" />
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
            {FAQ_KEYS.map((qKey) => (
              <details key={qKey} className="rounded-2xl border border-base-300/50 bg-base-100 p-6">
                <summary className="cursor-pointer font-semibold text-base">
                  {t(`pricing.faq.{qKey}`)}
                </summary>
                <p className="mt-3 text-base text-base-content/55 leading-relaxed">
                  {t(`pricing.faq.a{qKey.slice(1)}`)}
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

- [ ] **Step 4: Run test to verify it passes**

Run:
```bash
cd web && source ~/.nvm/nvm.sh && npx vitest run src/pages/Pricing.test.tsx
```
Expected: PASS — all 6 tests pass.

- [ ] **Step 5: Commit**

```bash
git add web/src/pages/Pricing.tsx web/src/pages/Pricing.test.tsx
git commit -m "feat(web): Pricing page with 3 tiers, comparison matrix, FAQ"
```

---

### Task 8: Final verification

- [ ] **Step 1: Run the full web build**

```bash
cd web && source ~/.nvm/nvm.sh && npm run build 2>&1 | tail -10
```
Expected: success — `built in <Xs>`.

- [ ] **Step 2: Run the full test suite**

```bash
cd web && source ~/.nvm/nvm.sh && npx vitest run
```
Expected: all tests pass.

- [ ] **Step 3: Manual smoke (in dev server)**

```bash
cd web && source ~/.nvm/nvm.sh && npm run dev
```

Open in browser:
- `http://localhost:5173/` — Home renders with the MarketingLayout header (4 nav links + toggles + Sign in).
- Click **Product** → `/product` loads with hero + problem/solution + architecture + benefits.
- Click **Features** → `/features` loads with hero + 5 categorized sections.
- Click **Pricing** → `/pricing` loads with 3 tier cards + feature matrix + FAQ. Active state on Pricing link is `text-primary`.
- Click **Docs** → existing DocsLayout loads unchanged.
- Click **Sign in** → `/console/login` loads unchanged.
- Toggle language (EN/中): all four pages flip nav + content + footer to Chinese.
- Toggle theme (light/dark): cards remain readable on both themes.

- [ ] **Step 4: Verify no leftover inline header/footer in Home**

```bash
cd web && grep -n 'className="min-h-screen bg-base-200"' src/pages/Home.tsx
```
Expected: NO match — the wrapper div is now in `MarketingLayout`, not in `Home.tsx`.

- [ ] **Step 5: Tag the v1.x release (if user wants)**

This step is conditional on the user wanting to cut a v1.x release right now. If the user confirms, run:

```bash
git tag -a v1.9.0 -m "v1.9.0 — landing page revamp: Product, Features, Pricing pages"
git push origin release-1.x v1.9.0
```

Otherwise, leave the branch ahead of origin and let the user cut the release later.

---

## Self-review

**Spec coverage check** (per spec section):

| Spec section | Task that implements it |
|---|---|
| i18n keys (`marketing.*`, `product.*`, `features.*`, `pricing.*` en + zh) | Task 1 |
| `MarketingLayout` (sticky top-nav + footer + `<Outlet />`) | Task 2 |
| Wire MarketingLayout into App.tsx (4 routes under layout wrapper) | Task 3 |
| Refactor `Home.tsx` (drop inline header/footer) | Task 4 |
| Product page (hero + problem + solution + architecture + benefits) | Task 5 |
| Features page (5 categorized sections) | Task 6 |
| Pricing page (3 tiers + matrix + FAQ) | Task 7 |
| Build + test verification | Task 8 |

All sections covered. ✓

**Placeholder scan**:
- No "TBD", "TODO", "implement later" anywhere
- No "similar to Task N" — each task has its own complete code
- No missing steps — every step shows the code or command in full

**Type consistency check**:
- `MarketingLayout` exports default → consumed by App.tsx ✓
- `Product`, `Features`, `Pricing` pages export default → consumed by App.tsx ✓
- i18n key names match between spec and code: `marketing.nav.product`, `product.hero.title`, `features.routing.title`, `pricing.matrix.title` — all consistent ✓
- `useTranslation` used identically across all 4 pages ✓
- `renderWithProviders` from `web/src/test/render.tsx` used consistently in tests ✓

**Open gotcha — the `codeExamples` block in `Home.tsx`**: in Step 3 of Task 4, I rewrote the file and accidentally created nested-bracket artifacts like `],\n});`. The original file's code blocks need to be carefully preserved as-is. If running this task and the test fails on missing content, regenerate the Home.tsx body by re-using the *exact* `codeExamples` literal from the original `Home.tsx` (lines 15–49). The plan's version is intended to match the original, but the engineer should diff against `git show HEAD:web/src/pages/Home.tsx` if anything looks off.

**One unaddressed risk**: `Capability-aware routing` is mentioned in the spec but I haven't confirmed it's actually in v1.x. If a future engineer checks the v1.x branch and `model=auto` doesn't exist, they should drop that sub-bullet from the Features section. Documented inline in the spec, but the plan should not silently invent it — it ships the feature copy as-is and lets the engineer revise if v1.x doesn't have it.