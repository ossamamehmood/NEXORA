// Preview data used only when the UI runs in a normal browser (development,
// website screenshots). The desktop app always talks to the real engine.
import type {
  AppSettings,
  CleanResult,
  GamingModeState,
  ScanCategoryResult,
  ScanSummary,
} from '../types';

const GB = 1024 ** 3;
const MB = 1024 ** 2;
const now = () => new Date().toISOString();
const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));

let settings: AppSettings = {
  theme: 'aurora',
  quarantine_enabled: true,
  keep_quarantine_days: 14,
  auto_check_updates: false,
  telemetry_enabled: false,
  lite_mode: null,
  auto_game_mode: false,
  game_preset: 'Performance',
  reduce_motion: false,
  onboarded: typeof location !== 'undefined' && location.search.includes('capture'),
  community_rules: false,
  update_check: true,
  streaming: false,
  weekly_care: false,
  weekly_care_day: 'SUN',
  weekly_care_hour: 19,
  close_to_tray: true,
  start_with_windows: false,
  memory_care_minutes: 30,
  notifications: true,
  guide_seen: '',
  // Screenshots (?capture) skip the guide unless ?guide is added.
  smart_throttle: true,
  battery_mode: true,
  battery_saver_at: 100,
  auto_clean_days: 7,
  low_disk_alert: true,
  device_alerts: true,
  device_tray: false,
  device_strip: true,
  bar_enabled: false,
  bar_opacity: 55,
  bar_blur: true,
  bar_top: false,
  bar_search: 'box',
  bar_task_view: false,
  bar_start: 'logo',
  bar_size: 'medium',
  bar_clock: true,
  island_on: true,
  overlay_seeded: true,
  clock_on: false,
  clock_pos: 'tc',
  clock_24h: false,
  layout_locked: true,
  speak_auto: true,
  layout_v2: true,
  bar_align: 'center',
  bar_flush: false,
  island_dx: 0,
  island_dy: 0,
  clock_dx: 0,
  clock_dy: 0,
  widget_on_close: true,
  widget_on_top: true,
  widget_locked: false,
  widget_animated: true,
  pet_on: true,
  pet_kind: typeof location !== 'undefined' && location.search.includes('mira') ? 'mira' : 'nex',
  pet_roam: true,
  pet_voice: false,
  pet_menu: true,
  pet_stay: false,
  pet_x: null,
  pet_y: null,
  pet_hat: 'white',
  pet_tee: 'tiedye',
  pet_visor: 'aurora',
  pet_skin: 'light',
  widget_x: null,
  widget_y: null,
  guide_hidden: typeof location !== 'undefined' && location.search.includes('capture') && !location.search.includes('guide'),
};

let tweaks: import('../types').TweakStatus[] = [
  { id: 'visual_effects', category: 'Speed', title: 'Visual effects for best performance', body: 'Turns off window animations, fades and shadows that cost a slow PC the most. Text stays smooth.', effect: 'Takes full effect after you sign out and back in.', admin: false, applied: false, undoable: false, frees_bytes: null },
  { id: 'transparency', category: 'Speed', title: 'Transparency effects off', body: 'The see-through Start menu and taskbar use the graphics chip all the time. Solid colours are lighter.', effect: 'Right away.', admin: false, applied: true, undoable: true, frees_bytes: null },
  { id: 'background_apps', category: 'Speed', title: 'Stop Store apps running in the background', body: "Store apps like Weather, News or Photos stop working in the background when you're not using them. Notifications from apps you open still work.", effect: 'Right away.', admin: false, applied: false, undoable: false, frees_bytes: null },
  { id: 'game_dvr', category: 'Gaming', title: 'Background game recording off', body: "Xbox Game Bar's always-on recording quietly costs FPS. You can still record clips with OBS or turn this back on.", effect: 'Next time a game starts.', admin: false, applied: false, undoable: false, frees_bytes: null },
  { id: 'storage_sense', category: 'Disk', title: 'Storage Sense on', body: "Windows' own cleaner empties temp files automatically when space runs low, so the disk doesn't fill up between scans.", effect: 'Right away.', admin: false, applied: false, undoable: false, frees_bytes: null },
  { id: 'advertising_id', category: 'Privacy', title: "Advertising ID off", body: "Apps can no longer use your personal advertising ID to follow you across apps. Apps keep working; ads just aren't tailored to you.", effect: "Right away.", admin: false, applied: false, undoable: false, frees_bytes: null },
  { id: 'tailored_experiences', category: 'Privacy', title: "No tailored tips from your diagnostic data", body: "Stops Windows using your diagnostic data to pick personalised tips, ads and recommendations.", effect: "Right away.", admin: false, applied: false, undoable: false, frees_bytes: null },
  { id: 'bing_search', category: 'Privacy', title: "Keep web results out of Start search", body: "Start search looks only at your PC and apps. Typing there no longer sends what you type to Bing.", effect: "Right away.", admin: false, applied: false, undoable: false, frees_bytes: null },
  { id: 'start_suggestions', category: 'Ads and suggestions', title: "Stop Windows suggestions and silent app installs", body: "Turns off suggested apps, promoted tiles, tips popups and the silent installs of sponsored apps. Apps you already have are not touched.", effect: "Right away; some changes show after you sign in again.", admin: false, applied: false, undoable: false, frees_bytes: null },
  { id: 'lock_screen_ads', category: 'Ads and suggestions', title: "Lock screen without ads and tips", body: "The lock screen stops showing fun facts, tips and promotions next to the picture.", effect: "Next time you lock your PC.", admin: false, applied: false, undoable: false, frees_bytes: null },
  { id: 'start_recommendations', category: 'Ads and suggestions', title: "Start menu without recommendations", body: "Hides the Recommended and account promotion rows in the Windows 11 Start menu. Your pinned apps stay.", effect: "Right away.", admin: false, applied: false, undoable: false, frees_bytes: null },
  { id: 'setup_nag', category: 'Ads and suggestions', title: "No finish-setting-up-your-device nags", body: "Stops the full-screen and notification reminders asking you to finish Windows setup.", effect: "Right away.", admin: false, applied: false, undoable: false, frees_bytes: null },
  { id: 'copilot_button', category: 'Ads and suggestions', title: "Hide the Copilot button", body: "Removes the Copilot button from the taskbar. You can still open Copilot from the Start menu if you want it.", effect: "Right away.", admin: false, applied: false, undoable: false, frees_bytes: null },
  { id: 'file_extensions', category: 'Explorer', title: "Always show file extensions", body: "Shows .pdf, .exe and .docx at the end of file names, so a program disguised as \"invoice.pdf.exe\" is easy to spot.", effect: "Right away.", admin: false, applied: false, undoable: false, frees_bytes: null },
  { id: 'task_view_button', category: 'Explorer', title: "Hide the Task View button", body: "Takes the Task View button off the taskbar. Win+Tab still works.", effect: "Right away.", admin: false, applied: false, undoable: false, frees_bytes: null },
  { id: 'startup_delay', category: 'Speed', title: "Start your startup apps sooner", body: "Windows waits about 10 seconds after sign-in before it starts your startup apps. This removes that wait, so the desktop is ready sooner.", effect: "Next time you sign in.", admin: false, applied: false, undoable: false, frees_bytes: null },
  { id: 'game_bar_popups', category: 'Gaming', title: "Game Bar tips and controller shortcut off", body: "Stops the Xbox Game Bar startup tips and stops the controller's Xbox button opening Game Bar over your game.", effect: "Next time a game starts.", admin: false, applied: false, undoable: false, frees_bytes: null },
  { id: "widgets_button", category: "Ads and suggestions", title: "Hide the Widgets and news button", body: "Takes the Widgets button (weather and news feed) off the taskbar. You can still open Widgets with Win+W.", effect: "Right away.", admin: false, applied: false, undoable: false, frees_bytes: null },
  { id: "chat_button", category: "Ads and suggestions", title: "Hide the Chat button", body: "Removes the Chat (Teams) button from the taskbar. Teams itself is not touched.", effect: "Right away.", admin: false, applied: false, undoable: false, frees_bytes: null },
  { id: "settings_suggestions", category: "Ads and suggestions", title: "No suggestions in the Settings app", body: "Stops the Settings app showing suggested content, tips and promotions in its pages.", effect: "Right away.", admin: false, applied: false, undoable: false, frees_bytes: null },
  { id: "explorer_promos", category: "Ads and suggestions", title: "No promotions in File Explorer", body: "Stops File Explorer showing sync provider notices and upsell banners above your files.", effect: "Right away.", admin: false, applied: false, undoable: false, frees_bytes: null },
  { id: "search_highlights", category: "Privacy", title: "Plain Start search, no highlights", body: "Removes the daily search highlights picture and keeps Start search from querying your work or Microsoft account in the cloud.", effect: "Right away.", admin: false, applied: false, undoable: false, frees_bytes: null },
  { id: "typing_data", category: "Privacy", title: "Stop collecting typing and handwriting data", body: "Windows stops gathering what you type and write to build its word suggestions. Autocorrect keeps working.", effect: "Right away.", admin: false, applied: false, undoable: false, frees_bytes: null },
  { id: "feedback_prompts", category: "Privacy", title: "No feedback pop-ups", body: "Windows stops asking you to rate things and give feedback.", effect: "Right away.", admin: false, applied: false, undoable: false, frees_bytes: null },
  { id: "start_tracking", category: "Privacy", title: "Do not track apps and files for Start", body: "Start stops remembering which apps you launch and which files you open to build its Most used and Recent lists. Pinned apps stay.", effect: "Right away.", admin: false, applied: false, undoable: false, frees_bytes: null },
  { id: "explorer_this_pc", category: "Explorer", title: "Open File Explorer on This PC", body: "New Explorer windows open on This PC (your drives) instead of Home with recent and pinned files.", effect: "Next time you open Explorer.", admin: false, applied: false, undoable: false, frees_bytes: null },
  { id: "snap_flyout", category: "Explorer", title: "No snap layout pop-up on the maximize button", body: "Stops the layout picker appearing when you hover the maximize button. Win+Z and dragging to the screen edge still snap windows.", effect: "Right away.", admin: false, applied: false, undoable: false, frees_bytes: null },
  { id: "aero_shake", category: "Explorer", title: "Turn off shake to minimize", body: "Shaking a window by its title bar no longer minimizes all your other windows, a common accident with a mouse or touchpad.", effect: "Right away.", admin: false, applied: false, undoable: false, frees_bytes: null },
  { id: "telemetry_tasks", category: "Privacy", title: "Pause Windows data-collection tasks", body: "Turns off six scheduled tasks that gather usage and compatibility data (the Customer Experience Improvement Program and feedback tasks). Windows Update, Defender and your apps are not touched, and Undo turns them back on.", effect: "Right away. Needs administrator rights.", admin: true, applied: false, undoable: false, frees_bytes: null },
  { id: 'hibernation', category: 'Disk', title: 'Hibernation off', body: 'Deletes hiberfil.sys, often 3 to 13 GB. Sleep keeps working, but Hibernate and Fast Startup stop until you undo this.', effect: 'Right away. Needs administrator rights.', admin: true, applied: false, undoable: false, frees_bytes: 6_400_000_000 },
];
const taskStarts: Record<string, number> = {};
const trends: import('../types').TrendSnapshot[] = Array.from({ length: 30 }, (_, i) => {
  const d = new Date(Date.now() - (29 - i) * 864e5);
  return {
    date: d.toISOString().slice(0, 10),
    disk_free: (38 + i * 0.55 + (i > 12 ? 9 : 0) + Math.sin(i) * 0.8) * 1e9,
    disk_total: 256e9,
    ram_used_pct: Math.round((78 - i * 0.6 + Math.cos(i) * 3) * 10) / 10,
    startup_apps: i < 12 ? 14 : 8,
    boot_seconds: i % 3 === 0 ? Math.round((52 - i * 0.7) * 10) / 10 : null,
  };
});

const fpsStat = (avg: number, low: number, hitches: number) => ({ frames: Math.round(avg * 60), seconds: 60, avg_fps: avg, low1_fps: low, median_ms: Math.round(100000 / avg) / 100, p99_ms: Math.round(100000 / low) / 100, hitches });
let fps: import('../types').FpsMeasurement[] = [
  { id: 'f2', game: 'Counter-Strike 2', executable: 'cs2.exe', taken_at: new Date(Date.now() - 600e3).toISOString(), game_mode: true, preset: 'Performance', stats: fpsStat(212.4, 148.9, 3) },
  { id: 'f1', game: 'Counter-Strike 2', executable: 'cs2.exe', taken_at: new Date(Date.now() - 1500e3).toISOString(), game_mode: false, preset: null, stats: fpsStat(196.8, 121.3, 17) },
];

type ProgressFn = (p: import('../types').CleanProgress) => void;
const progressListeners = new Set<ProgressFn>();
export function subscribeMockProgress(fn: ProgressFn) {
  progressListeners.add(fn);
  return () => progressListeners.delete(fn);
}
type UpdFn = (p: { done: number; total: number }) => void;
const updListeners = new Set<UpdFn>();
export function subscribeMockUpdate(fn: UpdFn) {
  updListeners.add(fn);
  return () => updListeners.delete(fn);
}
type ScanFn = (p: import('../types').ScanProgress) => void;
const scanListeners = new Set<ScanFn>();
export function subscribeMockScan(fn: ScanFn) {
  scanListeners.add(fn);
  return () => scanListeners.delete(fn);
}
let mockCancel = false;
let uninstallAt = 0;
let powerPlans = [
  { guid: '381b4222-f694-41f0-9685-ff5bb260df2e', name: 'Balanced', active: true },
  { guid: '8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c', name: 'High performance', active: false },
  { guid: 'a1841308-3541-4fab-bc81-f71556f20b4a', name: 'Power saver', active: false },
];
let exclusions: string[] = [];
let lastScan: ScanSummary | null = null;
let quarantine: Array<{ id: string; original_path: string; quarantined_path: string; file_size: number; timestamp: string }> = [];
let cleanedRules = new Set<string>();
let cleanHistory: Array<{ id: string; timestamp: string; cleaned_files: number; cleaned_bytes: number; skipped_files: number; quarantine_id: string | null }> = [];

const user = 'C:\\Users\\Alex\\AppData';
const cat = (
  rule_id: string,
  name: string,
  category: string,
  description: string,
  after_effect: string,
  count: number,
  size: number,
  opts: Partial<ScanCategoryResult> = {},
): ScanCategoryResult => ({
  rule_id,
  name,
  category,
  description,
  after_effect,
  source: 'builtin',
  warning: null,
  risk_level: 'Low',
  requires_admin: false,
  enabled_by_default: true,
  file_count: count,
  total_size: size,
  skipped_protected: 0,
  files: Array.from({ length: Math.min(count, 6) }, (_, i) => ({
    path: `${user}\\Local\\${name.replace(/\s/g, '')}\\cache_${String(i + 1).padStart(4, '0')}.tmp`,
    size: Math.round(size / Math.max(1, count)) * (6 - i),
    rule_id,
    risk_level: 'Low' as const,
  })),
  ...opts,
});

function scanResult(): ScanSummary {
  const categories = [
    cat('user_temp', 'User Temporary Files', 'System', 'Leftovers that apps and installers write to your temp folder', 'Nothing. Apps create new temp files when they need them.', 4821, 2.31 * GB),
    cat('win_update_cache', 'Windows Update Download Cache', 'System', 'Update packages that were already installed', 'Nothing for installed updates.', 312, 1.62 * GB, { requires_admin: true }),
    cat('thumb_cache', 'Explorer Thumbnail Cache', 'System', 'Cached previews of images, videos and documents', 'Explorer rebuilds thumbnails the next time you open a folder.', 9, 418 * MB),
    cat('chrome_cache', 'Google Chrome Cache', 'Browsers', 'Cached images, scripts and compiled code from websites (all profiles)', 'Websites load a little slower once. Logins, passwords, history and cookies are never touched.', 11482, 1.08 * GB, { app_open: true }),
    cat('edge_cache', 'Microsoft Edge Cache', 'Browsers', 'Cached images, scripts and compiled code from websites (all profiles)', 'Websites load a little slower once. Logins and history are never touched.', 3911, 612 * MB),
    cat('discord_cache', 'Discord Cache', 'Applications', 'Cached media, compiled scripts and GPU data', 'Discord reloads images once. Messages and sign-in are untouched.', 2210, 734 * MB),
    cat('steam_cache', 'Steam Web Cache', 'Gaming', 'Store and community page cache from the Steam client', 'Steam store pages reload once. Games and saves are untouched.', 1402, 388 * MB),
    cat('gpu_shader_cache', 'GPU Shader Caches', 'Gaming', 'Compiled shaders for DirectX, Vulkan and OpenGL', 'Games recompile shaders on next launch, which can stutter for a few minutes.', 640, 1.21 * GB, { risk_level: 'Medium', enabled_by_default: false }),
    cat('crash_dumps', 'Application Crash Dumps', 'Diagnostics', 'Memory dumps saved when apps crashed', 'You lose old crash data developers might ask for.', 14, 903 * MB),
    cat('npm_cache', 'npm Package Cache', 'Developer', 'Downloaded package archives from the npm registry', 'The next npm install downloads packages again.', 8100, 2.9 * GB, { risk_level: 'Medium', enabled_by_default: false }),
  ].map((c) => (cleanedRules.has(c.rule_id) ? { ...c, file_count: 0, total_size: 0, files: [] } : c));
  return {
    scan_id: crypto.randomUUID(),
    total_files: categories.reduce((a, c) => a + c.file_count, 0),
    total_bytes: categories.reduce((a, c) => a + c.total_size, 0),
    categories,
    scan_duration_ms: 1840,
  };
}

let game: GamingModeState = {
  is_enabled: false,
  preset: 'Performance',
  active_game: null,
  session_start: null,
  session_duration_seconds: 0,
  original_power_scheme_guid: null,
  current_power_scheme_name: 'Balanced',
  managed_processes_count: 0,
  activity_logs: [{ timestamp: now(), event_type: 'System', message: 'Game Mode ready. Nothing runs in the background until you turn it on.' }],
  actions: [],
  system_tier: { total_ram_gb: 16, logical_cpus: 12, is_low_end: false, recommended_preset: 'Performance', on_battery: false },
  auto_game_mode: false,
  recovered_from_crash: false,
};

const detected = { name: 'Counter-Strike 2', executable: 'cs2.exe', pid: 18244, cpu_usage: 38.2, memory_bytes: 3.4 * GB, source: 'profile' as const, start_time: 0 };

let tick = 0;

export async function mockInvoke<T>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
  await wait(cmd === 'execute_cleaner' ? 100 : 120);
  const r = (v: unknown) => v as T;
  switch (cmd) {
    case 'get_system_overview':
      return r({
        computer_name: 'ALEX-PC',
        os_name: 'Windows',
        os_version: '11 (26100)',
        cpu_model: 'AMD Ryzen 5 5600X 6-Core Processor',
        cpu_cores: 12,
        cpu_usage_pct: 18,
        total_memory_bytes: 16 * GB,
        used_memory_bytes: 9.2 * GB,
        total_swap_bytes: 0,
        used_swap_bytes: 0,
        uptime_seconds: 3 * 86400 + 4 * 3600,
        drives: [
          { mount_point: 'C:\\', name: 'Windows', total_bytes: 476 * GB, available_bytes: 61 * GB, file_system: 'NTFS' },
          { mount_point: 'D:\\', name: 'Games', total_bytes: 931 * GB, available_bytes: 402 * GB, file_system: 'NTFS' },
        ],
      });
    case 'get_realtime_metrics': {
      tick++;
      const wave = Math.sin(tick / 3) * 8 + Math.random() * 6;
      const base = game.is_enabled ? 46 : 14;
      return r({ cpu_usage_pct: Math.max(2, base + wave), used_memory_bytes: (game.is_enabled ? 11.1 : 9.2) * GB + wave * 20 * MB, total_memory_bytes: 16 * GB, processes_count: 212 });
    }
    case 'get_processes':
      return r(
        [
          ['chrome.exe', 1.9 * GB, 6.2],
          ['Discord.exe', 612 * MB, 1.1],
          ['Code.exe', 845 * MB, 2.4],
          ['explorer.exe', 210 * MB, 0.4],
          ['Spotify.exe', 388 * MB, 0.9],
          ['OneDrive.exe', 120 * MB, 0.2],
          ['svchost.exe', 96 * MB, 0.3],
          ['MsMpEng.exe', 240 * MB, 1.3],
          ['steam.exe', 330 * MB, 0.6],
          ['Teams.exe', 702 * MB, 1.8],
        ].map(([name, mem, cpu], i) => ({
          pid: 4000 + i * 37,
          name,
          memory_bytes: mem,
          cpu_usage: cpu,
          is_system_critical: ['explorer.exe', 'svchost.exe', 'MsMpEng.exe'].includes(name as string),
        })),
      );
    case 'terminate_process':
    case 'close_background_process':
      return r(true);
    case 'run_system_diagnostics':
      return r([
        { id: 'storage_C', title: 'Drive C:\\', category: 'Storage', status: 'Good', details: 'C:\\ is 87% full (61 GB free).', is_actionable: false },
        { id: 'storage_D', title: 'Drive D:\\', category: 'Storage', status: 'Optimal', details: 'D:\\ has 402 GB free (57% used).', is_actionable: false },
        { id: 'memory_check', title: 'Memory', category: 'Memory', status: 'Optimal', details: '57% of 16 GB RAM in use.', is_actionable: false },
        { id: 'uptime', title: 'Time since restart', category: 'System', status: 'Optimal', details: 'Restarted 3 day(s) ago.', is_actionable: false },
        { id: 'pending_reboot', title: 'Pending restart', category: 'Updates', status: 'Optimal', details: 'No restart is pending.', is_actionable: false },
        { id: 'startup_load', title: 'Startup apps', category: 'Performance', status: 'Warning', details: '14 apps start with Windows. Turning some off in Performance speeds up sign-in.', is_actionable: true },
        { id: 'recycle_bin', title: 'Recycle Bin', category: 'Storage', status: 'Good', details: '312 items use 2.4 GB. You can empty it from Health.', is_actionable: true },
      ]);
    case 'get_recycle_bin_info':
      return r({ bytes: 2.4 * GB, items: 312 });
    case 'get_app_version':
      return r('2.30.0');
    case 'get_cleaner_rules':
      return r([]);
    case 'scan_cleaner': {
      const result = scanResult();
      const total = result.categories.length;
      let files = 0;
      let bytesFound = 0;
      for (let i = 0; i < total; i++) {
        await wait(1400 / total);
        files += result.categories[i].file_count;
        bytesFound += result.categories[i].total_size;
        scanListeners.forEach((f) => f({ rules_done: i + 1, rules_total: total, files_found: files, bytes_found: bytesFound, current: result.categories[i].name, elapsed_ms: ((i + 1) * 1400) / total }));
      }
      lastScan = result;
      return r(lastScan);
    }
    case 'cancel_clean':
      mockCancel = true;
      return r(undefined);
    case 'get_community_info':
      return r({ bundled_entries: 4068, source: 'https://github.com/MoscaDotTo/Winapp2', license: 'CC BY-SA 4.0' });
    case 'get_protection_status':
      await wait(500);
      return r({ defender_available: true, realtime_protection: true, signature_age_days: 0, quick_scan_age_days: 3, last_quick_scan_minutes: 4, tamper_protection: true, products: [{ name: 'Microsoft Defender Antivirus', enabled: true, up_to_date: true }], verdict: 'protected', summary: 'Microsoft Defender Antivirus is on and up to date.' });
    case 'run_quick_scan':
      await wait(2500);
      return r('Quick scan finished. No threats found.');
    case 'deep_uninstall_start':
      uninstallAt = Date.now();
      return r('Opened the uninstaller.');
    case 'app_still_installed':
      return r(Date.now() - uninstallAt < 3000);
    case 'scan_leftovers':
      await wait(700);
      return r({
        app_name: 'Super Notes',
        total_bytes: 418 * 1024 * 1024,
        items: [
          { id: 'dir:1', kind: 'folder', path: 'C:\\Users\\Alex\\AppData\\Roaming\\Super Notes', size_bytes: 312 * 1024 * 1024, reason: 'Named after Super Notes in AppData\\Roaming', needs_admin: false, confident: true },
          { id: 'dir:2', kind: 'folder', path: 'C:\\Users\\Alex\\AppData\\Local\\SuperNotes', size_bytes: 106 * 1024 * 1024, reason: 'Named after Super Notes in AppData\\Local', needs_admin: false, confident: true },
          { id: 'reg:1', kind: 'registry', path: 'HKCU\\Software\\Acme\\Super Notes', size_bytes: 0, reason: "Settings key in Super Notes's publisher key", needs_admin: false, confident: true },
          { id: 'dir:3', kind: 'folder', path: 'C:\\Program Files\\NotesSuite', size_bytes: 2 * 1024 * 1024, reason: "The folder the app was installed to. Its name differs from the app's, so check it first", needs_admin: true, confident: false },
        ],
      });
    case 'remove_leftovers':
      await wait(600);
      return r({ removed: (args.ids as string[]).length, freed_bytes: 418 * 1024 * 1024, failed: [], backup_file: 'C:\\Users\\Alex\\AppData\\Local\\NEXORA\\Registry backups\\x.reg' });
    case 'open_registry_backups':
      return r(undefined);
    case 'list_power_plans':
      return r(powerPlans);
    case 'set_power_plan':
      powerPlans = powerPlans.map((p) => ({ ...p, active: p.guid === args.guid }));
      return r(undefined);
    case 'check_for_update':
      await wait(400);
      if (typeof location !== 'undefined' && !location.search.includes('update')) return r(null);
      return r({ version: '2.5.0', current: '2.4.0', notes: '### Added\n- Faster scans\n- New Game Mode options', page_url: 'https://github.com/ossamamehmood/NEXORA/releases/latest', installer_url: '', installer_size: 3200000, sums_url: '', published_at: now() });
    case 'install_update': {
      for (let i = 1; i <= 20; i++) {
        await wait(80);
        updListeners.forEach((f) => f({ done: i * 160000, total: 3200000 }));
      }
      return r(undefined);
    }
    case 'run_full_scan':
      await wait(4000);
      return r('Full scan finished. No threats found.');
    case 'open_windows_security':
      return r(undefined);
    case 'find_clutter':
      await wait(400);
      return r({
        folder: 'C:\\Users\\Alex\\Downloads',
        total_bytes: 3.9 * GB,
        items: [
          { path: 'C:\\Users\\Alex\\Downloads\\Win11_24H2_English_x64.iso', name: 'Win11_24H2_English_x64.iso', size: 2.9 * GB, kind: 'iso', age_days: 64 },
          { path: 'C:\\Users\\Alex\\Downloads\\SteamSetup.exe', name: 'SteamSetup.exe', size: 312 * MB, kind: 'exe', age_days: 120 },
          { path: 'C:\\Users\\Alex\\Downloads\\vlc-3.0.21-win64.exe', name: 'vlc-3.0.21-win64.exe', size: 41 * MB, kind: 'exe', age_days: 35 },
          { path: 'C:\\Users\\Alex\\Downloads\\drivers_566.14.zip', name: 'drivers_566.14.zip', size: 640 * MB, kind: 'zip', age_days: 22 },
        ],
      });
    case 'recycle_clutter':
      return r({ recycled: (args.paths as string[]).length, freed_bytes: 3.2 * GB, refused: [] });
    case 'execute_cleaner': {
      const ids = (args.ruleIds as string[]) ?? [];
      const cats = lastScan?.categories.filter((c) => ids.includes(c.rule_id)) ?? [];
      mockCancel = false;
      for (const c of cats) {
        for (let step = 1; step <= 4; step++) {
          if (mockCancel) break;
          await wait(220);
          const f = Math.round((c.file_count * step) / 4);
          progressListeners.forEach((fn) => fn({ rule_id: c.rule_id, files_done: f, bytes_done: Math.round((c.total_size * step) / 4), total_files: c.file_count, total_bytes: c.total_size, finished: step === 4 }));
        }
      }
      const files = cats.reduce((a, c) => a + c.file_count, 0);
      const size = cats.reduce((a, c) => a + c.total_size, 0);
      ids.forEach((i) => cleanedRules.add(i));
      const items = cats.flatMap((c) => c.files.map((f) => ({ id: crypto.randomUUID(), original_path: f.path, quarantined_path: 'Q', file_size: f.size })));
      if (args.useQuarantine) quarantine = [...items.map((i) => ({ ...i, timestamp: now() })), ...quarantine];
      const res: CleanResult = {
        cleaned_files: Math.round(files * 0.97),
        cleaned_bytes: Math.round(size * 0.97),
        skipped_files: Math.round(files * 0.03),
        changed_since_scan: 0,
        errors: [],
        quarantine_id: args.useQuarantine ? crypto.randomUUID() : null,
        quarantined_items: items,
        cancelled: mockCancel,
      };
      cleanHistory = [{ id: crypto.randomUUID(), timestamp: now(), cleaned_files: res.cleaned_files, cleaned_bytes: res.cleaned_bytes, skipped_files: res.skipped_files, quarantine_id: res.quarantine_id }, ...cleanHistory];
      return r(res);
    }
    case 'get_quarantine_records':
      return r(quarantine);
    case 'restore_quarantine_record':
    case 'delete_quarantine_records': {
      const ids = args.ids as string[] | null;
      const gone = quarantine.filter((q) => !ids || ids.includes(q.id));
      quarantine = quarantine.filter((q) => ids && !ids.includes(q.id));
      return r({ removed: gone.length, bytes: gone.reduce((a, q) => a + q.file_size, 0), failed: 0 });
    }
    case 'delete_quarantine_record': {
      const rec = quarantine.find((q) => q.id === args.recordId);
      quarantine = quarantine.filter((q) => q.id !== args.recordId);
      return r(rec?.original_path ?? '');
    }
    case 'analyze_directory':
      return r({
        target_path: args.targetPath,
        total_scanned_bytes: 182 * GB,
        file_count: 48211,
        extension_breakdown: { mp4: 84 * GB, mkv: 31 * GB, zip: 18 * GB, iso: 12 * GB, jpg: 9 * GB, png: 4 * GB, pdf: 2 * GB, other: 22 * GB },
        largest_files: [
          ['Windows11_InsiderPreview.iso', 6.1 * GB, 'iso'],
          ['Tournament_Final_4K.mp4', 4.4 * GB, 'mp4'],
          ['Holiday 2025.mkv', 3.2 * GB, 'mkv'],
          ['project-backup.zip', 2.7 * GB, 'zip'],
          ['VM Snapshot.zip', 2.1 * GB, 'zip'],
        ].map(([name, size, ext]) => ({ name, size, extension: ext, path: `${args.targetPath}\\${name}` })),
      });
    case 'find_duplicates':
      return r({
        total_examined_files: 9142,
        potential_reclaimable_bytes: 3.8 * GB,
        duplicate_groups: [
          { file_size: 1.2 * GB, sha256_hash: '9f2c…a81e', file_paths: [`${args.targetPath}\\Setup\\game_installer.exe`, `${args.targetPath}\\Old\\game_installer (1).exe`] },
          { file_size: 640 * MB, sha256_hash: '1b77…02cd', file_paths: [`${args.targetPath}\\Clips\\ace.mp4`, `${args.targetPath}\\Export\\ace-copy.mp4`, `${args.targetPath}\\Share\\ace.mp4`] },
        ],
      });
    case 'recycle_duplicates':
      return r({ recycled: (args.paths as string[]).length, freed_bytes: 1.84 * GB, refused: [] });
    case 'reveal_in_explorer':
      return r(undefined);
    case 'get_known_folders':
      return r([
        { id: 'downloads', label: 'Downloads', path: 'C:\\Users\\Alex\\Downloads' },
        { id: 'videos', label: 'Videos', path: 'C:\\Users\\Alex\\Videos' },
        { id: 'documents', label: 'Documents', path: 'C:\\Users\\Alex\\Documents' },
        { id: 'desktop', label: 'Desktop', path: 'C:\\Users\\Alex\\Desktop' },
        { id: 'pictures', label: 'Pictures', path: 'C:\\Users\\Alex\\Pictures' },
      ]);
    case 'get_startup_entries':
      return r([
        { id: 'hkcu_Discord', name: 'Discord', command: '"C:\\Users\\Alex\\AppData\\Local\\Discord\\Update.exe" --processStart Discord.exe', location: 'Your account (Run)', enabled: true, is_protected: false, requires_admin: false },
        { id: 'hkcu_Spotify', name: 'Spotify', command: 'C:\\Users\\Alex\\AppData\\Roaming\\Spotify\\Spotify.exe /minimized', location: 'Your account (Run)', enabled: true, is_protected: false, requires_admin: false },
        { id: 'hkcu_Steam', name: 'Steam', command: '"C:\\Program Files (x86)\\Steam\\steam.exe" -silent', location: 'Your account (Run)', enabled: false, is_protected: false, requires_admin: false },
        { id: 'hklm_SecurityHealth', name: 'SecurityHealth', command: '%windir%\\system32\\SecurityHealthSystray.exe', location: 'All users (Run)', enabled: true, is_protected: true, requires_admin: true },
        { id: 'hklm_RtkAudUService', name: 'RtkAudUService', command: '"C:\\Windows\\System32\\RtkAudUService64.exe" -background', location: 'All users (Run)', enabled: true, is_protected: true, requires_admin: true },
        { id: 'folder_OneNote.lnk', name: 'Send to OneNote', command: 'C:\\Users\\Alex\\AppData\\Roaming\\Microsoft\\Windows\\Start Menu\\Programs\\Startup\\OneNote.lnk', location: 'Startup folder', enabled: true, is_protected: false, requires_admin: false },
      ]);
    case 'toggle_startup_entry':
      return r(undefined);
    case 'get_installed_applications':
      return r(
        [
          ['Super Notes', 'Acme Software', '4.2.1', 418],
          ['Google Chrome', 'Google LLC', '131.0.6778.86', 410],
          ['Discord', 'Discord Inc.', '1.0.9172', 380],
          ['Steam', 'Valve Corporation', '2.10.91.91', 720],
          ['Visual Studio Code', 'Microsoft Corporation', '1.95.3', 390],
          ['VLC media player', 'VideoLAN', '3.0.21', 160],
          ['7-Zip 24.08 (x64)', 'Igor Pavlov', '24.08', 6],
          ['NVIDIA Graphics Driver 566.14', 'NVIDIA Corporation', '566.14', 1200],
        ].map(([name, publisher, version, mb], i) => ({
          id: `HKLM|app${i}`,
          name,
          publisher,
          version,
          install_date: '20261102',
          estimated_size_bytes: (mb as number) * MB,
          uninstall_string: 'C:\\Program Files\\x\\uninstall.exe',
          can_uninstall: true,
        })),
      );
    case 'uninstall_application':
      return r('Opened the uninstaller. Follow its steps to finish.');
    case 'list_app_updates':
      await wait(900);
      return r([
        { name: 'Mozilla Firefox (x64 en-US)', id: 'Mozilla.Firefox', current_version: '132.0', available_version: '133.0.3', source: 'winget' },
        { name: 'Visual Studio Code', id: 'Microsoft.VisualStudioCode', current_version: '1.95.3', available_version: '1.96.2', source: 'winget' },
        { name: '7-Zip', id: '7zip.7zip', current_version: '24.08', available_version: '24.09', source: 'winget' },
      ]);
    case 'upgrade_app':
      await wait(1200);
      return r('Successfully installed');
    case 'list_maintenance_tasks':
      return r([
        { id: 'flush_dns', title: 'Flush DNS cache', description: "Fixes sites that won't load after a network or DNS change. Windows rebuilds the cache automatically.", requires_admin: false, requires_restart: false, reversible: true, estimate: 'seconds' },
        { id: 'empty_recycle_bin', title: 'Empty Recycle Bin', description: "Permanently removes files you already deleted. This can't be undone.", requires_admin: false, requires_restart: false, reversible: false, estimate: 'a few seconds' },
        { id: 'clear_clipboard', title: 'Clear clipboard', description: 'Removes whatever you last copied, such as a password or address.', requires_admin: false, requires_restart: false, reversible: false, estimate: 'seconds' },
        { id: 'trim_ram', title: 'Free idle memory', description: 'Asks idle background apps to release unused memory. Nothing is closed; apps get memory back on demand.', requires_admin: false, requires_restart: false, reversible: true, estimate: 'a few seconds' },
        { id: 'rebuild_icon_cache', title: 'Refresh icon cache', description: 'Fixes blank or wrong icons. Explorer rebuilds the cache.', requires_admin: false, requires_restart: false, reversible: true, estimate: 'a few seconds' },
        { id: 'flush_arp', title: 'Reset ARP cache', description: 'Clears stale local network address mappings.', requires_admin: true, requires_restart: false, reversible: true, estimate: 'seconds' },
        { id: 'clean_component_store', title: 'Clean up Windows components', description: 'Uses DISM to remove superseded update components. Can take 10+ minutes.', requires_admin: true, requires_restart: false, reversible: false, estimate: '5 to 20 min' },
        { id: 'reset_winsock', title: 'Reset network stack (Winsock)', description: 'Last-resort fix for broken internet after malware or VPN removal. Needs a restart.', requires_admin: true, requires_restart: true, reversible: false, estimate: 'seconds' },
        { id: 'check_windows_update', title: 'Check for Windows updates', description: 'Asks Windows Update to look for updates now and opens its page in Settings.', requires_admin: false, requires_restart: false, reversible: true, estimate: 'a few seconds' },
        { id: 'repair_system_files', title: 'Repair Windows system files', description: "Runs DISM RestoreHealth, then System File Checker, the two tools Microsoft uses to find and replace damaged Windows files. Your files and apps aren't touched.", requires_admin: true, requires_restart: false, reversible: true, estimate: '15 to 40 min' },
        { id: 'optimize_drives', title: 'Optimize drives', description: "Runs Windows' own drive optimizer on every drive: TRIM for SSDs, defragmenting for hard drives. The same thing Windows schedules weekly.", requires_admin: true, requires_restart: false, reversible: true, estimate: '1 to 15 min' },
        { id: 'create_restore_point', title: 'Create a restore point', description: "Saves a Windows System Restore point, so you can roll Windows settings, drivers and installed apps back to right now. Your files aren't affected. Windows allows one a day.", requires_admin: true, requires_restart: false, reversible: true, estimate: 'about 1 min' },
        { id: 'reset_update_downloads', title: 'Fix stuck Windows Update downloads', description: 'Stops Windows Update, clears its download folder and starts it again, so stuck or corrupt downloads are fetched fresh. Skipped while an update is installing or waiting for a restart.', requires_admin: true, requires_restart: false, reversible: true, estimate: 'about 1 min' },
      ]);
    case 'execute_maintenance_task': {
      const id = args.taskId as string;
      if (['repair_system_files', 'optimize_drives', 'clean_component_store'].includes(id)) {
        taskStarts[id] = Date.now();
        await wait(9000);
        delete taskStarts[id];
      }
      return r({ task_id: id, success: true, message: 'Done.' });
    }
    case 'get_app_settings':
      return r(settings);
    case 'list_disk_cleanup':
      await wait(700);
      return r([
        { id: 'Update Cleanup', label: 'Windows Update cleanup', note: "Old versions of Windows components that newer updates replaced. You can't uninstall those older updates afterwards.", default_on: true, size_bytes: null },
        { id: 'Delivery Optimization Files', label: 'Delivery Optimization files', note: 'Update pieces your PC kept to share with other PCs. Windows downloads them again if needed.', default_on: true, size_bytes: 2_412_000_000 },
        { id: 'Temporary Windows installation files', label: 'Temporary Windows installation files', note: 'Leftovers from Windows feature updates.', default_on: true, size_bytes: 1_180_000_000 },
        { id: 'System error memory dump files', label: 'Full crash dump file', note: 'The large MEMORY.DMP file saved after a blue screen.', default_on: true, size_bytes: 812_000_000 },
        { id: 'Temporary Setup Files', label: 'Temporary setup files', note: 'Files left behind by app and Windows setups.', default_on: true, size_bytes: null },
        { id: 'Windows Error Reporting Files', label: 'Windows error reports', note: 'Problem reports Windows already handled.', default_on: true, size_bytes: null },
        { id: 'D3D Shader Cache', label: 'DirectX shader cache', note: 'Games rebuild shaders on next launch and may stutter briefly.', default_on: false, size_bytes: null },
        { id: 'Previous Installations', label: 'Previous Windows installation (Windows.old)', note: 'Removes the option to go back to your previous version of Windows. Only pick this once you are happy with the update.', default_on: false, size_bytes: 21_400_000_000 },
        { id: 'Device Driver Packages', label: 'Old driver versions', note: "Older copies of drivers. Current drivers stay, but you can't roll back to older ones.", default_on: false, size_bytes: null },
      ]);
    case 'run_disk_cleanup':
      await wait(2500);
      return r({ success: true, freed_bytes: 5_120_000_000, message: 'Windows Disk Cleanup finished.' });
    case 'search_driver_updates':
      await wait(1800);
      return r([
        { id: '0f8a6d3e-12ab-4cde-9f01-23456789abcd', title: 'Intel - Display - 31.0.101.5590', class: 'Display', manufacturer: 'Intel Corporation', date: '2024-06-10', size_bytes: 612_000_000 },
        { id: '1a2b3c4d-12ab-4cde-9f01-23456789abcd', title: 'Realtek Semiconductor Corp. - Audio - 6.0.9600.1', class: 'MEDIA', manufacturer: 'Realtek', date: '2024-03-02', size_bytes: 48_000_000 },
      ]);
    case 'install_driver_updates':
      await wait(2500);
      return r({ success: true, installed: (args.ids as string[]).length, restart_needed: true, message: `${(args.ids as string[]).length} drivers installed. Restart your PC to finish.` });
    case 'update_store_apps':
      await wait(800);
      return r('The Microsoft Store is updating your Store apps now. You can follow it on the Store page that just opened.');
    case 'set_ui_busy':
      return r(undefined);
    case 'throttle_status':
      return r({ enabled: settings.smart_throttle, slowed_now: [], times_helped: 37 });
    case 'list_tweaks':
      return r(tweaks);
    case 'export_tweak_setup':
      return r(JSON.stringify({ nexora_setup: 1, tweaks: tweaks.filter((t) => t.applied).map((t) => t.id) }));
    case 'import_tweak_setup': {
      let applied = 0;
      try {
        const ids = (JSON.parse(args.text as string).tweaks ?? []) as string[];
        tweaks = tweaks.map((t) => (ids.includes(t.id) && !t.applied && !t.admin ? (applied++, { ...t, applied: true, undoable: true }) : t));
      } catch {
        throw new Error("That doesn't look like a NEXORA setup.");
      }
      return r({ applied, already: 0, skipped: 0 });
    }
    case 'apply_tweak':
    case 'undo_tweak': {
      await wait(500);
      const on = cmd === 'apply_tweak';
      tweaks = tweaks.map((t) => (t.id === args.id ? { ...t, applied: on, undoable: on } : t));
      return r(tweaks);
    }
    case 'list_trends':
      return r(trends);
    case 'battery_status': {
      // ?desktop previews a PC without a battery.
      const desk = typeof location !== 'undefined' && location.search.includes('desktop');
      const unplugged = typeof location !== 'undefined' && location.search.includes('unplugged');
      return r(desk ? { present: false, on_battery: false, charging: false, percent: null, seconds_left: null, saver_on: false } : { present: true, on_battery: unplugged, charging: !unplugged, percent: unplugged ? 64 : 82, seconds_left: unplugged ? 3 * 3600 + 20 * 60 : null, saver_on: unplugged });
    }
    case 'devices_snapshot':
      await wait(500);
      return r({
        batteries: [
          { id: 'b1', name: 'Galaxy Buds2 Pro', kind: 'bluetooth', icon: 'headset', percent: 12, approx: false, wired: false, charging: false },
          { id: 'b2', name: 'Controller 1', kind: 'controller', icon: 'controller', percent: 60, approx: true, wired: false, charging: false },
          { id: 'b3', name: 'MX Master 3S', kind: 'hid', icon: 'mouse', percent: 78, approx: false, wired: false, charging: true },
          { id: 'b4', name: 'MX Keys', kind: 'hid', icon: 'keyboard', percent: 41, approx: false, wired: false, charging: false },
        ],
        devices: [
          { id: 'd1', name: 'WH-1000XM4', kind: 'bluetooth', enabled: true },
          { id: 'd2', name: 'Galaxy Buds2 Pro', kind: 'bluetooth', enabled: true },
          { id: 'd3', name: 'Integrated Webcam', kind: 'camera', enabled: true },
          { id: 'd4', name: 'SanDisk Ultra USB Device', kind: 'usb_drive', enabled: true },
        ],
        drives: [{ letter: 'E:', label: 'SANDISK', size_bytes: 32e9, free_bytes: 11e9 }],
        can_toggle: typeof location !== 'undefined' && location.search.includes('admin'),
      });
    case 'devices_hid_report':
      return r('HID devices (vendor:product, usage page/usage, name)\n046D:C548  FF00/0002  USB Receiver\n');
    case 'device_set_enabled':
    case 'device_eject':
      await wait(400);
      return r(undefined);
    case 'battery_health':
      await wait(700);
      return r(typeof location !== 'undefined' && location.search.includes('desktop') ? null : { name: 'LGC 5B10W51867', chemistry: 'LiP', design_mwh: 57000, full_mwh: 48450, health_pct: 85, cycles: 212 });
    case 'task_progress': {
      const t0 = taskStarts[args.taskId as string];
      return r(t0 ? Math.min(0.99, (Date.now() - t0) / 9000) : null);
    }
    case 'find_broken_shortcuts':
      await wait(600);
      return r({ checked: 63, items: [
        { path: 'C:\\Users\\Alex\\Desktop\\Old Photo Editor.lnk', name: 'Old Photo Editor', target: 'C:\\Program Files\\PhotoEd\\photoed.exe', place: 'Desktop' },
        { path: 'C:\\Users\\Alex\\AppData\\Roaming\\Microsoft\\Windows\\Start Menu\\Programs\\Trial VPN\\Trial VPN.lnk', name: 'Trial VPN', target: 'C:\\Program Files (x86)\\TrialVPN\\vpn.exe', place: 'Start menu' },
        { path: 'C:\\Users\\Alex\\Desktop\\Project notes.lnk', name: 'Project notes', target: 'D:\\Work\\2024\\notes.docx', place: 'Desktop' },
      ] });
    case 'recycle_shortcuts':
      await wait(500);
      return r({ recycled: (args.paths as string[]).length, freed_bytes: 0, refused: [] });
    case 'open_windows_settings':
      return r(undefined);
    case 'system_drive_free':
      return r(58e9);
    case 'notify':
    case 'hide_to_tray':
      return r(undefined);
    case 'widget_disk_space':
      return r([58e9, 512e9]);
    case 'widget_quick_scan':
      await wait(900);
      return r([1_420_000_000, 6240]);
    case 'widget_quick_clean':
      await wait(1400);
      return r([1_420_000_000, 6240]);
    case 'widget_close':
    case 'widget_show':
    case 'widget_open_app':
    case 'widget_set_locked':
    case 'pet_move':
    case 'pet_cursor':
      return r(null);
    case 'pet_save_pos':
    case 'agent_open':
    case 'agent_page':
    case 'pet_restack':
    case 'pet_refresh':
      return r(undefined);
    case 'pet_env':
      return r({ area: { x: 0, y: 0, w: 1280, h: 720 }, scale: 1, pet: { x: 0, y: 0, w: 168, h: 176 }, widget: { x: 980, y: 140, w: 232, h: 256 }, feetX: 84, feetY: 172, seatOverlap: 22 });
    case 'agent_listen':
      await wait(1200);
      return r('open notepad and write hello from nexora');
    case 'media_now':
      return r({ active: true, playing: true, title: 'Midnight City', artist: 'M83', pos: 74, len: 243 });
    case 'windows_list':
      return r([
        { hwnd: 1, title: 'Inbox - Mail', app: 'Chrome', active: true },
        { hwnd: 2, title: 'Downloads', app: 'File Explorer', active: false },
        { hwnd: 3, title: 'index.ts - NEXORA', app: 'VS Code', active: false },
      ]);
    case 'media_control':
    case 'island_size':
    case 'window_focus':
    case 'overlay_drag':
    case 'overlay_nudge':
    case 'voice_typing':
    case 'overlay_arrange':
    case 'overlay_moved':
      return r(undefined);
    case 'agent_do':
      return r({ known: true, ok: true, reply: 'Opening Notepad and typing your text.' });
    case 'voice_listen':
      await wait(1200);
      return r('open file explorer');
    case 'free_memory_now':
      await wait(1500);
      return r(1_288_000_000);
    case 'is_elevated':
      return r(typeof location !== 'undefined' && location.search.includes('admin'));
    case 'restart_as_admin':
      throw new Error('In the desktop app, Windows would now ask to give NEXORA administrator rights.');
    case 'take_launch_intent':
      return r(null);
    case 'list_fps_measurements':
      return r(fps);
    case 'clear_fps_measurements':
      fps = [];
      return r(undefined);
    case 'measure_fps': {
      await wait(Number(args.delay ?? 0) * 100 + 1500);
      const m = { id: `f${Date.now()}`, game: 'Counter-Strike 2', executable: 'cs2.exe', taken_at: now(), game_mode: game.is_enabled, preset: game.is_enabled ? game.preset : null, stats: game.is_enabled ? fpsStat(214.1, 151.2, 2) : fpsStat(195.5, 119.8, 15) };
      fps = [m, ...fps];
      return r(m);
    }
    case 'save_app_settings':
      settings = { ...(args.settings as AppSettings), telemetry_enabled: false };
      game = { ...game, auto_game_mode: settings.auto_game_mode };
      return r(settings);
    case 'get_scan_history':
      return r([{ id: 's1', timestamp: new Date(Date.now() - 86400e3).toISOString(), total_files: 30512, total_bytes: 11.2 * GB, duration_ms: 2140 }]);
    case 'get_clean_history':
      return r([...cleanHistory, { id: 'c1', timestamp: new Date(Date.now() - 86400e3).toISOString(), cleaned_files: 22140, cleaned_bytes: 7.9 * GB, skipped_files: 82, quarantine_id: 'q' }]);
    case 'get_exclusions':
      return r(exclusions);
    case 'add_exclusion':
      exclusions = [...exclusions, String(args.path)];
      return r(undefined);
    case 'remove_exclusion':
      exclusions = exclusions.filter((e) => e !== args.path);
      return r(undefined);
    case 'get_gaming_mode_state':
      if (game.is_enabled && game.session_start) {
        game = { ...game, session_duration_seconds: Math.round((Date.now() - new Date(game.session_start).getTime()) / 1000) };
      }
      return r(game);
    case 'toggle_gaming_mode': {
      const enable = Boolean(args.enable);
      const preset = (args.preset as GamingModeState['preset']) ?? 'Performance';
      if (enable) {
        game = {
          ...game,
          is_enabled: true,
          preset,
          active_game: detected,
          session_start: now(),
          session_duration_seconds: 0,
          current_power_scheme_name: 'High performance',
          managed_processes_count: preset === 'Balanced' ? 1 : 14,
          actions: [
            { id: 'power', label: 'Power plan', detail: 'Balanced → High performance', applied: true },
            ...(preset !== 'Balanced' ? [{ id: 'toasts', label: 'Notifications', detail: 'Pop-up notifications paused', applied: true }] : []),
            { id: 'game_priority', label: 'Game priority', detail: `Counter-Strike 2 set to ${preset === 'Balanced' ? 'AboveNormal' : 'High'}`, applied: true },
            ...(preset !== 'Balanced' ? [{ id: 'background', label: 'Background apps', detail: '13 apps lowered to Below normal priority', applied: true }] : []),
            ...(preset === 'Maximum'
              ? [
                  { id: 'efficiency', label: 'Efficiency mode', detail: '9 background apps in Windows Efficiency mode', applied: true },
                  { id: 'memory', label: 'Free memory', detail: 'Released unused memory from 22 idle apps', applied: true },
                ]
              : []),
            ...(preset !== 'Balanced' ? [{ id: 'capture', label: 'Background recording', detail: 'Game Bar\'s "record what happened" paused', applied: true }] : []),
            { id: 'nexora_quiet', label: 'NEXORA steps back', detail: 'NEXORA runs at low priority in Efficiency mode while you play', applied: true },
          ],
          activity_logs: [{ timestamp: now(), event_type: 'Session', message: `Game Mode on (${preset} preset)` }, ...game.activity_logs],
        };
      } else {
        game = {
          ...game,
          is_enabled: false,
          active_game: null,
          session_start: null,
          current_power_scheme_name: 'Balanced',
          managed_processes_count: 0,
          actions: game.actions.map((a) => ({ ...a, applied: false })),
          activity_logs: [{ timestamp: now(), event_type: 'Session', message: 'Game Mode off (Turned off by you). Restored: 14 apps, power plan, notifications' }, ...game.activity_logs],
        };
      }
      return r(game);
    }
    case 'detect_active_game':
      return r(detected);
    case 'get_background_process_candidates':
      return r([
        { pid: 4001, name: 'chrome.exe', memory_bytes: 1.9 * GB, cpu_usage: 6.2, is_safe_to_close: true, category: 'Web Browser' },
        { pid: 4002, name: 'Teams.exe', memory_bytes: 702 * MB, cpu_usage: 1.8, is_safe_to_close: true, category: 'Communication' },
        { pid: 4003, name: 'Code.exe', memory_bytes: 845 * MB, cpu_usage: 2.4, is_safe_to_close: true, category: 'Developer Tool' },
        { pid: 4004, name: 'Spotify.exe', memory_bytes: 388 * MB, cpu_usage: 0.9, is_safe_to_close: true, category: 'Media' },
      ]);
    case 'get_custom_game_profiles':
      return r([
        { id: 'builtin-1', name: 'Counter-Strike 2', executable: 'cs2.exe', priority: 'High', auto_detect: true },
        { id: 'builtin-2', name: 'Valorant', executable: 'valorant-win64-shipping.exe', priority: 'High', auto_detect: true },
        { id: 'builtin-3', name: 'Cyberpunk 2077', executable: 'cyberpunk2077.exe', priority: 'High', auto_detect: true },
      ]);
    case 'add_custom_game_profile':
      return r({ ...(args.profile as object), id: crypto.randomUUID() });
    case 'remove_custom_game_profile':
      return r(undefined);
    default:
      throw new Error(`Preview has no data for ${cmd}`);
  }
}
