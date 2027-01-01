import { useState } from 'react';
import * as api from '../lib/api';
import { useApp } from '../state/store';
import { useLoad } from '../components/ui';
import { minutesToText } from '../lib/format';
import { GlassCard, Spinner, EmptyState } from '../components/ui';

export function ScreenTimePage() {
  const { token, toast } = useApp();
  const { data: children, loading } = useLoad(() => api.listChildren(token!), [token]);
  const [selected, setSelected] = useState<number | null>(null);
  const id = selected ?? (children && children[0]?.child.id) ?? null;
  const { data: limits } = useLoad(() => (id ? api.listLimits(token!, id) : Promise.resolve([])), [token, id]);
  if (loading) return <Spinner />;
  if (!children || children.length === 0) return <EmptyState title="No children yet" text="Add a child in the Family page." />;

  return (
    <div className="space-y-6">
      <div>
        <h1 className="section-title">Screen Time</h1>
        <p className="section-sub">Daily and weekly allowances per child.</p>
      </div>
      <div className="flex gap-2">
        {children.map((c) => (
          <button
            key={c.child.id}
            onClick={() => setSelected(c.child.id)}
            className={`rounded-xl px-4 py-2 text-sm font-medium transition ${id === c.child.id ? 'bg-accent/20 text-white' : 'bg-white/[0.04] text-slate-300 hover:bg-white/[0.08]'}`}
          >
            {c.child.name}
          </button>
        ))}
      </div>
      {id && (
        <GlassCard title="Limits" subtitle="Configured limits">
          <div className="space-y-2">
            {(limits ?? []).length === 0 && <p className="text-sm text-slate-400">No extra limits configured.</p>}
            {(limits ?? []).map((l) => (
              <div key={l.id} className="flex items-center justify-between rounded-xl border border-white/[0.06] bg-white/[0.02] px-4 py-2.5">
                <span className="text-sm text-white">{l.kind}{l.category ? ` · ${l.category}` : ''}</span>
                <span className="text-sm text-slate-300">{minutesToText(l.minutes)}</span>
              </div>
            ))}
          </div>
        </GlassCard>
      )}
    </div>
  );
}