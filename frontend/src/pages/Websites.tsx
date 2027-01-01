import { useState } from 'react';
import * as api from '../lib/api';
import { useApp } from '../state/store';
import { useLoad } from '../components/ui';
import { GlassCard, Spinner, EmptyState } from '../components/ui';

export function WebsitesPage() {
  const { token } = useApp();
  const { data: children } = useLoad(() => api.listChildren(token!), [token]);
  const [selected, setSelected] = useState<number | null>(null);
  const id = selected ?? (children && children[0]?.child.id) ?? null;
  const { data: rules, loading } = useLoad(() => (id ? api.listWebsiteRules(token!, id) : Promise.resolve([])), [token, id]);
  if (loading) return <Spinner />;
  if (!children || children.length === 0) return <EmptyState title="No children yet" />;

  return (
    <div className="space-y-6">
      <div>
        <h1 className="section-title">Websites</h1>
        <p className="section-sub">Block and allow rules per child.</p>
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
      <GlassCard title="Rules">
        {(rules ?? []).length === 0 ? (
          <EmptyState title="No rules yet" />
        ) : (
          <div className="space-y-2">
            {(rules ?? []).map((r) => (
              <div key={r.id} className="flex items-center justify-between rounded-xl border border-white/[0.06] bg-white/[0.02] px-4 py-2.5">
                <span className="text-sm text-white">{r.pattern}</span>
                <span className={`text-xs font-medium ${r.kind === 'block' ? 'text-rose-300' : 'text-emerald-300'}`}>{r.kind}</span>
              </div>
            ))}
          </div>
        )}
      </GlassCard>
    </div>
  );
}