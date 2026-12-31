import type {
  NowPlaying,
  OpenWindow,
  AppSettings,
  PetEnv,
  AppUpdate,
  BackgroundAppCandidate,
  CleanLog,
  CleanResult,
  CleanerRule,
  DetectedGame,
  DiagnosticCheckResult,
  DiskAnalysisResult,
  DuplicateScanResult,
  PurgeSummary,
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
  SystemOverview, ScanProgress, UpdateInfo, LeftoverScan, LeftoverResult, PowerPlan, LaunchIntent, FpsMeasurement, Section, CleanupHandler, DiskCleanupResult, DriverUpdate, DriverInstallResult, TweakStatus, ImportSummary, ThrottleStatus, TrendSnapshot, BatteryStatus, BatteryHealth, DevicesSnapshot, ShortcutScan,
} from '../types';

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
  const { mockInvoke } = await import('./mock');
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
  checkUpdate: () => call<UpdateInfo | null>('check_for_update'),
  installUpdate: (info: UpdateInfo) => call<void>('install_update', { info }),
  isElevated: () => call<boolean>('is_elevated'),
  setUiBusy: (busy: boolean) => call<void>('set_ui_busy', { busy }),
  throttleStatus: () => call<ThrottleStatus>('throttle_status'),
  tweaks: () => call<TweakStatus[]>('list_tweaks'),
  applyTweak: (id: string) => call<TweakStatus[]>('apply_tweak', { id }),
  undoTweak: (id: string) => call<TweakStatus[]>('undo_tweak', { id }),
  exportTweakSetup: () => call<string>('export_tweak_setup'),
  importTweakSetup: (text: string) => call<ImportSummary>('import_tweak_setup', { text }),
  trends: () => call<TrendSnapshot[]>('list_trends'),
  batteryStatus: () => call<BatteryStatus>('battery_status'),
  batteryHealth: () => call<BatteryHealth | null>('battery_health'),
  devices: () => call<DevicesSnapshot>('devices_snapshot'),
  devicesHidReport: () => call<string>('devices_hid_report'),
  deviceSetEnabled: (id: string, enabled: boolean) => call<void>('device_set_enabled', { id, enabled }),
  deviceEject: (letter: string) => call<void>('device_eject', { letter }),
  /** Progress (0..1) a long Windows tool reports for a running task, if any. */
  taskProgress: (taskId: string) => call<number | null>('task_progress', { taskId }),
  systemDriveFree: () => call<number>('system_drive_free'),
  /** Opens a page of Windows Settings (only pages NEXORA knows). */
  openWindowsSettings: (page: 'display' | 'batterysaver' | 'powersleep') => call<void>('open_windows_settings', { page }),
  notify: (title: string, body: string) => call<void>('notify', { title, body }),
  hideToTray: () => call<void>('hide_to_tray'),
  freeMemoryNow: () => call<number>('free_memory_now'),
  // Desktop widget
  widgetDiskSpace: () => call<[number, number]>('widget_disk_space'),
  widgetQuickScan: () => call<[number, number]>('widget_quick_scan'),
  widgetQuickClean: () => call<[number, number]>('widget_quick_clean'),
  widgetClose: () => call<void>('widget_close'),
  widgetShow: () => call<void>('widget_show'),
  widgetOpenApp: () => call<void>('widget_open_app'),
  widgetSetLocked: (on: boolean) => call<void>('widget_set_locked', { on }),
  // Desktop buddy
  petEnv: () => call<PetEnv | null>('pet_env'),
  petMove: (x: number, y: number) => call<void>('pet_move', { x: Math.round(x), y: Math.round(y) }),
  petRestack: () => call<void>('pet_restack'),
  petRefresh: () => call<void>('pet_refresh'),
  petSavePos: (x: number, y: number) => call<void>('pet_save_pos', { x: Math.round(x), y: Math.round(y) }),
  petCursor: () => call<[number, number] | null>('pet_cursor'),
  agentOpen: (id: string) => call<void>('agent_open', { id }),
  agentPage: (page: string) => call<void>('agent_page', { page }),
  agentDo: (text: string) => call<{ known: boolean; ok: boolean; reply: string }>('agent_do', { text }),
  agentListen: () => call<string | null>('agent_listen'),
  mediaNow: () => call<NowPlaying>('media_now'),
  mediaControl: (action: 'toggle' | 'next' | 'previous') => call<void>('media_control', { action }),
  windowsList: () => call<OpenWindow[]>('windows_list'),
  windowFocus: (hwnd: number) => call<void>('window_focus', { hwnd }),
  overlayPos: (label: string) => call<[number, number] | null>('overlay_pos', { label }),
  overlayDrag: (label: string, x: number, y: number, done: boolean) => call<void>('overlay_drag', { label, x, y, done }),
  overlayNudge: (label: string, dx: number, dy: number, reset = false) => call<void>('overlay_nudge', { label, dx, dy, reset }),
  voiceTyping: () => call<void>('voice_typing'),
  overlayArrange: (on: boolean) => call<void>('overlay_arrange', { on }),
  overlayMoved: (label: string, x: number, y: number) => call<void>('overlay_moved', { label, x, y }),
  islandSize: (w: number, h: number) => call<void>('island_size', { w, h }),
  voiceListen: (phrases: string[]) => call<string | null>('voice_listen', { phrases }),
  diskCleanupList: () => call<CleanupHandler[]>('list_disk_cleanup'),
  runDiskCleanup: (ids: string[]) => call<DiskCleanupResult>('run_disk_cleanup', { ids }),
  driverUpdates: () => call<DriverUpdate[]>('search_driver_updates'),
  installDrivers: (ids: string[]) => call<DriverInstallResult>('install_driver_updates', { ids }),
  updateStoreApps: () => call<string>('update_store_apps'),
  restartAsAdmin: (page: Section, then?: 'full-scan') => call<void>('restart_as_admin', { page, then: then ?? null }),
  takeLaunchIntent: () => call<LaunchIntent | null>('take_launch_intent'),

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
  brokenShortcuts: () => call<ShortcutScan>('find_broken_shortcuts'),
  recycleShortcuts: (paths: string[]) => call<RecycleResult>('recycle_shortcuts', { paths }),
  restore: (recordId: string) => call<string>('restore_quarantine_record', { recordId }),
  deleteQuarantined: (recordId: string) => call<void>('delete_quarantine_record', { recordId }),
  /** Frees the disk space of restorable copies. No ids means every one. History totals stay. */
  deleteQuarantinedMany: (ids: string[] | null) => call<PurgeSummary>('delete_quarantine_records', { ids }),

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
  deepUninstallStart: (appId: string) => call<string>('deep_uninstall_start', { appId }),
  appInstalled: (appId: string) => call<boolean>('app_still_installed', { appId }),
  scanLeftovers: (appId: string) => call<LeftoverScan>('scan_leftovers', { appId }),
  removeLeftovers: (appId: string, ids: string[]) => call<LeftoverResult>('remove_leftovers', { appId, ids }),
  openRegistryBackups: () => call<void>('open_registry_backups'),
  updates: () => call<AppUpdate[]>('list_app_updates'),
  upgrade: (packageId: string) => call<string>('upgrade_app', { packageId }),
  powerPlans: () => call<PowerPlan[]>('list_power_plans'),
  setPowerPlan: (guid: string) => call<void>('set_power_plan', { guid }),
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
  measureFps: (delay: number, seconds: number) => call<FpsMeasurement>('measure_fps', { delay, seconds }),
  fpsMeasurements: () => call<FpsMeasurement[]>('list_fps_measurements'),
  clearFps: () => call<void>('clear_fps_measurements'),
};

/** Something outside the page changed Game Mode (tray menu, auto start, game closed). */
export async function onGameModeChanged(fn: () => void): Promise<() => void> {
  if (isDesktop) {
    const { listen } = await import('@tauri-apps/api/event');
    return listen('game-mode-changed', () => fn());
  }
  return () => undefined;
}

/** Weekly care started while NEXORA was already open. */
export async function onLaunchIntent(fn: (i: LaunchIntent) => void): Promise<() => void> {
  if (isDesktop) {
    const { listen } = await import('@tauri-apps/api/event');
    return listen<LaunchIntent>('launch-intent', (e) => fn(e.payload));
  }
  return () => undefined;
}

/** Subscribes to live cleaning progress. Returns an unsubscribe function. */
export async function onScanProgress(fn: (p: ScanProgress) => void): Promise<() => void> {
  if (isDesktop) {
    const { listen } = await import('@tauri-apps/api/event');
    return listen<ScanProgress>('scan-progress', (e) => fn(e.payload));
  }
  const { subscribeMockScan } = await import('./mock');
  return subscribeMockScan(fn);
}

export async function onUpdateProgress(fn: (p: { done: number; total: number }) => void): Promise<() => void> {
  if (isDesktop) {
    const { listen } = await import('@tauri-apps/api/event');
    return listen<{ done: number; total: number }>('update-progress', (e) => fn(e.payload));
  }
  const { subscribeMockUpdate } = await import('./mock');
  return subscribeMockUpdate(fn);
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
