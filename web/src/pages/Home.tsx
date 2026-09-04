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

const TAB_LABELS: Record<Protocol, string> = {
  openai: 'home.quickStart.openaiSdk',
  anthropic: 'home.quickStart.anthropicSdk',
};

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
                      <Icon className="h-5 w-5 text-primary" aria-hidden="true" />
                    </div>
                    <div className="flex items-center gap-2">
                      <span className="text-xs font-mono text-base-content/30">{String(i + 1).padStart(2, '0')}</span>
                      <h3 className="text-lg font-semibold">{step.title}</h3>
                    </div>
                  </div>
                  <p className="text-base text-base-content/55 leading-relaxed pl-[52px]">{step.desc}</p>
                  {i < steps.length - 1 && (
                    <div className="hidden md:block absolute top-5 -right-4 w-8">
                      <ChevronRight className="h-4 w-4 text-base-content/20" aria-hidden="true" />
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
            <div className="flex items-center gap-1 mb-4" role="tablist">
              {(['openai', 'anthropic'] as Protocol[]).map((p) => (
                <button
                  key={p}
                  role="tab"
                  id={`quickstart-tab-${p}`}
                  aria-selected={activeProtocol === p}
                  aria-controls="quickstart-code"
                  onClick={() => setActiveProtocol(p)}
                  className={`px-4 py-2 rounded-lg text-base font-medium transition-all cursor-pointer ${
                    activeProtocol === p
                      ? 'bg-base-100 text-base-content shadow-sm border border-base-300/50'
                      : 'text-base-content/50 hover:text-base-content/70'
                  }`}
                >
                  {t(TAB_LABELS[p])}
                </button>
              ))}
            </div>

            {/* Code block */}
            <div
              className="rounded-2xl border border-base-300/50 bg-base-100 overflow-hidden"
              id="quickstart-code"
              role="tabpanel"
              aria-labelledby={`quickstart-tab-${activeProtocol}`}
            >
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
