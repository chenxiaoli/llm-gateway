import { motion } from 'framer-motion';
import { useTranslation } from 'react-i18next';
import { BarChart, Bar, XAxis, YAxis, CartesianGrid, Tooltip, Legend, ResponsiveContainer } from 'recharts';
import { useCurrencyStore, formatCurrency } from '../../stores/currency';
import { useReducedMotion } from '../../hooks/useReducedMotion';
import type { UsageSummaryRecord } from '../../types';

const EASE = [0.16, 1, 0.3, 1] as const;

export function UsageByModelChart({ summary, loading }: { summary: UsageSummaryRecord[]; loading: boolean }) {
  const { t } = useTranslation();
  const symbol = useCurrencyStore((s) => s.symbol);
  const reducedMotion = useReducedMotion();

  const chartData = summary.map((r) => ({
    model: r.model_name,
    input: r.total_input_tokens,
    cache: r.total_cache_read_tokens,
    cacheCreation: r.total_cache_creation_tokens,
    output: r.total_output_tokens,
    cost: r.total_cost,
    requests: r.request_count,
  }));

  if (loading || chartData.length === 0) return null;

  return (
    <motion.div
      initial={reducedMotion ? false : { opacity: 0, y: 12 }}
      animate={{ opacity: 1, y: 0 }}
      transition={reducedMotion ? { duration: 0 } : { duration: 0.35, delay: 0.15, ease: EASE }}
      className="mb-6 rounded-2xl border border-base-300/40 bg-base-100 p-4 sm:p-5 overflow-hidden"
    >
      <h2 className="text-sm font-bold text-base-content/70 mb-4">{t('usage.chart.title')}</h2>
      <ResponsiveContainer width="100%" height={300}>
        <BarChart data={chartData}>
          <CartesianGrid strokeDasharray="3 3" stroke="var(--color-base-300)" opacity={0.4} />
          <XAxis dataKey="model" tick={{ fill: 'var(--color-base-content)', fontSize: 12, opacity: 0.5 }} />
          <YAxis tick={{ fill: 'var(--color-base-content)', fontSize: 12, opacity: 0.5 }} />
          <Tooltip
            contentStyle={{ background: 'var(--color-base-200)', border: '1px solid var(--color-base-300)', borderRadius: 12, fontSize: 13 }}
            formatter={(value: number, name: string) => {
              if (name === 'cost') return [formatCurrency(value, symbol, 4), t('usage.chart.cost')];
              if (name === 'requests') return [value.toLocaleString(), t('usage.chart.requests')];
              return [value.toLocaleString(), name.charAt(0).toUpperCase() + name.slice(1)];
            }}
          />
          <Legend wrapperStyle={{ fontSize: 12, opacity: 0.6 }} />
          <Bar dataKey="input" stackId="a" fill="var(--color-primary)" name={t('usage.chart.input')} />
          <Bar dataKey="cache" stackId="a" fill="#60a5fa" name={t('usage.chart.cacheRead')} />
          <Bar dataKey="cacheCreation" stackId="a" fill="#fb923c" name={t('usage.chart.cacheCreated')} />
          <Bar dataKey="output" stackId="a" fill="var(--color-secondary)" name={t('usage.chart.output')} radius={[4, 4, 0, 0]} />
        </BarChart>
      </ResponsiveContainer>
    </motion.div>
  );
}
