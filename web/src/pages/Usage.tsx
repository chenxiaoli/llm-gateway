import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { BarChart3, Filter, RotateCcw, Clock } from 'lucide-react';
import { motion } from 'framer-motion';
import { useUsage, useUsageSummary } from '../hooks/useUsage';
import { useKeys } from '../hooks/useKeys';
import { useAuthStore } from '../stores/authStore';
import { useReducedMotion } from '../hooks/useReducedMotion';
import { Button } from '../components/ui/Button';
import { UsageStatCards } from '../components/usage/UsageStatCards';
import { UsageByModelChart } from '../components/usage/UsageByModelChart';
import { UsageRecordsTable } from '../components/usage/UsageRecordsTable';

const EASE = [0.16, 1, 0.3, 1] as const;

export default function Usage() {
  const { t } = useTranslation();
  const user = useAuthStore((s) => s.user);
  const [since, setSince] = useState('');
  const [until, setUntil] = useState('');
  const [keyFilter, setKeyFilter] = useState('');
  const [page, setPage] = useState(1);
  const [pageSize] = useState(20);
  const reducedMotion = useReducedMotion();

  const filter = { since: since || undefined, until: until || undefined, key_id: keyFilter || undefined, user_id: user?.id };

  const { data, isLoading } = useUsage(filter, page, pageSize);
  const { data: summaryData, isLoading: summaryLoading } = useUsageSummary(filter);
  const { data: keys } = useKeys();

  const usageItems = data?.items ?? [];
  const summary = summaryData ?? [];

  const inputStyle = "h-9 rounded-lg border border-base-300 bg-base-200/50 px-3 text-sm text-base-content placeholder:text-base-content/25 focus:outline-none focus:border-accent/60 focus:ring-1 focus:ring-accent/20 transition-colors";
  const selectStyle = "h-9 rounded-lg border border-base-300 bg-base-200/50 px-3 text-sm text-base-content focus:outline-none focus:border-accent/60 focus:ring-1 focus:ring-accent/20 transition-colors cursor-pointer";

  return (
    <div className="px-6 pb-8">
      {/* Header */}
      <motion.div
        initial={reducedMotion ? false : { opacity: 0, y: -12 }}
        animate={{ opacity: 1, y: 0 }}
        transition={reducedMotion ? { duration: 0 } : { duration: 0.4, ease: EASE }}
        className="mb-6 pt-8 flex items-center justify-between gap-4"
      >
        <div>
          <h1 className="text-3xl font-black tracking-tight text-base-content leading-none mb-1">
            {t('usage.title')}
          </h1>
          <p className="text-base text-base-content/50">
            {t('usage.description')}
          </p>
        </div>
        {!isLoading && data && (
          <div className="hidden sm:flex items-center gap-2 px-4 py-2.5 rounded-xl border border-base-300/40 bg-base-100 shrink-0">
            <BarChart3 className="h-4 w-4 text-base-content/40" />
            <span className="font-mono text-sm font-medium">{data.total.toLocaleString()}</span>
            <span className="text-xs text-base-content/40">{t('usage.records')}</span>
          </div>
        )}
      </motion.div>

      {/* Filters */}
      <motion.div
        initial={reducedMotion ? false : { opacity: 0, y: 8 }}
        animate={{ opacity: 1, y: 0 }}
        transition={reducedMotion ? { duration: 0 } : { duration: 0.35, delay: 0.05, ease: EASE }}
        className="mb-5"
      >
        <div className="rounded-2xl border border-base-300/40 bg-base-100 overflow-hidden">
          <div className="px-5 py-3 border-b border-base-300/60 bg-base-100/60 flex items-center justify-between">
            <span className="text-[10px] font-mono font-semibold uppercase tracking-[0.18em] text-base-content/25 flex items-center gap-1.5">
              <Filter className="h-3 w-3" />
              {t('usage.filters')}
              {[since, until, keyFilter].filter(Boolean).length > 0 && (
                <span className="ml-1 inline-flex items-center justify-center w-4 h-4 rounded-full bg-primary/20 text-primary text-[10px] font-bold">
                  {[since, until, keyFilter].filter(Boolean).length}
                </span>
              )}
            </span>
            {(since || until || keyFilter) && (
              <Button
                variant="ghost"
                size="sm"
                icon={<RotateCcw className="h-3.5 w-3.5" />}
                onClick={() => { setSince(''); setUntil(''); setKeyFilter(''); setPage(1); }}
              >
                {t('usage.clear')}
              </Button>
            )}
          </div>
          <div className="p-4 flex flex-wrap items-end gap-3">
            <div>
              <label className="block text-xs font-semibold uppercase tracking-wider text-base-content/50 mb-1.5">
                <Clock className="h-3 w-3 inline mr-1" />
                {t('usage.from')}
              </label>
              <input type="date" value={since} onChange={(e) => { setSince(e.target.value); setPage(1); }} className={inputStyle} />
            </div>
            <div>
              <label className="block text-xs font-semibold uppercase tracking-wider text-base-content/50 mb-1.5">
                <Clock className="h-3 w-3 inline mr-1" />
                {t('usage.to')}
              </label>
              <input type="date" value={until} onChange={(e) => { setUntil(e.target.value); setPage(1); }} className={inputStyle} />
            </div>
            <div>
              <label className="block text-xs font-semibold uppercase tracking-wider text-base-content/50 mb-1.5">
                {t('usage.apiKey')}
              </label>
              <select value={keyFilter} onChange={(e) => { setKeyFilter(e.target.value); setPage(1); }} className={selectStyle}>
                <option value="">{t('usage.allApiKeys')}</option>
                {keys?.items?.map((k) => (<option key={k.id} value={k.id}>{k.name}</option>))}
              </select>
            </div>
          </div>
        </div>
      </motion.div>

      {/* Stat Cards */}
      <UsageStatCards summary={summary} loading={summaryLoading} />

      {/* Chart */}
      <UsageByModelChart summary={summary} loading={summaryLoading} />

      {/* Table */}
      <UsageRecordsTable
        items={usageItems}
        total={data?.total ?? 0}
        page={page}
        pageSize={pageSize}
        loading={isLoading}
        onPageChange={setPage}
      />
    </div>
  );
}
