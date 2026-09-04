import { describe, it, expect, vi, beforeEach } from 'vitest';
import { screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { renderWithProviders } from '../test/render';
import { Routes, Route } from 'react-router-dom';
import MarketingLayout from './MarketingLayout';

vi.mock('../api/client', async () => {
  const actual = await vi.importActual('../api/client');
  return { ...actual, getToken: () => null };
});

beforeEach(() => {
  localStorage.removeItem('theme');
  // Seed dark so the toggle test starts from a known non-light state
  // (jsdom's matchMedia is mocked to return false for dark-mode by default).
  localStorage.setItem('theme', 'dark');
  document.documentElement.setAttribute('data-theme', 'dark');
});

describe('MarketingLayout', () => {
  it('renders nav links in header', () => {
    renderWithProviders(
      <Routes>
        <Route element={<MarketingLayout />}>
          <Route path="*" element={<div data-testid="child" />} />
        </Route>
      </Routes>,
      { route: '/' },
    );
    const header = screen.getByRole('banner');
    expect(within(header).getByRole('link', { name: 'Product' })).toBeInTheDocument();
    expect(within(header).getByRole('link', { name: 'Features' })).toBeInTheDocument();
    expect(within(header).getByRole('link', { name: 'Pricing' })).toBeInTheDocument();
    expect(within(header).getByRole('link', { name: 'Docs' })).toBeInTheDocument();
    expect(within(header).getByText('tokenrouter', { selector: 'span' })).toBeInTheDocument();
  });

  it('renders child via <Outlet />', () => {
    renderWithProviders(
      <Routes>
        <Route element={<MarketingLayout />}>
          <Route path="*" element={<div data-testid="child">inner</div>} />
        </Route>
      </Routes>,
      { route: '/product' },
    );
    expect(screen.getByTestId('child')).toHaveTextContent('inner');
  });

  it('marks the active nav link with primary color', () => {
    renderWithProviders(
      <Routes>
        <Route element={<MarketingLayout />}>
          <Route path="*" element={<div />} />
        </Route>
      </Routes>,
      { route: '/pricing' },
    );
    const header = screen.getByRole('banner');
    const pricing = within(header).getByRole('link', { name: 'Pricing' });
    expect(pricing.className).toContain('text-primary');
  });

  it('renders footer with brand tagline', () => {
    renderWithProviders(
      <Routes>
        <Route element={<MarketingLayout />}>
          <Route path="*" element={<div />} />
        </Route>
      </Routes>,
      { route: '/' },
    );
    expect(screen.getByText(/tokenrouter — unified LLM gateway/)).toBeInTheDocument();
  });

  it('shows "Sign in" button when no token', () => {
    renderWithProviders(
      <Routes>
        <Route element={<MarketingLayout />}>
          <Route path="*" element={<div />} />
        </Route>
      </Routes>,
      { route: '/' },
    );
    expect(screen.getByRole('button', { name: /sign in/i })).toBeInTheDocument();
  });

  it('toggles theme on theme button click', async () => {
    renderWithProviders(
      <Routes>
        <Route element={<MarketingLayout />}>
          <Route path="*" element={<div />} />
        </Route>
      </Routes>,
      { route: '/' },
    );
    const themeBtn = screen.getByRole('button', { name: /toggle theme/i });
    expect(document.documentElement.getAttribute('data-theme')).not.toBe('light');
    await userEvent.click(themeBtn);
    expect(document.documentElement.getAttribute('data-theme')).toBe('light');
  });
});
