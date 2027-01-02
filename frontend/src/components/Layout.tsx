import { LogOut, ShieldCheck } from 'lucide-react';
import { useApp } from '../state/store';
import { ThemeToggle } from './ui';
import type { PageKey } from '../App';
import type { ReactNode } from 'react';

const NAV: { key: PageKey; label: string; icon: string }[] = [
  { key: 'overview', label: 'Overview', icon: '📊' },
  { key: 'screentime', label: 'Screen Time', icon: '⏱️' },
  { key: 'apps', label: 'Applications', icon: '🧩' },
  { key: 'websites', label: 'Websites', icon: '🌐' },
  { key: 'schedules', label: 'Schedules', icon: '📅' },
  { key: 'homework', label: 'Homework', icon: '📚' },
  { key: 'reports', label: 'Reports', icon: '📈' },
  { key: 'devices', label: 'Devices', icon: '💻' },
  { key: 'family', label: 'Family', icon: '👨‍👩‍👧' },
  { key: 'notifications', label: 'Notifications', icon: '🔔' },
  { key: 'settings', label: 'Settings', icon: '⚙️' },
];

export function Layout({ page, setPage, children }: { page: PageKey; setPage: (p: PageKey) => void; children: ReactNode }) {
  const { displayName, demo, signOut } = useApp();
  return (
    <div className="flex h-screen">
      <aside className="flex w-64 shrink-0 flex-col border-r border-white/[0.06] bg-ink-900/60 backdrop-blur-xl">
        <div className="flex items-center gap-3 px-5 py-5">
          <div className="flex h-10 w-10 items-center justify-center rounded-xl bg-gradient-to-br from-accent to-accent-violet shadow-glow">
            <ShieldCheck size={22} className="text-white" />
          </div>
          <div>
            <div className="text-sm font-semibold text-white">NexGuard</div>
            <div className="text-[11px] text-slate-400">{demo ? 'Preview data' : 'Parent console'}</div>
          </div>
        </div>
        <nav className="flex-1 space-y-1 overflow-y-auto px-3 py-2">
          {NAV.map((n) => (
            <button
              key={n.key}
              onClick={() => setPage(n.key)}
              className={`nav-item w-full ${page === n.key ? 'nav-item-active' : ''}`}
            >
              <span className="w-5 text-center">{n.icon}</span>
              <span>{n.label}</span>
            </button>
          ))}
        </nav>
        <div className="border-t border-white/[0.06] p-4">
          <div className="mb-3 flex items-center gap-3">
            <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-white/[0.06] text-sm font-semibold text-white">
              {displayName.charAt(0).toUpperCase() || 'P'}
            </div>
            <div className="min-w-0">
              <div className="truncate text-sm font-medium text-white">{displayName || 'Parent'}</div>
              <div className="text-[11px] text-slate-400">Parent account</div>
            </div>
          </div>
          <ThemeToggle className="mb-2 w-full justify-center" />
          <button onClick={signOut} className="btn-ghost w-full text-xs">
            <LogOut size={14} /> Sign out
          </button>
        </div>
      </aside>
      <main className="flex-1 overflow-y-auto">
        <div className="mx-auto max-w-7xl p-6">{children}</div>
      </main>
    </div>
  );
}