import { GitFork, Wallet, Activity, Users, Plug, Zap, ShieldCheck } from 'lucide-react';
import { useTranslation } from 'react-i18next';

const PROBLEM_CARDS = [
  { titleKey: 'product.problem.card1Title', bodyKey: 'product.problem.card1Body' },
  { titleKey: 'product.problem.card2Title', bodyKey: 'product.problem.card2Body' },
  { titleKey: 'product.problem.card3Title', bodyKey: 'product.problem.card3Body' },
  { titleKey: 'product.problem.card4Title', bodyKey: 'product.problem.card4Body' },
  { titleKey: 'product.problem.card5Title', bodyKey: 'product.problem.card5Body' },
];

const SOLUTION_CARDS = [
  { titleKey: 'product.solution.card1Title', bodyKey: 'product.solution.card1Body' },
  { titleKey: 'product.solution.card2Title', bodyKey: 'product.solution.card2Body' },
  { titleKey: 'product.solution.card3Title', bodyKey: 'product.solution.card3Body' },
  { titleKey: 'product.solution.card4Title', bodyKey: 'product.solution.card4Body' },
  { titleKey: 'product.solution.card5Title', bodyKey: 'product.solution.card5Body' },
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
          <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-6">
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
          <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-6">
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
      </section>
    </>
  );
}
