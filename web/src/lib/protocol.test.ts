import { describe, expect, it } from 'vitest';
import { protocolBadgeVariant } from './protocol';

describe('protocolBadgeVariant', () => {
  it('maps known protocols', () => {
    expect(protocolBadgeVariant('openai')).toBe('blue');
    expect(protocolBadgeVariant('anthropic')).toBe('purple');
    expect(protocolBadgeVariant('openai_responses')).toBe('green');
  });

  it('falls back to neutral', () => {
    expect(protocolBadgeVariant('whatever')).toBe('neutral');
  });
});
