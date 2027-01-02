// Browser preview backend.
//
// The real enforcement lives in the Rust core and the Windows service. When
// the React UI is opened in a plain browser (no Tauri runtime) this module
// answers the same commands with an in-memory dataset so the interface can be
// reviewed. It is clearly labelled "Preview data" in the UI and performs no
// system changes.

import type {
  ActivityRecord, ActivityReport, AppCategory, Application, ApplicationRule, AuditEntry,
  AuthResult, ChildHome, ChildProfile, ChildStatus, Device, FamilySummary, HomeworkProfile,
  HomeworkSession, Notification, PermissionRequest, Schedule, ScreenTimeLimit, ServiceHealth,
  User, WebSettings, WebsiteRule,
} from './types';
import { CATEGORY_LABELS, CATEGORY_COLORS } from './types';

const PARENT_TOKEN = 'demo-parent-token';
const CHILD_TOKEN = 'demo-child-token';

export const DEMO_CREDENTIALS = { username: 'parent', password: 'demo1234' };

function iso(d: Date): string {
  return d.toISOString().replace(/\.\d{3}Z$/, 'Z');
}
function nowIso(): string {
  return iso(new Date());
}
function hoursAgo(h: number): string {
  return iso(new Date(Date.now() - h * 3600_000));
}
function daysAgo(d: number): string {
  return iso(new Date(Date.now() - d * 86400_000));
}

let seq = 1000;
const nextId = () => ++seq;

interface State {
  setup: boolean;
  children: ChildProfile[];
  apps: Application[];
  appRules: ApplicationRule[];
  websiteRules: WebsiteRule[];
  limits: ScreenTimeLimit[];
  schedules: Schedule[];
  homeworkProfiles: HomeworkProfile[];
  homeworkSessions: HomeworkSession[];
  requests: PermissionRequest[];
  notifications: Notification[];
  devices: Device[];
  audit: AuditEntry[];
  settings: Record<string, string>;
  activity: ActivityRecord[];
  sessionStarted: string;
}

function seedActivity(): ActivityRecord[] {
  const out: ActivityRecord[] = [];
  const patterns: Record<number, Array<[string, string, string, number]>> = {
    1: [
      ['Khan Academy', 'khanacademy.exe', 'education', 45],
      ['Google Chrome', 'chrome.exe', 'productivity', 70],
      ['Roblox Player', 'robloxplayerbeta.exe', 'games', 55],
      ['Netflix', 'netflix.exe', 'entertainment', 40],
      ['Minecraft', 'minecraft.exe', 'games', 35],
      ['Discord', 'discord.exe', 'communication', 20],
    ],
    2: [
      ['ABC Mouse', 'abcmouse.exe', 'education', 30],
      ['Scratch', 'scratch.exe', 'education', 25],
      ['YouTube', 'youtube.exe', 'entertainment', 35],
      ['Toca Boca', 'tocaboca.exe', 'games', 20],
    ],
  };
  for (let day = 0; day < 21; day++) {
    for (const child of [1, 2]) {
      const list = patterns[child];
      for (let i = 0; i < list.length; i++) {
        const [app_name, exe_path, category, base] = list[i];
        // Deterministic pseudo-variation per day.
        const factor = ((day * 7 + i * 13 + child * 5) % 9) / 10 + 0.45;
        const weekend = [0, 6].includes(new Date(Date.now() - day * 86400_000).getDay());
        const minutes = Math.round(base * factor * (weekend ? 1.35 : 1) * (child === 2 ? 0.6 : 1));
        for (const m of [minutes]) {
          const start = new Date(Date.now() - day * 86400_000);
          start.setHours(16 + (i % 4), (i * 17) % 60, 0, 0);
          out.push({
            id: nextId(), child_id: child, device_id: 1, kind: 'app', app_name, exe_path,
            category, domain: null, detail: null, duration_secs: m * 60, blocked: false,
            occurred_at: iso(start),
          });
        }
      }
      const blockedCount = (day * 3 + child) % 4;
      for (let b = 0; b < blockedCount; b++) {
        out.push({
          id: nextId(), child_id: child, device_id: 1, kind: 'blocked_app',
          app_name: child === 1 ? 'RobloxPlayerBeta.exe' : 'YouTube.exe',
          exe_path: null, category: null, domain: null,
          detail: b % 2 === 0 ? 'Outside the allowed screen-time hours' : 'Blocked by a parent',
          duration_secs: 0, blocked: true,
          occurred_at: iso(new Date(Date.now() - day * 86400_000 - (b + 2) * 3600_000)),
        });
      }
    }
  }
  return out;
}

function initState(): State {
  return {
    setup: true,
    children: [
      {
        id: 1, parent_user_id: 1, name: 'Alex', birth_year: 2016, avatar: 'rocket',
        daily_limit_minutes: 120, weekly_limit_minutes: 720, bedtime_start: '21:00',
        bedtime_end: '07:00', wind_down_minutes: 30, time_bank_minutes: 25, is_active: true,
        device_id: 1, created_at: daysAgo(40),
      },
      {
        id: 2, parent_user_id: 1, name: 'Mia', birth_year: 2019, avatar: 'fox',
        daily_limit_minutes: 60, weekly_limit_minutes: 300, bedtime_start: '19:30',
        bedtime_end: '07:00', wind_down_minutes: 20, time_bank_minutes: 10, is_active: true,
        device_id: null, created_at: daysAgo(32),
      },
    ],
    apps: [
      ['Khan Academy', 'khanacademy.exe', 'Education', 'education', false],
      ['Google Chrome', 'chrome.exe', 'Google LLC', 'productivity', false],
      ['Microsoft Edge', 'msedge.exe', 'Microsoft', 'productivity', false],
      ['Microsoft Word', 'winword.exe', 'Microsoft', 'productivity', false],
      ['Roblox Player', 'robloxplayerbeta.exe', 'Roblox Corporation', 'games', false],
      ['Minecraft Launcher', 'minecraft.exe', 'Mojang Studios', 'games', false],
      ['Netflix', 'netflix.exe', 'Netflix Inc', 'entertainment', false],
      ['YouTube', 'youtube.exe', 'Google', 'entertainment', false],
      ['Spotify', 'spotify.exe', 'Spotify AB', 'entertainment', false],
      ['Discord', 'discord.exe', 'Discord Inc', 'communication', false],
      ['Zoom', 'zoom.exe', 'Zoom Video', 'communication', false],
      ['Scratch 3', 'scratch.exe', 'MIT', 'education', false],
      ['ABC Mouse', 'abcmouse.exe', 'Age of Learning', 'education', false],
      ['Krita', 'krita.exe', 'Krita Foundation', 'creativity', false],
      ['Steam', 'steam.exe', 'Valve', 'games', false],
      ['Windows Calculator', 'calculator.exe', 'Microsoft', 'utilities', true],
      ['File Explorer', 'explorer.exe', 'Microsoft', 'utilities', true],
    ].map(([name, exe, publisher, category, sys]) => ({
      id: nextId(), name: name as string, exe_path: `C:\\Program Files\\${name}\\${exe}`, exe_name: exe as string,
      publisher: publisher as string, version: '1.0', category: category as AppCategory,
      icon_path: null, is_system: sys as boolean, first_seen_at: daysAgo(35), last_seen_at: nowIso(),
    })),
    appRules: [],
    websiteRules: [],
    limits: [],
    schedules: [],
    homeworkProfiles: [],
    homeworkSessions: [],
    requests: [],
    notifications: [],
    devices: [
      {
        id: 1, name: 'ALEX-PC', os_version: 'Windows 11 (Win32)', is_primary: true,
        last_seen_at: nowIso(), service_version: '0.1.0', protection_enabled: true,
        created_at: daysAgo(40), service_running: true, heartbeat_age_secs: 3,
      },
      {
        id: 2, name: 'Family Laptop', os_version: 'Windows 11 (Win32)', is_primary: false,
        last_seen_at: hoursAgo(30), service_version: '0.1.0', protection_enabled: true,
        created_at: daysAgo(12), service_running: false, heartbeat_age_secs: null,
      },
    ],
    audit: [],
    settings: {
      family_name: 'The Morgan Family',
      website_filter_enabled: 'true',
      safe_search_enabled: 'true',
      app_time_bank_enabled: 'true',
      usb_notifications_enabled: 'true',
      install_notifications_enabled: 'true',
      remote_api_enabled: 'false',
      remote_api_port: '47820',
      warning_lead_minutes: '10',
      emergency_minutes: '10',
      filter_adult: 'true',
      filter_social: 'false',
      filter_gaming: 'false',
      filter_streaming: 'false',
    },
    activity: seedActivity(),
    sessionStarted: nowIso(),
  };
}

const state: State = initState();

// Seed relations now that ids exist.
const app = (exe: string) => state.apps.find((a) => a.exe_name === exe)!;
const rule = (child: number, exe: string, kind: 'allow' | 'block', opts: Partial<ApplicationRule> = {}) => {
  const a = app(exe);
  state.appRules.push({
    id: nextId(), child_id: child, app_id: a.id, kind, daily_limit_minutes: null,
    allowed_window: null, temporary_until: null, updated_at: nowIso(),
    app_name: a.name, exe_name: a.exe_name, category: a.category, ...opts,
  });
};
rule(1, 'robloxplayerbeta.exe', 'block');
rule(1, 'chrome.exe', 'allow', { daily_limit_minutes: 90 });
rule(1, 'khanacademy.exe', 'allow');
rule(1, 'netflix.exe', 'block');
rule(1, 'discord.exe', 'allow', { daily_limit_minutes: 30 });
rule(2, 'youtube.exe', 'block');
rule(2, 'abcmouse.exe', 'allow');
rule(2, 'scratch.exe', 'allow');

state.websiteRules.push(
  { id: nextId(), child_id: 1, pattern: 'roblox.com', kind: 'block', category: 'gaming', temporary_until: null, note: 'Games', created_at: daysAgo(10) },
  { id: nextId(), child_id: 1, pattern: 'tiktok.com', kind: 'block', category: 'social', temporary_until: null, note: null, created_at: daysAgo(9) },
  { id: nextId(), child_id: 1, pattern: 'khanacademy.org', kind: 'allow', category: 'education', temporary_until: null, note: 'School', created_at: daysAgo(8) },
  { id: nextId(), child_id: 2, pattern: 'pbskids.org', kind: 'allow', category: 'education', temporary_until: null, note: null, created_at: daysAgo(6) },
);
state.schedules.push(
  { id: nextId(), child_id: 1, name: 'School hours', kind: 'block', days_mask: 0b0011111, start_min: 8 * 60, end_min: 14 * 60, enabled: true, homework_profile_id: null, created_at: daysAgo(20) },
  { id: nextId(), child_id: 1, name: 'Evening study', kind: 'homework', days_mask: 0b0011111, start_min: 16 * 60, end_min: 17 * 60, enabled: true, homework_profile_id: null, created_at: daysAgo(18) },
  { id: nextId(), child_id: 2, name: 'Weekend play', kind: 'allow', days_mask: 0b1100000, start_min: 9 * 60, end_min: 19 * 60, enabled: true, homework_profile_id: null, created_at: daysAgo(15) },
);
state.homeworkProfiles.push(
  { id: nextId(), child_id: 1, name: 'Study focus', duration_minutes: 45, break_interval_minutes: 15, allowed_categories: 'education,productivity', blocked_apps: 'discord.exe,netflix.exe', allowed_websites: 'khanacademy.org,wikipedia.org,classroom.google.com', block_other_websites: true, created_at: daysAgo(15) },
  { id: nextId(), child_id: 2, name: 'Reading time', duration_minutes: 30, break_interval_minutes: 10, allowed_categories: 'education', blocked_apps: 'youtube.exe', allowed_websites: 'pbskids.org', block_other_websites: true, created_at: daysAgo(10) },
);
state.schedules[1].homework_profile_id = state.homeworkProfiles[0].id;
state.limits.push(
  { id: nextId(), child_id: 1, kind: 'weekday', category: null, minutes: 120, updated_at: nowIso() },
  { id: nextId(), child_id: 1, kind: 'weekend', category: null, minutes: 180, updated_at: nowIso() },
  { id: nextId(), child_id: 1, kind: 'category', category: 'games', minutes: 60, updated_at: nowIso() },
);
state.requests.push(
  { id: nextId(), child_id: 1, kind: 'extra_time', message: 'Can I finish my Minecraft build with Sam?', amount_minutes: 15, target: null, status: 'pending', created_at: hoursAgo(1), decided_at: null, decided_by: null, expires_at: null, child_name: 'Alex' },
  { id: nextId(), child_id: 2, kind: 'unblock_website', message: 'My friend sent a video on TikTok', amount_minutes: 20, target: 'tiktok.com', status: 'pending', created_at: hoursAgo(3), decided_at: null, decided_by: null, expires_at: null, child_name: 'Mia' },
  { id: nextId(), child_id: 1, kind: 'extra_time', message: 'One more level', amount_minutes: 10, target: null, status: 'denied', created_at: daysAgo(1), decided_at: daysAgo(1), decided_by: 1, expires_at: null, child_name: 'Alex' },
);
state.notifications.push(
  { id: nextId(), child_id: 1, kind: 'request', title: 'Alex asked for 15 more minutes', body: 'Approve to take the minutes from the App Time Bank.', severity: 'info', is_read: false, created_at: hoursAgo(1), child_name: 'Alex' },
  { id: nextId(), child_id: 1, kind: 'system', title: 'Blocked: RobloxPlayerBeta.exe', body: 'Alex tried to open RobloxPlayerBeta.exe (Roblox Player is blocked by a parent).', severity: 'warning', is_read: false, created_at: hoursAgo(2), child_name: 'Alex' },
  { id: nextId(), child_id: 2, kind: 'limit_warning', title: 'Screen time almost used up', body: 'Mia has about 8 minutes left today.', severity: 'warning', is_read: false, created_at: hoursAgo(3), child_name: 'Mia' },
  { id: nextId(), child_id: null, kind: 'usb_device', title: 'USB storage connected', body: 'A removable drive (E:\\) was connected to this PC.', severity: 'info', is_read: true, created_at: hoursAgo(5), child_name: null },
  { id: nextId(), child_id: null, kind: 'software_install', title: 'New software installed', body: 'Steam was installed on this PC (version 1.0).', severity: 'info', is_read: true, created_at: daysAgo(2), child_name: null },
  { id: nextId(), child_id: null, kind: 'tamper', title: 'Protection service stopped', body: 'The NexGuard protection service was stopped. Rules were not enforced for 4 minutes.', severity: 'critical', is_read: true, created_at: daysAgo(4), child_name: null },
);
state.audit.push(
  { id: nextId(), actor: 'parent', action: 'parent.setup', detail: 'Parent account created', created_at: daysAgo(40) },
  { id: nextId(), actor: 'parent', action: 'child.create', detail: "child #1 'Alex'", created_at: daysAgo(40) },
  { id: nextId(), actor: 'parent', action: 'apps.rule', detail: "child #1 app 'Roblox Player' → block", created_at: daysAgo(12) },
  { id: nextId(), actor: 'parent', action: 'web.rule', detail: "child #1 block 'tiktok.com'", created_at: daysAgo(9) },
  { id: nextId(), actor: 'service', action: 'service.start', detail: 'NexGuard service 0.1.0 started', created_at: hoursAgo(6) },
  { id: nextId(), actor: 'system', action: 'tamper.detected', detail: 'Protection service stopped', created_at: daysAgo(4) },
);

function audit(actor: string, action: string, detail: string) {
  state.audit.unshift({ id: nextId(), actor, action, detail, created_at: nowIso() });
}
function notify(childId: number | null, kind: string, title: string, body: string, severity = 'info') {
  const child = state.children.find((c) => c.id === childId);
  state.notifications.unshift({
    id: nextId(), child_id: childId, kind, title, body, severity, is_read: false,
    created_at: nowIso(), child_name: child?.name ?? null,
  });
}

function todayUsage(childId: number): number {
  const start = new Date();
  start.setHours(0, 0, 0, 0);
  return Math.round(
    state.activity
      .filter((a) => a.child_id === childId && a.kind === 'app' && new Date(a.occurred_at) >= start)
      .reduce((s, a) => s + a.duration_secs, 0) / 60,
  );
}
function weekUsage(childId: number): number {
  const d = new Date();
  const day = (d.getDay() + 6) % 7;
  const start = new Date(d.getFullYear(), d.getMonth(), d.getDate() - day);
  return Math.round(
    state.activity
      .filter((a) => a.child_id === childId && a.kind === 'app' && new Date(a.occurred_at) >= start)
      .reduce((s, a) => s + a.duration_secs, 0) / 60,
  );
}
function grantedToday(childId: number): number {
  const start = new Date();
  start.setHours(0, 0, 0, 0);
  return state.requests
    .filter((r) => r.child_id === childId && r.status === 'approved' && ['extra_time', 'emergency_time'].includes(r.kind) && new Date(r.created_at) >= start)
    .reduce((s, r) => s + r.amount_minutes, 0);
}

function childStatus(childId: number): ChildStatus {
  const child = state.children.find((c) => c.id === childId)!;
  const usedToday = todayUsage(childId);
  const usedWeek = weekUsage(childId);
  const extra = grantedToday(childId);
  const cap = child.daily_limit_minutes > 0 ? child.daily_limit_minutes + extra : 0;
  const remainingToday = cap > 0 ? Math.max(0, cap - usedToday) : -1;
  const remainingWeek = child.weekly_limit_minutes > 0 ? Math.max(0, child.weekly_limit_minutes - usedWeek) : -1;
  const rules = state.appRules.filter((r) => r.child_id === childId);
  const hw = state.homeworkSessions.find((s) => s.child_id === childId && !s.ended_at && new Date(s.ends_at) > new Date()) ?? null;
  const now = new Date();
  const mins = now.getHours() * 60 + now.getMinutes();
  const inBedtime = !!child.bedtime_start && !!child.bedtime_end && (() => {
    const [sh, sm] = child.bedtime_start!.split(':').map(Number);
    const [eh, em] = child.bedtime_end!.split(':').map(Number);
    const s = sh * 60 + sm, e = eh * 60 + em;
    return s < e ? mins >= s && mins < e : mins >= s || mins < e;
  })();
  const warning = inBedtime ? 'Bedtime is active' : remainingToday >= 0 && remainingToday > 0 && remainingToday <= 10 ? `Only ${remainingToday} minutes of screen time left today` : remainingToday === 0 ? 'Daily screen time limit reached' : null;
  return {
    child,
    remaining_today_minutes: remainingToday,
    used_today_minutes: usedToday,
    daily_limit_minutes: cap,
    remaining_week_minutes: remainingWeek,
    used_week_minutes: usedWeek,
    weekly_limit_minutes: child.weekly_limit_minutes,
    extra_minutes_granted: extra,
    in_bedtime: inBedtime,
    wind_down_active: false,
    homework: hw,
    blocked_apps: rules.filter((r) => r.kind === 'block').map((r) => r.app_name),
    allowed_apps: rules.filter((r) => r.kind === 'allow').map((r) => r.app_name),
    scheduled_restrictions: state.schedules.filter((s) => s.child_id === childId && s.enabled && s.kind !== 'allow'),
    protection_active: state.devices[0].protection_enabled,
    pending_requests: state.requests.filter((r) => r.child_id === childId && r.status === 'pending').length,
    warning,
  };
}

function serviceHealth(): ServiceHealth {
  const d = state.devices[0];
  return {
    platform_supported: false,
    installed: false,
    running: d.service_running,
    heartbeat_age_secs: d.heartbeat_age_secs,
    healthy: false,
    message: 'Windows service integration is not available in the browser preview. Preview data only.',
  };
}

function familySummary(): FamilySummary {
  const children = state.children.map((c) => childStatus(c.id));
  return {
    family_name: state.settings.family_name,
    generated_at: nowIso(),
    children,
    total_used_today_minutes: children.reduce((s, c) => s + c.used_today_minutes, 0),
    total_used_week_minutes: children.reduce((s, c) => s + c.used_week_minutes, 0),
    pending_requests: state.requests.filter((r) => r.status === 'pending').length,
    unread_notifications: state.notifications.filter((n) => !n.is_read).length,
    protection_active: state.devices[0].protection_enabled,
    service: serviceHealth(),
    devices: state.devices.length,
    blocked_app_attempts_today: state.activity.filter((a) => a.blocked && new Date(a.occurred_at).toDateString() === new Date().toDateString()).length,
  };
}

function report(childId: number | null, days: number): ActivityReport {
  const end = new Date();
  end.setHours(23, 59, 59, 999);
  const start = new Date(end.getTime() - days * 86400_000);
  const prevStart = new Date(start.getTime() - days * 86400_000);
  const inRange = state.activity.filter((a) => (childId === null || a.child_id === childId) && new Date(a.occurred_at) >= start && new Date(a.occurred_at) <= end);
  const prev = state.activity.filter((a) => (childId === null || a.child_id === childId) && new Date(a.occurred_at) >= prevStart && new Date(a.occurred_at) < start);
  const sum = (rows: ActivityRecord[]) => rows.filter((r) => r.kind === 'app').reduce((s, r) => s + r.duration_secs, 0) / 60;
  const total = Math.round(sum(inRange));
  const todayStart = new Date();
  todayStart.setHours(0, 0, 0, 0);
  const today = Math.round(sum(inRange.filter((r) => new Date(r.occurred_at) >= todayStart)));

  const appMap = new Map<string, { app_name: string; exe_name: string; category: string; minutes: number }>();
  const catMap = new Map<string, number>();
  const dayMap = new Map<string, { minutes: number; blocked: number }>();
  const hourArr = new Array(24).fill(0);
  for (let i = days - 1; i >= 0; i--) {
    const d = new Date(Date.now() - i * 86400_000);
    dayMap.set(`${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`, { minutes: 0, blocked: 0 });
  }
  const webMap = new Map<string, { minutes: number; blocked: number }>();
  for (const r of inRange) {
    const d = new Date(r.occurred_at);
    const key = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
    const day = dayMap.get(key);
    if (r.kind === 'app') {
      if (day) day.minutes += r.duration_secs / 60;
      const exe = r.exe_path ?? r.app_name ?? 'unknown';
      const entry = appMap.get(exe) ?? { app_name: r.app_name ?? 'Unknown app', exe_name: exe, category: r.category ?? 'unknown', minutes: 0 };
      entry.minutes += r.duration_secs / 60;
      appMap.set(exe, entry);
      catMap.set(r.category ?? 'unknown', (catMap.get(r.category ?? 'unknown') ?? 0) + r.duration_secs / 60);
      hourArr[d.getHours()] += r.duration_secs / 60;
    } else if (r.kind === 'blocked_app') {
      if (day) day.blocked += 1;
    } else if (r.kind === 'blocked_website') {
      if (day) day.blocked += 1;
      const w = webMap.get(r.domain ?? 'unknown') ?? { minutes: 0, blocked: 0 };
      w.blocked += 1;
      webMap.set(r.domain ?? 'unknown', w);
    }
  }
  return {
    child_id: childId,
    days,
    total_minutes: total,
    previous_total_minutes: Math.round(sum(prev)),
    today_minutes: today,
    avg_daily_minutes: Math.round(total / days),
    educational_minutes: Math.round(catMap.get('education') ?? 0),
    game_minutes: Math.round(catMap.get('games') ?? 0),
    entertainment_minutes: Math.round(catMap.get('entertainment') ?? 0),
    blocked_app_attempts: inRange.filter((r) => r.kind === 'blocked_app').length,
    blocked_web_attempts: inRange.filter((r) => r.kind === 'blocked_website').length,
    by_app: [...appMap.values()].map((a) => ({ ...a, minutes: Math.round(a.minutes) })).sort((a, b) => b.minutes - a.minutes),
    by_category: [...catMap.entries()].map(([category, m]) => ({ category, minutes: Math.round(m) })).sort((a, b) => b.minutes - a.minutes),
    daily: [...dayMap.entries()].map(([date, v]) => ({ date, minutes: Math.round(v.minutes), blocked: v.blocked })),
    by_hour: hourArr.map((m, hour) => ({ hour, minutes: Math.round(m) })),
    recent_blocked: state.activity.filter((a) => a.blocked && (childId === null || a.child_id === childId)).slice(0, 12).map((a) => ({ occurred_at: a.occurred_at, app_name: a.app_name, domain: a.domain, detail: a.detail })),
    top_websites: [...webMap.entries()].map(([domain, v]) => ({ domain, minutes: Math.round(v.minutes), blocked_attempts: v.blocked })),
  };
}

interface DemoAccount {
  id: number;
  username: string;
  display_name: string;
  password: string;
  created_at: string;
}

const accounts: DemoAccount[] = [
  { id: 1, username: DEMO_CREDENTIALS.username, display_name: 'Jordan Morgan', password: DEMO_CREDENTIALS.password, created_at: daysAgo(40) },
];
let currentAccountId = 1;
let accountSeq = 1;

function currentAccount(): DemoAccount {
  return accounts.find((a) => a.id === currentAccountId) ?? accounts[0];
}

function demoUser(acc: DemoAccount): User {
  return { id: acc.id, username: acc.username, display_name: acc.display_name, role: 'parent', created_at: acc.created_at, last_login_at: nowIso() };
}

function authResult(token: string, childId: number | null): AuthResult {
  if (childId !== null) {
    const child = state.children.find((c) => c.id === childId)!;
    return {
      token, role: 'child', child_profile_id: childId, expires_at: iso(new Date(Date.now() + 12 * 3600_000)),
      user: { id: 1, username: `child:${childId}`, display_name: child.name, role: 'child', created_at: nowIso(), last_login_at: null },
    };
  }
  return { token, role: 'parent', child_profile_id: null, expires_at: iso(new Date(Date.now() + 12 * 3600_000)), user: demoUser(currentAccount()) };
}

function childHome(): ChildHome {
  const status = childStatus(1);
  return {
    status,
    allowed_apps: state.appRules.filter((r) => r.child_id === 1 && r.kind === 'allow').map((r) => ({
      app_id: r.app_id, name: r.app_name, exe_name: r.exe_name, category: r.category,
      daily_limit_minutes: r.daily_limit_minutes, allowed_window: r.allowed_window, temporary_until: r.temporary_until,
    })),
    blocked_websites: state.websiteRules.filter((r) => r.child_id === 1 && r.kind === 'block').map((r) => r.pattern),
    allowed_websites: state.websiteRules.filter((r) => r.child_id === 1 && r.kind === 'allow').map((r) => r.pattern),
    schedules: state.schedules.filter((s) => s.child_id === 1),
    notifications: state.notifications.filter((n) => n.child_id === 1 || n.child_id === null).slice(0, 8),
    requests: state.requests.filter((r) => r.child_id === 1).slice(0, 8),
    time_bank_enabled: state.settings.app_time_bank_enabled === 'true',
  };
}

type Args = Record<string, any>;
type Handler = (a: Args) => unknown;

const handlers: Record<string, Handler> = {
  get_platform: () => ({
    platform: 'browser-preview', enforcement_available: false, app_version: '0.1.0 (preview)',
    data_dir: '(in-memory preview)', elevated: false,
  }),
  needs_setup: () => false,
  setup_parent: (a) => {
    const username = String(a.username ?? '').trim().toLowerCase();
    const displayName = String(a.displayName ?? '').trim() || username;
    const password = String(a.password ?? '');
    if (username.length < 3 || username.length > 32 || !/^[a-z0-9_.-]+$/.test(username)) {
      throw { kind: 'validation', message: 'username must be 3-32 characters and use only letters, digits, ".", "_" and "-"' };
    }
    if (!displayName) throw { kind: 'validation', message: 'name must not be empty' };
    if (password.length < 8 || !/[A-Za-z]/.test(password) || !/[0-9]/.test(password)) {
      throw { kind: 'validation', message: 'password must be at least 8 characters with at least one letter and one digit' };
    }
    if (accounts.some((acc) => acc.username === username)) {
      throw { kind: 'validation', message: 'username is already taken' };
    }
    const acc: DemoAccount = { id: ++accountSeq, username, display_name: displayName.slice(0, 40), password, created_at: nowIso() };
    accounts.push(acc);
    currentAccountId = acc.id;
    audit(username, 'parent.setup', 'Parent account created');
    return authResult(PARENT_TOKEN, null);
  },
  login: (a) => {
    const username = String(a.username ?? '').trim().toLowerCase();
    const password = String(a.password ?? '');
    const acc = accounts.find((x) => x.username === username);
    if (!acc || acc.password !== password) {
      throw { kind: 'auth', message: 'invalid username or password' };
    }
    currentAccountId = acc.id;
    audit(acc.username, 'auth.login', 'Parent signed in');
    return authResult(PARENT_TOKEN, null);
  },
  logout: () => null,
  authenticate: (a) => {
    if (a.token === CHILD_TOKEN) return { role: 'child', user_id: 1, display_name: 'Alex', child_profile_id: 1, expires_at: iso(new Date(Date.now() + 3600_000)) };
    if (a.token !== PARENT_TOKEN) throw { kind: 'auth', message: 'session is not valid' };
    const acc = currentAccount();
    return { role: 'parent', user_id: acc.id, display_name: acc.display_name, child_profile_id: null, expires_at: iso(new Date(Date.now() + 12 * 3600_000)) };
  },
  change_password: (a) => {
    const acc = currentAccount();
    if (acc.password !== a.currentPassword) throw { kind: 'auth', message: 'current password is wrong' };
    const next = String(a.newPassword ?? '');
    if (next.length < 8 || !/[A-Za-z]/.test(next) || !/[0-9]/.test(next)) {
      throw { kind: 'validation', message: 'password must be at least 8 characters with at least one letter and one digit' };
    }
    acc.password = next;
    audit(acc.username, 'auth.password_change', 'Parent password changed');
    return null;
  },
  start_child_session: (a) => {
    const child = state.children.find((c) => c.id === a.childId)!;
    audit('parent', 'child.session_start', `Child mode started for ${child.name}`);
    return authResult(CHILD_TOKEN, a.childId);
  },
  parent_lock: (a) => {
    if (!a.parentPassword) throw { kind: 'auth', message: 'parent password is wrong' };
    return authResult(PARENT_TOKEN, null);
  },
  family_summary: () => familySummary(),
  list_children: () => state.children.map((c) => childStatus(c.id)),
  create_child: (a) => {
    const c: ChildProfile = {
      id: nextId(), parent_user_id: 1, name: a.input.name, birth_year: a.input.birthYear ?? null,
      avatar: a.input.avatar ?? 'shield', daily_limit_minutes: a.input.dailyLimitMinutes,
      weekly_limit_minutes: a.input.weeklyLimitMinutes, bedtime_start: a.input.bedtimeStart || null,
      bedtime_end: a.input.bedtimeEnd || null, wind_down_minutes: a.input.windDownMinutes ?? 30,
      time_bank_minutes: 0, is_active: true, device_id: null, created_at: nowIso(),
    };
    state.children.push(c);
    audit('parent', 'child.create', `child #${c.id} '${c.name}'`);
    return c;
  },
  update_child: (a) => {
    const c = state.children.find((x) => x.id === a.childId)!;
    c.name = a.name; c.birth_year = a.birthYear; c.avatar = a.avatar;
    audit('parent', 'child.update', `child #${c.id} '${c.name}'`);
    return c;
  },
  delete_child: (a) => {
    state.children = state.children.filter((c) => c.id !== a.childId);
    audit('parent', 'child.delete', `child #${a.childId}`);
    return null;
  },
  assign_child_to_device: (a) => {
    const c = state.children.find((x) => x.id === a.childId)!;
    c.device_id = a.deviceId ?? null;
    audit('parent', 'child.assign_device', `child #${c.id} device ${a.deviceId}`);
    return null;
  },
  set_daily_weekly: (a) => {
    const c = state.children.find((x) => x.id === a.childId)!;
    c.daily_limit_minutes = a.dailyLimitMinutes; c.weekly_limit_minutes = a.weeklyLimitMinutes;
    audit('parent', 'limits.daily_weekly', `child #${c.id} daily=${a.dailyLimitMinutes}m weekly=${a.weeklyLimitMinutes}m`);
    return c;
  },
  set_limit: (a) => {
    const existing = state.limits.find((l) => l.child_id === a.childId && l.kind === a.kind && (l.category ?? '') === (a.category ?? ''));
    if (existing) existing.minutes = a.minutes;
    else state.limits.push({ id: nextId(), child_id: a.childId, kind: a.kind, category: a.category ?? null, minutes: a.minutes, updated_at: nowIso() });
    audit('parent', 'limits.set', `child #${a.childId} ${a.kind} ${a.category ?? '*'} = ${a.minutes}m`);
    return null;
  },
  list_limits: (a) => state.limits.filter((l) => l.child_id === a.childId),
  delete_limit: (a) => { state.limits = state.limits.filter((l) => l.id !== a.id); return null; },
  set_bedtime: (a) => {
    const c = state.children.find((x) => x.id === a.childId)!;
    c.bedtime_start = a.bedtimeStart || null; c.bedtime_end = a.bedtimeEnd || null; c.wind_down_minutes = a.windDownMinutes;
    audit('parent', 'limits.bedtime', `child #${c.id} bedtime=${c.bedtime_start}-${c.bedtime_end}`);
    return c;
  },
  list_apps: () => state.apps,
  refresh_apps: () => { audit('parent', 'apps.refresh', `${state.apps.length} applications discovered`); return state.apps.length; },
  set_app_category: (a) => {
    const app = state.apps.find((x) => x.id === a.appId)!;
    app.category = a.category;
    audit('parent', 'apps.category', `${app.name} → ${a.category}`);
    return app;
  },
  set_app_rule: (a) => {
    const app = state.apps.find((x) => x.id === a.appId)!;
    let existing = state.appRules.find((r) => r.child_id === a.childId && r.app_id === a.appId);
    if (existing) {
      existing.kind = a.kind; existing.daily_limit_minutes = a.dailyLimitMinutes ?? null; existing.allowed_window = a.allowedWindow || null; existing.updated_at = nowIso();
    } else {
      existing = {
        id: nextId(), child_id: a.childId, app_id: a.appId, kind: a.kind, daily_limit_minutes: a.dailyLimitMinutes ?? null,
        allowed_window: a.allowedWindow || null, temporary_until: null, updated_at: nowIso(),
        app_name: app.name, exe_name: app.exe_name, category: app.category,
      };
      state.appRules.push(existing);
    }
    audit('parent', 'apps.rule', `child #${a.childId} app '${app.name}' → ${a.kind}`);
    return existing;
  },
  remove_app_rule: (a) => { state.appRules = state.appRules.filter((r) => !(r.child_id === a.childId && r.app_id === a.appId)); audit('parent', 'apps.rule_removed', `child #${a.childId} app #${a.appId}`); return null; },
  list_app_rules: (a) => state.appRules.filter((r) => r.child_id === a.childId),
  grant_app_access: (a) => {
    const r = state.appRules.find((x) => x.child_id === a.childId && x.app_id === a.appId)!;
    r.temporary_until = iso(new Date(Date.now() + a.minutes * 60_000));
    audit('parent', 'apps.temporary_access', `child #${a.childId} app #${a.appId} for ${a.minutes} min`);
    notify(a.childId, 'system', 'Temporary app access approved', `A parent allowed temporary access for ${a.minutes} minutes.`, 'success');
    return r.temporary_until;
  },
  revoke_app_access: (a) => {
    const r = state.appRules.find((x) => x.child_id === a.childId && x.app_id === a.appId);
    if (r) r.temporary_until = null;
    return null;
  },
  list_website_rules: (a) => state.websiteRules.filter((r) => r.child_id === a.childId),
  set_website_rule: (a) => {
    let pattern: string = a.pattern.trim().toLowerCase().replace(/^https?:\/\//, '').replace(/^www\./, '').split('/')[0];
    if (!pattern.includes('.')) throw { kind: 'validation', message: 'domain must contain a dot, for example example.com' };
    let existing = state.websiteRules.find((r) => r.child_id === a.childId && r.pattern === pattern);
    if (existing) { existing.kind = a.kind; existing.category = a.category ?? null; existing.note = a.note ?? null; }
    else {
      existing = { id: nextId(), child_id: a.childId, pattern, kind: a.kind, category: a.category ?? null, temporary_until: null, note: a.note ?? null, created_at: nowIso() };
      state.websiteRules.push(existing);
    }
    audit('parent', 'web.rule', `child #${a.childId} ${a.kind} '${pattern}'`);
    return existing;
  },
  delete_website_rule: (a) => { state.websiteRules = state.websiteRules.filter((r) => r.id !== a.id); return null; },
  set_website_exception: (a) => {
    const until = iso(new Date(Date.now() + a.minutes * 60_000));
    for (const r of state.websiteRules.filter((x) => x.child_id === a.childId && x.kind === 'block')) {
      const domain = a.domain.toLowerCase();
      if (domain === r.pattern || domain.endsWith(`.${r.pattern}`)) r.temporary_until = until;
    }
    audit('parent', 'web.exception', `child #${a.childId} '${a.domain}' for ${a.minutes} min`);
    return until;
  },
  get_web_settings: (): WebSettings => ({
    website_filter_enabled: state.settings.website_filter_enabled === 'true',
    safe_search_enabled: state.settings.safe_search_enabled === 'true',
    filters: {
      social: state.settings.filter_social === 'true', gaming: state.settings.filter_gaming === 'true',
      streaming: state.settings.filter_streaming === 'true', adult: state.settings.filter_adult === 'true',
    },
    blocked_domain_count: state.websiteRules.filter((r) => r.kind === 'block').length + 17,
  }),
  set_web_switches: (a) => {
    if (a.websiteFilterEnabled !== null && a.websiteFilterEnabled !== undefined) state.settings.website_filter_enabled = String(a.websiteFilterEnabled);
    if (a.safeSearchEnabled !== null && a.safeSearchEnabled !== undefined) state.settings.safe_search_enabled = String(a.safeSearchEnabled);
    audit('parent', 'web.switches', `filter=${state.settings.website_filter_enabled} safe_search=${state.settings.safe_search_enabled}`);
    return null;
  },
  set_category_filter: (a) => { state.settings[`filter_${a.category}`] = String(a.enabled); audit('parent', 'web.category_filter', `${a.category} → ${a.enabled}`); return null; },
  sync_website_filter: () => { audit('parent', 'web.sync', 'Preview: hosts file not changed'); return state.websiteRules.filter((r) => r.kind === 'block').length; },
  list_schedules: (a) => state.schedules.filter((s) => s.child_id === a.childId),
  create_schedule: (a) => {
    const toMin = (v: string) => { const [h, m] = v.split(':').map(Number); return h * 60 + (m || 0); };
    const s: Schedule = {
      id: nextId(), child_id: a.childId, name: a.name, kind: a.kind, days_mask: a.daysMask,
      start_min: toMin(a.start), end_min: toMin(a.end), enabled: true, homework_profile_id: a.homeworkProfileId ?? null, created_at: nowIso(),
    };
    state.schedules.push(s);
    audit('parent', 'schedule.create', `child #${a.childId} '${a.name}' ${a.kind} ${a.start}-${a.end}`);
    return s;
  },
  update_schedule: (a) => {
    const toMin = (v: string) => { const [h, m] = v.split(':').map(Number); return h * 60 + (m || 0); };
    const s = state.schedules.find((x) => x.id === a.scheduleId)!;
    s.name = a.name; s.days_mask = a.daysMask; s.start_min = toMin(a.start); s.end_min = toMin(a.end); s.enabled = a.enabled;
    return s;
  },
  delete_schedule: (a) => { state.schedules = state.schedules.filter((s) => s.id !== a.scheduleId); audit('parent', 'schedule.delete', `schedule #${a.scheduleId}`); return null; },
  list_homework_profiles: (a) => state.homeworkProfiles.filter((p) => p.child_id === a.childId),
  create_homework_profile: (a) => {
    const p: HomeworkProfile = {
      id: nextId(), child_id: a.childId, name: a.input.name, duration_minutes: a.input.durationMinutes,
      break_interval_minutes: a.input.breakIntervalMinutes, allowed_categories: a.input.allowedCategories,
      blocked_apps: a.input.blockedApps, allowed_websites: a.input.allowedWebsites,
      block_other_websites: a.input.blockOtherWebsites, created_at: nowIso(),
    };
    state.homeworkProfiles.push(p);
    audit('parent', 'homework.profile', `child #${a.childId} profile '${p.name}'`);
    return p;
  },
  update_homework_profile: (a) => {
    const p = state.homeworkProfiles.find((x) => x.id === a.profileId)!;
    Object.assign(p, {
      name: a.input.name, duration_minutes: a.input.durationMinutes, break_interval_minutes: a.input.breakIntervalMinutes,
      allowed_categories: a.input.allowedCategories, blocked_apps: a.input.blockedApps,
      allowed_websites: a.input.allowedWebsites, block_other_websites: a.input.blockOtherWebsites,
    });
    audit('parent', 'homework.profile_update', `profile #${p.id} '${p.name}'`);
    return p;
  },
  delete_homework_profile: (a) => { state.homeworkProfiles = state.homeworkProfiles.filter((p) => p.id !== a.profileId); return null; },
  start_homework: (a) => {
    const profile = a.profileId ? state.homeworkProfiles.find((p) => p.id === a.profileId)! : state.homeworkProfiles.find((p) => p.child_id === a.childId)!;
    if (!profile) throw { kind: 'validation', message: 'Create a homework profile first.' };
    for (const s of state.homeworkSessions) if (s.child_id === a.childId && !s.ended_at) s.ended_at = nowIso();
    const dur = a.durationMinutes || profile.duration_minutes;
    const session: HomeworkSession = {
      id: nextId(), child_id: a.childId, profile_id: profile.id, started_at: nowIso(),
      ends_at: iso(new Date(Date.now() + dur * 60_000)),
      next_break_at: profile.break_interval_minutes > 0 ? iso(new Date(Date.now() + profile.break_interval_minutes * 60_000)) : null,
      ended_at: null, ended_reason: null,
    };
    state.homeworkSessions.push(session);
    audit('parent', 'homework.start', `child #${a.childId} profile '${profile.name}' for ${dur}m`);
    notify(a.childId, 'homework', 'Homework Mode started', `${dur} minutes of study. Educational apps and websites stay open.`);
    notify(a.parentId ?? null, 'homework', 'Homework Mode started', `Homework Mode is active for ${dur} minutes.`, 'success');
    return session;
  },
  stop_homework: (a) => {
    const s = state.homeworkSessions.find((x) => x.child_id === a.childId && !x.ended_at);
    if (s) { s.ended_at = nowIso(); s.ended_reason = 'parent_stop'; }
    audit('parent', 'homework.stop', `child #${a.childId}`);
    return null;
  },
  activity_report: (a) => report(a.childId ?? null, a.days),
  recent_activity: (a) => state.activity
    .filter((r) => a.childId === null || a.childId === undefined || r.child_id === a.childId)
    .sort((x, y) => y.occurred_at.localeCompare(x.occurred_at)).slice(0, a.limit),
  list_requests: (a) => state.requests
    .filter((r) => (a.childId === null || a.childId === undefined || r.child_id === a.childId) && (!a.status || r.status === a.status))
    .map((r) => ({ ...r, child_name: state.children.find((c) => c.id === r.child_id)?.name ?? r.child_name })),
  approve_request: (a) => {
    const r = state.requests.find((x) => x.id === a.requestId)!;
    if (r.status !== 'pending') throw { kind: 'validation', message: 'This request was already handled.' };
    if (r.kind === 'extra_time') {
      const c = state.children.find((x) => x.id === r.child_id)!;
      if (c.time_bank_minutes < r.amount_minutes) throw { kind: 'validation', message: 'The Time Bank has not enough minutes for this request.' };
      c.time_bank_minutes -= r.amount_minutes;
    }
    if (r.kind === 'unblock_website' && r.target) {
      for (const w of state.websiteRules.filter((x) => x.child_id === r.child_id && x.kind === 'block')) {
        if (r.target === w.pattern || r.target.endsWith(`.${w.pattern}`)) w.temporary_until = iso(new Date(Date.now() + r.amount_minutes * 60_000));
      }
    }
    if (r.kind === 'unblock_app' && r.target) {
      const w = state.appRules.find((x) => x.child_id === r.child_id && x.exe_name === r.target);
      if (w) w.temporary_until = iso(new Date(Date.now() + r.amount_minutes * 60_000));
    }
    if (r.kind === 'homework_pause') {
      const s = state.homeworkSessions.find((x) => x.child_id === r.child_id && !x.ended_at);
      if (s) { s.ended_at = nowIso(); s.ended_reason = 'parent_approved_pause'; }
    }
    r.status = 'approved'; r.decided_at = nowIso(); r.decided_by = 1;
    r.expires_at = iso(new Date(new Date().setHours(24, 0, 0, 0)));
    audit('parent', 'request.approve', `request #${r.id} child #${r.child_id} ${r.kind} amount=${r.amount_minutes}`);
    notify(r.child_id, 'system', 'Request approved', 'A parent approved your request.', 'success');
    return r;
  },
  deny_request: (a) => {
    const r = state.requests.find((x) => x.id === a.requestId)!;
    r.status = 'denied'; r.decided_at = nowIso(); r.decided_by = 1;
    audit('parent', 'request.deny', `request #${r.id} child #${r.child_id}`);
    notify(r.child_id, 'system', 'Request declined', 'A parent declined this request.', 'warning');
    return r;
  },
  adjust_time_bank: (a) => {
    const c = state.children.find((x) => x.id === a.childId)!;
    c.time_bank_minutes = Math.max(0, c.time_bank_minutes + a.delta);
    audit('parent', 'time_bank.adjust', `child #${c.id} delta=${a.delta}m → ${c.time_bank_minutes}m`);
    return c.time_bank_minutes;
  },
  list_notifications: (a) => state.notifications.filter((n) => !a.unreadOnly || !n.is_read).slice(0, a.limit ?? 60),
  mark_notification_read: (a) => { const n = state.notifications.find((x) => x.id === a.id); if (n) n.is_read = true; return null; },
  mark_all_notifications_read: () => { state.notifications.forEach((n) => { n.is_read = true; }); return null; },
  unread_count: () => state.notifications.filter((n) => !n.is_read).length,
  list_devices: () => state.devices,
  rename_device: (a) => { const d = state.devices.find((x) => x.id === a.id)!; d.name = a.name; audit('parent', 'device.rename', `device #${a.id} → ${a.name}`); return d; },
  set_device_protection: (a) => { const d = state.devices.find((x) => x.id === a.id)!; d.protection_enabled = a.enabled; audit('parent', a.enabled ? 'protection.enable' : 'protection.disable', `device #${a.id}`); return null; },
  pairing_key: () => 'ng_demo_pairing_key_5f3c9a7e21b84d6f0a2c4e6b8d1f3a5c',
  get_service_health: () => serviceHealth(),
  install_service: () => { throw { kind: 'windows', message: 'Installing the Windows service is only available in the desktop app on Windows.' }; },
  start_service: () => { throw { kind: 'windows', message: 'Windows services are only available on Windows.' }; },
  stop_service: () => { throw { kind: 'windows', message: 'Windows services are only available on Windows.' }; },
  uninstall_service: () => { throw { kind: 'windows', message: 'Windows services are only available on Windows.' }; },
  harden_data_dir: () => { throw { kind: 'windows', message: 'ACL hardening is only available on Windows.' }; },
  list_audit: (a) => state.audit.slice(0, a.limit ?? 100),
  list_settings: () => Object.entries(state.settings).sort(([a], [b]) => a.localeCompare(b)),
  update_setting: (a) => { state.settings[a.key] = a.value; audit('parent', 'settings.update', `${a.key}=${a.value}`); return null; },
  child_home: () => childHome(),
  create_request: (a) => {
    const child = state.children.find((c) => c.id === 1)!;
    const kind = a.kind;
    let amount = a.amountMinutes ?? 15;
    if (kind === 'emergency_time') amount = 10;
    if (kind === 'homework_pause') amount = 0;
    if (kind === 'extra_time' && amount > child.time_bank_minutes) throw { kind: 'validation', message: `Not enough minutes in your Time Bank (${child.time_bank_minutes} minutes available)` };
    if (kind === 'emergency_time' && state.requests.some((r) => r.child_id === 1 && r.kind === kind && r.status === 'pending')) throw { kind: 'validation', message: 'A request of this type is already waiting for a parent.' };
    const r: PermissionRequest = {
      id: nextId(), child_id: 1, kind, message: a.message ?? null, amount_minutes: amount, target: a.target ?? null,
      status: 'pending', created_at: nowIso(), decided_at: null, decided_by: null, expires_at: null, child_name: child.name,
    };
    state.requests.unshift(r);
    audit(`child:${child.name}`, 'request.create', `${kind} amount=${amount}`);
    notify(1, 'request', `${child.name} sent a request`, `${child.name} asked for ${kind.replace('_', ' ')}${amount ? ` (${amount} min)` : ''}.`, 'info');
    return r;
  },
};

export function isDemoMode(): boolean {
  return !(window as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__;
}

export async function demoInvoke<T>(cmd: string, args: Args = {}): Promise<T> {
  // Simulate a tiny bit of latency so loading states are visible.
  await new Promise((r) => setTimeout(r, 60));
  const handler = handlers[cmd];
  if (!handler) throw { kind: 'not_found', message: `Preview mode does not implement '${cmd}'` };
  return handler(args) as T;
}

export { CATEGORY_LABELS, CATEGORY_COLORS };
