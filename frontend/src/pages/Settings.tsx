import * as api from '../lib/api';
import { useApp } from '../state/store';
import { useLoad } from '../components/ui';
import { GlassCard, Spinner } from '../components/ui';

export function SettingsPage() {
  const { token } = useApp();
  const { data: settings, loading } = useLoad(() => api.listSettings(token!), [token]);
  if (loading) return <Spinner />;
  return (
    <div className="space-y-6">
      <div>
        <h1 className="section-title">Settings</h1>
        <p className="section-sub">Family and protection settings.</p>
      </div>
      <GlassCard title="Configuration">
        <div className="space-y-2">
          {(settings ?? []).map(([k, v]) => (
            <div key={k} className="flex items-center justify-between rounded-xl border border-white/[0.06] bg-white/[0.02] px-4 py-2.5">
              <span className="text-sm text-white">{k}</span>
              <span className="text-sm text-slate-300">{v}</span>
            </div>
          ))}
        </div>
      </GlassCard>
    </div>
  );
}