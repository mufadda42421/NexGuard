import { useCallback, useEffect, useRef, useState } from 'react';
import type { ReactNode } from 'react';
import { AlertTriangle, CheckCircle2, Info, Loader2, Moon, Sun, X } from 'lucide-react';
import { applyTheme, getStoredTheme } from '../lib/theme';
import type { Theme } from '../lib/theme';
import { useApp } from '../state/store';
import { errorText } from '../lib/format';

export function GlassCard({ children, className = '', title, subtitle, action }: {
  children?: ReactNode; className?: string; title?: string; subtitle?: string; action?: ReactNode;
}) {
  return (
    <section className={`glass animate-fade-up p-5 ${className}`}>
      {(title || action) && (
        <header className="mb-4 flex items-start justify-between gap-3">
          <div>
            {title && <h3 className="text-[15px] font-semibold tracking-tight text-white">{title}</h3>}
            {subtitle && <p className="mt-0.5 text-xs text-slate-400">{subtitle}</p>}
          </div>
          {action}
        </header>
      )}
      {children}
    </section>
  );
}

export function StatCard({ label, value, hint, icon, tone = 'accent' }: {
  label: string; value: string; hint?: string; icon?: ReactNode; tone?: 'accent' | 'violet' | 'mint' | 'amber' | 'rose';
}) {
  const tones: Record<string, string> = {
    accent: 'from-accent/25 to-accent/5 text-accent-soft',
    violet: 'from-accent-violet/25 to-accent-violet/5 text-violet-300',
    mint: 'from-emerald-400/20 to-emerald-400/5 text-emerald-300',
    amber: 'from-amber-400/20 to-amber-400/5 text-amber-300',
    rose: 'from-rose-400/20 to-rose-400/5 text-rose-300',
  };
  return (
    <div className="glass animate-fade-up flex items-center gap-4 p-4">
      {icon && (
        <div className={`flex h-11 w-11 shrink-0 items-center justify-center rounded-xl bg-gradient-to-br ${tones[tone]}`}>
          {icon}
        </div>
      )}
      <div className="min-w-0">
        <div className="text-[11px] font-semibold uppercase tracking-[0.14em] text-slate-400">{label}</div>
        <div className="mt-0.5 truncate text-2xl font-semibold tracking-tight text-white">{value}</div>
        {hint && <div className="mt-0.5 truncate text-xs text-slate-400">{hint}</div>}
      </div>
    </div>
  );
}

export function Toggle({ checked, onChange, disabled = false, label }: {
  checked: boolean; onChange: (v: boolean) => void; disabled?: boolean; label?: string;
}) {
  return (
    <button
      type="button"
      aria-label={label}
      disabled={disabled}
      onClick={() => onChange(!checked)}
      className={`relative h-6 w-11 shrink-0 rounded-full transition ${checked ? 'bg-gradient-to-r from-accent to-accent-violet' : 'bg-white/10'} ${disabled ? 'opacity-50' : ''}`}
    >
      <span className={`absolute top-0.5 h-5 w-5 rounded-full bg-[#ffffff] shadow transition-all ${checked ? 'left-[22px]' : 'left-0.5'}`} />
    </button>
  );
}

export function Badge({ children, tone = 'slate' }: { children: ReactNode; tone?: 'slate' | 'green' | 'amber' | 'rose' | 'violet' | 'blue' }) {
  const tones: Record<string, string> = {
    slate: 'border-white/10 bg-white/[0.05] text-slate-300',
    green: 'border-emerald-400/25 bg-emerald-400/10 text-emerald-300',
    amber: 'border-amber-400/25 bg-amber-400/10 text-amber-300',
    rose: 'border-rose-400/25 bg-rose-400/10 text-rose-300',
    violet: 'border-violet-400/25 bg-violet-400/10 text-violet-300',
    blue: 'border-accent/30 bg-accent/10 text-accent-soft',
  };
  return (
    <span className={`inline-flex items-center gap-1 rounded-full border px-2 py-0.5 text-[11px] font-medium ${tones[tone]}`}>
      {children}
    </span>
  );
}

export function ProgressBar({ value, max, tone = 'accent' }: { value: number; max: number; tone?: 'accent' | 'amber' | 'rose' | 'mint' }) {
  const pct = max > 0 ? Math.min(100, Math.round((value / max) * 100)) : 0;
  const tones: Record<string, string> = {
    accent: 'from-accent to-accent-violet',
    amber: 'from-amber-400 to-orange-400',
    rose: 'from-rose-500 to-rose-400',
    mint: 'from-emerald-400 to-teal-400',
  };
  return (
    <div className="h-2 w-full overflow-hidden rounded-full bg-white/[0.07]">
      <div className={`h-full rounded-full bg-gradient-to-r ${tones[tone]} transition-all duration-700`} style={{ width: `${pct}%` }} />
    </div>
  );
}

export function Avatar({ name, avatar = 'shield', size = 'md' }: { name: string; avatar?: string; size?: 'sm' | 'md' | 'lg' }) {
  const emoji: Record<string, string> = { shield: '🛡️', star: '⭐', rocket: '🚀', fox: '🦊', owl: '🦉', bear: '🐻', panda: '🐼', lion: '🦁' };
  const sizes = { sm: 'h-8 w-8 text-base', md: 'h-10 w-10 text-lg', lg: 'h-14 w-14 text-2xl' };
  return (
    <div className={`flex ${sizes[size]} shrink-0 items-center justify-center rounded-2xl border border-white/10 bg-gradient-to-br from-accent/25 to-accent-violet/20`}>
      <span>{emoji[avatar] ?? '🛡️'}</span>
    </div>
  );
}

export function Modal({ open, onClose, title, children, width = 'max-w-lg' }: {
  open: boolean; onClose: () => void; title: string; children: ReactNode; width?: string;
}) {
  if (!open) return null;
  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center p-4">
      <div className="absolute inset-0 bg-ink-950/75 backdrop-blur-sm" onClick={onClose} />
      <div className={`glass-strong relative z-10 max-h-[88vh] w-full ${width} animate-fade-up overflow-y-auto p-6`}>
        <div className="mb-5 flex items-center justify-between">
          <h3 className="text-lg font-semibold tracking-tight text-white">{title}</h3>
          <button onClick={onClose} className="rounded-lg p-1.5 text-slate-400 transition hover:bg-white/10 hover:text-white">
            <X size={18} />
          </button>
        </div>
        {children}
      </div>
    </div>
  );
}

export function EmptyState({ icon, title, text }: { icon?: ReactNode; title: string; text?: string }) {
  return (
    <div className="flex flex-col items-center justify-center gap-2 rounded-xl border border-dashed border-white/10 px-6 py-10 text-center">
      {icon && <div className="mb-1 text-slate-500">{icon}</div>}
      <div className="text-sm font-medium text-slate-200">{title}</div>
      {text && <div className="max-w-sm text-xs text-slate-400">{text}</div>}
    </div>
  );
}

export function Spinner({ label }: { label?: string }) {
  return (
    <div className="flex items-center justify-center gap-2 py-8 text-sm text-slate-400">
      <Loader2 size={16} className="animate-spin" /> {label ?? 'Loading…'}
    </div>
  );
}

export function Segmented<T extends string>({ value, options, onChange }: {
  value: T; options: { value: T; label: string }[]; onChange: (v: T) => void;
}) {
  return (
    <div className="inline-flex rounded-xl border border-white/10 bg-white/[0.03] p-1">
      {options.map((o) => (
        <button
          key={o.value}
          type="button"
          onClick={() => onChange(o.value)}
          className={`rounded-lg px-3 py-1.5 text-xs font-semibold transition ${value === o.value ? 'bg-gradient-to-r from-accent/30 to-accent-violet/20 text-white shadow-[inset_0_0_0_1px_rgba(122,162,255,0.3)]' : 'text-slate-400 hover:text-slate-200'}`}
        >
          {o.label}
        </button>
      ))}
    </div>
  );
}

export function ThemeToggle({ className = '' }: { className?: string }) {
  const [theme, setTheme] = useState<Theme>(() => getStoredTheme());
  const toggle = () => {
    const next: Theme = theme === 'dark' ? 'light' : 'dark';
    setTheme(next);
    applyTheme(next);
  };
  return (
    <button
      type="button"
      onClick={toggle}
      title={theme === 'dark' ? 'Switch to light theme' : 'Switch to dark theme'}
      aria-label={theme === 'dark' ? 'Switch to light theme' : 'Switch to dark theme'}
      className={`inline-flex items-center gap-2 rounded-xl border border-white/10 bg-white/[0.04] px-3 py-2 text-xs font-medium text-slate-300 transition hover:bg-white/[0.08] hover:text-white ${className}`}
    >
      {theme === 'dark' ? <Sun size={14} /> : <Moon size={14} />}
      <span>{theme === 'dark' ? 'Light theme' : 'Dark theme'}</span>
    </button>
  );
}

export function Toasts() {
  const { toasts, dismissToast } = useApp();
  return (
    <div className="pointer-events-none fixed bottom-5 right-5 z-[60] flex w-80 flex-col gap-2">
      {toasts.map((t) => (
        <div key={t.id} className="glass-strong pointer-events-auto flex items-start gap-2.5 px-4 py-3 text-sm animate-fade-up">
          {t.kind === 'success' && <CheckCircle2 size={17} className="mt-0.5 shrink-0 text-emerald-400" />}
          {t.kind === 'error' && <AlertTriangle size={17} className="mt-0.5 shrink-0 text-rose-400" />}
          {t.kind === 'info' && <Info size={17} className="mt-0.5 shrink-0 text-accent-soft" />}
          <span className="flex-1 text-slate-100">{t.text}</span>
          <button onClick={() => dismissToast(t.id)} className="text-slate-500 hover:text-white"><X size={15} /></button>
        </div>
      ))}
    </div>
  );
}

/** Load data for a page with error handling and optional polling. */
export function useLoad<T>(loader: () => Promise<T>, deps: unknown[], pollMs?: number) {
  const [data, setData] = useState<T | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const loaderRef = useRef(loader);
  loaderRef.current = loader;

  const reload = useCallback(async (quiet = false) => {
    if (!quiet) setLoading(true);
    try {
      const result = await loaderRef.current();
      setData(result);
      setError(null);
    } catch (e) {
      setError(errorText(e));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    reload();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, deps);

  useEffect(() => {
    if (!pollMs) return;
    const id = window.setInterval(() => reload(true), pollMs);
    return () => window.clearInterval(id);
  }, [pollMs, reload]);

  return { data, error, loading, reload, setData };
}
