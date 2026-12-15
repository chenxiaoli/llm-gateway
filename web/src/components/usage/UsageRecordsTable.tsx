import { motion } from 'framer-motion';
import { useTranslation } from 'react-i18next';
import { Button } from '../ui/Button';
import { Badge } from '../ui/Badge';
import { CopyButton } from '../ui/CopyButton';
import { cn } from '../../lib/cn';
import { protocolBadgeVariant } from '../../lib/protocol';
import { useCurrencyStore, formatCurrency } from '../../stores/currency';
import { useReducedMotion } from '../../hooks/useReducedMotion';
import type { UsageRecord } from '../../types';

const EASE = [0.16, 1, 0.3, 1] as const;

/**
 * A usage record with its owner id. The API returns `user_id` on every record;
 * the shared `UsageRecord` type does not declare it yet.
 */
export type UsageRecordWithOwner = UsageRecord & { user_id?: string | null };

export interface UsageRecordsTableProps {
  items: UsageRecordWithOwner[];
  total: number;
  page: number;
  pageSize: number;
  loading: boolean;
  onPageChange: (page: number) => void;
  /** Owner id → name. When given, a User column is rendered. */
  userNames?: Record<string, string>;
  /** Channel id → name. When given, a Channel column is rendered. */
  channelNames?: Record<string, string>;
}

export function UsageRecordsTable({
  items,
  total,
  page,
  pageSize,
  loading,
  onPageChange,
  userNames,
  channelNames,
}: UsageRecordsTableProps) {
  const { t } = useTranslation();
  const symbol = useCurrencyStore((s) => s.symbol);
  const reducedMotion = useReducedMotion();

  const totalPages = Math.ceil(total / pageSize);
  const hasUserColumn = userNames !== undefined;
  const hasChannelColumn = channelNames !== undefined;

  // The owner columns sit between the Key and the Model column, and the
  // empty row spans however many columns are rendered. Their headers reuse
  // the existing user and channel column labels — no new i18n keys.
  const headers: { key: string; label: string; right?: boolean }[] = [
    { key: 'requestId', label: t('usage.table.requestId') },
    { key: 'time', label: t('usage.table.time') },
    { key: 'key', label: t('usage.table.key') },
    ...(hasUserColumn ? [{ key: 'user', label: t('users.table.username') }] : []),
    ...(hasChannelColumn ? [{ key: 'channel', label: t('logs.table.channel') }] : []),
    { key: 'model', label: t('usage.table.model') },
    { key: 'protocol', label: t('usage.table.protocol') },
    { key: 'input', label: t('usage.table.input'), right: true },
    { key: 'cacheRead', label: t('usage.table.cacheRead'), right: true },
    { key: 'cacheCreated', label: t('usage.table.cacheCreated'), right: true },
    { key: 'output', label: t('usage.table.output'), right: true },
    { key: 'cost', label: t('usage.table.cost'), right: true },
  ];

  const ownerLabel = (item: UsageRecordWithOwner): string => {
    if (!item.user_id) return '—';
    return userNames?.[item.user_id] ?? item.user_id;
  };

  const channelLabel = (item: UsageRecordWithOwner): string => {
    if (!item.channel_id) return '—';
    return channelNames?.[item.channel_id] ?? item.channel_id;
  };

  return (
    <motion.div
      initial={reducedMotion ? false : { opacity: 0, y: 12 }}
      animate={{ opacity: 1, y: 0 }}
      transition={reducedMotion ? { duration: 0 } : { duration: 0.35, delay: 0.2, ease: EASE }}
    >
      {loading ? (
        <div className="flex items-center justify-center py-12">
          <span className="loading loading-spinner loading-lg" />
        </div>
      ) : (
        <>
          <div className="overflow-x-auto rounded-2xl border border-base-300/40 bg-base-100">
            <table className="table table-sm">
              <thead>
                <tr className="border-b border-base-300/40">
                  {headers.map((header) => (
                    <th
                      key={header.key}
                      className={cn(
                        'text-xs font-semibold uppercase tracking-wider text-base-content/45',
                        header.right && 'text-right'
                      )}
                    >
                      {header.label}
                    </th>
                  ))}
                </tr>
              </thead>
              <tbody>
                {items.map((item) => (
                  <tr key={item.id} className="border-b border-base-200/40 hover:bg-base-200/20 transition-colors">
                    <td className="font-mono text-xs text-base-content/55">
                      <div className="flex items-center gap-1">
                        <span>{item.request_id?.substring(0, 8) ?? '-'}</span>
                        {item.request_id && <CopyButton value={item.request_id} />}
                      </div>
                    </td>
                    <td className="font-mono text-[13px] text-base-content/55">
                      {new Date(item.created_at).toLocaleString()}
                    </td>
                    <td className="font-mono text-sm text-base-content/55" title={item.key_id}>
                      {item.key_name ?? `${item.key_id.substring(0, 8)}...`}
                    </td>
                    {hasUserColumn && (
                      <td className="font-mono text-sm text-base-content/55">{ownerLabel(item)}</td>
                    )}
                    {hasChannelColumn && (
                      <td className="font-mono text-sm text-base-content/55">{channelLabel(item)}</td>
                    )}
                    <td className="font-mono text-sm font-medium">{item.model_name}</td>
                    <td><Badge variant={protocolBadgeVariant(item.protocol)}>{item.protocol}</Badge></td>
                    <td className="font-mono text-sm text-right text-base-content/55">{(item.input_tokens ?? 0).toLocaleString()}</td>
                    <td className="font-mono text-sm text-right text-base-content/55">{(item.cache_read_tokens ?? 0).toLocaleString()}</td>
                    <td className="font-mono text-sm text-right text-base-content/55">{(item.cache_creation_tokens ?? 0).toLocaleString()}</td>
                    <td className="font-mono text-sm text-right text-base-content/55">{(item.output_tokens ?? 0).toLocaleString()}</td>
                    <td className="font-mono text-sm text-right">{formatCurrency(item.cost, symbol, 6)}</td>
                  </tr>
                ))}
                {items.length === 0 && (
                  <tr>
                    <td colSpan={headers.length} className="text-center py-12 text-base-content/40 text-sm">
                      {t('usage.noData')}
                    </td>
                  </tr>
                )}
              </tbody>
            </table>
          </div>

          {totalPages > 1 && (
            <div className="mt-4 flex items-center justify-between text-sm">
              <span className="text-xs text-base-content/40">{t('usage.pagination.total', { count: total })}</span>
              <div className="join">
                <Button variant="ghost" size="sm" disabled={page <= 1} onClick={() => onPageChange(page - 1)}>
                  {t('usage.pagination.previous')}
                </Button>
                <span className="px-3 flex items-center text-sm text-base-content/60">
                  {page} / {totalPages}
                </span>
                <Button variant="ghost" size="sm" disabled={page >= totalPages} onClick={() => onPageChange(page + 1)}>
                  {t('usage.pagination.next')}
                </Button>
              </div>
            </div>
          )}
        </>
      )}
    </motion.div>
  );
}
