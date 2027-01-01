// Typed bridge to the Rust core. In the Tauri desktop app every call goes to
// a real #[tauri::command]; in a plain browser it goes to the in-memory
// preview backend.

import { demoInvoke, isDemoMode } from './demoBackend';
import type {
  ActivityRecord, ActivityReport, AppCategory, Application, ApplicationRule, AuditEntry,
  AuthResult, ChildHome, ChildProfile, ChildStatus, Device, FamilySummary, HomeworkProfile,
  HomeworkSession, Notification, PermissionRequest, PlatformInfo, Schedule, ScreenTimeLimit,
  ServiceHealth, SessionInfo, WebSettings, WebsiteRule,
} from './types';

export { isDemoMode };

async function call<T>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
  if (isDemoMode()) return demoInvoke<T>(cmd, args);
  const { invoke } = await import('@tauri-apps/api/core');
  return invoke<T>(cmd, args);
}

// ---------------------------------------------------------------------------
// Auth / platform
// ---------------------------------------------------------------------------
export const getPlatform = () => call<PlatformInfo>('get_platform');
export const needsSetup = () => call<boolean>('needs_setup');
export const setupParent = (username: string, displayName: string, password: string) =>
  call<AuthResult>('setup_parent', { username, displayName, password });
export const login = (username: string, password: string) => call<AuthResult>('login', { username, password });
export const logout = (token: string) => call<void>('logout', { token });
export const authenticate = (token: string) => call<SessionInfo>('authenticate', { token });
export const changePassword = (token: string, currentPassword: string, newPassword: string) =>
  call<void>('change_password', { token, currentPassword, newPassword });
export const startChildSession = (token: string, childId: number, parentPassword: string) =>
  call<AuthResult>('start_child_session', { token, childId, parentPassword });
export const parentLock = (token: string, parentPassword: string) =>
  call<AuthResult>('parent_lock', { token, parentPassword });

// ---------------------------------------------------------------------------
// Family
// ---------------------------------------------------------------------------
export const familySummary = (token: string) => call<FamilySummary>('family_summary', { token });
export const listChildren = (token: string) => call<ChildStatus[]>('list_children', { token });
export interface NewChildInput {
  name: string; birthYear: number | null; avatar: string; dailyLimitMinutes: number;
  weeklyLimitMinutes: number; bedtimeStart: string | null; bedtimeEnd: string | null; windDownMinutes: number;
}
export const createChild = (token: string, input: NewChildInput) => call<ChildProfile>('create_child', { token, input });
export const updateChild = (token: string, childId: number, name: string, birthYear: number | null, avatar: string) =>
  call<ChildProfile>('update_child', { token, childId, name, birthYear, avatar });
export const deleteChild = (token: string, childId: number) => call<void>('delete_child', { token, childId });
export const assignChildToDevice = (token: string, childId: number, deviceId: number | null) =>
  call<void>('assign_child_to_device', { token, childId, deviceId });

// ---------------------------------------------------------------------------
// Screen time
// ---------------------------------------------------------------------------
export const setDailyWeekly = (token: string, childId: number, dailyLimitMinutes: number, weeklyLimitMinutes: number) =>
  call<ChildProfile>('set_daily_weekly', { token, childId, dailyLimitMinutes, weeklyLimitMinutes });
export const setLimit = (token: string, childId: number, kind: string, category: string | null, minutes: number) =>
  call<void>('set_limit', { token, childId, kind, category, minutes });
export const listLimits = (token: string, childId: number) => call<ScreenTimeLimit[]>('list_limits', { token, childId });
export const deleteLimit = (token: string, id: number) => call<void>('delete_limit', { token, id });
export const setBedtime = (token: string, childId: number, bedtimeStart: string | null, bedtimeEnd: string | null, windDownMinutes: number) =>
  call<ChildProfile>('set_bedtime', { token, childId, bedtimeStart, bedtimeEnd, windDownMinutes });

// ---------------------------------------------------------------------------
// Applications
// ---------------------------------------------------------------------------
export const listApps = (token: string) => call<Application[]>('list_apps', { token });
export const refreshApps = (token: string) => call<number>('refresh_apps', { token });
export const setAppCategory = (token: string, appId: number, category: AppCategory) =>
  call<Application>('set_app_category', { token, appId, category });
export const setAppRule = (
  token: string, childId: number, appId: number, kind: 'allow' | 'block',
  dailyLimitMinutes: number | null, allowedWindow: string | null,
) => call<ApplicationRule>('set_app_rule', { token, childId, appId, kind, dailyLimitMinutes, allowedWindow });
export const removeAppRule = (token: string, childId: number, appId: number) =>
  call<void>('remove_app_rule', { token, childId, appId });
export const listAppRules = (token: string, childId: number) => call<ApplicationRule[]>('list_app_rules', { token, childId });
export const grantAppAccess = (token: string, childId: number, appId: number, minutes: number) =>
  call<string>('grant_app_access', { token, childId, appId, minutes });
export const revokeAppAccess = (token: string, childId: number, appId: number) =>
  call<void>('revoke_app_access', { token, childId, appId });

// ---------------------------------------------------------------------------
// Websites
// ---------------------------------------------------------------------------
export const listWebsiteRules = (token: string, childId: number) => call<WebsiteRule[]>('list_website_rules', { token, childId });
export const setWebsiteRule = (
  token: string, childId: number, pattern: string, kind: 'allow' | 'block', category: string | null, note: string | null,
) => call<WebsiteRule>('set_website_rule', { token, childId, pattern, kind, category, note });
export const deleteWebsiteRule = (token: string, id: number) => call<void>('delete_website_rule', { token, id });
export const setWebsiteException = (token: string, childId: number, domain: string, minutes: number) =>
  call<string>('set_website_exception', { token, childId, domain, minutes });
export const getWebSettings = (token: string) => call<WebSettings>('get_web_settings', { token });
export const setWebSwitches = (token: string, websiteFilterEnabled: boolean | null, safeSearchEnabled: boolean | null) =>
  call<void>('set_web_switches', { token, websiteFilterEnabled, safeSearchEnabled });
export const setCategoryFilter = (token: string, category: string, enabled: boolean) =>
  call<void>('set_category_filter', { token, category, enabled });
export const syncWebsiteFilter = (token: string) => call<number>('sync_website_filter', { token });

// ---------------------------------------------------------------------------
// Schedules
// ---------------------------------------------------------------------------
export const listSchedules = (token: string, childId: number) => call<Schedule[]>('list_schedules', { token, childId });
export const createSchedule = (
  token: string, childId: number, name: string, kind: 'allow' | 'block' | 'homework',
  daysMask: number, start: string, end: string, homeworkProfileId: number | null,
) => call<Schedule>('create_schedule', { token, childId, name, kind, daysMask, start, end, homeworkProfileId });
export const updateSchedule = (
  token: string, scheduleId: number, name: string, daysMask: number, start: string, end: string, enabled: boolean,
) => call<Schedule>('update_schedule', { token, scheduleId, name, daysMask, start, end, enabled });
export const deleteSchedule = (token: string, scheduleId: number) => call<void>('delete_schedule', { token, scheduleId });

// ---------------------------------------------------------------------------
// Homework Mode
// ---------------------------------------------------------------------------
export const listHomeworkProfiles = (token: string, childId: number) =>
  call<HomeworkProfile[]>('list_homework_profiles', { token, childId });
export interface HomeworkProfileInput {
  name: string; durationMinutes: number; breakIntervalMinutes: number; allowedCategories: string;
  blockedApps: string; allowedWebsites: string; blockOtherWebsites: boolean;
}
export const createHomeworkProfile = (token: string, childId: number, input: HomeworkProfileInput) =>
  call<HomeworkProfile>('create_homework_profile', { token, childId, input });
export const updateHomeworkProfile = (token: string, profileId: number, input: HomeworkProfileInput) =>
  call<HomeworkProfile>('update_homework_profile', { token, profileId, input });
export const deleteHomeworkProfile = (token: string, profileId: number) =>
  call<void>('delete_homework_profile', { token, profileId });
export const startHomework = (token: string, childId: number, profileId: number | null, durationMinutes: number | null) =>
  call<HomeworkSession>('start_homework', { token, childId, profileId, durationMinutes });
export const stopHomework = (token: string, childId: number) => call<void>('stop_homework', { token, childId });

// ---------------------------------------------------------------------------
// Reports
// ---------------------------------------------------------------------------
export const activityReport = (token: string, childId: number | null, days: number) =>
  call<ActivityReport>('activity_report', { token, childId, days });
export const recentActivity = (token: string, childId: number | null, limit: number) =>
  call<ActivityRecord[]>('recent_activity', { token, childId, limit });

// ---------------------------------------------------------------------------
// Requests / time bank / notifications
// ---------------------------------------------------------------------------
export const listRequests = (token: string, childId: number | null, status: string | null) =>
  call<PermissionRequest[]>('list_requests', { token, childId, status });
export const approveRequest = (token: string, requestId: number) =>
  call<PermissionRequest>('approve_request', { token, requestId });
export const denyRequest = (token: string, requestId: number) =>
  call<PermissionRequest>('deny_request', { token, requestId });
export const adjustTimeBank = (token: string, childId: number, delta: number) =>
  call<number>('adjust_time_bank', { token, childId, delta });
export const listNotifications = (token: string, limit: number | null, unreadOnly: boolean | null) =>
  call<Notification[]>('list_notifications', { token, limit, unreadOnly });
export const markNotificationRead = (token: string, id: number) =>
  call<void>('mark_notification_read', { token, id });
export const markAllNotificationsRead = (token: string) => call<void>('mark_all_notifications_read', { token });
export const unreadCount = (token: string) => call<number>('unread_count', { token });

// ---------------------------------------------------------------------------
// Devices / service / security
// ---------------------------------------------------------------------------
export const listDevices = (token: string) => call<Device[]>('list_devices', { token });
export const renameDevice = (token: string, id: number, name: string) =>
  call<Device>('rename_device', { token, id, name });
export const setDeviceProtection = (token: string, id: number, enabled: boolean) =>
  call<void>('set_device_protection', { token, id, enabled });
export const pairingKey = (token: string) => call<string>('pairing_key', { token });
export const getServiceHealth = (token: string) => call<ServiceHealth>('get_service_health', { token });
export const installService = (token: string) => call<string>('install_service', { token });
export const startService = (token: string) => call<void>('start_service', { token });
export const stopService = (token: string, parentPassword: string) =>
  call<void>('stop_service', { token, parentPassword });
export const uninstallService = (token: string) => call<string>('uninstall_service', { token });
export const hardenDataDir = (token: string) => call<string>('harden_data_dir', { token });
export const listAudit = (token: string, limit: number | null) => call<AuditEntry[]>('list_audit', { token, limit });
export const listSettings = (token: string) => call<[string, string][]>('list_settings', { token });
export const updateSetting = (token: string, key: string, value: string) =>
  call<void>('update_setting', { token, key, value });

// ---------------------------------------------------------------------------
// Child interface
// ---------------------------------------------------------------------------
export const childHome = (token: string) => call<ChildHome>('child_home', { token });
export const createRequest = (
  token: string, kind: string, message: string | null, amountMinutes: number | null, target: string | null,
) => call<PermissionRequest>('create_request', { token, kind, message, amountMinutes, target });
