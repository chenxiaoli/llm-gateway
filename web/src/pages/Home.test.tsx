import { describe, it, expect, vi, beforeEach } from 'vitest';
import { screen } from '@testing-library/react';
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

describe('Home page (body content inside MarketingLayout)', () => {
  it('renders hero title', () => {
    renderWithProviders(
      <Routes>
        <Route element={<MarketingLayout />}>
          <Route path="/" element={<Home />} />
        </Route>
      </Routes>,
      { route: '/' },
    );
    expect(screen.getByText('Drop-in compatible')).toBeInTheDocument();
    expect(screen.getByText('OpenAI and Anthropic SDKs')).toBeInTheDocument();
  });

  it('renders How it works with 3 steps', () => {
    renderWithProviders(
      <Routes>
        <Route element={<MarketingLayout />}>
          <Route path="/" element={<Home />} />
        </Route>
      </Routes>,
      { route: '/' },
    );
    expect(screen.getByText('How it works')).toBeInTheDocument();
    expect(screen.getByText('Configure Providers')).toBeInTheDocument();
    expect(screen.getByText('Route Requests')).toBeInTheDocument();
    expect(screen.getByText('Monitor Usage')).toBeInTheDocument();
  });

  it('renders Quick Start code block with both protocol tabs', () => {
    renderWithProviders(
      <Routes>
        <Route element={<MarketingLayout />}>
          <Route path="/" element={<Home />} />
        </Route>
      </Routes>,
      { route: '/' },
    );
    expect(screen.getByText('Quick Start')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'OpenAI SDK' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Anthropic SDK' })).toBeInTheDocument();
  });

  it('renders CTA section', () => {
    renderWithProviders(
      <Routes>
        <Route element={<MarketingLayout />}>
          <Route path="/" element={<Home />} />
        </Route>
      </Routes>,
      { route: '/' },
    );
    expect(screen.getByText('Ready to get started?')).toBeInTheDocument();
  });
});
