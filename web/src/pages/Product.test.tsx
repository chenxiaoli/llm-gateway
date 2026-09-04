import { describe, it, expect, vi, beforeEach } from 'vitest';
import { screen } from '@testing-library/react';
import { renderWithProviders } from '../test/render';
import { Routes, Route } from 'react-router-dom';
import MarketingLayout from '../components/MarketingLayout';
import Product from './Product';

vi.mock('../api/client', async () => {
  const actual = await vi.importActual('../api/client');
  return { ...actual, getToken: () => null };
});

beforeEach(() => {
  localStorage.removeItem('theme');
});

describe('Product page', () => {
  it('renders hero title and subtitle', () => {
    renderWithProviders(
      <Routes>
        <Route element={<MarketingLayout />}>
          <Route path="/product" element={<Product />} />
        </Route>
      </Routes>,
      { route: '/product' },
    );
    expect(screen.getByRole('heading', { level: 1, name: 'One gateway. Every LLM provider.' })).toBeInTheDocument();
    expect(screen.getByText(/TokenVis unifies OpenAI and Anthropic/)).toBeInTheDocument();
  });

  it('renders 3 problem cards', () => {
    renderWithProviders(
      <Routes>
        <Route element={<MarketingLayout />}>
          <Route path="/product" element={<Product />} />
        </Route>
      </Routes>,
      { route: '/product' },
    );
    expect(screen.getByText('Provider lock-in')).toBeInTheDocument();
    expect(screen.getByText('Cost sprawl')).toBeInTheDocument();
    expect(screen.getByText('Operational complexity')).toBeInTheDocument();
  });

  it('renders 3 solution cards', () => {
    renderWithProviders(
      <Routes>
        <Route element={<MarketingLayout />}>
          <Route path="/product" element={<Product />} />
        </Route>
      </Routes>,
      { route: '/product' },
    );
    expect(screen.getByText('Drop-in replacement')).toBeInTheDocument();
    expect(screen.getByText('Per-key budgets')).toBeInTheDocument();
    expect(screen.getByText('One audit trail')).toBeInTheDocument();
  });

  it('renders 6 benefits', () => {
    renderWithProviders(
      <Routes>
        <Route element={<MarketingLayout />}>
          <Route path="/product" element={<Product />} />
        </Route>
      </Routes>,
      { route: '/product' },
    );
    expect(screen.getByText('Unified API')).toBeInTheDocument();
    expect(screen.getByText('Smart routing')).toBeInTheDocument();
    expect(screen.getByText('Cost control')).toBeInTheDocument();
    expect(screen.getByText('Audit trail')).toBeInTheDocument();
    expect(screen.getByText('Multi-tenant')).toBeInTheDocument();
    expect(screen.getByText('Drop-in')).toBeInTheDocument();
  });

  it('renders architecture diagram labels', () => {
    renderWithProviders(
      <Routes>
        <Route element={<MarketingLayout />}>
          <Route path="/product" element={<Product />} />
        </Route>
      </Routes>,
      { route: '/product' },
    );
    expect(screen.getByText('Your app')).toBeInTheDocument();
    expect(screen.getByText('Upstream LLMs')).toBeInTheDocument();
  });
});
