import { useState } from 'react';
import { UserPlus } from 'lucide-react';
import * as api from '../lib/api';
import { useApp } from '../state/store';
import { useLoad } from '../components/ui';
import { GlassCard, Spinner, EmptyState, Avatar, Modal, Badge, Toggle } from '../components/ui';
import { errorText } from '../lib/format';

const AVATARS = ['shield', 'star', 'rocket', 'fox', 'owl', 'bear', 'panda', 'lion'];

interface ChildForm {
  name: string;
  birthYear: string;
  avatar: string;
  dailyLimitMinutes: string;
  weeklyLimitMinutes: string;
  bedtimeEnabled: boolean;
  bedtimeStart: string;
  bedtimeEnd: string;
  windDownMinutes: string;
}

const emptyForm = (): ChildForm => ({
  name: '', birthYear: '', avatar: 'shield',
  dailyLimitMinutes: '120', weeklyLimitMinutes: '720',
  bedtimeEnabled: false, bedtimeStart: '21:00', bedtimeEnd: '07:00', windDownMinutes: '30',
});

export function FamilyPage() {
  const { token, toast } = useApp();
  const { data: children, loading, reload } = useLoad(() => api.listChildren(token!), [token]);
  const [open, setOpen] = useState(false);
  const [form, setForm] = useState<ChildForm>(emptyForm);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const set = <K extends keyof ChildForm>(key: K, value: ChildForm[K]) =>
    setForm((f) => ({ ...f, [key]: value }));

  const openAdd = () => {
    setForm(emptyForm());
    setError(null);
    setOpen(true);
  };

  const submit = async () => {
    const name = form.name.trim();
    if (!name) { setError('Enter a name for the child.'); return; }
    const daily = Number(form.dailyLimitMinutes);
    const weekly = Number(form.weeklyLimitMinutes);
    const windDown = Number(form.windDownMinutes);
    if (!Number.isFinite(daily) || daily < 0 || daily > 1440) { setError('Daily limit must be between 0 and 1440 minutes.'); return; }
    if (!Number.isFinite(weekly) || weekly < 0 || weekly > 10080) { setError('Weekly limit must be between 0 and 10080 minutes.'); return; }
    if (!Number.isFinite(windDown) || windDown < 0 || windDown > 180) { setError('Wind-down must be between 0 and 180 minutes.'); return; }
    let birthYear: number | null = null;
    if (form.birthYear.trim() !== '') {
      birthYear = Number(form.birthYear);
      if (!Number.isInteger(birthYear) || birthYear < 1990 || birthYear > 2035) {
        setError('Birth year must be between 1990 and 2035.'); return;
      }
    }
    setSaving(true);
    setError(null);
    try {
      await api.createChild(token!, {
        name, birthYear, avatar: form.avatar,
        dailyLimitMinutes: Math.round(daily), weeklyLimitMinutes: Math.round(weekly),
        bedtimeStart: form.bedtimeEnabled ? form.bedtimeStart : null,
        bedtimeEnd: form.bedtimeEnabled ? form.bedtimeEnd : null,
        windDownMinutes: Math.round(windDown),
      });
      setOpen(false);
      toast(`Child "${name}" added.`);
      await reload(true);
    } catch (e) {
      setError(errorText(e));
    } finally {
      setSaving(false);
    }
  };

  if (loading) return <Spinner />;

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-end justify-between gap-3">
        <div>
          <h1 className="section-title">Family</h1>
          <p className="section-sub">Child profiles.</p>
        </div>
        <button type="button" onClick={openAdd} className="btn-primary text-sm">
          <UserPlus size={16} /> Add child
        </button>
      </div>

      {!children || children.length === 0 ? (
        <EmptyState
          title="No children yet"
          text="Use the Add child button to create the first child profile."
        />
      ) : (
        <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
          {children.map((c) => (
            <GlassCard
              key={c.child.id}
              title={c.child.name}
              subtitle={c.child.birth_year ? `Born ${c.child.birth_year}` : undefined}
              action={c.protection_active ? <Badge tone="green">Protected</Badge> : <Badge tone="amber">Not protected</Badge>}
            >
              <div className="flex items-center gap-3">
                <Avatar name={c.child.name} avatar={c.child.avatar} />
                <div className="space-y-1 text-sm text-slate-300">
                  <div>Daily limit: {c.daily_limit_minutes} min · Weekly: {c.weekly_limit_minutes} min</div>
                  <div className="text-xs text-slate-400">
                    {c.child.bedtime_start && c.child.bedtime_end
                      ? `Bedtime: ${c.child.bedtime_start}–${c.child.bedtime_end}`
                      : 'No bedtime set'}
                  </div>
                </div>
              </div>
            </GlassCard>
          ))}
        </div>
      )}

      <Modal open={open} onClose={() => setOpen(false)} title="Add child" width="max-w-xl">
        <div className="space-y-4">
          <div>
            <label className="label" htmlFor="child-name">Name</label>
            <input
              id="child-name"
              className="field"
              value={form.name}
              onChange={(e) => set('name', e.target.value)}
              placeholder="e.g. Alex"
              autoFocus
            />
          </div>

          <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
            <div>
              <label className="label" htmlFor="child-birth-year">Birth year (optional)</label>
              <input
                id="child-birth-year"
                className="field"
                inputMode="numeric"
                value={form.birthYear}
                onChange={(e) => set('birthYear', e.target.value)}
                placeholder="e.g. 2016"
              />
            </div>
            <div>
              <label className="label" htmlFor="child-daily">Daily limit (minutes)</label>
              <input
                id="child-daily"
                className="field"
                inputMode="numeric"
                value={form.dailyLimitMinutes}
                onChange={(e) => set('dailyLimitMinutes', e.target.value)}
              />
            </div>
          </div>

          <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
            <div>
              <label className="label" htmlFor="child-weekly">Weekly limit (minutes)</label>
              <input
                id="child-weekly"
                className="field"
                inputMode="numeric"
                value={form.weeklyLimitMinutes}
                onChange={(e) => set('weeklyLimitMinutes', e.target.value)}
              />
            </div>
            <div>
              <label className="label" htmlFor="child-wind-down">Wind-down (minutes)</label>
              <input
                id="child-wind-down"
                className="field"
                inputMode="numeric"
                value={form.windDownMinutes}
                onChange={(e) => set('windDownMinutes', e.target.value)}
              />
            </div>
          </div>

          <div>
            <span className="label">Avatar</span>
            <div className="flex flex-wrap gap-2">
              {AVATARS.map((a) => (
                <button
                  key={a}
                  type="button"
                  onClick={() => set('avatar', a)}
                  aria-label={`Avatar ${a}`}
                  className={`rounded-xl p-1 transition ${form.avatar === a ? 'ring-2 ring-accent' : 'opacity-70 hover:opacity-100'}`}
                >
                  <Avatar name={a} avatar={a} size="sm" />
                </button>
              ))}
            </div>
          </div>

          <div className="rounded-xl border border-white/[0.06] bg-white/[0.02] p-4">
            <div className="flex items-center justify-between">
              <div>
                <div className="text-sm font-medium text-white">Bedtime</div>
                <div className="text-xs text-slate-400">Block the device during these hours.</div>
              </div>
              <Toggle
                checked={form.bedtimeEnabled}
                onChange={(v) => set('bedtimeEnabled', v)}
                label="Enable bedtime"
              />
            </div>
            {form.bedtimeEnabled && (
              <div className="mt-3 grid grid-cols-2 gap-4">
                <div>
                  <label className="label" htmlFor="child-bed-start">Start</label>
                  <input
                    id="child-bed-start"
                    type="time"
                    className="field"
                    value={form.bedtimeStart}
                    onChange={(e) => set('bedtimeStart', e.target.value)}
                  />
                </div>
                <div>
                  <label className="label" htmlFor="child-bed-end">End</label>
                  <input
                    id="child-bed-end"
                    type="time"
                    className="field"
                    value={form.bedtimeEnd}
                    onChange={(e) => set('bedtimeEnd', e.target.value)}
                  />
                </div>
              </div>
            )}
          </div>

          {error && (
            <div className="rounded-xl border border-rose-500/30 bg-rose-500/10 px-3.5 py-2.5 text-sm text-rose-300">
              {error}
            </div>
          )}

          <div className="flex justify-end gap-2 pt-1">
            <button type="button" onClick={() => setOpen(false)} className="btn-ghost text-sm" disabled={saving}>
              Cancel
            </button>
            <button type="button" onClick={submit} className="btn-primary text-sm" disabled={saving}>
              {saving ? 'Saving…' : 'Add child'}
            </button>
          </div>
        </div>
      </Modal>
    </div>
  );
}
