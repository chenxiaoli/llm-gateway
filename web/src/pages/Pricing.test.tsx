import { describe, it, expect, vi, beforeEach } from 'vitest';
import { screen, within } from '@testing-library/react';
import { renderWithProviders } from '../test/render';
import { Routes, Route } from 'react-router-dom';
import MarketingLayout from '../components/MarketingLayout';
import Pricing from './Pricing';

vi.mock('../api/client', async () => {
  const actual = await vi.importActual('../api/client');
  return { ...actual, getToken: () => null };
});

beforeEach(() => {
  localStorage.removeItem('theme');
});

function renderPricing() {
  return renderWithProviders(
    <Routes>
      <Route element={<MarketingLayout />}>
        <Route path="/pricing" element={<Pricing />} />
      </Route>
    </Routes>,
    { route: '/pricing' },
  );
}

describe('Pricing page', () => {
  it('renders hero title and subtitle', () => {
    renderPricing();
    expect(screen.getByRole('heading', { level: 1, name: 'Pricing' })).toBeInTheDocument();
    expect(screen.getByText('Self-host for free. Hosted and Enterprise are coming.')).toBeInTheDocument();
  });

  it('renders 3 tier cards with correct names, taglines and prices', () => {
    renderPricing();

    const community = screen.getByRole('article', { name: 'Community' });
    expect(within(community).getByText('Self-hosted, full functionality.')).toBeInTheDocument();
    expect(within(community).getByText('$0')).toBeInTheDocument();

    const cloud = screen.getByRole('article', { name: 'Cloud' });
    expect(within(cloud).getByText('Hosted SaaS — coming soon.')).toBeInTheDocument();
    expect(within(cloud).getByText('Waitlist')).toBeInTheDocument();

    const enterprise = screen.getByRole('article', { name: 'Enterprise' });
    expect(within(enterprise).getByText('Commercial license + SLA.')).toBeInTheDocument();
    expect(within(enterprise).getByText('Custom')).toBeInTheDocument();
  });

  it('renders per-tier license / deployment / support rows', () => {
    renderPricing();

    const community = screen.getByRole('article', { name: 'Community' });
    expect(within(community).getByText('License: AGPLv3')).toBeInTheDocument();
    expect(within(community).getByText('Deployment: Self-host')).toBeInTheDocument();
    expect(within(community).getByText('Support: GitHub issues')).toBeInTheDocument();

    const enterprise = screen.getByRole('article', { name: 'Enterprise' });
    expect(within(enterprise).getByText('License: Commercial')).toBeInTheDocument();
    expect(within(enterprise).getByText('Deployment: Self-host or on-prem')).toBeInTheDocument();
    expect(within(enterprise).getByText('Support: Dedicated CSM')).toBeInTheDocument();
  });

  it('renders 3 tier CTAs pointing at the right destinations', () => {
    renderPricing();

    expect(screen.getByRole('link', { name: 'View on GitHub' })).toHaveAttribute(
      'href',
      'https://github.com/chenxiaoli/llm-gateway',
    );
    expect(screen.getByRole('link', { name: 'Join waitlist' })).toHaveAttribute(
      'href',
      'mailto:sales@tokenvis.example?subject=Cloud%20waitlist',
    );
    expect(screen.getByRole('link', { name: 'Contact sales' })).toHaveAttribute(
      'href',
      'mailto:sales@tokenvis.example?subject=Enterprise%20inquiry',
    );
  });

  it('renders feature-comparison matrix with 5 feature groups', () => {
    renderPricing();
    expect(screen.getByText('Feature comparison')).toBeInTheDocument();
    expect(screen.getByText('Routing & failover')).toBeInTheDocument();
    expect(screen.getByText('Cost control')).toBeInTheDocument();
    expect(screen.getByText('Observability')).toBeInTheDocument();
    expect(screen.getByText('Multi-tenancy')).toBeInTheDocument();
    expect(screen.getByText('API compatibility')).toBeInTheDocument();
  });

  it('marks SSO / SAML and Custom SLA as Enterprise-only', () => {
    renderPricing();

    for (const label of ['SSO / SAML', 'Custom SLA']) {
      const row = screen.getByText(label).closest('tr');
      expect(row).not.toBeNull();
      const cells = within(row as HTMLElement).getAllByRole('cell');
      expect(cells[1]).toHaveTextContent('Not included');
      expect(cells[2]).toHaveTextContent('Not included');
      expect(cells[3]).toHaveTextContent('Included');
    }
  });

  it('renders audit retention per tier', () => {
    renderPricing();
    const row = screen.getByText('Audit retention').closest('tr');
    const cells = within(row as HTMLElement).getAllByRole('cell');
    expect(cells[1]).toHaveTextContent('30 days');
    expect(cells[2]).toHaveTextContent('90 days');
    expect(cells[3]).toHaveTextContent('Custom');
  });

  it('renders FAQ with 4 questions and answers', () => {
    renderPricing();
    expect(screen.getByText('Frequently asked questions')).toBeInTheDocument();
    expect(screen.getByText('Can I self-host under AGPLv3?')).toBeInTheDocument();
    expect(screen.getByText('What does the waitlist mean?')).toBeInTheDocument();
    expect(screen.getByText('How is Enterprise priced?')).toBeInTheDocument();
    expect(screen.getByText('Do you offer a free trial of paid tiers?')).toBeInTheDocument();
    expect(screen.getByText(/The Community edition is AGPLv3/)).toBeInTheDocument();
    expect(screen.getByText(/Enterprise pricing is based on deployment size/)).toBeInTheDocument();
  });
});
