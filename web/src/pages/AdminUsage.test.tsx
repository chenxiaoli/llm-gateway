import { describe, it, expect } from 'vitest';
import { renderWithProviders } from '../test/render';
import { server } from '../test/server';
import { http, HttpResponse } from 'msw';
import { screen, waitFor, within, fireEvent } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import AdminUsage from './AdminUsage';

const mockUsageItem = {
  id: 'u-1',
  request_id: 'req-1',
  key_id: 'key-abcdef12',
  key_name: 'Production Claude Code',
  user_id: 'user-1',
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

const mockKeys = [
  {
    id: 'key-abcdef12',
    name: 'Production Claude Code',
    key_hash: 'hash',
    key_prefix: 'sk-abc',
    rate_limit: null,
    budget_monthly: null,
    enabled: true,
    model_fallback_id: null,
    created_at: '2026-07-01T00:00:00Z',
    updated_at: '2026-07-01T00:00:00Z',
  },
];

const mockUsers = [
  {
    id: 'user-1',
    username: 'alice',
    role: 'user',
    enabled: true,
    group_id: null,
    group_name: null,
    balance: 0,
    threshold: 0,
    created_at: '2026-07-01T00:00:00Z',
    updated_at: '2026-07-01T00:00:00Z',
  },
];

const mockChannels = [
  {
    id: 'ch-1',
    provider_id: 'p1',
    name: 'primary',
    api_key: 'sk-x',
    priority: 1,
    enabled: true,
    created_at: '2026-07-01T00:00:00Z',
    updated_at: '2026-07-01T00:00:00Z',
  },
];

const mockModels = [
  {
    model: {
      id: 'm-1',
      name: 'glm-5.2',
      model_type: 'chat',
      pricing_policy_id: null,
      created_at: '2026-07-01T00:00:00Z',
    },
    pricing_policy_name: null,
    channel_ids: ['ch-1'],
    channel_names: ['primary'],
  },
];

/**
 * Mounts every endpoint the page talks to. `seen` collects the query string
 * of each request to /api/v1/usage.
 */
function mockUsageApi(seen: URLSearchParams[]) {
  server.use(
    http.get('*/api/v1/usage', ({ request }) => {
      seen.push(new URL(request.url).searchParams);
      return HttpResponse.json({
        items: [mockUsageItem],
        total: 1,
        page: 1,
        page_size: 20,
      });
    }),
    http.get('*/api/v1/usage/summary', () => HttpResponse.json([])),
    http.get('*/api/v1/keys', () =>
      HttpResponse.json({ items: mockKeys, total: mockKeys.length, page: 1, page_size: 100 }),
    ),
    http.get('*/api/v1/admin/users', () =>
      HttpResponse.json({ items: mockUsers, total: mockUsers.length, page: 1, page_size: 100 }),
    ),
    http.get('*/api/v1/admin/channels', () => HttpResponse.json(mockChannels)),
    http.get('*/api/v1/admin/models', () => HttpResponse.json(mockModels)),
  );
}

/**
 * The datalist options are not exposed in the accessibility tree, so wait for
 * the list to be populated by looking the option up in the DOM.
 */
async function waitForDatalistOption(listId: string, name: string) {
  await waitFor(() => {
    const list = document.getElementById(listId);
    const names = Array.from(list?.querySelectorAll('option') ?? []).map((o) => o.textContent);
    expect(names).toContain(name);
  });
}

describe('AdminUsage page', () => {
  it('lists usage without pinning it to the viewer', async () => {
    const seen: URLSearchParams[] = [];
    mockUsageApi(seen);

    renderWithProviders(<AdminUsage />, { route: '/admin/usage' });

    await waitFor(() => expect(seen.length).toBeGreaterThan(0));

    // an admin sees every user's usage — no user_id is sent unless picked
    for (const params of seen) {
      expect(params.has('user_id')).toBe(false);
    }
  });

  it('sends each filter to the API', async () => {
    const seen: URLSearchParams[] = [];
    mockUsageApi(seen);

    const user = userEvent.setup();
    renderWithProviders(<AdminUsage />, { route: '/admin/usage' });

    await waitFor(() => expect(seen.length).toBeGreaterThan(0));

    // the channel and model lists are loaded asynchronously
    await screen.findByRole('option', { name: 'primary' });
    await screen.findByRole('option', { name: 'glm-5.2' });

    await user.selectOptions(screen.getByLabelText(/Channel|通道/), 'ch-1');
    await user.selectOptions(screen.getByLabelText(/Model|模型/), 'glm-5.2');
    fireEvent.change(screen.getByLabelText(/API Key|API 密钥/), { target: { value: 'key-abcdef12' } });
    fireEvent.change(screen.getByLabelText(/User|用户/), { target: { value: 'user-1' } });
    fireEvent.change(screen.getByLabelText(/From|开始/), { target: { value: '2026-07-01' } });
    fireEvent.change(screen.getByLabelText(/To|结束/), { target: { value: '2026-07-31' } });

    await waitFor(() => {
      const complete = seen.filter(
        (params) =>
          params.get('channel_id') === 'ch-1' &&
          params.get('model_name') === 'glm-5.2' &&
          params.get('key_id') === 'key-abcdef12' &&
          params.get('user_id') === 'user-1' &&
          params.get('since') === '2026-07-01' &&
          params.get('until') === '2026-07-31',
      );
      expect(complete.length).toBeGreaterThan(0);
    });
  });

  it('accepts a key and a user that are not in the loaded lists', async () => {
    const seen: URLSearchParams[] = [];
    mockUsageApi(seen);

    renderWithProviders(<AdminUsage />, { route: '/admin/usage' });

    await waitFor(() => expect(seen.length).toBeGreaterThan(0));

    // the key and user lists are paginated — an id past the first page still
    // reaches the API
    fireEvent.change(screen.getByLabelText(/API Key|API 密钥/), { target: { value: 'key-later' } });
    fireEvent.change(screen.getByLabelText(/User|用户/), { target: { value: 'user-later' } });

    await waitFor(() => {
      const matching = seen.filter(
        (params) => params.get('key_id') === 'key-later' && params.get('user_id') === 'user-later',
      );
      expect(matching.length).toBeGreaterThan(0);
    });
  });

  it('resolves a typed key name to the key id', async () => {
    const seen: URLSearchParams[] = [];
    mockUsageApi(seen);

    renderWithProviders(<AdminUsage />, { route: '/admin/usage' });

    await waitFor(() => expect(seen.length).toBeGreaterThan(0));
    // the key list has to be loaded before a name can be resolved
    await waitForDatalistOption('admin-usage-key-options', 'Production Claude Code');

    fireEvent.change(screen.getByLabelText(/API Key|API 密钥/), {
      target: { value: 'Production Claude Code' },
    });

    await waitFor(() => {
      const matching = seen.filter((params) => params.get('key_id') === 'key-abcdef12');
      expect(matching.length).toBeGreaterThan(0);
    });

    // the input keeps showing what the admin typed
    expect(screen.getByLabelText(/API Key|API 密钥/)).toHaveValue('Production Claude Code');
  });

  it('resolves a typed user name to the user id', async () => {
    const seen: URLSearchParams[] = [];
    mockUsageApi(seen);

    renderWithProviders(<AdminUsage />, { route: '/admin/usage' });

    await waitFor(() => expect(seen.length).toBeGreaterThan(0));
    await waitForDatalistOption('admin-usage-user-options', 'alice');

    fireEvent.change(screen.getByLabelText(/User|用户/), { target: { value: 'alice' } });

    await waitFor(() => {
      const matching = seen.filter((params) => params.get('user_id') === 'user-1');
      expect(matching.length).toBeGreaterThan(0);
    });

    // the input keeps showing what the admin typed
    expect(screen.getByLabelText(/User|用户/)).toHaveValue('alice');
  });

  it('shows the key, user and channel names', async () => {
    const seen: URLSearchParams[] = [];
    mockUsageApi(seen);

    renderWithProviders(<AdminUsage />, { route: '/admin/usage' });

    await waitFor(() => {
      const table = screen.getByRole('table');
      expect(within(table).getByText('Production Claude Code')).toBeInTheDocument();
      expect(within(table).getByText('alice')).toBeInTheDocument();
      expect(within(table).getByText('primary')).toBeInTheDocument();
    });
  });
});
