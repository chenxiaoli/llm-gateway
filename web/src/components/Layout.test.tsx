import { describe, it, expect, afterEach } from 'vitest';
import { screen } from '@testing-library/react';
import { renderWithProviders } from '../test/render';
import { useAuthStore } from '../stores/authStore';
import Layout from './Layout';

function renderLayout(role: 'admin' | 'user') {
  useAuthStore.setState({ user: { id: 'u-1', username: 'tester', role } });
  return renderWithProviders(<Layout />, { route: '/admin/dashboard' });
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
    expect(screen.getAllByRole('button', { name: 'Usage' })).toHaveLength(2);
  });

  it('does not offer the admin entries to a normal user', () => {
    renderLayout('user');

    expect(screen.queryByText('Admin')).not.toBeInTheDocument();
    // only the console's usage entry is left
    expect(screen.getAllByRole('button', { name: 'Usage' })).toHaveLength(1);
  });
});
