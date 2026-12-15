import { motion } from 'framer-motion';
import { useTranslation } from 'react-i18next';
import { DollarSign, MessageSquare, Zap, ArrowDownToLine, ArrowUpFromLine } from 'lucide-react';
import { useCurrencyStore, formatCurrency } from '../../stores/currency';
import { useReducedMotion } from '../../hooks/useReducedMotion';
import type { UsageSummaryRecord } from '../../types';

const EASE = [0.16, 1, 0.3, 1] as const;

interface MetricCardProps {
  label: string;
  value: string;
  icon: React.ReactNode;
  index: number;
  reducedMotion: boolean;
}

function MetricCard({ label, value, icon, index, reducedMotion }: MetricCardProps) {
  return (
    <motion.div
      initial={reducedMotion ? false : { opacity: 0, y: 12 }}
      animate={{ opacity: 1, y: 0 }}
      transition={reducedMotion ? { duration: 0 } : { duration: 0.35, delay: index * 0.05, ease: EASE }}
      className="relative rounded-2xl border border-base-300/40 bg-base-100 p-4 sm:p-5 overflow-hidden"
    >
      <div className="flex items-center justify-between mb-3">
        <span className="text-[11px] font-semibold uppercase tracking-wider text-base-content/50">{label}</span>
        <div className="w-7 h-7 rounded-lg flex items-center justify-center bg-base-200/60 shrink-0">
          {icon}
        </div>
      </div>
      <div className="font-mono text-lg sm:text-2xl font-bold tracking-tight leading-tight break-all">{value}</div>
    </motion.div>
  );
}

export function UsageStatCards({ summary, loading }: { summary: UsageSummaryRecord[]; loading: boolean }) {
  const { t } = useTranslation();
  const symbol = useCurrencyStore((s) => s.symbol);
  const reducedMotion = useReducedMotion();

  const grandTotals = summary.reduce<{ cost: number; requests: number; inputTokens: number; cacheReadTokens: number; cacheCreationTokens: number; outputTokens: number }>(
    (acc, r) => ({
      cost: acc.cost + r.total_cost,
      requests: acc.requests + r.request_count,
      inputTokens: acc.inputTokens + r.total_input_tokens,
      cacheReadTokens: acc.cacheReadTokens + r.total_cache_read_tokens,
      cacheCreationTokens: acc.cacheCreationTokens + r.total_cache_creation_tokens,
      outputTokens: acc.outputTokens + r.total_output_tokens,
    }),
    { cost: 0, requests: 0, inputTokens: 0, cacheReadTokens: 0, cacheCreationTokens: 0, outputTokens: 0 }
  );

  if (loading) return null;

  return (
    <div className="grid grid-cols-2 md:grid-cols-3 xl:grid-cols-6 gap-3 mb-6">
      <MetricCard
        label={t('usage.stats.totalCost')}
        value={formatCurrency(grandTotals.cost, symbol, 4)}
        icon={<DollarSign className="h-4 w-4 text-emerald-400" />}
        index={0}
        reducedMotion={reducedMotion}
      />
      <MetricCard
        label={t('usage.stats.requests')}
        value={grandTotals.requests.toLocaleString()}
        icon={<MessageSquare className="h-4 w-4 text-blue-400" />}
        index={1}
        reducedMotion={reducedMotion}
      />
      <MetricCard
        label={t('usage.stats.inputTokens')}
        value={grandTotals.inputTokens.toLocaleString()}
        icon={<ArrowDownToLine className="h-4 w-4 text-violet-400" />}
        index={2}
        reducedMotion={reducedMotion}
      />
      <MetricCard
        label={t('usage.stats.cacheRead')}
        value={grandTotals.cacheReadTokens.toLocaleString()}
        icon={<Zap className="h-4 w-4 text-amber-400" />}
        index={3}
        reducedMotion={reducedMotion}
      />
      <MetricCard
        label={t('usage.stats.cacheCreated')}
        value={grandTotals.cacheCreationTokens.toLocaleString()}
        icon={<Zap className="h-4 w-4 text-orange-400" />}
        index={4}
        reducedMotion={reducedMotion}
      />
      <MetricCard
        label={t('usage.stats.outputTokens')}
        value={grandTotals.outputTokens.toLocaleString()}
        icon={<ArrowUpFromLine className="h-4 w-4 text-rose-400" />}
        index={5}
        reducedMotion={reducedMotion}
      />
    </div>
  );
}
