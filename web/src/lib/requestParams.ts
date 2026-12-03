/**
 * Parsing for the request-body overrides a channel-model binding carries.
 *
 * The admin API takes `extra_params` as a JSON object (or `null` to clear
 * the set), so the textarea content is parsed here rather than sent as a
 * string.
 */

export type RequestParamsError = 'invalidJson' | 'notAnObject';

export type ParseRequestParamsResult =
  | { ok: true; value: Record<string, unknown> | null }
  | { ok: false; error: RequestParamsError };

export function parseRequestParams(text: string): ParseRequestParamsResult {
  const trimmed = text.trim();
  if (trimmed === '') return { ok: true, value: null };

  let parsed: unknown;
  try {
    parsed = JSON.parse(trimmed);
  } catch {
    return { ok: false, error: 'invalidJson' };
  }

  if (typeof parsed !== 'object' || parsed === null || Array.isArray(parsed)) {
    return { ok: false, error: 'notAnObject' };
  }

  return { ok: true, value: parsed as Record<string, unknown> };
}
