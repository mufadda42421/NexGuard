import { useState } from 'react';
import * as api from '../lib/api';
import { useApp } from '../state/store';
import { useLoad } from '../components/ui';
import { GlassCard, Spinner, EmptyState } from '../components/ui';
import { minutesToText } from '../lib/format';

export function ReportsPage() {
  const { token } = useApp();
  const { data: children } = useLoad(() => api.listChildren(token!), [token]);
  const [selected, setSelected] = useState<number | null>(null);
  const sel = selected;
  const { data: report, loading } = useLoad(() => api.activityReport(token!, sel, 14), [token, sel]);
  if (loading) return <Spinner />;
  if (!children || children.length === 0) return <EmptyState title="No children yet" />;

  return (
    <div className="space-y-6">
      <div>
        <h1 className="section-title">Reports</h1>
        <p className="section-sub">Activity summary for the last 14 days.</p>
      </div>
      <div className="flex gap-2">
        <button onClick={() => setSelected(null)} className={`rounded-xl px-4 py-2 text-sm font-medium transition ${selected === null ? 'bg-accent/20 text-white' : 'bg-white/[0.04] text-slate-300 hover:bg-white/[0.08]'}`}>
          All
        </button>
        {children.map((c) => (
          <button key={c.child.id} onClick={() => setSelected(c.child.id)} className={`rounded-xl px-4 py-2 text-sm font-medium transition ${selected === c.child.id ? 'bg-accent/20 text-white' : 'bg-white/[0.04] text-slate-300 hover:bg-white/[0.08]'}`}>
            {c.child.name}
          </button>
        ))}
      </div>
      {report && (
        <div className="grid grid-cols-1 gap-4 sm:grid-cols-3">
          <GlassCard title="Total"><div className="text-2xl font-semibold text-white">{minutesToText(report.total_minutes)}</div></GlassCard>
          <GlassCard title="Educational"><div className="text-2xl font-semibold text-white">{minutesToText(report.educational_minutes)}</div></GlassCard>
          <GlassCard title="Blocked attempts"><div className="text-2xl font-semibold text-white">{report.blocked_app_attempts + report.blocked_web_attempts}</div></GlassCard>
        </div>
      )}
    </div>
  );
}