import { useState } from 'react';
import * as api from '../lib/api';
import { useApp } from '../state/store';
import { useLoad } from '../components/ui';
import { daysToText, hhmm } from '../lib/format';
import { GlassCard, Spinner, EmptyState } from '../components/ui';

export function SchedulesPage() {
  const { token } = useApp();
  const { data: children } = useLoad(() => api.listChildren(token!), [token]);
  const [selected, setSelected] = useState<number | null>(null);
  const sel = selected ?? (children && children[0]?.child.id) ?? null;
  const { data: schedules, loading } = useLoad(() => (sel ? api.listSchedules(token!, sel) : Promise.resolve([])), [token, sel]);
  if (loading) return <Spinner />;
  if (!children || children.length === 0) return <EmptyState title="No children yet" />;

  return (
    <div className="space-y-6">
      <div>
        <h1 className="section-title">Schedules</h1>
        <p className="section-sub">Time-based rules per child.</p>
      </div>
      <div className="flex gap-2">
        {children.map((c) => (
          <button key={c.child.id} onClick={() => setSelected(c.child.id)} className={`rounded-xl px-4 py-2 text-sm font-medium transition ${sel === c.child.id ? 'bg-accent/20 text-white' : 'bg-white/[0.04] text-slate-300 hover:bg-white/[0.08]'}`}>
            {c.child.name}
          </button>
        ))}
      </div>
      <GlassCard title="Schedules">
        {(schedules ?? []).length === 0 ? (
          <EmptyState title="No schedules" />
        ) : (
          <div className="space-y-2">
            {(schedules ?? []).map((s) => (
              <div key={s.id} className="flex items-center justify-between rounded-xl border border-white/[0.06] bg-white/[0.02] px-4 py-2.5">
                <div>
                  <div className="text-sm font-medium text-white">{s.name}</div>
                  <div className="text-xs text-slate-400">{daysToText(s.days_mask)} · {hhmm(s.start_min)}–{hhmm(s.end_min)}</div>
                </div>
                <span className="text-xs text-slate-300">{s.kind}</span>
              </div>
            ))}
          </div>
        )}
      </GlassCard>
    </div>
  );
}