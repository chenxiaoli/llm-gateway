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
    expect(
      screen.getByText('All editions are self-hosted docker. Start free, pay only for support.'),
    ).toBeInTheDocument();
  });

  it('renders 3 tier cards with correct names, taglines and prices', () => {
    renderPricing();

    const community = screen.getByRole('article', { name: 'Community' });
    expect(within(community).getByText('Self-hosted, full functionality.')).toBeInTheDocument();
    expect(within(community).getByText('$0')).toBeInTheDocument();

    const team = screen.getByRole('article', { name: 'Team' });
    expect(within(team).getByText('Annual support plan, same self-hosted deployment.')).toBeInTheDocument();
    expect(within(team).getByText('from $699')).toBeInTheDocument();
    expect(within(team).getByText('/ yr')).toBeInTheDocument();

    const enterprise = screen.getByRole('article', { name: 'Enterprise' });
    expect(within(enterprise).getByText('Commercial license + SLA.')).toBeInTheDocument();
    expect(within(enterprise).getByText('Custom')).toBeInTheDocument();
  });

  it('renders per-tier license / deployment / support rows', () => {
    renderPricing();

    const community = screen.getByRole('article', { name: 'Community' });
    expect(within(community).getByText('License: AGPLv3')).toBeInTheDocument();
    expect(within(community).getByText('Deployment: Self-hosted docker')).toBeInTheDocument();
    expect(within(community).getByText('Support: GitHub Issues')).toBeInTheDocument();

    const team = screen.getByRole('article', { name: 'Team' });
    expect(within(team).getByText('License: AGPLv3 + support contract')).toBeInTheDocument();
    expect(within(team).getByText('Deployment: Self-hosted docker')).toBeInTheDocument();
    expect(within(team).getByText('Support: Email tickets, business-day response')).toBeInTheDocument();

    const enterprise = screen.getByRole('article', { name: 'Enterprise' });
    expect(within(enterprise).getByText('License: Commercial')).toBeInTheDocument();
    expect(within(enterprise).getByText('Deployment: Self-hosted docker or on-prem')).toBeInTheDocument();
    expect(within(enterprise).getByText('Support: Dedicated support + SLA')).toBeInTheDocument();
  });

  it('renders 3 tier CTAs pointing at the right destinations', () => {
    renderPricing();

    expect(screen.getByRole('link', { name: 'View on GitHub' })).toHaveAttribute(
      'href',
      'https://github.com/chenxiaoli/llm-gateway',
    );
    expect(
      within(screen.getByRole('article', { name: 'Team' })).getByRole('link', { name: 'Email us' }),
    ).toHaveAttribute('href', 'mailto:sales@tokenrouter.local?subject=Team%20plan%20inquiry');
    expect(
      within(screen.getByRole('article', { name: 'Enterprise' })).getByRole('link', { name: 'Email us' }),
    ).toHaveAttribute('href', 'mailto:sales@tokenrouter.local?subject=Enterprise%20inquiry');
  });

  it('renders docker quick-deploy block with the compose topology', () => {
    renderPricing();

    expect(screen.getByText('Quick deploy')).toBeInTheDocument();
    expect(screen.getByText(/# docker-compose\.yml — one image, three roles/)).toBeInTheDocument();
    expect(screen.getByText(/gateway:\s+# API server, :8080/)).toBeInTheDocument();
    expect(screen.getByText(/usage-worker:\s+# usage aggregation/)).toBeInTheDocument();
    expect(screen.getByText(/audit-worker:\s+# async audit ingestion/)).toBeInTheDocument();
    expect(screen.getByText(/# Postgres: external/)).toBeInTheDocument();
    expect(
      screen.getByText(
        'Deploy in minutes — gateway, usage, and audit roles run in your own docker; your data never leaves your machines.',
      ),
    ).toBeInTheDocument();
  });

  it('renders support-level matrix with 8 rows', () => {
    renderPricing();

    expect(screen.getByText('Support levels')).toBeInTheDocument();
    expect(screen.getAllByRole('row')).toHaveLength(9); // 1 header + 8 support rows

    const emailRow = screen.getByText('Email ticket support').closest('tr');
    const emailCells = within(emailRow as HTMLElement).getAllByRole('cell');
    expect(emailCells[1]).toHaveTextContent('Not included');
    expect(emailCells[2]).toHaveTextContent('Included');
    expect(emailCells[3]).toHaveTextContent('Included');

    const responseRow = screen.getByText('Response time').closest('tr');
    const responseCells = within(responseRow as HTMLElement).getAllByRole('cell');
    expect(responseCells[1]).toHaveTextContent('Best effort');
    expect(responseCells[2]).toHaveTextContent('24h business days');
    expect(responseCells[3]).toHaveTextContent('Custom SLA');

    const upgradeRow = screen.getByText('Upgrade assistance').closest('tr');
    const upgradeCells = within(upgradeRow as HTMLElement).getAllByRole('cell');
    expect(upgradeCells[1]).toHaveTextContent('Not included');
    expect(upgradeCells[2]).toHaveTextContent('Included');
    expect(upgradeCells[3]).toHaveTextContent('Included');

    const licenseRow = screen.getByText('Commercial license (AGPLv3 exemption)').closest('tr');
    const licenseCells = within(licenseRow as HTMLElement).getAllByRole('cell');
    expect(licenseCells[1]).toHaveTextContent('Not included');
    expect(licenseCells[2]).toHaveTextContent('Not included');
    expect(licenseCells[3]).toHaveTextContent('Included');
  });

  it('renders FAQ with 4 questions and answers', () => {
    renderPricing();
    expect(screen.getByText('Frequently asked questions')).toBeInTheDocument();
    expect(screen.getByText('Where does my data live?')).toBeInTheDocument();
    expect(screen.getByText('Do Team and Community differ in features?')).toBeInTheDocument();
    expect(screen.getByText('What does the Enterprise commercial license solve?')).toBeInTheDocument();
    expect(screen.getByText('Can I self-host under AGPLv3?')).toBeInTheDocument();
    expect(screen.getByText(/no data ever flows to us/)).toBeInTheDocument();
    expect(screen.getByText(/not feature unlocks/)).toBeInTheDocument();
    expect(screen.getByText(/Deployment stays on your own infrastructure/)).toBeInTheDocument();
  });
});
