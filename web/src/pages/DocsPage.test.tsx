import { describe, it, expect } from 'vitest';
import { render, screen } from '@testing-library/react';
import { MemoryRouter, Routes, Route } from 'react-router-dom';
import DocsPage from './DocsPage';

function renderDoc(path: string) {
  return render(
    <MemoryRouter initialEntries={[path]}>
      <Routes>
        <Route path="/docs/:lang/:section/:slug" element={<DocsPage />} />
      </Routes>
    </MemoryRouter>,
  );
}

describe('DocsPage', () => {
  it('renders the admin usage doc', () => {
    renderDoc('/docs/en/admin/usage');

    expect(screen.getByRole('heading', { name: 'All Usage' })).toBeInTheDocument();
    expect(screen.getByText('Filters')).toBeInTheDocument();
  });

  it('renders the admin usage doc in Chinese', () => {
    renderDoc('/docs/zh/admin/usage');

    expect(screen.getByRole('heading', { name: '全部用量' })).toBeInTheDocument();
    expect(screen.getByText('筛选条件')).toBeInTheDocument();
  });

  it('still renders the user usage doc — the two share the slug', () => {
    renderDoc('/docs/en/user/usage');

    expect(screen.getByRole('heading', { name: 'Usage Statistics' })).toBeInTheDocument();
    expect(screen.queryByRole('heading', { name: 'All Usage' })).not.toBeInTheDocument();
  });

  it('shows 404 for a slug that does not exist in the section', () => {
    renderDoc('/docs/en/admin/nonexistent');

    expect(screen.getByText('404')).toBeInTheDocument();
  });
});
