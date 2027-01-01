import * as api from '../lib/api';
import { useApp } from '../state/store';
import { useLoad } from '../components/ui';
import { GlassCard, Spinner, EmptyState } from '../components/ui';

export function ApplicationsPage() {
  const { token } = useApp();
  const { data: apps, loading } = useLoad(() => api.listApps(token!), [token]);
  if (loading) return <Spinner />;
  if (!apps || apps.length === 0) return <EmptyState title="No applications" text="Refresh to discover installed apps." />;

  return (
    <div className="space-y-6">
      <div className="flex items-center justify-between">
        <div>
          <h1 className="section-title">Applications</h1>
          <p className="section-sub">Discovered apps and categories.</p>
        </div>
      </div>
      <GlassCard>
        <div className="overflow-x-auto">
          <table className="w-full text-sm">
            <thead>
              <tr className="text-left text-[11px] uppercase tracking-wider text-slate-400">
                <th className="pb-3">Name</th>
                <th className="pb-3">Category</th>
                <th className="pb-3">Publisher</th>
                <th className="pb-3">System</th>
              </tr>
            </thead>
            <tbody>
              {apps.map((a) => (
                <tr key={a.id} className="border-t border-white/[0.05]">
                  <td className="py-2.5 text-white">{a.name}</td>
                  <td className="py-2.5 text-slate-300">{a.category}</td>
                  <td className="py-2.5 text-slate-400">{a.publisher ?? '—'}</td>
                  <td className="py-2.5 text-slate-400">{a.is_system ? 'Yes' : 'No'}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </GlassCard>
    </div>
  );
}