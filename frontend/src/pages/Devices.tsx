import * as api from '../lib/api';
import { useApp } from '../state/store';
import { useLoad } from '../components/ui';
import { GlassCard, Spinner } from '../components/ui';
import { relativeTime } from '../lib/format';

export function DevicesPage() {
  const { token } = useApp();
  const { data: devices, loading } = useLoad(() => api.listDevices(token!), [token]);
  if (loading) return <Spinner />;
  return (
    <div className="space-y-6">
      <div>
        <h1 className="section-title">Devices</h1>
        <p className="section-sub">Registered PCs and protection status.</p>
      </div>
      <div className="space-y-3">
        {(devices ?? []).map((d) => (
          <GlassCard key={d.id} title={d.name} subtitle={d.os_version ?? undefined}>
            <div className="grid grid-cols-2 gap-3 text-sm">
              <div className="text-slate-400">Protection</div>
              <div className="text-white">{d.protection_enabled ? 'Enabled' : 'Disabled'}</div>
              <div className="text-slate-400">Service</div>
              <div className="text-white">{d.service_running ? 'Running' : 'Not running'}</div>
              <div className="text-slate-400">Last seen</div>
              <div className="text-white">{relativeTime(d.last_seen_at)}</div>
            </div>
          </GlassCard>
        ))}
      </div>
    </div>
  );
}