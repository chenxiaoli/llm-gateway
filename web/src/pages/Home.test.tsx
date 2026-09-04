import { describe, it, expect, vi, beforeEach } from 'vitest';
import { screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { renderWithProviders } from '../test/render';
import { Routes, Route } from 'react-router-dom';
import MarketingLayout from '../components/MarketingLayout';
import Home from './Home';

vi.mock('../api/client', async () => {
  const actual = await vi.importActual('../api/client');
  return { ...actual, getToken: () => null };
});

vi.mock('axios', () => {
  const get = vi.fn().mockResolvedValue({ data: { version: '1.8.6' } });
  return {
    default: {
      create: () => ({ get, interceptors: { request: { use: () => {} }, response: { use: () => {} } } }),
      get,
    },
  };
});

beforeEach(() => {
  localStorage.removeItem('theme');
});

function renderHome() {
  return renderWithProviders(
    <Routes>
      <Route element={<MarketingLayout />}>
        <Route path="/" element={<Home />} />
      </Route>
    </Routes>,
    { route: '/' },
  );
}

describe('Home page', () => {
  it('renders hero with badge, title lines and positioning description', () => {
    renderHome();
    expect(screen.getByText('Self-hosted · your data never leaves')).toBeInTheDocument();
    expect(screen.getByText('One endpoint')).toBeInTheDocument();
    expect(screen.getByText('Every LLM provider')).toBeInTheDocument();
    expect(screen.getByText(/talks to a single API/)).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Get Started' })).toBeInTheDocument();
  });

  it('renders 5 pain rows', () => {
    renderHome();
    expect(screen.getByText('The pitfalls teams hit')).toBeInTheDocument();
    expect(screen.getByText('Keys scattered, risk unmanaged')).toBeInTheDocument();
    expect(screen.getByText('Fragmented protocols')).toBeInTheDocument();
    expect(screen.getByText('Cost black box')).toBeInTheDocument();
    expect(screen.getByText('Single-vendor fragility')).toBeInTheDocument();
    expect(screen.getByText('No audit trail')).toBeInTheDocument();
  });

  it('links to /product from the pain section', () => {
    renderHome();
    expect(screen.getByRole('link', { name: /See the full story/ })).toHaveAttribute('href', '/product');
  });

  it('renders 7 capability cards and links to /features', () => {
    renderHome();
    expect(screen.getByText('Core capabilities')).toBeInTheDocument();
    expect(screen.getByText('Unified endpoint')).toBeInTheDocument();
    expect(screen.getByText('Provider & channel management')).toBeInTheDocument();
    expect(screen.getByText('Protocol translation + load balancing')).toBeInTheDocument();
    expect(screen.getByText('Managed keys & rate limits')).toBeInTheDocument();
    expect(screen.getByText('Usage monitoring')).toBeInTheDocument();
    expect(screen.getByText('Full audit logs')).toBeInTheDocument();
    expect(screen.getByText('Self-hosted')).toBeInTheDocument();
    expect(screen.getByRole('link', { name: /Explore all features/ })).toHaveAttribute('href', '/features');
  });

  it('renders 5 value rows and 4 audience pills', () => {
    renderHome();
    expect(screen.getByText('The value you get')).toBeInTheDocument();
    expect(screen.getByText('Ship faster')).toBeInTheDocument();
    expect(screen.getByText('Cost under control')).toBeInTheDocument();
    expect(screen.getByText('More resilient')).toBeInTheDocument();
    expect(screen.getByText('Secure & compliant')).toBeInTheDocument();
    expect(screen.getByText('Sovereign')).toBeInTheDocument();
    expect(screen.getByText("Who it's for")).toBeInTheDocument();
    expect(
      screen.getByText('AI teams switching, price-comparing, and failing over across models'),
    ).toBeInTheDocument();
    expect(screen.getByText('SaaS and app vendors shipping AI features')).toBeInTheDocument();
  });

  it('renders 3 steps and Quick Start tabs', () => {
    renderHome();
    expect(screen.getByText('Configure providers')).toBeInTheDocument();
    expect(screen.getByText('Route requests')).toBeInTheDocument();
    expect(screen.getByText('Monitor usage')).toBeInTheDocument();
    expect(screen.getByText('Quick Start')).toBeInTheDocument();
    expect(screen.getByRole('tab', { name: 'OpenAI SDK' })).toBeInTheDocument();
    expect(screen.getByRole('tab', { name: 'Anthropic SDK' })).toBeInTheDocument();
  });

  it('switches Quick Start protocol tabs', async () => {
    renderHome();
    expect(screen.getByText('openai-client.ts')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('tab', { name: 'Anthropic SDK' }));
    expect(screen.getByText('anthropic-client.ts')).toBeInTheDocument();
    expect(screen.getByText(/\/v1\/messages/)).toBeInTheDocument();
    expect(screen.getAllByText(/localhost:8080/).length).toBeGreaterThan(0);
    expect(screen.getByRole('tab', { name: 'Anthropic SDK' })).toHaveAttribute('aria-selected', 'true');
    expect(screen.getByRole('tab', { name: 'OpenAI SDK' })).toHaveAttribute('aria-selected', 'false');
  });

  it('renders CTA with console and pricing actions', () => {
    renderHome();
    expect(screen.getByText('From "calling models" to "one API"')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Go to Console' })).toBeInTheDocument();
    expect(screen.getByRole('link', { name: 'See pricing' })).toHaveAttribute('href', '/pricing');
  });
});
