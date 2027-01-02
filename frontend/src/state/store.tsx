import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState } from 'react';
import type { ReactNode } from 'react';
import * as api from '../lib/api';
import type { PlatformInfo, Role } from '../lib/types';

const TOKEN_KEY = 'nexguard.token';

export interface Toast {
  id: number;
  kind: 'success' | 'error' | 'info';
  text: string;
}

interface AppContextValue {
  loading: boolean;
  token: string | null;
  role: Role | null;
  displayName: string;
  childProfileId: number | null;
  platform: PlatformInfo | null;
  demo: boolean;
  toasts: Toast[];
  toast: (text: string, kind?: Toast['kind']) => void;
  dismissToast: (id: number) => void;
  signIn: (token: string, role: Role, childProfileId: number | null) => Promise<void>;
  signOut: () => Promise<void>;
}

const AppContext = createContext<AppContextValue | null>(null);

export function AppProvider({ children }: { children: ReactNode }) {
  const [loading, setLoading] = useState(true);
  const [token, setToken] = useState<string | null>(null);
  const [role, setRole] = useState<Role | null>(null);
  const [displayName, setDisplayName] = useState('');
  const [childProfileId, setChildProfileId] = useState<number | null>(null);
  const [platform, setPlatform] = useState<PlatformInfo | null>(null);
  const [demo] = useState(api.isDemoMode());
  const [toasts, setToasts] = useState<Toast[]>([]);
  const toastSeq = useRef(1);

  const toast = useCallback((text: string, kind: Toast['kind'] = 'success') => {
    const id = toastSeq.current++;
    setToasts((t) => [...t, { id, kind, text }]);
    window.setTimeout(() => setToasts((t) => t.filter((x) => x.id !== id)), 4200);
  }, []);
  const dismissToast = useCallback((id: number) => setToasts((t) => t.filter((x) => x.id !== id)), []);

  useEffect(() => {
    (async () => {
      try {
        setPlatform(await api.getPlatform());
      } catch {
        // Platform info is optional; the interface can still render.
      }
      try {
        const stored = localStorage.getItem(TOKEN_KEY);
        if (stored) {
          try {
            const info = await api.authenticate(stored);
            setToken(stored);
            setRole(info.role);
            setDisplayName(info.display_name);
            setChildProfileId(info.child_profile_id);
          } catch {
            localStorage.removeItem(TOKEN_KEY);
          }
        }
      } catch {
        // Ignore storage/auth restore failures; show the sign-in page.
      } finally {
        setLoading(false);
      }
    })();
  }, []);

  const signIn = useCallback(async (newToken: string, newRole: Role, newChildId: number | null) => {
    localStorage.setItem(TOKEN_KEY, newToken);
    setToken(newToken);
    setRole(newRole);
    setChildProfileId(newChildId);
    try {
      const info = await api.authenticate(newToken);
      setDisplayName(info.display_name);
    } catch {
      setDisplayName(newRole === 'child' ? 'Child' : 'Parent');
    }
  }, []);

  const signOut = useCallback(async () => {
    if (token) {
      try { await api.logout(token); } catch { /* ignore */ }
    }
    localStorage.removeItem(TOKEN_KEY);
    setToken(null);
    setRole(null);
    setDisplayName('');
    setChildProfileId(null);
  }, [token]);

  const value = useMemo<AppContextValue>(() => ({
    loading, token, role, displayName, childProfileId, platform, demo, toasts,
    toast, dismissToast, signIn, signOut,
  }), [loading, token, role, displayName, childProfileId, platform, demo, toasts, toast, dismissToast, signIn, signOut]);

  return <AppContext.Provider value={value}>{children}</AppContext.Provider>;
}

export function useApp(): AppContextValue {
  const ctx = useContext(AppContext);
  if (!ctx) throw new Error('useApp must be used inside AppProvider');
  return ctx;
}
