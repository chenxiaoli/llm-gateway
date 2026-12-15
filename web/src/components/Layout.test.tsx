import { describe, it, expect, afterEach } from 'vitest';
import { screen, within } from '@testing-library/react';
import { renderWithProviders } from '../test/render';
import { useAuthStore } from '../stores/authStore';
import Layout from './Layout';

function renderLayout(role: 'admin' | 'user', route = '/admin/dashboard') {
  useAuthStore.setState({ user: { id: 'u-1', username: 'tester', role } });
  return renderWithProviders(<Layout />, { route });
}

afterEach(() => {
  useAuthStore.setState({ user: null });
});

describe('Layout admin menu', () => {
  it('offers the usage entry to an admin', () => {
    renderLayout('admin');

    // the admin group is there, and it carries the usage entry next to the
    // console's own usage entry
    expect(screen.getByText('Admin')).toBeInTheDocument();
    expect(screen.getAllByRole('button', { name: 'Usage' })).toHaveLength(1);
    expect(screen.getAllByRole('button', { name: 'All Usage' })).toHaveLength(1);
  });

  it('labels the admin usage entry apart from the console one', () => {
    renderLayout('admin', '/admin/usage');

    // the two entries are told apart by their labels
    expect(screen.getAllByRole('button', { name: 'Usage' })).toHaveLength(1);
    expect(screen.getAllByRole('button', { name: 'All Usage' })).toHaveLength(1);

    // the breadcrumb of the admin route uses the admin label too
    const breadcrumb = screen
      .getAllByRole('navigation')
      .find((nav) => !nav.hasAttribute('aria-label'))!;
    expect(within(breadcrumb).getByText('All Usage')).toBeInTheDocument();
  });

  it('keeps the console usage label on the console route', () => {
    renderLayout('admin', '/console/usage');

    expect(screen.getAllByRole('button', { name: 'Usage' })).toHaveLength(1);
    expect(screen.getAllByRole('button', { name: 'All Usage' })).toHaveLength(1);

    const breadcrumb = screen
      .getAllByRole('navigation')
      .find((nav) => !nav.hasAttribute('aria-label'))!;
    expect(within(breadcrumb).getByText('Usage')).toBeInTheDocument();
  });

  it('does not offer the admin entries to a normal user', () => {
    renderLayout('user');

    expect(screen.queryByText('Admin')).not.toBeInTheDocument();
    // only the console's usage entry is left
    expect(screen.getAllByRole('button', { name: 'Usage' })).toHaveLength(1);
    expect(screen.queryByRole('button', { name: 'All Usage' })).not.toBeInTheDocument();
  });
});
