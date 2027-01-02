import { ShieldCheck, Users, Clock, AlertTriangle } from 'lucide-react';
import * as api from '../lib/api';
import { useApp } from '../state/store';
import { useLoad } from '../components/ui';
import { minutesToText } from '../lib/format';
import { GlassCard, StatCard, Spinner } from '../components/ui';

export function OverviewPage() {
  const { token, toast } = useApp();
  const { data, loading, error } = useLoad(() => api.familySummary(token!), [token]);
  if (loading) return <Spinner label="Loading overview…" />;
  if (error || !data) return <div className="text-rose-300">{error ?? 'No data'}</div>;

  return (
    <div className="space-y-6">
      <div>
        <h1 className="section-title">Overview</h1>
        <p className="section-sub">Family protection at a glance.</p>
      </div>
      <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 xl:grid-cols-4">
        <StatCard label="Children" value={String(data.children.length)} icon={<Users size={20} />} />
        <StatCard label="Used today" value={minutesToText(data.total_used_today_minutes)} icon={<Clock size={20} />} tone="violet" />
        <StatCard label="Pending requests" value={String(data.pending_requests)} icon={<AlertTriangle size={20} />} tone="amber" />
        <StatCard label="Protection" value={data.protection_active ? 'Active' : 'Off'} icon={<ShieldCheck size={20} />} tone={data.protection_active ? 'mint' : 'rose'} />
      </div>
      <GlassCard title="Children" subtitle="Status for each child">
        <div className="space-y-3">
          {data.children.map((c) => (
            <div key={c.child.id} className="flex items-center justify-between rounded-xl border border-white/[0.06] bg-white/[0.02] px-4 py-3">
              <div className="flex items-center gap-3">
                <span className="text-2xl">{c.child.avatar === 'rocket' ? '🚀' : '🛡️'}</span>
                <div>
                  <div className="text-sm font-medium text-white">{c.child.name}</div>
                  <div className="text-xs text-slate-400">{minutesToText(c.used_today_minutes)} of {minutesToText(c.daily_limit_minutes)} used</div>
                </div>
              </div>
              <div className="text-right">
                <div className="text-sm font-semibold text-white">{minutesToText(c.remaining_today_minutes)}</div>
                <div className="text-xs text-slate-400">remaining</div>
              </div>
            </div>
          ))}
        </div>
      </GlassCard>
    </div>
  );
}