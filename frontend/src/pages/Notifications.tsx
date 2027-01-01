import * as api from '../lib/api';
import { useApp } from '../state/store';
import { useLoad } from '../components/ui';
import { GlassCard, Spinner, EmptyState } from '../components/ui';
import { relativeTime } from '../lib/format';

export function NotificationsPage() {
  const { token } = useApp();
  const { data: notes, loading, reload } = useLoad(() => api.listNotifications(token!, 50, null), [token]);
  if (loading) return <Spinner />;
  if (!notes || notes.length === 0) return <EmptyState title="No notifications" />;

  return (
    <div className="space-y-6">
      <div className="flex items-center justify-between">
        <div>
          <h1 className="section-title">Notifications</h1>
          <p className="section-sub">Recent alerts.</p>
        </div>
        <button onClick={() => { api.markAllNotificationsRead(token!).then(() => reload()); }} className="btn-ghost text-xs">Mark all read</button>
      </div>
      <div className="space-y-2">
        {notes.map((n) => (
          <GlassCard key={n.id} title={n.title} subtitle={relativeTime(n.created_at)}>
            <p className="text-sm text-slate-300">{n.body}</p>
          </GlassCard>
        ))}
      </div>
    </div>
  );
}