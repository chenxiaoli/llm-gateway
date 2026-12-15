import { describe, it, expect, afterEach } from 'vitest';
import { render, screen, waitFor } from '@testing-library/react';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { http, HttpResponse } from 'msw';
import { server } from './test/server';
import { useAuthStore } from './stores/authStore';
import App from './App';

/**
 * The admin usage page is reachable at /admin/usage — the route lives in the
 * admin tree, next to the other admin routes.
 */
describe('App admin usage route', () => {
  afterEach(() => {
    useAuthStore.setState({ user: null });
    window.history.pushState({}, '', '/');
  });

  function renderApp() {
    const queryClient = new QueryClient({
      defaultOptions: { queries: { retry: false, gcTime: 0 } },
    });
    // App brings its own BrowserRouter, so only the query client is wrapped
    return render(
      <QueryClientProvider client={queryClient}>
        <App />
      </QueryClientProvider>,
    );
  }

  function mockUsage() {
    server.use(
      http.get('*/api/v1/usage', () =>
        HttpResponse.json({ items: [], total: 0, page: 1, page_size: 20 }),
      ),
      http.get('*/api/v1/usage/summary', () => HttpResponse.json([])),
      http.get('*/api/v1/keys', () => HttpResponse.json({ items: [], total: 0, page: 1, page_size: 100 })),
      http.get('*/api/v1/admin/users', () =>
        HttpResponse.json({ items: [], total: 0, page: 1, page_size: 100 }),
      ),
      http.get('*/api/v1/admin/channels', () => HttpResponse.json([])),
      http.get('*/api/v1/admin/models', () => HttpResponse.json([])),
    );
  }

  it('renders the admin usage page at /admin/usage', async () => {
    mockUsage();
    useAuthStore.setState({ user: { id: 'u-1', username: 'admin', role: 'admin' } });
    window.history.pushState({}, '', '/admin/usage');

    renderApp();

    await waitFor(() => {
      expect(screen.getByRole('heading', { name: 'All Usage' })).toBeInTheDocument();
    });
  });

  it('does not render the admin usage page to a normal user', async () => {
    mockUsage();
    useAuthStore.setState({ user: { id: 'u-1', username: 'tester', role: 'user' } });
    window.history.pushState({}, '', '/admin/usage');

    renderApp();

    await waitFor(() => {
      expect(screen.queryByRole('heading', { name: 'All Usage' })).not.toBeInTheDocument();
    });
  });
});
