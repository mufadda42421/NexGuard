import { useState } from 'react';
import * as api from '../lib/api';
import { useApp } from '../state/store';
import { useLoad } from '../components/ui';
import { GlassCard, Spinner, EmptyState } from '../components/ui';

export function HomeworkPage() {
  const { token } = useApp();
  const { data: children } = useLoad(() => api.listChildren(token!), [token]);
  const [selected, setSelected] = useState<number | null>(null);
  const sel = selected ?? (children && children[0]?.child.id) ?? null;
  const { data: profiles, loading } = useLoad(() => (sel ? api.listHomeworkProfiles(token!, sel) : Promise.resolve([])), [token, sel]);
  if (loading) return <Spinner />;
  if (!children || children.length === 0) return <EmptyState title="No children yet" />;

  return (
    <div className="space-y-6">
      <div>
        <h1 className="section-title">Homework Mode</h1>
        <p className="section-sub">Study profiles per child.</p>
      </div>
      <div className="flex gap-2">
        {children.map((c) => (
          <button key={c.child.id} onClick={() => setSelected(c.child.id)} className={`rounded-xl px-4 py-2 text-sm font-medium transition ${sel === c.child.id ? 'bg-accent/20 text-white' : 'bg-white/[0.04] text-slate-300 hover:bg-white/[0.08]'}`}>
            {c.child.name}
          </button>
        ))}
      </div>
      <GlassCard title="Profiles">
        {(profiles ?? []).length === 0 ? (
          <EmptyState title="No profiles" />
        ) : (
          <div className="space-y-2">
            {(profiles ?? []).map((p) => (
              <div key={p.id} className="rounded-xl border border-white/[0.06] bg-white/[0.02] px-4 py-3">
                <div className="text-sm font-medium text-white">{p.name}</div>
                <div className="text-xs text-slate-400">{p.duration_minutes} min · break every {p.break_interval_minutes} min</div>
              </div>
            ))}
          </div>
        )}
      </GlassCard>
    </div>
  );
}