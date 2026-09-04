import { Check, Minus } from 'lucide-react';
import { useTranslation } from 'react-i18next';

const TIERS = ['community', 'team', 'enterprise'] as const;
type Tier = (typeof TIERS)[number];

const TIER_CTA_HREF: Record<Tier, string> = {
  community: 'https://github.com/chenxiaoli/llm-gateway',
  team: 'mailto:sales@tokenrouter.local?subject=Team%20plan%20inquiry',
  enterprise: 'mailto:sales@tokenrouter.local?subject=Enterprise%20inquiry',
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
