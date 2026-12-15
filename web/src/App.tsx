import { BrowserRouter, Routes, Route, Navigate, Outlet } from 'react-router-dom';
import { useAuthStore, useAuthBootstrap } from './stores/authStore';
import { getToken } from './api/client';
import { LoadingSpinner } from './components/ui/LoadingSpinner';
import Layout from './components/Layout';
import MarketingLayout from './components/MarketingLayout';
import Home from './pages/Home';
import Login from './pages/Login';
import Product from './pages/Product';
import Features from './pages/Features';
import Pricing from './pages/Pricing';
import Register from './pages/Register';
import Dashboard from './pages/Dashboard';
import Account from './pages/Account';
import ChangePassword from './pages/ChangePassword';
import Keys from './pages/Keys';
import KeyDetail from './pages/KeyDetail';
import ModelFallbacks from './pages/ModelFallbacks';
import ConsoleModels from './pages/ConsoleModels';
import Channels from './pages/Channels';
import ChannelDetail from './pages/ChannelDetail';
import Models from './pages/Models';
import PricingPolicies from './pages/PricingPolicies';
import Providers from './pages/Providers';
import ProviderDetail from './pages/ProviderDetail';
import Users from './pages/Users';
import Groups from './pages/Groups';
import AccountBalance from './pages/AccountBalance';
import Settings from './pages/Settings';
import Usage from './pages/Usage';
import AdminUsage from './pages/AdminUsage';
import Logs from './pages/Logs';
import AdminDashboard from './pages/AdminDashboard';
import DocsLayout from './pages/DocsLayout';
import DocsPage from './pages/DocsPage';

function RequireAuth() {
  const user = useAuthStore((s) => s.user);
  const { isLoading } = useAuthBootstrap();
  if (isLoading) return <div className="flex h-screen items-center justify-center"><LoadingSpinner size="lg" /></div>;
  if (!user) {
    if (getToken()) return <div className="flex h-screen items-center justify-center"><LoadingSpinner size="lg" /></div>;
    return <Navigate to="/console/login" replace />;
  }
  return <Outlet />;
}

function RequireAdmin() {
  const user = useAuthStore((s) => s.user);
  const { isLoading } = useAuthBootstrap();
  if (isLoading) return <div className="flex h-screen items-center justify-center"><LoadingSpinner size="lg" /></div>;
  if (!user) {
    if (getToken()) return <div className="flex h-screen items-center justify-center"><LoadingSpinner size="lg" /></div>;
    return <Navigate to="/console/login" replace />;
  }
  if (user.role !== 'admin') return <Navigate to="/console/dashboard" replace />;
  return <Outlet />;
}

function App() {
  return (
    <BrowserRouter>
      <Routes>
        <Route element={<MarketingLayout />}>
          <Route path="/" element={<Home />} />
          <Route path="/product" element={<Product />} />
          <Route path="/features" element={<Features />} />
          <Route path="/pricing" element={<Pricing />} />
        </Route>
        <Route path="/docs" element={<DocsLayout />}>
          <Route
            index
            element={<Navigate to={`${localStorage.getItem('i18n-language') === 'en' ? 'en' : 'zh'}/user/getting-started`} replace />}
          />
          <Route path=":lang/:section/:slug" element={<DocsPage />} />
        </Route>
        <Route path="/console/login" element={<Login />} />
        <Route path="/console/register" element={<Register />} />
        <Route path="/console" element={<Layout />}>
          <Route element={<RequireAuth />}>
            <Route index element={<Navigate to="dashboard" replace />} />
            <Route path="dashboard" element={<Dashboard />} />
            <Route path="account" element={<Account />} />
            <Route path="change-password" element={<ChangePassword />} />
            <Route path="keys" element={<Keys />} />
            <Route path="keys/:id" element={<KeyDetail />} />
            <Route path="model-fallbacks" element={<ModelFallbacks />} />
            <Route path="models" element={<ConsoleModels />} />
            <Route path="usage" element={<Usage />} />
          </Route>
        </Route>
        <Route path="/admin" element={<Layout />}>
          <Route element={<RequireAdmin />}>
            <Route index element={<Navigate to="dashboard" replace />} />
            <Route path="dashboard" element={<AdminDashboard />} />
            <Route path="channels" element={<Channels />} />
            <Route path="channels/:id" element={<ChannelDetail />} />
            <Route path="providers" element={<Providers />} />
            <Route path="providers/:id" element={<ProviderDetail />} />
            <Route path="models" element={<Models />} />
            <Route path="pricing-policies" element={<PricingPolicies />} />
            <Route path="users" element={<Users />} />
            <Route path="groups" element={<Groups />} />
            <Route path="users/:userId/balance" element={<AccountBalance />} />
            <Route path="settings" element={<Settings />} />
            <Route path="logs" element={<Logs />} />
            <Route path="usage" element={<AdminUsage />} />
          </Route>
        </Route>
        <Route path="*" element={<Navigate to="/" replace />} />
      </Routes>
    </BrowserRouter>
  );
}

export default App;