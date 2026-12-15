import { useEffect, useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { BarChart3, Filter, RotateCcw, Clock } from 'lucide-react';
import { motion } from 'framer-motion';
import { useUsage, useUsageSummary } from '../hooks/useUsage';
import { useKeys } from '../hooks/useKeys';
import { useUsers } from '../hooks/useUsers';
import { useAllChannels } from '../hooks/useChannels';
import { useAllModels } from '../hooks/useModels';
import { useReducedMotion } from '../hooks/useReducedMotion';
import { Button } from '../components/ui/Button';
import { UsageStatCards } from '../components/usage/UsageStatCards';
import { UsageByModelChart } from '../components/usage/UsageByModelChart';
import { UsageRecordsTable } from '../components/usage/UsageRecordsTable';

const EASE = [0.16, 1, 0.3, 1] as const;

/** The key and user lists are paginated; the server clamps the page size to 100. */
const LIST_PAGE_SIZE = 100;

/**
 * How long the free-text filters wait for the typing to settle before they are
 * sent. Each request runs a `COUNT(*)` and a `GROUP BY` over the whole
 * `usage_records` table, so a request per keystroke is far too expensive.
 */
const FILTER_DEBOUNCE_MS = 250;

/**
 * Holds the free-text filters back until they have stopped changing for
 * `delayMs`. Both filters share one timer, so changing them together fires a
 * single request.
 */
function useDebouncedFilters(key: string, user: string, delayMs: number) {
  const [debounced, setDebounced] = useState({ key, user });
  useEffect(() => {
    const timer = setTimeout(() => setDebounced({ key, user }), delayMs);
    return () => clearTimeout(timer);
  }, [key, user, delayMs]);
  return debounced;
}

/**
 * The key and user filters are free-text inputs with a datalist of names, but
 * the API filters on ids. A typed name is resolved to the id of the loaded
 * entity; anything else — an id that is not in the loaded page, say — is sent
 * verbatim.
 */
export function resolveId(text: string, idsByName: Record<string, string>): string | undefined {
  if (!text) return undefined;
  // Only an own property of the map is a name. `constructor`, `toString` and
  // the other `Object.prototype` members are inherited, not names, and must
  // never be sent as an id.
  if (!Object.prototype.hasOwnProperty.call(idsByName, text)) return text;
  return idsByName[text];
}

export default function AdminUsage() {
  const { t } = useTranslation();
  const [since, setSince] = useState('');
  const [until, setUntil] = useState('');
  const [keyFilter, setKeyFilter] = useState('');
  const [userFilter, setUserFilter] = useState('');
  const [channelFilter, setChannelFilter] = useState('');
  const [modelFilter, setModelFilter] = useState('');
  const [page, setPage] = useState(1);
  const [pageSize] = useState(20);
  const reducedMotion = useReducedMotion();

  const { data: keys } = useKeys(1, LIST_PAGE_SIZE);
  const { data: users } = useUsers(1, LIST_PAGE_SIZE);
  const { data: channels } = useAllChannels();
  const { data: models } = useAllModels();

  const userNames = useMemo(() => {
    const names: Record<string, string> = {};
    for (const user of users?.items ?? []) names[user.id] = user.username;
    return names;
  }, [users]);

  const channelNames = useMemo(() => {
    const names: Record<string, string> = {};
    for (const channel of channels ?? []) names[channel.id] = channel.name;
    return names;
  }, [channels]);

  const keyIdsByName = useMemo(() => {
    // A null-prototype map: the names are looked up by arbitrary user input,
    // which must not be able to reach `Object.prototype`'s members.
    const ids: Record<string, string> = Object.create(null);
    for (const key of keys?.items ?? []) ids[key.name] = key.id;
    return ids;
  }, [keys]);

  const userIdsByName = useMemo(() => {
    const ids: Record<string, string> = Object.create(null);
    for (const user of users?.items ?? []) ids[user.username] = user.id;
    return ids;
  }, [users]);

  // The free-text filters are debounced: without it every keystroke would
  // refire both the usage and the usage-summary query.
  const debouncedFilters = useDebouncedFilters(keyFilter, userFilter, FILTER_DEBOUNCE_MS);

  // `user_id` is only sent when an admin picks a user — an admin sees every
  // user's usage by default.
  const filter = {
    since: since || undefined,
    until: until || undefined,
    key_id: resolveId(debouncedFilters.key, keyIdsByName),
    user_id: resolveId(debouncedFilters.user, userIdsByName),
    channel_id: channelFilter || undefined,
    model_name: modelFilter || undefined,
  };

  const { data, isLoading } = useUsage(filter, page, pageSize);
  const { data: summaryData, isLoading: summaryLoading } = useUsageSummary(filter);

  const usageItems = data?.items ?? [];
  const summary = summaryData ?? [];

  const activeFilters = [since, until, keyFilter, userFilter, channelFilter, modelFilter].filter(Boolean);

  const clearFilters = () => {
    setSince('');
    setUntil('');
    setKeyFilter('');
    setUserFilter('');
    setChannelFilter('');
    setModelFilter('');
    setPage(1);
  };

  const inputStyle = "h-9 rounded-lg border border-base-300 bg-base-200/50 px-3 text-sm text-base-content placeholder:text-base-content/25 focus:outline-none focus:border-accent/60 focus:ring-1 focus:ring-accent/20 transition-colors";
  const selectStyle = "h-9 rounded-lg border border-base-300 bg-base-200/50 px-3 text-sm text-base-content focus:outline-none focus:border-accent/60 focus:ring-1 focus:ring-accent/20 transition-colors cursor-pointer";
  const labelStyle = "block text-xs font-semibold uppercase tracking-wider text-base-content/50 mb-1.5";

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
            {t('adminUsage.title')}
          </h1>
          <p className="text-base text-base-content/50">
            {t('adminUsage.description')}
          </p>
        </div>
        {!isLoading && data && (
          <div className="hidden sm:flex items-center gap-2 px-4 py-2.5 rounded-xl border border-base-300/40 bg-base-100 shrink-0">
            <BarChart3 className="h-4 w-4 text-base-content/40" />
            <span className="font-mono text-sm font-medium">{data.total.toLocaleString()}</span>
            <span className="text-xs text-base-content/40">{t('adminUsage.records')}</span>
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
              {t('adminUsage.filters')}
              {activeFilters.length > 0 && (
                <span className="ml-1 inline-flex items-center justify-center w-4 h-4 rounded-full bg-primary/20 text-primary text-[10px] font-bold">
                  {activeFilters.length}
                </span>
              )}
            </span>
            {activeFilters.length > 0 && (
              <Button
                variant="ghost"
                size="sm"
                icon={<RotateCcw className="h-3.5 w-3.5" />}
                onClick={clearFilters}
              >
                {t('adminUsage.clear')}
              </Button>
            )}
          </div>
          <div className="p-4 flex flex-wrap items-end gap-3">
            <div>
              <label htmlFor="admin-usage-from" className={labelStyle}>
                <Clock className="h-3 w-3 inline mr-1" />
                {t('adminUsage.from')}
              </label>
              <input
                id="admin-usage-from"
                type="date"
                value={since}
                onChange={(e) => { setSince(e.target.value); setPage(1); }}
                className={inputStyle}
              />
            </div>
            <div>
              <label htmlFor="admin-usage-to" className={labelStyle}>
                <Clock className="h-3 w-3 inline mr-1" />
                {t('adminUsage.to')}
              </label>
              <input
                id="admin-usage-to"
                type="date"
                value={until}
                onChange={(e) => { setUntil(e.target.value); setPage(1); }}
                className={inputStyle}
              />
            </div>
            <div>
              <label htmlFor="admin-usage-key" className={labelStyle}>
                {t('adminUsage.apiKey')}
              </label>
              <input
                id="admin-usage-key"
                type="text"
                list="admin-usage-key-options"
                value={keyFilter}
                onChange={(e) => { setKeyFilter(e.target.value); setPage(1); }}
                placeholder={t('adminUsage.allApiKeys')}
                className={inputStyle}
              />
              <datalist id="admin-usage-key-options">
                {/* The datalist suggests the names; the input still accepts an
                    id, and a typed name is resolved to its id before the
                    request goes out. */}
                {(keys?.items ?? []).map((k) => (
                  <option key={k.id} value={k.name}>{k.name}</option>
                ))}
              </datalist>
            </div>
            <div>
              <label htmlFor="admin-usage-user" className={labelStyle}>
                {t('adminUsage.user')}
              </label>
              <input
                id="admin-usage-user"
                type="text"
                list="admin-usage-user-options"
                value={userFilter}
                onChange={(e) => { setUserFilter(e.target.value); setPage(1); }}
                placeholder={t('adminUsage.allUsers')}
                className={inputStyle}
              />
              <datalist id="admin-usage-user-options">
                {(users?.items ?? []).map((u) => (
                  <option key={u.id} value={u.username}>{u.username}</option>
                ))}
              </datalist>
            </div>
            <div>
              <label htmlFor="admin-usage-channel" className={labelStyle}>
                {t('adminUsage.channel')}
              </label>
              <select
                id="admin-usage-channel"
                value={channelFilter}
                onChange={(e) => { setChannelFilter(e.target.value); setPage(1); }}
                className={selectStyle}
              >
                <option value="">{t('adminUsage.allChannels')}</option>
                {(channels ?? []).map((ch) => (
                  <option key={ch.id} value={ch.id}>{ch.name}</option>
                ))}
              </select>
            </div>
            <div>
              <label htmlFor="admin-usage-model" className={labelStyle}>
                {t('adminUsage.model')}
              </label>
              <select
                id="admin-usage-model"
                value={modelFilter}
                onChange={(e) => { setModelFilter(e.target.value); setPage(1); }}
                className={selectStyle}
              >
                <option value="">{t('adminUsage.allModels')}</option>
                {(models ?? []).map((m) => (
                  <option key={m.id} value={m.name}>{m.name}</option>
                ))}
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
        userNames={userNames}
        channelNames={channelNames}
      />
    </div>
  );
}
