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