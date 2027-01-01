// Mirrors the Rust structs in src-tauri/core. Keep field names in sync.

export type RiskLevel = 'Low' | 'Medium' | 'High';

export interface DriveInfo {
  mount_point: string;
  name: string;
  total_bytes: number;
  available_bytes: number;
  file_system: string;
}

export interface SystemOverview {
  computer_name: string;
  os_name: string;
  os_version: string;
  cpu_model: string;
  cpu_cores: number;
  cpu_usage_pct: number;
  total_memory_bytes: number;
  used_memory_bytes: number;
  total_swap_bytes: number;
  used_swap_bytes: number;
  uptime_seconds: number;
  drives: DriveInfo[];
}

export interface RealtimeMetrics {
  cpu_usage_pct: number;
  used_memory_bytes: number;
  total_memory_bytes: number;
  processes_count: number;
}

export interface ProcessItem {
  pid: number;
  name: string;
  memory_bytes: number;
  cpu_usage: number;
  is_system_critical: boolean;
}

export interface CleanerRule {
  id: string;
  name: string;
  description: string;
  category: string;
  risk_level: RiskLevel;
  target_paths: string[];
  extensions: string[];
  name_prefixes: string[];
  min_age_hours: number;
  enabled_by_default: boolean;
  requires_admin: boolean;
  after_effect: string;
}

export interface CandidateFile {
  path: string;
  size: number;
  rule_id: string;
  risk_level: RiskLevel;
}

export interface ScanCategoryResult {
  rule_id: string;
  name: string;
  category: string;
  description: string;
  after_effect: string;
  risk_level: RiskLevel;
  requires_admin: boolean;
  enabled_by_default: boolean;
  file_count: number;
  total_size: number;
  files: CandidateFile[];
  skipped_protected: number;
  source: string;
  warning: string | null;
  /** The app that owns this cache is open; files it's using are skipped. */
  app_open?: boolean;
}

export interface ScanSummary {
  scan_id: string;
  total_files: number;
  total_bytes: number;
  categories: ScanCategoryResult[];
  scan_duration_ms: number;
}

export interface QuarantinedItemInfo {
  id: string;
  original_path: string;
  quarantined_path: string;
  file_size: number;
}

export interface CleanResult {
  cleaned_files: number;
  cleaned_bytes: number;
  skipped_files: number;
  changed_since_scan: number;
  errors: string[];
  quarantine_id: string | null;
  quarantined_items: QuarantinedItemInfo[];
  cancelled: boolean;
}

export interface PurgeSummary {
  removed: number;
  bytes: number;
  failed: number;
}

export interface QuarantineRecord {
  id: string;
  original_path: string;
  quarantined_path: string;
  file_size: number;
  timestamp: string;
}

export interface StartupEntry {
  id: string;
  name: string;
  command: string;
  location: string;
  enabled: boolean;
  is_protected: boolean;
  requires_admin: boolean;
}

export interface InstalledApp {
  id: string;
  name: string;
  publisher: string;
  version: string;
  install_date: string;
  estimated_size_bytes: number;
  uninstall_string: string | null;
  can_uninstall: boolean;
  install_location?: string;
  icon_dir?: string;
}

export interface Leftover {
  id: string;
  kind: 'folder' | 'registry';
  path: string;
  size_bytes: number;
  reason: string;
  needs_admin: boolean;
  confident: boolean;
}

export interface LeftoverScan {
  app_name: string;
  items: Leftover[];
  total_bytes: number;
}

export interface LeftoverResult {
  removed: number;
  freed_bytes: number;
  failed: string[];
  backup_file: string | null;
}

export interface AppUpdate {
  name: string;
  id: string;
  current_version: string;
  available_version: string;
  source: string;
}

export interface DiagnosticCheckResult {
  id: string;
  title: string;
  category: string;
  status: 'Optimal' | 'Good' | 'Warning';
  details: string;
  is_actionable: boolean;
}

export interface MaintenanceTask {
  id: string;
  title: string;
  description: string;
  requires_admin: boolean;
  requires_restart: boolean;
  reversible: boolean;
  /** Typical duration, e.g. "15 to 40 min". */
  estimate: string;
}

export interface MaintenanceExecutionResult {
  task_id: string;
  success: boolean;
  message: string;
}

export interface LargeFileItem {
  path: string;
  name: string;
  size: number;
  extension: string;
}

export interface DiskAnalysisResult {
  target_path: string;
  total_scanned_bytes: number;
  file_count: number;
  extension_breakdown: Record<string, number>;
  largest_files: LargeFileItem[];
}

export interface DuplicateGroup {
  file_size: number;
  sha256_hash: string;
  file_paths: string[];
}

export interface DuplicateScanResult {
  total_examined_files: number;
  duplicate_groups: DuplicateGroup[];
  potential_reclaimable_bytes: number;
}

export interface RecycleResult {
  recycled: number;
  freed_bytes: number;
  refused: string[];
}

export interface KnownFolder {
  id: string;
  label: string;
  path: string;
}

export type Theme = 'aurora' | 'midnight' | 'daylight';
export type GamePreset = 'Balanced' | 'Performance' | 'Maximum';

export interface AppSettings {
  theme: Theme;
  quarantine_enabled: boolean;
  keep_quarantine_days: number;
  auto_check_updates: boolean;
  telemetry_enabled: boolean;
  lite_mode: boolean | null;
  auto_game_mode: boolean;
  game_preset: GamePreset;
  reduce_motion: boolean;
  onboarded: boolean;
  community_rules: boolean;
  update_check: boolean;
  streaming: boolean;
  weekly_care: boolean;
  weekly_care_day: WeekDay;
  weekly_care_hour: number;
  close_to_tray: boolean;
  start_with_windows: boolean;
  memory_care_minutes: number;
  notifications: boolean;
  guide_seen: string;
  guide_hidden: boolean;
  smart_throttle: boolean;
  battery_mode: boolean;
  /** Charge (%) at which Windows Energy Saver turns on; 100 = when unplugged. */
  battery_saver_at: number;
  /** Background cleanup every N days, 0 = off. */
  auto_clean_days: number;
  low_disk_alert: boolean;
  device_alerts: boolean;
  device_tray: boolean;
  device_strip: boolean;
  bar_enabled: boolean;
  bar_opacity: number;
  bar_blur: boolean;
  bar_top: boolean;
  bar_search: 'hidden' | 'icon' | 'label' | 'box';
  bar_task_view: boolean;
  bar_start: 'glass' | 'logo' | 'orb' | 'nexora';
  bar_size: 'small' | 'medium' | 'large';
  bar_clock: boolean;
  island_on: boolean;
  overlay_seeded: boolean;
  clock_on: boolean;
  clock_pos: 'tc' | 'tr' | 'tl' | 'br' | 'bl' | 'c';
  clock_24h: boolean;
  layout_locked: boolean;
  speak_auto: boolean;
  layout_v2: boolean;
  bar_align: 'left' | 'center' | 'right';
  bar_flush: boolean;
  island_dx: number;
  island_dy: number;
  clock_dx: number;
  clock_dy: number;
  widget_on_close: boolean;
  widget_on_top: boolean;
  widget_locked: boolean;
  widget_animated: boolean;
  /** The roaming desktop buddy (Nex or Mira) that lives with the widget. */
  pet_on: boolean;
  pet_kind: 'nex' | 'mira';
  pet_roam: boolean;
  pet_voice: boolean;
  pet_menu: boolean;
  pet_stay: boolean;
  pet_x: number | null;
  pet_y: number | null;
  pet_hat: string;
  pet_tee: string;
  pet_visor: string;
  pet_skin: string;
  widget_x: number | null;
  widget_y: number | null;
}

export type PetEnv = {
  area: { x: number; y: number; w: number; h: number };
  scale: number;
  pet: { x: number; y: number; w: number; h: number };
  widget: { x: number; y: number; w: number; h: number } | null;
  feetX: number;
  feetY: number;
  seatOverlap: number;
};

export type WeekDay = 'MON' | 'TUE' | 'WED' | 'THU' | 'FRI' | 'SAT' | 'SUN';

export interface LaunchIntent {
  page: Section | null;
  wait_pid: number | null;
  care: boolean;
  tray?: boolean;
  full?: boolean;
}

export interface FrameStats {
  frames: number;
  seconds: number;
  avg_fps: number;
  low1_fps: number;
  median_ms: number;
  p99_ms: number;
  hitches: number;
}

export interface FpsMeasurement {
  id: string;
  game: string;
  executable: string;
  taken_at: string;
  game_mode: boolean;
  preset: string | null;
  stats: FrameStats;
}

export interface ScanLog {
  id: string;
  timestamp: string;
  total_files: number;
  total_bytes: number;
  duration_ms: number;
}

export interface CleanLog {
  id: string;
  timestamp: string;
  cleaned_files: number;
  cleaned_bytes: number;
  skipped_files: number;
  quarantine_id: string | null;
}

export interface GameProfile {
  id: string;
  name: string;
  executable: string;
  priority: string;
  auto_detect: boolean;
}

export interface DetectedGame {
  name: string;
  executable: string;
  pid: number;
  cpu_usage: number;
  memory_bytes: number;
  source: 'profile' | 'library' | 'fullscreen';
  start_time: number;
}

export interface BackgroundAppCandidate {
  pid: number;
  name: string;
  memory_bytes: number;
  cpu_usage: number;
  is_safe_to_close: boolean;
  category: string;
}

export interface GamingLogEntry {
  timestamp: string;
  event_type: string;
  message: string;
}

export interface BoostAction {
  id: string;
  label: string;
  detail: string;
  applied: boolean;
}

export interface SystemTier {
  total_ram_gb: number;
  logical_cpus: number;
  is_low_end: boolean;
  recommended_preset: GamePreset;
  on_battery: boolean | null;
}

export interface GamingModeState {
  is_enabled: boolean;
  preset: GamePreset;
  active_game: DetectedGame | null;
  session_start: string | null;
  session_duration_seconds: number;
  original_power_scheme_guid: string | null;
  current_power_scheme_name: string;
  managed_processes_count: number;
  activity_logs: GamingLogEntry[];
  actions: BoostAction[];
  system_tier: SystemTier;
  auto_game_mode: boolean;
  recovered_from_crash: boolean;
}

export interface UpdateInfo {
  version: string;
  current: string;
  notes: string;
  page_url: string;
  installer_url: string;
  installer_size: number;
  sums_url: string;
  published_at: string;
  in_place?: boolean;
}

export interface PowerPlan {
  guid: string;
  name: string;
  active: boolean;
}

export interface ScanProgress {
  rules_done: number;
  rules_total: number;
  files_found: number;
  bytes_found: number;
  current: string;
  elapsed_ms: number;
}

export interface RecycleBinInfo {
  bytes: number;
  items: number;
}

export type Section =
  | 'care'
  | 'cleaner'
  | 'protection'
  | 'performance'
  | 'taskmanager'
  | 'devices'
  | 'customize'
  | 'agent'
  | 'game'
  | 'apps'
  | 'clutter'
  | 'health'
  | 'history'
  | 'settings';

export interface ProtectionStatus {
  defender_available: boolean;
  realtime_protection: boolean | null;
  signature_age_days: number | null;
  quick_scan_age_days: number | null;
  last_quick_scan_minutes?: number | null;
  tamper_protection: boolean | null;
  products: Array<{ name: string; enabled: boolean; up_to_date: boolean }>;
  verdict: 'protected' | 'attention' | 'unknown';
  summary: string;
}

export interface ClutterItem {
  path: string;
  name: string;
  size: number;
  kind: string;
  age_days: number;
}

export interface ClutterScan {
  folder: string;
  items: ClutterItem[];
  total_bytes: number;
}

export interface CleanProgress {
  rule_id: string;
  files_done: number;
  bytes_done: number;
  total_files: number;
  total_bytes: number;
  finished: boolean;
}

export interface CommunityInfo {
  bundled_entries: number;
  source: string;
  license: string;
}

export interface CleanupHandler {
  id: string;
  label: string;
  note: string;
  default_on: boolean;
  size_bytes: number | null;
}

export interface DiskCleanupResult {
  success: boolean;
  freed_bytes: number;
  message: string;
}

export interface DriverUpdate {
  id: string;
  title: string;
  class: string;
  manufacturer: string;
  date: string;
  size_bytes: number;
}

export interface DriverInstallResult {
  success: boolean;
  installed: number;
  restart_needed: boolean;
  message: string;
}

export interface ImportSummary {
  applied: number;
  already: number;
  skipped: number;
}

export interface TweakStatus {
  id: string;
  category: string;
  title: string;
  body: string;
  effect: string;
  admin: boolean;
  applied: boolean;
  undoable: boolean;
  frees_bytes: number | null;
}

export interface ThrottleStatus {
  enabled: boolean;
  slowed_now: string[];
  times_helped: number;
}

export interface BrokenShortcut {
  path: string;
  name: string;
  target: string;
  place: string;
}

export interface ShortcutScan {
  items: BrokenShortcut[];
  checked: number;
}

export interface DeviceBattery {
  id: string;
  name: string;
  kind: 'bluetooth' | 'controller' | 'hid';
  icon: 'headset' | 'mouse' | 'keyboard' | 'controller' | 'other';
  percent: number;
  approx: boolean;
  wired: boolean;
  charging: boolean;
}

export interface ToggleDevice {
  id: string;
  name: string;
  kind: 'bluetooth' | 'camera' | 'usb_drive' | 'phone';
  enabled: boolean;
}

export interface UsbDrive {
  letter: string;
  label: string;
  size_bytes: number;
  free_bytes: number;
}

export interface DevicesSnapshot {
  batteries: DeviceBattery[];
  devices: ToggleDevice[];
  drives: UsbDrive[];
  can_toggle: boolean;
}

export interface BatteryStatus {
  present: boolean;
  on_battery: boolean;
  charging: boolean;
  percent: number | null;
  seconds_left: number | null;
  saver_on: boolean;
}

export interface BatteryHealth {
  name: string;
  chemistry: string;
  design_mwh: number;
  full_mwh: number;
  health_pct: number;
  cycles: number | null;
}

export interface TrendSnapshot {
  date: string;
  disk_free: number;
  disk_total: number;
  ram_used_pct: number;
  startup_apps: number;
  boot_seconds: number | null;
}

/** What is playing in Windows' media controls. */
export interface NowPlaying {
  active: boolean;
  playing: boolean;
  title: string;
  artist: string;
  pos?: number;
  len?: number;
}

export interface OpenWindow {
  hwnd: number;
  title: string;
  app: string;
  active: boolean;
}
