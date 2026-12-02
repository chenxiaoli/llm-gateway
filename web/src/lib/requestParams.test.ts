import { describe, it, expect } from 'vitest';
import { parseRequestParams } from './requestParams';

describe('parseRequestParams', () => {
  it('accepts a JSON object', () => {
    const result = parseRequestParams('{"thinking": {"type": "adaptive"}}');

    expect(result).toEqual({ ok: true, value: { thinking: { type: 'adaptive' } } });
  });

  it('treats an empty string as clearing the set', () => {
    expect(parseRequestParams('')).toEqual({ ok: true, value: null });
    expect(parseRequestParams('   \n ')).toEqual({ ok: true, value: null });
  });

  it('rejects malformed JSON', () => {
    const result = parseRequestParams('{"thinking":');

    expect(result).toEqual({ ok: false, error: 'invalidJson' });
  });

  it('rejects a JSON array', () => {
    expect(parseRequestParams('[1, 2]')).toEqual({ ok: false, error: 'notAnObject' });
  });

  it('rejects a JSON scalar', () => {
    expect(parseRequestParams('42')).toEqual({ ok: false, error: 'notAnObject' });
    expect(parseRequestParams('null')).toEqual({ ok: false, error: 'notAnObject' });
  });
});
