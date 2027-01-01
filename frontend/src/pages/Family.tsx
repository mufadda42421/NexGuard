import * as api from '../lib/api';
import { useApp } from '../state/store';
import { useLoad } from '../components/ui';
import { GlassCard, Spinner, EmptyState, Avatar } from '../components/ui';

export function FamilyPage() {
  const { token } = useApp();
  const { data: children, loading } = useLoad(() => api.listChildren(token!), [token]);
  if (loading) return <Spinner />;
  if (!children || children.length === 0) return <EmptyState title="No children yet" />;

  return (
    <div className="space-y-6">
      <div>
        <h1 className="section-title">Family</h1>
        <p className="section-sub">Child profiles.</p>
      </div>
      <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
        {children.map((c) => (
          <GlassCard key={c.child.id} title={c.child.name} subtitle={c.child.birth_year ? `Born ${c.child.birth_year}` : undefined}>
            <div className="flex items-center gap-3">
              <Avatar name={c.child.name} avatar={c.child.avatar} />
              <div className="text-sm text-slate-300">
                Daily limit: {c.daily_limit_minutes} min · Weekly: {c.weekly_limit_minutes} min
              </div>
            </div>
          </GlassCard>
        ))}
      </div>
    </div>
  );
}