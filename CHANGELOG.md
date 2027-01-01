# Changelog

All notable changes to the NEXORA system suite are documented in this file.

## [2.30.0] - 2027-01-01

### Added
- Island timer: start 5, 10 or 25 minutes from the open island; the closed pill counts down (next to the music if it plays) and beeps with an alert when done. Pause and cancel included.
- Island music progress bar with elapsed and total time.
- Island charging badge (bolt and percent) on the closed pill while the battery charges.
- Tap the island to keep it open; tap again to let it close by itself.
- "Let Speak fix Windows settings" (Super Agent tab, on by default): switches on Online speech recognition and microphone access for your user, and if no speech language is installed asks Windows to add the English speech pack (Windows shows its own approval prompt). Turn it off and nothing is changed.

### Changed
- The desktop widget is clear glass: no dark tint, a bright curved highlight and rim, softer shadows.

## [2.29.0] - 2026-12-31

### Fixed
- Speak: tries every installed speech language (English first) and reports which ones Windows has. If none is installed it says how to add one, instead of "Element not found".
- Moving the clock: while Customize is unlocked the clock rides above other windows, so it can be grabbed.

### Added
- Arrow buttons in Customize to place the clock and island (works even where dragging does not).
- A Windows voice typing (Win+H) button in the widget's type box as a backup for Speak.
- The island's window stack is a small 3D stack: point at a window to bring it forward, click to switch.

### Changed
- The widget and island glass are lighter and more see-through, with a brighter rim.

## [2.28.0] - 2026-12-31

### Fixed
- Dock hover no longer washes the dock out to white. The glass backdrop is copied once and remembered (the old code photographed the dock itself on every repaint, so it got brighter each time).
- Dragging the clock and island now works (the page moves the window itself, so it does not need focus).

### Added
- Dock position: left, middle or right along the edge, or edge to edge with square corners.
- Island window stack: open the island and pick any open window (Chrome, Explorer, and so on), front window first like Alt+Tab. The closed island shows your RAM load beside the time.
- The desktop widget (Free RAM, Speak) is glass like the dock, follows the Transparency slider, and starts centered under the clock (moved once for existing installs, drag and lock still work).

### Changed
- The desktop clock sits lower by default.

## [2.27.3] - 2026-12-31

### Fixed
- Speak: used only the older System.Speech recognizer, which fails with "Object reference not set" on PCs that have no voices installed for it. It now tries the speech recognizer built into Windows 10 and 11 first (free dictation, then the list of commands the agent knows, which needs no internet) and falls back to the old one.
- Clearer messages when a speech language pack or the Online speech recognition setting is missing.

## [2.27.2] - 2026-12-31

### Fixed
- Speak: the speech script is now run from a temporary file, so Windows no longer refuses it as too long (os error 206).
- Desktop clock showed a white box instead of numbers; it is plain glass-white numbers with a soft shadow now.
- Island and clock time follow Windows' own 12 or 24 hour setting (the "0:56" at midnight is gone).
- Dock hover glass no longer flashes bright white: it is a soft cool tint with a thin rim.

### Added
- Drag the Dynamic Island and desktop clock anywhere: unlock the layout in Customize (dashed outlines appear), drag, then lock it. "Reset places" puts them back.
- A glass Super Agent button right next to the dock clock. It opens the island and listens. The island also has a Speak button and shows what it heard and did.

## [2.27.1] - 2026-12-31

### Changed
- Dynamic Island and desktop clock are on by default (switched on once for existing installs too).
- The Transparency slider now controls the dock, the island and the clock together; island and clock got a brighter, lighter glass look.
- The Windows logo on the Start button is drawn as four panes instead of a font glyph, so it looks right everywhere.
- Dock glass is lighter, and falls back to a soft blue glass instead of black if Windows cannot copy the screen behind the dock.

## [2.27.0] - 2026-12-30

### Added
- Dynamic Island opens on hover: now-playing title and artist with previous, play/pause and next (Windows media controls), and shortcuts for Files, Task Manager, Notepad, Calculator, Settings, screenshot and NEXORA.
- Task Manager page: live CPU and memory graphs, processes grouped by app, sort and filter, End task with confirmation. Protected Windows processes are locked.

### Changed
- Desktop clock is now large, thin glass numbers with no card, placed top center just below the island (default position).
- Island polls media every 4 seconds only while it is on, and battery and memory every 32 seconds.

## [2.26.0] - 2026-12-30

### Added
- **Dynamic Island** (Customize): a small pill at the top of the screen with the time. It opens for plugged in or unplugged, battery low (20%), fully charged, memory nearly full (92%) and what the Super Agent just did. It ignores the mouse, checks the battery and memory only every 30 seconds, and goes away while Game Mode is on.
- **Desktop clock** (Customize): a big glass time and date behind your windows, in any corner or the center, with 12 or 24-hour time. It ignores the mouse too.
- Both are off by default and only exist while switched on.

## [2.25.2] - 2026-12-30

### Fixed
- **Speak: "LoadGrammar ... Access is denied".** When Windows refuses free dictation, Speak now falls back to the list of commands the agent knows ("open Chrome", "bluetooth settings"...). If speech is blocked or the microphone cannot open, you get a plain message naming the Windows privacy setting to switch on, and the widget shows a small box to type the command instead.
- **The dock went black with Glass on.** Windows' own blur turns solid black on PCs with transparency effects off or in battery saver. The dock now makes its own frosted glass (a blurred copy of what is behind it, tinted), so it looks the same on every PC. The Transparency slider sets the tint.
- Hovering the search box, Start button or any icon showed a blue box. They now light up like glass.

### Added
- **Windows logo** (the real Windows glyph) is the default Start button, and there is a new **NEXORA** option with the N on the brand colours.
- **Glass across Windows** switch in Customize: turns on Windows' own transparency effects for the Start menu, notification panel, Wi-Fi and sound panel and title bars (the reverse of the existing "Transparency effects off" tweak). Nothing outside that Windows setting is touched.

## [2.25.1] - 2026-12-29

### Fixed
- **Speak and Talk failed with "Exception calling InstalledRecognizers".** The listener no longer asks Windows to list recognizers (that call crashes on some PCs). It opens the default recognizer, then tries English variants, and runs in a single-threaded PowerShell as speech needs. If none exists, you now get a clear message.

## [2.25.0] - 2026-12-29

### Added
- **Speak button on the widget**, replacing the Recycle Bin chip. Press it, say what you want, and the agent does it. The microphone only opens after you press, and closes by itself.
- **A new offline command engine written in Rust.** No AI, no account, no key. Say or type "open Chrome", "open Firefox", "open File Explorer", "open Bluetooth settings", "open the Start menu", "open Downloads", "search for cats on YouTube", "open github.com", "volume down", "take a screenshot", or "open a new Notepad and write hello". Several commands in one sentence work too.
- **Typing into apps.** "Write ..." types into the window it just opened, or the one in front. It refuses to type if it cannot bring that window forward, and never types into NEXORA itself.
- Free speech recognition (Windows dictation, offline) for the Speak button and the Talk tab.

### Changed
- The buddy no longer talks on its own. Bubbles are silent text. He only answers out loud after you press Speak or Talk. Random tips and the spoken greeting are gone; the only unprompted bubble is a memory warning.

### Safety
- The agent never shuts down, restarts, signs out, deletes or formats. Spoken words are never run as raw commands: apps come from a fixed table, Start menu shortcuts or installed apps.

## [2.24.9] - 2026-12-29

### Added
- **Store apps on the dock.** WhatsApp, Calculator, Photos and the other Microsoft Store apps pinned to the Windows taskbar were missing because Windows pins them by app id, with no shortcut file. They now show in the same place, with their own icon, open when clicked, and join their window once running.
- **New Start button**, in three looks you can switch in Customize: a glass tile (default), the logo alone, or a round orb. It still opens the Windows Start menu.
- **Search in all four Windows forms:** hidden, icon, icon and label, or a search box. The box is drawn as frosted glass. It shrinks to a smaller form by itself when the screen is short of room.
- **Task view button** (Win+Tab), icon size (small, medium, large) and a switch for the clock and date.

## [2.24.8] - 2026-12-29

### Added
- **Windows logo on the Start button** (it showed an empty box), and a **Search** pill next to it like the Windows taskbar has. Search opens Windows Search.
- **Right-click menu like the Windows taskbar.** Anywhere on the dock: Task Manager, Show the desktop, Cascade windows, Show windows stacked, Show windows side by side, Windows taskbar settings. NEXORA's own dock settings and the switch back to the Windows taskbar sit at the bottom. Right-click on an app still offers Close window and Open new window first.
- **Overflow menu.** The dock grows as you open more apps. If they ever fill the whole screen width, a "more" button lists the rest.
- **Edge is on the dock** when it is pinned on the Windows taskbar (Windows pins it by app id, with no shortcut file, so it was missing).

## [2.24.7] - 2026-12-28

### Changed
- **Dock style.** The NEXORA taskbar is now a floating, rounded glass dock, centred on the screen and only as wide as its contents, with a gap around it. The strip of screen it reserves is the same as before, so windows still stop at the dock.
- **Same order as the Windows taskbar.** Pinned apps now follow the order Windows keeps for its own taskbar instead of alphabetical order. Anything Windows has no order for goes after them.

## [2.24.6] - 2026-12-28

### Fixed
- **The glass looked like a solid black bar.** The bar asked Windows for acrylic, which switches to a flat solid colour whenever its window is not the active one, and the bar is never active. It now asks for plain blur-behind, which stays blurred, and the transparency slider decides how much tint sits on top (0% is clear glass). A fine light line now marks the edge facing the screen.

## [2.24.5] - 2026-12-28

### Fixed
- **The taskbar crashed while drawing itself.** The crash log pinned it to a User32 call made while the bar painted (a read of address 0x2 inside USER32.dll). The bar now writes its text with plain GDI instead of User32's text and rectangle calls, and only draws an icon after Windows has confirmed the handle is a real icon. The log also records which drawing step and which icon were in progress if anything still fails.

## [2.24.4] - 2026-12-28

### Fixed
- **A fault in the taskbar can no longer close NEXORA.** The crash log from 2.24.3 showed a Windows access violation (0xc0000005) inside a system call on the taskbar thread. If that ever happens now, only the taskbar thread is ended, the Windows taskbar is given back, the bar stays off, and NEXORA keeps running.
- **Crash log names the spot.** It now records the Windows file and offset of the fault, what was being read or written, and the step the taskbar was on, so the root cause can be fixed.

## [2.24.3] - 2026-12-28

### Added
- **Crash log.** If NEXORA ever stops unexpectedly, the reason is written to `crash.log` in NEXORA's data folder (`%LOCALAPPDATA%\NEXORA`), with the place in the code or the Windows error code. It also notes each start, so a launch that is handed to a copy already running shows up. It does nothing while NEXORA runs.

## [2.24.2] - 2026-12-28

### Changed
- **The NEXORA taskbar is now opt-in.** NEXORA starts exactly as it did before 2.24, with the Windows taskbar untouched. Turn the bar on in Customize when you want to try it. An earlier "on" setting from 2.24.0 or 2.24.1 is ignored, so nobody is switched into it by the update. The crash guard stays: if NEXORA stops within 20 seconds of starting with the bar on, the bar switches itself off.

## [2.24.1] - 2026-12-28

### Fixed
- **Crash on start with the NEXORA taskbar.** The bar's window code could be hit by a Windows message while it was updating itself, and a failure there ended the whole app. That state is now never held across calls that wait on other programs, a failure inside the bar can no longer take NEXORA down, and the Windows taskbar is given back if the bar stops for any reason.
- **Black bar.** The bar is now drawn as a layered window with its own glass tint (so it is see-through at the chosen opacity) and it only appears, and only hides the Windows taskbar, after it has drawn successfully. Acrylic blur is requested on top where Windows supports it.
- **Crash guard.** If NEXORA stops within 20 seconds of starting with the bar on, the bar is switched off the next time so the app starts normally; turn it back on in Customize.

## [2.24.0] - 2026-12-27

### Added
- **NEXORA taskbar.** A slim native glass bar that takes the place of the Windows taskbar while NEXORA runs (off until you turn it on in Customize): Start, your pinned apps from the Windows taskbar, open windows grouped per app, clock and date, quick settings, laptop battery and the battery of each wireless device. It is drawn with GDI, repaints only when something changes and uses no GPU.
- **Customize tab** with the taskbar switch, glass transparency slider, blur toggle, top or bottom position and the device batteries toggle.
- Safe by design: Windows' taskbar is only auto-hidden and given back exactly as you had it when you turn the bar off, quit NEXORA, or end NEXORA from Task Manager (a tiny watchdog restores it). It also hides during Game Mode and full-screen apps, and Explorer, Start and Search are never touched.

### Changed
- Device batteries now live on the NEXORA taskbar. The old floating battery strip is gone.
- Lighter background work: wireless device scans run every 2 minutes (was 1) and the Bluetooth scan every 15 minutes (was 5).

## [2.23.1] - 2026-12-27

### Fixed
- **Auto-hide taskbar.** The battery strip is now a child of the taskbar window, so when the taskbar slides down the strip goes with it instead of staying on the desktop, and it returns with the taskbar. If the child window can't be created it falls back to the old floating window.
- The strip starts again by itself if the taskbar window is recreated (Explorer restart) and it never disappears while NEXORA is running.
- Removed the "~" before approximate readings (it looked like a minus sign).

## [2.23.0] - 2026-12-27

### Changed
- **Taskbar battery strip rebuilt as a native window.** Each device's picture and charge ("headphones 30%  mouse 93%") is drawn directly on the taskbar next to the tray as plain text with no background, using the Segoe icon font that ships with Windows. White on dark taskbars, dark on light ones, red at 15% or less, with a bolt while charging. Click it to open the Devices page.
- It shows immediately when NEXORA starts: the last readings are saved and drawn right away, and the first real reading replaces them a few seconds later (it used to wait 40 seconds). Readings refresh every 60 seconds.
- Much lighter: no web page, no GPU, no memory beyond a small bitmap, and its only timer is a 3-second check that the taskbar did not move. It hides in games and full-screen apps and closes when no device has a battery.
- The extra tray battery icons are now off by default (turn them on from the Devices page if you want both).

### Removed
- The web-page version of the strip from 2.22.0.

## [2.22.1] - 2026-12-27

### Changed
- Tray battery icons show the device's picture (headphones, mouse, keyboard, controller) on top and the charge as a large colour-coded number underneath, instead of a number alone. Drawn at 64 x 64 so Windows scales them down cleanly at any display scale.

## [2.22.0] - 2026-12-27

### Added
- **Battery strip on the taskbar.** A small bar next to the clock showing each wireless device's picture (headphones, mouse, keyboard, controller) with its charge in large text: red at 15% or less, amber to 30%, blue with a bolt while charging. Click it to open the Devices page. Turn it off on the Devices page.
- It adds no timers of its own: the existing 20-second device thread moves and refreshes it. It exists only while a device with a battery is connected, and it is closed during Game Mode and whenever a full-screen app or presentation is in front. It sits on the empty part of the taskbar because Windows has no official place for apps to draw inside it.

### Changed
- Tray battery icons now show the charge as a big number with a level bar underneath, instead of a small picture plus a small number, because the combination was unreadable at tray size. The device's picture is on the strip and in the icon's tooltip.

## [2.21.0] - 2026-12-27

### Added
- **Talk to your agent.** A Talk button on the desktop buddy's shortcut bubble and a "Talk to your agent" card on the Super Agent tab. Say or type a command: open File Explorer, Downloads, Task Manager, Paint, Camera, Control Panel, Device Manager, Windows settings pages (display, sound, Wi-Fi, Bluetooth, apps, battery and more), lock the PC, mute, volume up and down, show the desktop, free RAM, open a NEXORA page, or ask the buddy to follow, dance, nap, wave, ride the ship or go home.
- Speech is recognised by the speech engine built into Windows, offline, against a fixed list of phrases only. The microphone opens only after you press the button, for about seven seconds, and nothing is recorded or saved. The agent stays quiet while it listens so it can't hear itself.
- Typed commands understand natural sentences ("could you please open the downloads folder").

### Safety
- Every command maps to one built-in id from a fixed list. Nothing said or typed is ever run as a command or path. There is no shutdown, restart, sign-out or "close this program" command, so a misheard word can't lose your work.

### Fixed
- Removed a duplicated block in the buddy's shortcut handler.

## [2.20.0] - 2026-12-27

### Added
- **Battery icons in the notification area.** One small icon per wireless device with a picture (headphones, mouse, keyboard, controller) and the charge as a number: red at 15% or less, amber to 30%, blue while charging. Click an icon to open the Devices page. Can be turned off on that page. One sleeping thread refreshes them (controllers and Logitech devices every 90 seconds, Bluetooth every 5 minutes), never during Game Mode. Windows doesn't let apps draw in the Start menu, so the tray is where these live.
- **Logitech support.** Mice, keyboards and headsets on Unifying, Bolt, Lightspeed or Nano receivers, and Logitech devices connected directly, are read through Logitech's documented HID++ battery features. Read-only questions, sent only to Logitech's own vendor interface.
- "Copy device list" on the Devices page: a plain list of the HID devices Windows sees (vendor, product, name, no serial numbers) for adding support for other brands.
- Buddy: three pages of click shortcuts, "Follow me" (trots after your pointer for about 25 seconds), Dance, Nap, Ship ride, Wave, and Calculator, Notepad, Screenshot, Startup, Storage, Updates and Bluetooth settings.

### Not included
- Razer, SteelSeries, Corsair, PlayStation and other private vendor protocols. They are not read yet, and no guess is shown instead.

## [2.19.0] - 2026-12-26

### Added
- **Super Agent tab.** The buddy and widget settings now live on their own page, with a live preview in a home scene, a Nex or Mira switch, and colour presets for beanie or hair, tee, visor and skin.
- Click the buddy on the desktop for six shortcuts: Free RAM, Downloads, Desktop, Task Manager, Recycle Bin and NEXORA. They open only those fixed places.
- Optional voice: the buddy can say its messages out loud with Windows' own offline voices (off by default; nothing leaves your PC).
- "Stay where I put them": drag the buddy anywhere and it stays there, even after a restart, instead of wandering back.
- The buddy now greets you by time of day, warns when memory is almost full, and offers a tip every 9 to 14 minutes while idle.
- More detail on the avatar (shading, folds, highlights) and a bigger preview in the new tab.

### Changed
- Removed the thin box that appeared around the buddy and widget while moving them: the focus outline is gone, and on Windows 11 the window border and rounded frame are switched off for those two windows.
- The Settings page now points to Super Agent instead of repeating the same toggles.

## [2.18.0] - 2026-12-26

### Added
- **Devices tab.** Battery levels for Bluetooth devices (the level Windows itself stores for the device) and Xbox or other XInput controllers (four steps, shown as an approximate percentage). A low-battery notification at 15% or less, once a day per device, checked every 10 minutes while NEXORA runs in the tray, never during a game, and it can be turned off on the page.
- Switch Bluetooth devices, cameras, USB drives and phones off and on with Windows' own Disable/Enable device switch (administrator rights needed). Keyboards, mice, touchpads, pens, the Bluetooth radio, screens, network and system devices are never listed, and an id is re-checked against a fresh list before anything changes.
- Safe eject for USB drives, the same action as the tray icon.
- Nothing runs while the page is closed. No vendor-specific protocols are read. Windows can't show content inside the Start menu, so levels are shown here and in notifications.

## [2.17.0] - 2026-12-25

### Added
- **12 more Windows tweaks (30 in all)**, each saved first and undone exactly with its own button:
  - Ads and suggestions: hide the Widgets and news button, hide the Chat button, no suggestions in the Settings app, no promotions in File Explorer.
  - Privacy: plain Start search with no highlights or cloud lookups, stop collecting typing and handwriting data, no feedback pop-ups, don't track launched apps and opened files for Start, and pause six Windows data-collection scheduled tasks (administrator rights needed; they are paused, never deleted).
  - Explorer: open File Explorer on This PC, no snap layout pop-up on the maximize button, turn off shake to minimize.
- These were chosen after comparing NEXORA with other Windows tuning projects. Anything that weakens security (Defender, CPU protections, Windows Update), removes services or changes drivers was left out on purpose.

## [2.16.0] - 2026-12-25

### Added
- **A new Nex and a refreshed Mira:** white knit beanie, over-ear headphones, a holographic visor and a tie-dye tee in soft 3D-style shading. The figure tilts toward your cursor.
- **Superhero flight and a proper button press.** When you press a widget button the buddy flies to it with a cape, hovers, and taps the button with his hand (no more stomping).
- **Cleaning for real.** While a scan or clean runs he glides around your desktop with the scanner or the brush, then flies back with a cheer.
- **Spaceship.** He hops into his ship, flies to a spot and parks. Right-click him for a ride, or wait, he does it on his own now and then.
- **More ways to play.** Double-click and he falls to the bottom of the screen, lies there, gets up and walks back. Poke him a few times and he gets annoyed, too many and he storms off. Press and hold to tickle him. He sits down anywhere you drop him, listens to music, and patrols the desktop.

### Changed
- **Smaller widget** (208 by 238) with a soft theme-coloured aurora background, a glass card behind the gauges and smaller round buttons.
- The buddy window is a little larger (224 by 200) to fit the ship.

## [2.15.0] - 2026-12-25

### Added
- **Desktop buddy.** Pick Nex (boy) or Mira (girl) under Settings, Desktop buddy. They live in their own tiny transparent window behind your other windows, wander around the desktop, nap when it is quiet, and sit on top of the widget when idle. When you press a widget button they run to it, stomp it, and then the scan, clean or RAM job starts, with the brush and scanner animations as before.
- **Play with them.** Drag to pick them up, toss them and they slide and bounce off the screen edges, shake them and they get dizzy, drop them near the widget and they hop back on. Their eyes follow your cursor.
- **Settings:** show or hide the buddy, choose Nex or Mira, and turn roaming off if you want them to just sit on the widget.

### Changed
- The widget panel is now 232 by 256 because the character moved into the buddy window. The widget no longer takes focus when you click it, so it stays behind your apps.
- The buddy exists only while the widget does, and both close when Game Mode starts. It adds one small extra window, so memory use of the widget rises a little. Turn the buddy off in Settings on a very low-end PC.

## [2.14.0] - 2026-12-25

### Fixed
- **Nex didn't move on some PCs.** NEXORA froze all animation when Windows had animation effects turned off, which also froze the widget. The widget now has its own switch (Settings, "Animate the widget assistant", on by default), and Nex's hops use the Web Animations API, so they work whatever Windows is set to. Turn the switch off on a very slow PC and he stays still.

### Changed
- **Smaller widget:** 232 by 340 (was 264 by 388), with smaller rings, buttons and chips.
- **A cuter Nex:** bigger head and eyes, cat-ear hood, glowing antenna that sways, chubby legs and shoes with glowing soles.
- **Nex hops** along an arc to the button you press, stomps it, and hops back while the job runs.

## [2.13.0] - 2026-12-24

### Changed
- **Nex is more alive.** Press Free RAM, Quick scan, Game Mode, Recycle Bin or power plan and Nex runs to that button, jumps on it, then heads back to his seat while the job runs. His eyes follow your cursor, he dozes off after a minute of quiet (and wakes with a wave when you come back), and does a small wave or cheer now and then. New details: hood, glowing seams, lit soles, a pulsing chest orb and a soft shadow.
- **Sharper widget.** Ring gauges with tick marks and a soft halo, glass-finish round buttons, a slowly orbiting ring on Quick scan, a press ripple, a live status pill (cyan, amber or red) and a faint HUD grid with corner glows. All static or compositor-only, so it stays light.
- Lite mode and reduce motion skip the running and orbit animations; every animation pauses while the widget isn't visible, and a sleeping Nex stops most of them.

## [2.12.0] - 2026-12-24

### Changed
- **New widget design.** Smaller (264 by 388), a solid theme-coloured background so it's always readable, ring gauges for CPU, RAM and disk, and round buttons for Free RAM, Quick scan (which becomes Clean) and Game Mode. Two chips under them empty the Recycle Bin (with a second tap to confirm) and switch the Windows power plan.
- **Desktop only.** The widget now sits on the desktop behind your other windows and no longer covers browsers or Explorer. The "keep on top" pin is gone; lock it to keep it where it is.
- **Closes for Game Mode.** When Game Mode starts, from the widget, the app, the tray or a game launching, the widget closes so the game gets all of your CPU, memory and graphics. It returns when the game ends.
- **Nex, an animated assistant** sits on the widget: it scans with a magnifier, cleans with a brush, cheers when memory is freed and gives short tips when you tap it. It is plain vector art moved with CSS, no 3D engine, and all motion pauses when the widget isn't visible. Lite mode and reduce motion turn the animation off.

### Performance
- The widget page no longer loads the rest of NEXORA (about 20 KB of its own code), refreshes every 3 seconds instead of 2, skips redraws when numbers haven't changed, and has no blur or transparency effects.

## [2.11.0] - 2026-12-24

### Added
- **Desktop widget.** When you close NEXORA to the tray, a small widget appears in the top right corner of your main screen. It shows live processor, memory and free disk space, and has Free RAM, Quick scan then Clean, and a Game Mode switch, so you never have to open the app. Pin it on top of other windows, lock it where you put it, drag it anywhere, or close it with the X. It remembers its place, and it also starts on its own if NEXORA launches straight into the tray. Turn it off in Settings, or bring it back from the tray menu.
- **Light on purpose.** The widget is built only when it is shown and destroyed when closed, so a closed widget costs nothing. While visible it refreshes every 2 seconds and pauses when hidden. The tray helper is still the same tiny Rust process.
- **Quick clean uses only the safest rules:** low-risk, no administrator needed, skipping any app that is running. Cleaned files stay restorable when Quarantine is on.

## [2.10.0] - 2026-12-24

### Added
- **12 new Windows tweaks (18 in all), grouped by what they do:** Privacy (advertising ID off, no tailored tips from diagnostic data, no web results in Start search), Ads and suggestions (stop suggestions and silent app installs, lock screen without ads, Start menu without recommendations, no finish-setting-up nags, hide the Copilot button), Explorer (always show file extensions, hide Task View), Speed (start startup apps sooner) and Gaming (Game Bar tips and controller shortcut off). Every one is a normal Windows setting for your account only, saved first and reversible with its own Undo. None touch services, Defender, Windows Update, drivers or policies.
- **Copy my setup / Apply a saved setup.** Copies the list of tweaks you have on, so you can put them back after a fresh install. Only tweaks built into NEXORA are ever applied; anything else in the text is ignored, and tweaks that need administrator rights are skipped unless NEXORA has them.

## [2.9.2] - 2026-12-24

### Added
- **Delete all in History.** Restorable copies kept after a clean-up can now be deleted for good: tick files and press Delete selected, or press Delete all. The disk space comes back right away (including leftover batch folders in NEXORA's Quarantine folder). Your totals and clean-up list stay; only the restorable files go.
- **Select all / Select none** on every long list with tick boxes: the Cleaner categories, History, Deep Uninstall leftovers, Deep disk cleanup items and driver updates.

### Fixed
- **Game Mode turning on for WhatsApp.** Automatic detection now ignores any maximized or title-barred window (a real fullscreen game has none) and recognises chat and office apps by name, including every WhatsApp build.
- **FPS meter said "run as administrator" while already running as administrator.** The message now only appears when NEXORA really lacks the rights. Otherwise it shows what PresentMon itself reported. Each measurement also uses its own trace session name, so a leftover session from an earlier run can no longer block it.

## [2.9.1] - 2026-12-09

### Added
- **Broken shortcuts** (My Clutter): Desktop and Start menu shortcuts whose program or file is gone, usually left by an uninstall. Network, USB, Store app and Windows Installer shortcuts are never listed; each is checked again before it goes to the Recycle Bin. Smart scan mentions them next to old installers.
- **Open-app notice**: when a browser or app whose cache is being cleaned is open, the results say so and suggest closing it for a full clean.

### Changed
- **Faster scans**: cleaning rules are scanned side by side on up to three threads (never more than half the processor), each in Windows' background mode.
- **Safer folder lookups** (follow-up to the security audit): Program Files and ProgramData come from Windows itself; your temp folder is only cleaned if it really is inside your profile; Steam's folder from the registry must look like a Steam install and pass the hard floor; Defender's scanner is found through Windows' known folders.

## [2.9.0] - 2026-12-09

### Added
- **Battery mode for laptops** (on by default). NEXORA sets Windows' own Energy Saver to turn on when you unplug (or below 50, 30 or 20%), so Windows switches it on and off by itself even when NEXORA isn't running. The previous value is saved and restored when you turn battery mode off. On battery NEXORA also pauses memory care and automatic cleanup, steps in sooner with smart throttling, leaves the long Full scan jobs unticked and warns you if you start a game. Nothing changes on a PC without a battery.
- **Battery page** (Performance › Battery): charge and time left, health (today's full charge against the original capacity, from Windows' battery report), charge cycles and practical tips.
- **Automatic cleanup** (weekly by default; daily to monthly or off). Only low-risk rules that are ticked by default, only while you're away (5 minutes without input), plugged in and not gaming, skipping the cache of any app that's open. Keeps restorable copies when Quarantine is on and notifies you with what it freed.
- **Low disk warning**, at most once a day, when the Windows drive has less than 10% (and under 15 GB) free.
- **17 new cleaning rules (44 built in):** old AMD and NVIDIA driver installers, Windows crash dumps and LiveKernelReports, Windows Update logs, Microsoft Store app temp files, the new Microsoft Teams, Opera and Opera GX, browser-wide shader caches and sent crash reports for Chromium browsers, Firefox startup cache, thumbnails and crash reports, Discord PTB and Canary, VS Code leftovers, Zoom logs, Java cache, Steam logs and dumps, Battle.net, GOG Galaxy and Ubisoft launcher caches, Go build cache and Gradle caches (opt-in).
- **Live progress for long tasks.** Windows repairs (DISM and SFC), component cleanup and Optimize drives report their own progress; deep disk cleanup is tracked by the space it frees.
- **Integration tests for both roles** (normal user and administrator): admin-only tasks, fixed allowlists for tasks, tweaks, Disk Cleanup items and Settings pages, the hard floor on every built-in rule, settings clamping, and a full scan, clean and restore round trip.

### Security
- Audited with Cloudflare's security-audit skill (quick profile, report in `docs/security-audit-2026-12/`). It found seven leads, all about NEXORA running as administrator over folders other accounts can write to. All seven are fixed:
  - Cleanup deletes and quarantines through one verified handle (real final path, no link, a single hard link), and refuses a rule folder that resolves somewhere other than it did during the scan.
  - Restore, duplicate removal and clutter removal refuse a path if any folder on the way has become a link.
  - Updates install only the release NEXORA itself found on GitHub, with strictly checked download links, and never an older version.
  - Windows tools and protected folders are located by asking Windows, not by reading environment variables.
  - Automatic cleanup never runs admin-only rules.
  - The last check before deletion also refuses `..` and trailing-dot path tricks.

### Changed
- **Time estimates** blend each task's own progress with how long it usually takes on your PC. You always see time left, percent done and time so far, and a task that runs past its usual time says so instead of showing "a few seconds".
- **Lighter on the PC.** Scans, cleanups, duplicate search and Deep Uninstall scans run in Windows' background mode (low CPU, disk and memory priority). DISM, SFC and Optimize drives run at below-normal priority.
- Background care runs in one light loop: a cheap check every 30 seconds, heavier checks once an hour.

## [2.8.0] - 2026-12-09

### Added
- **Speed tweaks with undo.** One click turns off animations and transparency, stops Store apps running in the background, turns off Game DVR background recording, turns on Storage Sense and (with administrator rights) turns off hibernation to free disk space. Every tweak is a documented per-user Windows setting, NEXORA saves the old value first, and each has its own Undo.
- **Smart background throttling** (on by default). When the processor stays above 85% busy, up to four heavy background apps are put in Windows' own Efficiency mode with a lower priority, so the app you're using stays fast. Nothing is closed, the app you're using, system processes and apps like OBS, Discord, Teams and Zoom are never touched, and everything goes back to normal when the load drops, after two minutes, or the moment you switch to that app.
- **Your PC over time.** History now keeps one small snapshot a day (free space, memory in use, startup apps and, with administrator rights, Windows' own boot time) and charts the last 180 days, so you can see what changed.

### Changed
- **Ultra-light tray.** Closing the window now closes the interface completely, not just hides it, so NEXORA uses only a few tens of MB in the tray. Clicking the tray icon opens it again instantly. If a scan or cleanup is still running, the window is hidden instead so nothing is interrupted.
- Background throttling is undone when NEXORA quits.

## [2.7.0] - 2026-12-09

### Safety audit
Every place NEXORA deletes, moves or changes anything was reviewed again. Changes from the audit:
- **A last line of defence before every deletion.** Whatever feature asks (Cleanup, duplicates, clutter, Deep Uninstall), NEXORA now refuses at the last moment to touch drive roots, `Windows\System32`, `SysWOW64`, `WinSxS`, `Boot`, `Fonts`, `INF`, `servicing`, the .NET and assembly folders, boot and paging files (`bootmgr`, `pagefile.sys`, `hiberfil.sys`, `swapfile.sys`), `System Volume Information`, the Recycle Bin, EFI and Recovery folders, the top of Program Files, ProgramData and Users, and anyone's profile or AppData folder itself.
- **No silent permanent deletes.** If a file is too big for the Recycle Bin, Windows now asks first instead of deleting it for good.
- **Duplicates can never lose your last copy.** Right before removing a copy, NEXORA checks again, byte for byte (SHA-256), that the copy being removed and at least one copy being kept are still identical. If either changed, nothing in that group is removed. The page won't let you tick every copy, shows which one is kept, and has "Select all extra copies" and "Clear selection".

### Added
- **Game Mode for any game.** Besides known games and anything in a game store's folder, Auto Game Mode now recognises any fullscreen 3D game it has never seen (an app filling the screen with Direct3D, Vulkan or OpenGL loaded). Browsers, video players and other everyday fullscreen apps are excluded. Nothing is injected into the game.
- **Cached memory.** With administrator rights, "Free idle memory", memory care and Game Mode (Performance and Maximum) also clear Windows' standby (cached) memory, the same call Sysinternals RAMMap uses.

### Changed
- **Full scan asks for administrator rights when you press Scan.** Windows shows its prompt, NEXORA restarts and starts the Full scan by itself, so deep disk cleanup, drive optimizing, repairs and cached memory all work. Say no and it scans anyway, without those.
- **Everything is ticked by default** after a scan (cleanup, performance, virus scan, app updates and, with administrator rights, deep disk cleanup, drive optimizing and Windows repair). Emptying the Recycle Bin stays unticked because it can't be undone.
- Memory care is on by default for new installs, every 30 minutes (recommended). The guide asks how often you'd like it.

## [2.6.0] - 2026-12-09

### Added
- **One-click updates that restart NEXORA.** "Update and restart" downloads the new version, checks its SHA-256, installs it quietly in the same folder with no setup screens, and opens NEXORA again. (Portable copies get a download link instead.)
- **System tray.** Closing the window keeps NEXORA in the tray (you can turn this off). While hidden it stops refreshing and releases its own memory. The tray menu runs a Smart scan, frees memory, toggles Game Mode or quits.
- **Start with Windows** (optional): opens quietly in the tray at sign-in, so Game Mode is ready.
- **Memory care** (optional): every 10 minutes to 4 hours, frees memory idle apps are holding, only when RAM is at least 70% used and no game is running.
- **Notifications** when a scan, cleanup, disk cleanup, driver install or FPS measurement finishes while you're elsewhere, and when Game Mode turns itself on or off.
- **How-to guide** on first launch and after each update, with quick switches for the tray, auto Game Mode, memory care and notifications, and "Don't show this again".
- **Full scan report.** When Smart Care finishes, it shows space freed, jobs done, how long it took, and one card per job with what it did.

### Changed
- Smart Care and Cleanup keep running when you switch pages, and keep their results. While one of them is working, other pages show what's running and pause their buttons, so jobs never clash.
- Deep disk cleanup now runs completely out of sight (as a one-off Windows task with no window) and removes its task afterwards.
- Store apps update in the background without opening the Microsoft Store.
- Estimates learn from your PC: after a scan or task runs once, its estimate uses how long it really took.
- Auto Game Mode is on by default for new installs.
- Redesigned selection boxes: bigger, high contrast and a clear filled tick.

## [2.5.0] - 2026-12-09

### Added
- **Deep disk cleanup.** Runs Windows' own Disk Cleanup ("Clean up system files") for the items you pick: Windows Update cleanup, Delivery Optimization files, temporary Windows installation files, crash dumps, upgrade logs, error reports and more, with sizes NEXORA can measure shown up front. Windows itself does the removing. Windows.old, reset files and old driver versions are listed but never ticked for you. NEXORA's marks in the registry are removed again after every run. Part of Full scan and the Cleanup page. Needs administrator rights.
- **Optimize drives in Full scan.** TRIM for SSDs and defragment for hard drives with Windows' own `defrag`, the same as its weekly maintenance. Opt-in.
- **Driver updates from Windows Update.** Applications > Drivers lists the drivers Windows Update offers for this PC (the same as Optional updates in Settings). Nothing is installed unless you tick it, a restore point is made first, and NEXORA never downloads drivers from anywhere else.
- **Microsoft Store apps.** "Update Store apps" asks the Store to update every Store app now, alongside the winget updates for desktop apps.

## [2.4.0] - 2026-12-09

### Added
- **Measured FPS.** Game Mode can now record your real frame rate with Microsoft's open-source PresentMon (MIT), once with Game Mode off and once on, and shows average FPS, 1% lows and hitches side by side. PresentMon only reads Windows' own frame timing events, so nothing is injected into the game and it's safe with anti-cheat. The bundled copy is checked against a pinned SHA-256 before every run.
- **Restart as administrator.** Tools that need administrator rights (Windows repairs, Optimize drives, restore points, fixing Windows Update downloads, system-wide startup apps, leftovers in Program Files and the FPS meter) now offer a one-click restart with those rights. Windows asks first, Game Mode is put back before the restart, and NEXORA reopens on the same page. The title bar shows when NEXORA has administrator rights.
- **Create a restore point** in Health, which reports honestly when Windows skips it because one was made in the last 24 hours or System Protection is off.
- **Weekly care** (off by default). Windows Task Scheduler opens NEXORA once a week at the day and time you pick and starts a Smart scan. Nothing is cleaned until you review the results. Uninstalling NEXORA removes the task.
- **Ready for code signing.** Releases are signed automatically once signing credentials are added to the repository, so Windows SmartScreen stops warning.

### Changed
- Admin-only maintenance tasks now stop before running anything when NEXORA lacks the rights, instead of failing part-way.
- Deep Uninstall warns before you start when an app is installed for all users, so you can restart as administrator and clear every leftover.
- The launch film is longer and shows Measured FPS, Deep Uninstall and the ongoing care tools. Its full source (animation, score, narration and render script) is in `tools/promo`.

## [2.3.0] - 2026-12-09

### Added
- **In-app updates.** NEXORA checks its GitHub releases when it opens and shows an Update button in the title bar. Updating downloads the installer from GitHub releases only, checks it against the release's SHA-256 checksum, then runs it. Drafts, pre-releases and releases without checksums are never offered. The check can be turned off in Settings.
- **Deep Uninstall.** Runs an app's own uninstaller, waits until Windows no longer lists it, then finds the folders and registry keys it left behind. Only exact name matches in known app locations are offered; shared and publisher folders, links, and anything another app uses are never touched. Folders go to the Recycle Bin and registry keys are backed up to a `.reg` file before removal.
- **Streaming mode for Game Mode.** Raises OBS, Streamlabs, XSplit, Twitch Studio, PRISM and NVIDIA Broadcast to Above normal and keeps the game at Above normal, so the encoder never starves.
- **Power plan switcher** on the Performance page, using only the plans already on your PC.
- **Optimize drives** maintenance task: Windows' own TRIM for SSDs and defrag for hard drives.

### Changed
- Performance opens on **Startup apps**, with Processes and Power plan beside it.
- Website: much faster. The film no longer downloads until you press play (page weight 5.7 MB to 0.4 MB), blur filters were replaced with gradients, and scroll work is batched into one frame, so scrolling stays at 60 fps even on slow laptops.
- Website SEO: clearer titles and descriptions, complete social cards, and FAQ structured data.
- Dialogs use a solid surface so text behind them never shows through.

## [2.2.0] - 2026-12-08

### Added
- **Full scan.** Smart Care now offers a Smart scan (about 30 s) or a Full scan that adds a Microsoft Defender virus scan, Windows health checks, the Recycle Bin, startup apps and an optional Windows repair.
- **Time estimates everywhere.** Scans show progress and time left, the Run button says how long the selected tasks take, cleaning shows time left from its measured speed, and virus scans use the last scan's real duration. Every maintenance task lists how long it usually takes.
- **Defender full scan** on the Protection page.
- **New maintenance tasks**, brought over from the Junk_Files_Cleaner scripts: check for Windows updates, repair Windows system files (DISM RestoreHealth + SFC), and fix stuck Windows Update downloads (stops the service, clears only the download folder, restarts it, and refuses while an update is installing).
- **Stronger Game Mode.** Pauses Game Bar's background recording (Microsoft notes it can cost performance), makes sure Windows Game Mode is on, and picks up a game started after Game Mode was turned on. NEXORA itself drops to low priority and Efficiency mode, frees its memory and stops animating while you play. Everything is journaled and restored.
- **Daylight theme.** A light version of the Aurora look, next to Aurora and Midnight. You can pick it in the welcome screen or in Settings, and the old 2.0 light theme setting now carries over to it.
- **Launch film voiceover.** The film on the website now has narration, timed to the words on screen, over the score. The narration is made with the open Kokoro voice model, and its source is in `tools/promo`.

### Changed
- The welcome screen previews each theme as you pick it.
- Lite interface keeps your light or dark choice and only removes blur and motion.

### Fixed
- **Flicker after pressing Scan.** Page and panel entrance animations faded their opacity, which made the frosted glass inside render unblurred for a moment. They now slide without fading, and the Scan/Run/Stop button no longer remounts.
- **NEXORA itself used more resources than it should.** The CPU/RAM meter no longer walks every process every 2 seconds, process refreshes skip command lines, environments and disk counters, startup no longer loads disks and networks, refreshes slow to every 15 s when the window is in the background, all animation pauses when the window isn't in front, and costly blur filters were replaced with gradients.
- Restoring or deleting quarantined files now runs in the background, so the window stays responsive during large restores.
- After a scan you can go back and choose a different scan type.
- System repair tasks are no longer labelled as permanent.

## [2.1.0] - 2026-12-08

A new look and one-button care, with every safety rule from 2.0 kept.

### Added
- **Smart Care.** One read-only scan across Cleanup, Protection, Performance, Applications and My Clutter. Results come back as tiles you can tick, a Run button does the rest, and a Stop button halts it at any point.
- **Live cleaning progress** per category, with Stop. Anything not yet cleaned is left untouched.
- **Protection.** Reads Microsoft Defender and other antivirus status from Windows Security, and starts Defender's own quick scan.
- **My Clutter.** Old installers and archives in Downloads (over 5 MB, older than two weeks) next to large files and duplicates. Ticked files go to the Recycle Bin.
- **Health.** A device health ring, recommendations that link to the right fix, and the maintenance tasks in one place.
- **Community cleaning rules** from Winapp2 (4,068 entries, CC BY-SA 4.0). Off by default, never pre-selected, warnings shown, personal folders and broad roots filtered out, registry entries ignored.
- **First-run welcome** with the three safety promises, theme choice, Lite interface and community rules opt-in.
- History totals: space freed, files cleaned, clean-ups and what can still be restored.
- New website with light and dark themes, scroll animation and a launch film.

### Changed
- New brand: aurora logo, Bricolage Grotesque and Onest type, glass surfaces and a glowing icon per module.
- Custom Windows title bar.
- Themes are now Aurora and Midnight. Midnight and the Lite interface drop blur for older PCs.
- Navigation renamed: Home is Smart Care, Cleaner is Cleanup, Storage is My Clutter, Maintenance is Health.

### Fixed
- Duplicates: a copy only counts as the one kept if it is still on disk, so deleting the kept copy outside NEXORA can no longer leave a group with none.
- My Clutter: a file is only recycled if its size and modified time match the scan, repeated paths are ignored, and one request is capped at 5,000 files.
- Smart Care now says when cleaning will be permanent because restorable copies are off.

### Removed
- Light and System themes, replaced by Aurora and Midnight.

## [2.0.0] - 2026-12-08

A ground-up rebuild focused on safety, gaming performance and low-end PCs.

### Added
- **Game Mode v2.** Balanced, Performance and Maximum presets: existing high-performance power plan (on AC only), game priority, background apps at Below normal, Windows Efficiency mode, paused toasts and idle-app memory release. Every change is journaled first and undone on game exit, app exit or after a crash. Auto start when a known game launches.
- **Game detection** for 36 games by name plus anything launched from Steam, Epic, Xbox, GOG, Riot, EA, Ubisoft, Rockstar and Battle.net library folders.
- **App updates** through winget, one app or all at once.
- **Official uninstaller** launch for installed apps.
- **Duplicates to Recycle Bin**: undoable, only files from the last scan, and one copy of every file is always kept.
- **Maintenance**: empty Recycle Bin, clear clipboard, free idle memory; honest health checks (every drive, pending restart, startup load, Recycle Bin, battery).
- **Startup apps** from all-users Run keys, 32-bit Run keys and the Startup folder.
- **Lite interface** for low-end PCs, reduce motion, light and system themes, command palette (Ctrl+K).
- New cleaning rules: every browser profile for Chrome, Edge, Brave, Vivaldi and Chromium, every Firefox profile, Slack, Teams classic, VS Code, NuGet, Yarn, GPU shader caches (opt-in), legacy INetCache, system error reports, DISM logs.
- New website with a code-rendered product film, Security, Privacy and Terms pages.

### Changed
- Engine split into the `nexora-core` crate, tested on Windows in CI with clippy `-D warnings`.
- Cleaning now only accepts files from the current scan and re-verifies each file right before removal.
- Protected paths are derived from Windows itself and work on any system drive.
- User temp files younger than 24 hours are kept; Windows Update downloads younger than 10 days are kept.
- Settings and quarantine records are written atomically with a backup copy.
- Single instance; strict Content Security Policy; fonts bundled locally.

### Fixed
- A failed quarantine restore no longer loses the record, and restores never overwrite newer files.
- Game Mode crash recovery could change the priority of an unrelated process that reused a PID.
- Duplicate finder no longer follows symlinked files or downloads OneDrive cloud-only files.
- Firefox cache scanning covered only the first profile.
- Ending a process now checks the process name, so a reused PID is never affected.

### Removed
- "Reset Windows Update cache" task (deleting the folder during an update could corrupt it).
- Placeholder diagnostics that always reported "Optimal" without measuring.
- Beta feedback screen (feedback now goes to GitHub issues).

## [1.0.0] - 2026-11-24

### Added
- **Core Hybrid Engine:** Complete integration between Tauri 2, Rust native backend, and React 19/TypeScript.
- **Security Validation:** Multi-level path validator blocking system files, boot records, user personal files, and path traversal exploits.
- **Smart Cleaner:** Pre-validated scanners for temporary files, Windows temp, thumbnail caches, and Chromium/Edge caches.
- **Quarantine Vault:** Operation journaling and 14-day quarantine rollback mechanism.
- **Startup Manager:** Non-destructive startup entry toggling via Windows `StartupApproved\Run` binary flags.
- **System Diagnostics & Telemetry:** Real-time CPU, RAM, and drive storage gauges without artificial memory paging gimmicks.
- **Duplicate Finder:** Cryptographic SHA-256 duplicate file detection.
- **Disk Analyzer:** Folder hierarchy breakdown and top largest file identification.
- **Brand System:** Modern dark and light themes using Inter typography and Electric Mint / Indigo gradients.
- **Official Website:** Multi-page responsive product documentation and download portal.
