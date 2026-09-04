import { useEffect, useState } from 'react';
import { Outlet, Link, useLocation } from 'react-router-dom';
import { useTranslation } from 'react-i18next';
import { Sun, Moon } from 'lucide-react';
import { Button } from './ui/Button';
import { getToken } from '../api/client';

const NAV_LINKS = [
  { path: '/product', key: 'product' },
  { path: '/features', key: 'features' },
  { path: '/pricing', key: 'pricing' },
  { path: '/docs', key: 'docs' },
] as const;

function useTheme() {
  const [theme, setTheme] = useState<'light' | 'dark'>(() => {
    const stored = localStorage.getItem('theme');
    if (stored === 'light' || stored === 'dark') return stored;
    return window.matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light';
  });
  useEffect(() => {
    document.documentElement.setAttribute('data-theme', theme);
    localStorage.setItem('theme', theme);
  }, [theme]);
  return { theme, toggle: () => setTheme((t) => (t === 'dark' ? 'light' : 'dark')) };
}

export default function MarketingLayout() {
  const { t, i18n } = useTranslation();
  const location = useLocation();
  const { theme, toggle: toggleTheme } = useTheme();
  const [signedIn] = useState(() => Boolean(getToken()));

  const toggleLanguage = () => {
    const next = i18n.language === 'zh' ? 'en' : 'zh';
    i18n.changeLanguage(next);
    localStorage.setItem('i18n-language', next);
  };

  const isActive = (path: string) =>
    path === '/' ? location.pathname === '/' : location.pathname.startsWith(path);

  const linkClass = (path: string) =>
    `btn btn-ghost btn-sm font-medium ${isActive(path) ? 'text-primary' : 'text-base-content/70'}`;

  return (
    <div className="min-h-screen bg-base-200">
      <header className="fixed top-0 inset-x-0 z-50 border-b border-base-300/40 bg-base-200/80 backdrop-blur-md">
        <div className="max-w-6xl mx-auto h-14 flex items-center justify-between px-6">
          <Link to="/" className="flex items-center gap-2.5">
            <div className="h-8 w-8 rounded-lg bg-primary flex items-center justify-center text-primary-content font-bold text-sm">TV</div>
            <span className="font-semibold text-lg">tokenrouter</span>
          </Link>
          <nav className="flex items-center gap-1">
            {NAV_LINKS.map((link) => (
              <Link key={link.path} to={link.path} className={linkClass(link.path)}>
                {t(`marketing.nav.${link.key}` as const)}
              </Link>
            ))}
          </nav>
          <div className="flex items-center gap-2">
            <button
              className="btn btn-ghost btn-sm"
              onClick={toggleLanguage}
              aria-label="Toggle language"
              title={i18n.language === 'zh' ? 'Switch to English' : '切换到中文'}
            >
              {i18n.language === 'zh' ? 'EN' : '中'}
            </button>
            <button
              className="btn btn-ghost btn-sm btn-circle"
              onClick={toggleTheme}
              aria-label="Toggle theme"
            >
              {theme === 'dark' ? <Sun className="h-4 w-4" /> : <Moon className="h-4 w-4" />}
            </button>
            <Button
              variant="primary"
              size="sm"
              onClick={() => { window.location.href = signedIn ? '/console/dashboard' : '/console/login'; }}
            >
              {t(signedIn ? 'marketing.nav.dashboard' : 'marketing.nav.signIn')}
            </Button>
          </div>
        </div>
      </header>

      <main className="pt-14">
        <Outlet />
      </main>

      <footer className="border-t border-base-300/40 py-8 px-6">
        <div className="max-w-6xl mx-auto flex flex-col sm:flex-row items-start sm:items-center justify-between gap-4">
          <span className="text-sm text-base-content/50 font-mono">tokenrouter</span>
          <nav className="flex flex-wrap items-center gap-6 text-sm">
            {NAV_LINKS.map((link) => (
              <Link key={link.path} to={link.path} className="text-base-content/50 hover:text-base-content/80">
                {t(`marketing.nav.${link.key}` as const)}
              </Link>
            ))}
          </nav>
          <span className="text-sm text-base-content/40">{t('marketing.footer.tagline')}</span>
        </div>
      </footer>
    </div>
  );
}
