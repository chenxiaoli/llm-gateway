import { describe, it, expect } from 'vitest';
import { renderWithProviders } from '../test/render';
import { server } from '../test/server';
import { http, HttpResponse } from 'msw';
import { screen, waitFor } from '@testing-library/react';
import Usage from './Usage';

const mockUsageItem = {
  id: 'u-1',
  request_id: 'req-1',
  key_id: 'key-abcdef12',
  key_name: 'Production Claude Code',
  model_name: 'glm-5.2',
  provider_id: 'p1',
  channel_id: 'ch-1',
  protocol: 'openai',
  input_tokens: 10,
  output_tokens: 20,
  cache_read_tokens: 0,
  cache_creation_tokens: 0,
  cost: 100,
  pricing_policy: null,
  weighted_tokens: 50,
  created_at: '2026-07-01T00:00:00Z',
};

function mockUsage(overrides: Record<string, unknown> = {}) {
  server.use(
    http.get('*/api/v1/usage', () =>
      HttpResponse.json({
        items: [{ ...mockUsageItem, ...overrides }],
        total: 1,
        page: 1,
        page_size: 20,
      }),
    ),
    http.get('*/api/v1/usage/summary', () => HttpResponse.json([])),
    http.get('*/api/v1/usage/channel-summary', () => HttpResponse.json([])),
    http.get('*/api/v1/usage/daily*', () => HttpResponse.json([])),
    http.get('*/api/v1/keys', () => HttpResponse.json([])),
  );
}

describe('Usage page', () => {
  it('shows the api key name in the list', async () => {
    mockUsage();

    renderWithProviders(<Usage />, { route: '/admin/usage' });

    await waitFor(() => {
      expect(screen.getByText('Production Claude Code')).toBeInTheDocument();
    });
    // the id is only a tooltip, not the cell content
    expect(screen.queryByText('key-abcd...')).not.toBeInTheDocument();
  });

  it('falls back to the key id when the key has been deleted', async () => {
    mockUsage({ key_name: null });

    renderWithProviders(<Usage />, { route: '/admin/usage' });

    await waitFor(() => {
      expect(screen.getByText('key-abcd...')).toBeInTheDocument();
    });
  });

  it('keeps the empty state spanning every column', async () => {
    server.use(
      http.get('*/api/v1/usage', () => HttpResponse.json({ items: [], total: 0, page: 1, page_size: 20 })),
      http.get('*/api/v1/usage/summary', () => HttpResponse.json([])),
      http.get('*/api/v1/keys', () => HttpResponse.json({ items: [], total: 0, page: 1, page_size: 20 })),
    );

    renderWithProviders(<Usage />, { route: '/console/usage' });

    await waitFor(() => {
      // the zh wording is 所选时段暂无用量数据
      expect(screen.getByText(/No usage data|暂无用量数据/)).toBeInTheDocument();
    });
  });
});
