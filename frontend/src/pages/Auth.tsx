import { useEffect, useState } from 'react';
import { Eye, EyeOff, Lock, ShieldCheck, User } from 'lucide-react';
import * as api from '../lib/api';
import { DEMO_CREDENTIALS } from '../lib/demoBackend';
import { errorText } from '../lib/format';
import { useApp } from '../state/store';
import { ThemeToggle } from '../components/ui';

type Mode = 'signin' | 'signup';

export function AuthPage() {
  const { signIn, demo, platform, toast } = useApp();
  const [needsSetup, setNeedsSetup] = useState<boolean | null>(null);
  const [mode, setMode] = useState<Mode | null>(null);
  const [username, setUsername] = useState(demo ? DEMO_CREDENTIALS.username : '');
  const [displayName, setDisplayName] = useState('');
  const [password, setPassword] = useState(demo ? DEMO_CREDENTIALS.password : '');
  const [confirm, setConfirm] = useState(demo ? DEMO_CREDENTIALS.password : '');
  const [show, setShow] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const activeMode: Mode = mode ?? (needsSetup ? 'signup' : 'signin');
  const isSignup = activeMode === 'signup';

  useEffect(() => {
    api.needsSetup().then(setNeedsSetup).catch((e) => {
      setNeedsSetup(false);
      setError(errorText(e));
    });
  }, []);

  const switchMode = (next: Mode) => {
    setMode(next);
    setError(null);
    setConfirm('');
    if (demo) {
      setUsername(next === 'signin' ? DEMO_CREDENTIALS.username : '');
      setPassword(next === 'signin' ? DEMO_CREDENTIALS.password : '');
      setDisplayName('');
    }
  };

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    setBusy(true);
    try {
      if (isSignup) {
        if (password !== confirm) throw { message: 'Passwords do not match.' };
        const res = await api.setupParent(username, displayName || username, password);
        await signIn(res.token, res.role, res.child_profile_id);
        toast(needsSetup ? 'Parent account created. Welcome to NexGuard.' : 'Account created. Welcome to NexGuard.');
      } else {
        const res = await api.login(username, password);
        await signIn(res.token, res.role, res.child_profile_id);
        toast('Signed in.');
      }
    } catch (err) {
      const msg = errorText(err);
      if (isSignup && /already set up/i.test(msg)) {
        setError('An account already exists on this PC. Switch to Sign in.');
      } else {
        setError(msg);
      }
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="flex min-h-screen items-center justify-center p-6">
      <div className="grid w-full max-w-5xl overflow-hidden rounded-3xl border border-white/[0.07] bg-ink-850/70 shadow-glow backdrop-blur-2xl lg:grid-cols-2">
        {/* Brand panel */}
        <div className="relative hidden flex-col justify-between overflow-hidden bg-gradient-to-br from-accent/20 via-ink-850 to-accent-violet/15 p-10 lg:flex">
          <div className="absolute -right-24 -top-24 h-72 w-72 rounded-full bg-accent/20 blur-3xl" />
          <div className="absolute -bottom-24 -left-16 h-72 w-72 rounded-full bg-accent-violet/20 blur-3xl" />
          <div className="relative">
            <div className="flex items-center gap-3">
              <div className="flex h-11 w-11 items-center justify-center rounded-2xl bg-gradient-to-br from-accent to-accent-violet shadow-glow">
                <ShieldCheck size={24} className="text-white" />
              </div>
              <div>
                <div className="text-xl font-semibold tracking-tight text-white">NexGuard</div>
                <div className="text-xs text-slate-400">Family protection for Windows</div>
              </div>
            </div>
            <h1 className="mt-12 text-3xl font-semibold leading-tight tracking-tight text-white">
              Calm, consistent screen-time protection at the operating-system level.
            </h1>
            <p className="mt-4 max-w-sm text-sm leading-relaxed text-slate-300">
              Limits, schedules, application rules and website filters are enforced by a Windows service, not by a timer in a window.
            </p>
          </div>
          <div className="relative space-y-3 text-sm text-slate-300">
            {['Per-child profiles and schedules', 'Homework Mode with break reminders', 'Tamper alerts and audit log', 'Remote parent dashboard over HTTPS'].map((t) => (
              <div key={t} className="flex items-center gap-2.5">
                <span className="h-1.5 w-1.5 rounded-full bg-accent-soft" /> {t}
              </div>
            ))}
          </div>
        </div>

        {/* Form panel */}
        <div className="p-8 sm:p-10">
          <div className="mb-8">
            <div className="mb-4 flex items-center justify-between gap-3">
              <div className="inline-flex items-center gap-2 rounded-full border border-white/10 bg-white/[0.04] px-3 py-1 text-[11px] font-semibold uppercase tracking-[0.16em] text-slate-300">
                <Lock size={12} /> {isSignup ? (needsSetup ? 'First-time setup' : 'Create account') : 'Parent sign in'}
              </div>
              <ThemeToggle />
            </div>
            <h2 className="text-2xl font-semibold tracking-tight text-white">
              {isSignup ? (needsSetup ? 'Create the parent account' : 'Create your parent account') : 'Welcome back'}
            </h2>
            <p className="mt-1 text-sm text-slate-400">
              {isSignup
                ? 'This account protects settings, approvals and the protection service.'
                : 'Sign in to manage your family.'}
            </p>
          </div>

          {demo && (
            <div className="mb-5 rounded-xl border border-accent/25 bg-accent/10 px-4 py-3 text-xs leading-relaxed text-accent-soft">
              <strong className="font-semibold">Preview mode.</strong> The interface runs on in-memory sample data in the browser.
              Windows enforcement is active only in the desktop build. Demo login: <span className="font-mono">parent / demo1234</span>.
            </div>
          )}

          {needsSetup === null ? (
            <div className="py-10 text-center text-sm text-slate-400">Checking setup…</div>
          ) : (
            <>
              <div role="tablist" aria-label="Sign in or sign up" className="mb-6 grid grid-cols-2 gap-1 rounded-xl border border-white/10 bg-white/[0.03] p-1">
                {(['signin', 'signup'] as Mode[]).map((m) => (
                  <button
                    key={m}
                    type="button"
                    role="tab"
                    aria-selected={activeMode === m}
                    onClick={() => switchMode(m)}
                    className={`rounded-lg px-3 py-2 text-sm font-semibold transition ${
                      activeMode === m
                        ? 'bg-gradient-to-r from-accent/30 to-accent-violet/20 text-white shadow-[inset_0_0_0_1px_rgba(122,162,255,0.3)]'
                        : 'text-slate-400 hover:text-slate-200'
                    }`}
                  >
                    {m === 'signin' ? 'Sign in' : 'Sign up'}
                  </button>
                ))}
              </div>

              <form onSubmit={submit} className="space-y-4">
                <div>
                  <label className="label">Username</label>
                  <div className="relative">
                    <User size={16} className="pointer-events-none absolute left-3.5 top-1/2 -translate-y-1/2 text-slate-500" />
                    <input className="field pl-10" value={username} onChange={(e) => setUsername(e.target.value)} autoFocus autoComplete="username" placeholder="parent" />
                  </div>
                </div>
                {isSignup && (
                  <div>
                    <label className="label">Display name</label>
                    <input className="field" value={displayName} onChange={(e) => setDisplayName(e.target.value)} placeholder="Your name" />
                  </div>
                )}
                <div>
                  <label className="label">Password</label>
                  <div className="relative">
                    <Lock size={16} className="pointer-events-none absolute left-3.5 top-1/2 -translate-y-1/2 text-slate-500" />
                    <input
                      className="field pl-10 pr-10"
                      type={show ? 'text' : 'password'}
                      value={password}
                      onChange={(e) => setPassword(e.target.value)}
                      autoComplete={isSignup ? 'new-password' : 'current-password'}
                      placeholder="••••••••"
                    />
                    <button type="button" onClick={() => setShow(!show)} className="absolute right-3 top-1/2 -translate-y-1/2 text-slate-500 hover:text-slate-200">
                      {show ? <EyeOff size={16} /> : <Eye size={16} />}
                    </button>
                  </div>
                  {isSignup && <p className="mt-1.5 text-xs text-slate-500">At least 8 characters, with at least one letter and one digit.</p>}
                </div>
                {isSignup && (
                  <div>
                    <label className="label">Confirm password</label>
                    <input className="field" type={show ? 'text' : 'password'} value={confirm} onChange={(e) => setConfirm(e.target.value)} autoComplete="new-password" />
                  </div>
                )}

                {error && <div className="rounded-xl border border-rose-400/25 bg-rose-500/10 px-4 py-2.5 text-sm text-rose-300">{error}</div>}

                <button type="submit" disabled={busy} className="btn-primary w-full">
                  {busy ? 'Please wait…' : isSignup ? 'Create account and continue' : 'Sign in'}
                </button>
              </form>
            </>
          )}

          <div className="mt-8 flex items-center justify-between text-[11px] text-slate-500">
            <span>NexGuard {platform?.app_version ?? '0.1.0'}</span>
            <span>{platform?.platform === 'windows' ? 'Windows enforcement available' : demo ? 'Browser preview' : 'Enforcement unavailable on this OS'}</span>
          </div>
        </div>
      </div>
    </div>
  );
}
