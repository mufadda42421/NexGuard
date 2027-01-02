import { useState } from 'react';
import { useApp } from './state/store';
import { AuthPage } from './pages/Auth';
import { Layout } from './components/Layout';
import { Toasts } from './components/ui';
import { OverviewPage } from './pages/Overview';
import { ScreenTimePage } from './pages/ScreenTime';
import { ApplicationsPage } from './pages/Applications';
import { WebsitesPage } from './pages/Websites';
import { SchedulesPage } from './pages/Schedules';
import { HomeworkPage } from './pages/Homework';
import { ReportsPage } from './pages/Reports';
import { DevicesPage } from './pages/Devices';
import { FamilyPage } from './pages/Family';
import { NotificationsPage } from './pages/Notifications';
import { SettingsPage } from './pages/Settings';
import { ChildHomePage } from './pages/ChildHome';

export type PageKey =
  | 'overview' | 'screentime' | 'apps' | 'websites' | 'schedules'
  | 'homework' | 'reports' | 'devices' | 'family' | 'notifications' | 'settings';

export default function App() {
  const { loading, token, role } = useApp();
  const [page, setPage] = useState<PageKey>('overview');

  if (loading) {
    return (
      <div className="flex min-h-screen items-center justify-center text-slate-400">
        <span className="animate-pulse-soft">Loading NexGuard…</span>
      </div>
    );
  }
  if (!token) return <><AuthPage /><Toasts /></>;
  if (role === 'child') return <><ChildHomePage /><Toasts /></>;

  const renderPage = () => {
    switch (page) {
      case 'overview': return <OverviewPage />;
      case 'screentime': return <ScreenTimePage />;
      case 'apps': return <ApplicationsPage />;
      case 'websites': return <WebsitesPage />;
      case 'schedules': return <SchedulesPage />;
      case 'homework': return <HomeworkPage />;
      case 'reports': return <ReportsPage />;
      case 'devices': return <DevicesPage />;
      case 'family': return <FamilyPage />;
      case 'notifications': return <NotificationsPage />;
      case 'settings': return <SettingsPage />;
      default: return <OverviewPage />;
    }
  };

  return (
    <>
      <Layout page={page} setPage={setPage}>{renderPage()}</Layout>
      <Toasts />
    </>
  );
}