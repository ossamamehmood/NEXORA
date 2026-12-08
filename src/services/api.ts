import type {
  AppSettings,
  AppUpdate,
  BackgroundAppCandidate,
  CleanLog,
  CleanResult,
  CleanerRule,
  DetectedGame,
  DiagnosticCheckResult,
  DiskAnalysisResult,
  DuplicateScanResult,
  GameProfile,
  GamingModeState,
  InstalledApp,
  MaintenanceExecutionResult,
  MaintenanceTask,
  ProcessItem,
  QuarantineRecord,
  RealtimeMetrics,
  RecycleBinInfo,
  ProtectionStatus,
  ClutterScan,
  CleanProgress,
  CommunityInfo,
  RecycleResult,
  KnownFolder,
  ScanLog,
  ScanSummary,
  StartupEntry,
  SystemOverview, ScanProgress,
} from '../types';
import { mockInvoke } from './mock';

/** True inside the desktop app; false in a normal browser (preview data is used). */
export const isDesktop = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (isDesktop) {
    const { invoke } = await import('@tauri-apps/api/core');
    try {
      return await invoke<T>(cmd, args);
    } catch (e) {
      throw new Error(typeof e === 'string' ? e : (e as Error)?.message ?? 'Something went wrong');
    }
  }
  return mockInvoke<T>(cmd, args);
}

export const api = {
  // System
  overview: () => call<SystemOverview>('get_system_overview'),
  metrics: () => call<RealtimeMetrics>('get_realtime_metrics'),
  processes: () => call<ProcessItem[]>('get_processes'),
  endProcess: (pid: number, name: string) => call<boolean>('terminate_process', { pid, name }),
  diagnostics: () => call<DiagnosticCheckResult[]>('run_system_diagnostics'),
  recycleBin: () => call<RecycleBinInfo | null>('get_recycle_bin_info'),
  version: () => call<string>('get_app_version'),

  // Cleaner
  rules: () => call<CleanerRule[]>('get_cleaner_rules'),
  scan: (ruleIds?: string[]) => call<ScanSummary>('scan_cleaner', { ruleIds }),
  clean: (scanId: string, ruleIds: string[], useQuarantine: boolean, filePaths: string[] = []) =>
    call<CleanResult>('execute_cleaner', { scanId, ruleIds, filePaths, useQuarantine }),
  cancelClean: () => call<void>('cancel_clean'),
  communityInfo: () => call<CommunityInfo>('get_community_info'),
  quarantine: () => call<QuarantineRecord[]>('get_quarantine_records'),

  // Protection and clutter
  protection: () => call<ProtectionStatus>('get_protection_status'),
  quickScan: () => call<string>('run_quick_scan'),
  fullVirusScan: () => call<string>('run_full_scan'),
  openSecurity: () => call<void>('open_windows_security'),
  clutter: () => call<ClutterScan>('find_clutter'),
  recycleClutter: (paths: string[]) => call<RecycleResult>('recycle_clutter', { paths }),
  restore: (recordId: string) => call<string>('restore_quarantine_record', { recordId }),
  deleteQuarantined: (recordId: string) => call<void>('delete_quarantine_record', { recordId }),

  // Storage
  analyze: (targetPath: string) => call<DiskAnalysisResult>('analyze_directory', { targetPath }),
  duplicates: (targetPath: string) => call<DuplicateScanResult>('find_duplicates', { targetPath }),
  recycleDuplicates: (paths: string[]) => call<RecycleResult>('recycle_duplicates', { paths }),
  reveal: (path: string) => call<void>('reveal_in_explorer', { path }),
  knownFolders: () => call<KnownFolder[]>('get_known_folders'),

  // Startup, apps, updates, maintenance
  startup: () => call<StartupEntry[]>('get_startup_entries'),
  toggleStartup: (entryId: string, enable: boolean) => call<void>('toggle_startup_entry', { entryId, enable }),
  apps: () => call<InstalledApp[]>('get_installed_applications'),
  uninstall: (appId: string) => call<string>('uninstall_application', { appId }),
  updates: () => call<AppUpdate[]>('list_app_updates'),
  upgrade: (packageId: string) => call<string>('upgrade_app', { packageId }),
  tasks: () => call<MaintenanceTask[]>('list_maintenance_tasks'),
  runTask: (taskId: string) => call<MaintenanceExecutionResult>('execute_maintenance_task', { taskId }),

  // Settings & history
  settings: () => call<AppSettings>('get_app_settings'),
  saveSettings: (settings: AppSettings) => call<AppSettings>('save_app_settings', { settings }),
  scanHistory: () => call<ScanLog[]>('get_scan_history'),
  cleanHistory: () => call<CleanLog[]>('get_clean_history'),
  exclusions: () => call<string[]>('get_exclusions'),
  addExclusion: (path: string) => call<void>('add_exclusion', { path }),
  removeExclusion: (path: string) => call<void>('remove_exclusion', { path }),

  // Game Mode
  game: () => call<GamingModeState>('get_gaming_mode_state'),
  setGameMode: (enable: boolean, preset: string) => call<GamingModeState>('toggle_gaming_mode', { enable, preset }),
  detectGame: () => call<DetectedGame | null>('detect_active_game'),
  backgroundApps: () => call<BackgroundAppCandidate[]>('get_background_process_candidates'),
  closeApp: (pid: number, name: string) => call<boolean>('close_background_process', { pid, name }),
  profiles: () => call<GameProfile[]>('get_custom_game_profiles'),
  addProfile: (profile: GameProfile) => call<GameProfile>('add_custom_game_profile', { profile }),
  removeProfile: (id: string) => call<void>('remove_custom_game_profile', { id }),
};

/** Subscribes to live cleaning progress. Returns an unsubscribe function. */
export async function onScanProgress(fn: (p: ScanProgress) => void): Promise<() => void> {
  if (isDesktop) {
    const { listen } = await import('@tauri-apps/api/event');
    return listen<ScanProgress>('scan-progress', (e) => fn(e.payload));
  }
  const { subscribeMockScan } = await import('./mock');
  return subscribeMockScan(fn);
}

export async function onCleanProgress(fn: (p: CleanProgress) => void): Promise<() => void> {
  if (isDesktop) {
    const { listen } = await import('@tauri-apps/api/event');
    return listen<CleanProgress>('clean-progress', (e) => fn(e.payload));
  }
  const { subscribeMockProgress } = await import('./mock');
  return subscribeMockProgress(fn);
}

/** Opens a URL in the user's browser (desktop) or a new tab (preview). */
export async function openExternal(url: string) {
  if (!/^https:\/\//.test(url)) return;
  if (isDesktop) {
    const { open } = await import('@tauri-apps/plugin-shell');
    await open(url);
  } else {
    window.open(url, '_blank', 'noopener');
  }
}
