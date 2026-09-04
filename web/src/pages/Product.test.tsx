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

function renderProduct() {
  return renderWithProviders(
    <Routes>
      <Route element={<MarketingLayout />}>
        <Route path="/product" element={<Product />} />
      </Route>
    </Routes>,
    { route: '/product' },
  );
}

describe('Product page', () => {
  it('renders hero title and subtitle', () => {
    renderProduct();
    expect(screen.getByRole('heading', { level: 1, name: 'One gateway. Every LLM provider.' })).toBeInTheDocument();
    expect(screen.getByText(/unified keys, rate limits, billing, and audit/)).toBeInTheDocument();
    expect(screen.getByText(/no SaaS, your data never leaves your infrastructure/)).toBeInTheDocument();
  });

  it('renders 5 problem cards from the positioning copy', () => {
    renderProduct();
    expect(screen.getByText('The pitfalls teams hit')).toBeInTheDocument();
    expect(screen.getByText('Keys scattered, risk unmanaged')).toBeInTheDocument();
    expect(screen.getByText('Fragmented protocols, forced rewrites')).toBeInTheDocument();
    expect(screen.getByText('Cost black box')).toBeInTheDocument();
    expect(screen.getByText('Single-vendor fragility')).toBeInTheDocument();
    expect(screen.getByText('No audit trail')).toBeInTheDocument();
  });

  it('renders 5 solution cards matching the pain points', () => {
    renderProduct();
    expect(screen.getByText('How tokenrouter solves it')).toBeInTheDocument();
    expect(screen.getByText('Managed keys & rate limits')).toBeInTheDocument();
    expect(screen.getByText('One endpoint, protocol translation')).toBeInTheDocument();
    expect(screen.getByText('Usage visibility')).toBeInTheDocument();
    expect(screen.getByText('Load balancing & fallback')).toBeInTheDocument();
    expect(screen.getByText('Full audit logs')).toBeInTheDocument();
  });

  it('folds monthly budget and balance specifics into the usage solution card', () => {
    renderProduct();
    expect(screen.getByText(/monthly budgets and rechargeable balances/)).toBeInTheDocument();
  });

  it('does not render the removed benefits section or multi-tenant claim', () => {
    renderProduct();
    expect(screen.queryByText('What you get')).not.toBeInTheDocument();
    expect(screen.queryByText('Multi-tenant')).not.toBeInTheDocument();
  });

  it('renders architecture diagram labels', () => {
    renderProduct();
    expect(screen.getByText('Your app')).toBeInTheDocument();
    expect(screen.getByText('Upstream LLMs')).toBeInTheDocument();
  });

  it('renders deployment topology with three roles and external Postgres', () => {
    renderProduct();
    expect(screen.getByText('Deployment topology')).toBeInTheDocument();
    expect(screen.getByText('gateway')).toBeInTheDocument();
    expect(screen.getByText('usage-worker')).toBeInTheDocument();
    expect(screen.getByText('audit-worker')).toBeInTheDocument();
    expect(screen.getByText('Postgres')).toBeInTheDocument();
    expect(screen.getByText('external')).toBeInTheDocument();
    expect(
      screen.getByText('One image, three roles — all running in your own docker.'),
    ).toBeInTheDocument();
  });
});
