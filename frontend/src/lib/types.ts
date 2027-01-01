// Types mirror the Rust structs (snake_case, as serialized by serde).

export type Role = 'parent' | 'child' | 'service';
export type AppCategory =
  | 'education' | 'entertainment' | 'games' | 'social' | 'productivity'
  | 'creativity' | 'communication' | 'utilities' | 'unknown';

export const CATEGORIES: AppCategory[] = [
  'education', 'entertainment', 'games', 'social', 'productivity',
  'creativity', 'communication', 'utilities', 'unknown',
];

export const CATEGORY_LABELS: Record<string, string> = {
  education: 'Education', entertainment: 'Entertainment', games: 'Games', social: 'Social',
  productivity: 'Productivity', creativity: 'Creativity', communication: 'Communication',
  utilities: 'Utilities', unknown: 'Unknown',
};

export const CATEGORY_COLORS: Record<string, string> = {
  education: '#34d399', entertainment: '#fb7185', games: '#fbbf24', social: '#f472b6',
  productivity: '#5b8cff', creativity: '#a78bfa', communication: '#22d3ee',
  utilities: '#94a3b8', unknown: '#64748b',
};

export interface User {
  id: number;
  username: string;
  display_name: string;
  role: Role;
  created_at: string;
  last_login_at: string | null;
}

export interface AuthResult {
  token: string;
  user: User;
  role: Role;
  child_profile_id: number | null;
  expires_at: string;
}

export interface SessionInfo {
  role: Role;
  user_id: number;
  display_name: string;
  child_profile_id: number | null;
  expires_at: string;
}

export interface ChildProfile {
  id: number;
  parent_user_id: number;
  name: string;
  birth_year: number | null;
  avatar: string;
  daily_limit_minutes: number;
  weekly_limit_minutes: number;
  bedtime_start: string | null;
  bedtime_end: string | null;
  wind_down_minutes: number;
  time_bank_minutes: number;
  is_active: boolean;
  device_id: number | null;
  created_at: string;
}

export interface HomeworkSession {
  id: number;
  child_id: number;
  profile_id: number;
  started_at: string;
  ends_at: string;
  next_break_at: string | null;
  ended_at: string | null;
  ended_reason: string | null;
}

export interface Schedule {
  id: number;
  child_id: number;
  name: string;
  kind: 'allow' | 'block' | 'homework';
  days_mask: number;
  start_min: number;
  end_min: number;
  enabled: boolean;
  homework_profile_id: number | null;
  created_at: string;
}

export interface ChildStatus {
  child: ChildProfile;
  remaining_today_minutes: number;
  used_today_minutes: number;
  daily_limit_minutes: number;
  remaining_week_minutes: number;
  used_week_minutes: number;
  weekly_limit_minutes: number;
  extra_minutes_granted: number;
  in_bedtime: boolean;
  wind_down_active: boolean;
  homework: HomeworkSession | null;
  blocked_apps: string[];
  allowed_apps: string[];
  scheduled_restrictions: Schedule[];
  protection_active: boolean;
  pending_requests: number;
  warning: string | null;
}

export interface Application {
  id: number;
  name: string;
  exe_path: string;
  exe_name: string;
  publisher: string | null;
  version: string | null;
  category: AppCategory;
  icon_path: string | null;
  is_system: boolean;
  first_seen_at: string;
  last_seen_at: string;
}

export interface ApplicationRule {
  id: number;
  child_id: number;
  app_id: number;
  kind: 'allow' | 'block';
  daily_limit_minutes: number | null;
  allowed_window: string | null;
  temporary_until: string | null;
  updated_at: string;
  app_name: string;
  exe_name: string;
  category: AppCategory;
}

export interface WebsiteRule {
  id: number;
  child_id: number;
  pattern: string;
  kind: 'block' | 'allow';
  category: string | null;
  temporary_until: string | null;
  note: string | null;
  created_at: string;
}

export interface ScreenTimeLimit {
  id: number;
  child_id: number;
  kind: 'daily' | 'weekly' | 'weekday' | 'weekend' | 'category';
  category: string | null;
  minutes: number;
  updated_at: string;
}

export interface HomeworkProfile {
  id: number;
  child_id: number;
  name: string;
  duration_minutes: number;
  break_interval_minutes: number;
  allowed_categories: string;
  blocked_apps: string;
  allowed_websites: string;
  block_other_websites: boolean;
  created_at: string;
}

export interface AppUsage { app_name: string; exe_name: string; category: string; minutes: number }
export interface CategoryUsage { category: string; minutes: number }
export interface DailyPoint { date: string; minutes: number; blocked: number }
export interface HourPoint { hour: number; minutes: number }
export interface WebsiteUsage { domain: string; minutes: number; blocked_attempts: number }
export interface BlockedAttempt { occurred_at: string; app_name: string | null; domain: string | null; detail: string | null }

export interface ActivityReport {
  child_id: number | null;
  days: number;
  total_minutes: number;
  previous_total_minutes: number;
  today_minutes: number;
  avg_daily_minutes: number;
  educational_minutes: number;
  game_minutes: number;
  entertainment_minutes: number;
  blocked_app_attempts: number;
  blocked_web_attempts: number;
  by_app: AppUsage[];
  by_category: CategoryUsage[];
  daily: DailyPoint[];
  by_hour: HourPoint[];
  recent_blocked: BlockedAttempt[];
  top_websites: WebsiteUsage[];
}

export interface ActivityRecord {
  id: number;
  child_id: number;
  device_id: number | null;
  kind: string;
  app_name: string | null;
  exe_path: string | null;
  category: string | null;
  domain: string | null;
  detail: string | null;
  duration_secs: number;
  blocked: boolean;
  occurred_at: string;
}

export interface PermissionRequest {
  id: number;
  child_id: number;
  kind: 'extra_time' | 'emergency_time' | 'unblock_app' | 'unblock_website' | 'homework_pause';
  message: string | null;
  amount_minutes: number;
  target: string | null;
  status: 'pending' | 'approved' | 'denied' | 'expired';
  created_at: string;
  decided_at: string | null;
  decided_by: number | null;
  expires_at: string | null;
  child_name: string;
}

export interface Notification {
  id: number;
  child_id: number | null;
  kind: string;
  title: string;
  body: string;
  severity: string;
  is_read: boolean;
  created_at: string;
  child_name?: string | null;
}

export interface Device {
  id: number;
  name: string;
  os_version: string | null;
  is_primary: boolean;
  last_seen_at: string | null;
  service_version: string | null;
  protection_enabled: boolean;
  created_at: string;
  service_running: boolean;
  heartbeat_age_secs: number | null;
}

export interface ServiceHealth {
  platform_supported: boolean;
  installed: boolean;
  running: boolean;
  heartbeat_age_secs: number | null;
  healthy: boolean;
  message: string;
}

export interface FamilySummary {
  family_name: string;
  generated_at: string;
  children: ChildStatus[];
  total_used_today_minutes: number;
  total_used_week_minutes: number;
  pending_requests: number;
  unread_notifications: number;
  protection_active: boolean;
  service: ServiceHealth;
  devices: number;
  blocked_app_attempts_today: number;
}

export interface AuditEntry {
  id: number;
  actor: string;
  action: string;
  detail: string;
  created_at: string;
}

export interface AppView {
  app_id: number;
  name: string;
  exe_name: string;
  category: string;
  daily_limit_minutes: number | null;
  allowed_window: string | null;
  temporary_until: string | null;
}

export interface ChildHome {
  status: ChildStatus;
  allowed_apps: AppView[];
  blocked_websites: string[];
  allowed_websites: string[];
  schedules: Schedule[];
  notifications: Notification[];
  requests: PermissionRequest[];
  time_bank_enabled: boolean;
}

export interface PlatformInfo {
  platform: string;
  enforcement_available: boolean;
  app_version: string;
  data_dir: string;
  elevated: boolean;
}

export interface WebSettings {
  website_filter_enabled: boolean;
  safe_search_enabled: boolean;
  filters: Record<string, boolean>;
  blocked_domain_count: number;
}
