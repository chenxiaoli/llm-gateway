import { describe, it, expect, vi, beforeEach } from 'vitest';
import { screen } from '@testing-library/react';
import { renderWithProviders } from '../test/render';
import { Routes, Route } from 'react-router-dom';
import MarketingLayout from '../components/MarketingLayout';
import Features from './Features';

vi.mock('../api/client', async () => {
  const actual = await vi.importActual('../api/client');
  return { ...actual, getToken: () => null };
});

beforeEach(() => {
  localStorage.removeItem('theme');
});

describe('Features page', () => {
  it('renders hero', () => {
    renderWithProviders(
      <Routes>
        <Route element={<MarketingLayout />}>
          <Route path="/features" element={<Features />} />
        </Route>
      </Routes>,
      { route: '/features' },
    );
    expect(screen.getByRole('heading', { level: 1, name: 'Everything in the box' })).toBeInTheDocument();
    expect(
      screen.getByText('Every feature, in every edition — tiers differ only in support level.'),
    ).toBeInTheDocument();
  });

  it('renders all 4 feature section headings', () => {
    renderWithProviders(
      <Routes>
        <Route element={<MarketingLayout />}>
          <Route path="/features" element={<Features />} />
        </Route>
      </Routes>,
      { route: '/features' },
    );
    expect(screen.getByText('Routing & failover')).toBeInTheDocument();
    expect(screen.getByText('Cost control')).toBeInTheDocument();
    expect(screen.getByText('Observability')).toBeInTheDocument();
    expect(screen.getByText('API compatibility')).toBeInTheDocument();
    expect(screen.queryByText('Multi-tenancy')).not.toBeInTheDocument();
  });

  it('renders routing section sub-bullets', () => {
    renderWithProviders(
      <Routes>
        <Route element={<MarketingLayout />}>
          <Route path="/features" element={<Features />} />
        </Route>
      </Routes>,
      { route: '/features' },
    );
    expect(screen.getByText(/Model fallback —/)).toBeInTheDocument();
    expect(screen.getByText(/Weighted channel routing/)).toBeInTheDocument();
    expect(screen.getByText(/Model fallback chains/)).toBeInTheDocument();
  });

  it('renders observability section sub-bullets', () => {
    renderWithProviders(
      <Routes>
        <Route element={<MarketingLayout />}>
          <Route path="/features" element={<Features />} />
        </Route>
      </Routes>,
      { route: '/features' },
    );
    expect(screen.getByText(/Audit logs with the full routing chain/)).toBeInTheDocument();
    expect(screen.getByText(/Real-time recent requests feed/)).toBeInTheDocument();
    expect(screen.getByText(/Per-key cost attribution/)).toBeInTheDocument();
  });
});