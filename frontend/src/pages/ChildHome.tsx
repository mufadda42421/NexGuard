import * as api from '../lib/api';
import { useApp } from '../state/store';
import { useLoad } from '../components/ui';
import { GlassCard, Spinner } from '../components/ui';
import { minutesToText } from '../lib/format';

export function ChildHomePage() {
  const { token } = useApp();
  const { data, loading } = useLoad(() => api.childHome(token!), [token]);
  if (loading) return <Spinner />;
  if (!data) return null;
  const s = data.status;
  return (
    <div className="min-h-screen p-6">
      <div className="mx-auto max-w-3xl space-y-6">
        <div>
          <h1 className="section-title">Hi, {s.child.name}</h1>
          <p className="section-sub">Your screen time today.</p>
        </div>
        <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
          <GlassCard title="Remaining today"><div className="text-2xl font-semibold text-white">{minutesToText(s.remaining_today_minutes)}</div></GlassCard>
          <GlassCard title="Used today"><div className="text-2xl font-semibold text-white">{minutesToText(s.used_today_minutes)}</div></GlassCard>
        </div>
        {data.blocked_websites.length > 0 && (
          <GlassCard title="Blocked websites">
            <div className="flex flex-wrap gap-2">
              {data.blocked_websites.map((w) => <span key={w} className="chip">{w}</span>)}
            </div>
          </GlassCard>
        )}
      </div>
    </div>
  );
}