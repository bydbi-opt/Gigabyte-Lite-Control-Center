# Gigabyte Lite — V1.1.1

A lightweight, native Windows alternative to GIGABYTE Control Center (GCC) for supported AORUS and AERO laptops. Gigabyte Lite controls fans, CPU power limits, the battery charge limit, keyboard and lightbar lighting, and the MUX directly through the official GIGABYTE ACPI/WMI interface — without keeping GCC background services running. V1.1 added optional automation (profiles that switch with the power source, follow your games and applications, or run on a schedule); V1.1.1 fixes GCC cleanup so running GCC processes are terminated, recognises GCC 26.12.14.01 components and legacy 32-bit autostart entries, keeps the runtime GCC guard active while the app is running, fixes desktop and Start Menu shortcut icons, and replaces the .NET installer with a fully native Rust installer.

> **Current release: V1.1.1.** This maintenance update fixes GitHub issue #2 — disabling GCC now terminates running GCC processes such as `OSDwindow.exe` instead of leaving them active after services, tasks, autostart entries and shortcuts are disabled. It also adds GCC 26.12.14.01 components and services to GCC detection and cleanup, reads the explicit 32-bit `WOW6432Node` autostart keys (catching legacy entries such as `GCCOSD` → `OSDwindow.exe`), re-checks GCC every second and before every hardware write while running (matching V0.3), fixes the shortcut icon and Start Menu folder handling, and ships a fully native Rust `GigabyteLiteSetup.exe` that needs no .NET Framework or C# compiler. The installer runs the GCC check on every install and offers cleanup before driver consent, so cleanup is never skipped because a driver is missing. The settings schema stays at v7, all 16 languages (481 keys) and every V1.1 feature remain unchanged, and existing settings are kept on upgrade.

## 📥 Download and install

1. Open the **[latest release](https://github.com/bydbi-opt/Gigabyte-Lite-Control-Center/releases/latest)** page.
2. Download **`GigabyteLiteSetup.exe`** from the release assets.
3. Run the installer and confirm the administrator prompt (UAC). It checks your laptop model before changing anything.
4. On the first launch, choose your language and complete the short hardware test.
5. Optionally, check the installer hash against `SHA256SUMS.txt` attached to the same release.

Requirements: Windows 10/11 on a [supported AORUS or AERO laptop](#-supported-models) and administrator rights.

**SHA-256 checksums for V1.1.1:**

- `GigabyteLiteSetup.exe` — `AEFF4BBA97F59828408ED3DDF7F8109450540EB05A6DD7F6B1B5917868C17B34`
- `GigabyteLite.exe` (installed by setup) — `08CAEF93B3BCFE5DAB7FC60D9AD902A69515D87A818265EAFEC0C65404615C53`

> **Upgrading:** run the new `GigabyteLiteSetup.exe` over your existing installation — your settings in `%ProgramData%\GigabyteLite` are kept. Close Gigabyte Lite (use **Exit** in the tray menu so the fans return to automatic EC control) before installing, and do not run different versions of Gigabyte Lite at the same time. To remove the app, see the **Uninstallation** section below.

The installer does **not** bundle, copy or redistribute `acpimof.dll`, `YccDrvv3.dll`, GCC executables or GIGABYTE drivers. Only the official GCC installer obtained from GIGABYTE can install those components, after your consent.

## ⚠️ Important warning

This software sends low-level commands to the Embedded Controller. **Use it at your own risk.** The author is not responsible for hardware damage, data loss, system instability, or warranty issues. Do not bypass the model check or the first-run hardware tests.

> **Automatic protection**
>
> 1. **Model allowlist.** The installer and the app check the laptop model before sending any EC write command. An unsupported model is blocked with a blocking dialog.
> 2. **Active GCC conflict.** If GCC services, scheduled tasks, autostart entries, processes, or shortcuts are detected, every write action is blocked while read-only telemetry remains available. Gigabyte Lite offers to disable GCC background components after explicit confirmation; disabling also terminates running GCC processes, while GCC files and drivers are preserved.
> 3. **Feature tests.** On first run, Gigabyte Lite offers a hardware test. A feature that fails its test is permanently blocked for safety until the app is reinstalled.

## 🆕 What's new

### V1.1.1 — GCC cleanup, runtime guard and shortcut fixes, native Rust installer (current)

- **Issue #2 fix — running GCC processes are terminated.** After disabling GCC services, scheduled tasks, autostart entries and shortcuts, the cleanup now enumerates running processes (read-only ToolHelp32 snapshot), matches them against the known GCC process names (path-checked for ambiguous names such as `GCC` and `ControlCenter`; `MSIV` is path-checked when its path is readable and matches if the path cannot be read; Gigabyte Lite itself is never matched), posts `WM_CLOSE` to the process's top-level windows, waits up to 1 second, terminates the process if it is still alive, waits up to 5 seconds, and then re-checks. If any GCC process cannot be stopped or reappears, cleanup reports an error instead of claiming success. `OSDwindow.exe` is covered, and the app and installer use the same cleanup code.
- **GCC 26.12.14.01 support.** GCC detection/cleanup now recognises the newer launcher and companion components (`LaunchGCC`, `Ai Power Gear`, `ConsoleAppNvapi25`, `NvWalkThrough`, `AorusLcdService`, `Gv.PresentMon`, `GvFPS`, `GvFvSDKCSharp`, `AorusLcdAmdGpuHelper`, `MSIV`, `Monitor_SIV`, `uthardwaremonitorcmd`, `cpudump`) and services (`AorusLcdService`, `MSIV`, `AORUS LCD Panel Service`, `AORUS AIO 2 Panel Service`), in addition to the existing GCC components.
- **Runtime GCC guard and 32-bit autostart detection.** Detection now reads the explicit `Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run` and `RunOnce` keys (HKLM and HKCU) in addition to the 64-bit view, so legacy entries such as `GCCOSD` → `OSDwindow.exe` are detected and cleaned. While the app is running, the Ready loop re-checks GCC once per second, every hardware write performs a fresh check, and the independent fan worker is paused through the same guard. When GCC becomes active, the session enters the blocked state: the flag is persisted, evidence is stored, logging is written, hotkeys are disabled and the GCC banner is shown. After GCC is disabled from the main window, control is unlocked immediately, hotkeys are re-enabled and the saved profile is restored. The cached light probe is limited to one second and updated after disable/restore. The installer preflight now always runs the GCC check and offers cleanup even when drivers are not ready yet.
- **Shortcut icon and Start Menu fixes.** Desktop and Start Menu shortcuts use the plain executable path as the icon location with index 0, so the icon is no longer replaced by a generic white sheet. The Start Menu Programs folder is resolved directly from the Windows shell folder (`CSIDL_COMMON_PROGRAMS`), avoiding a duplicated `Programs\Programs` path, and stray `Start Menu\Programs\Programs\Gigabyte Lite.lnk` entries left by the earlier build are removed on install and uninstall. The shell is notified (`SHChangeNotify`) after shortcuts are written or removed.
- **Fully native Rust installer and uninstaller.** `GigabyteLiteSetup.exe` is now a second binary built from the same Rust crate with the same software-rendered egui UI stack (no .NET Framework, no C# compiler and no PowerShell scripts required). It embeds the exact `GigabyteLite.exe` bytes at build time and verifies them, has its own `requireAdministrator` manifest and `1.1.1.0` version resource (`Gigabyte Lite V1.1.1 Setup`), and keeps the setup flow: model check, environment check, consent dialogs, official GCC download/manual ZIP/website options, Authenticode publisher verification, GCC cleanup, install/uninstall, uninstall GCC choices, post-GCC cleanup after reboot, and completion screen.
- **Restore and console encoding fixes.** Task Scheduler XML backups are saved as UTF-16LE with BOM so `schtasks /Create /XML` accepts them when restoring GCC, and output from `schtasks.exe` and `sc.exe` is decoded with UTF-16LE/BE and UTF-8 BOM detection.
- **Version and compatibility.** Version `V1.1.1` / `1.1.1.0`, AUMID `GigabyteLite.V1.1.1`; the installer/task name (`GigabyteLite`), data folder (`%ProgramData%\GigabyteLite`), settings schema v7, 481 localization keys in 16 languages and all V1.1 features are unchanged.
- **Validation:** 105 passing unit tests (74 for the application, 31 for the installer/shared modules), including tests for the shortcut icon path, the single Start Menu Programs path, 64/32-bit Run key coverage, `GCCOSD` detection and the runtime guard helpers; a warning-free `cargo check --bins --tests`; and a clean release build of both executables with payload verification. Live GUI/EC verification of the new build is left to the user.

### V1.1 — Automation (included)

- **New Automation page** (sidebar index 7, between Lighting and Settings; Settings moves to index 8). All automation is **opt-in**: the master switch is on, but power-source switching is off and the application and schedule lists are empty by default, so upgrading users see no behaviour change until they add a rule.
- **Power-source switching:** applies a chosen profile when AC power is connected and another when running on battery. Defaults: Balanced on AC, Quiet on battery; both selectors are configurable. The current power source is shown on the page.
- **Application profiles:** bind a profile to up to 16 executable names (for example `Cyberpunk2077.exe`). Enter the name manually or pick it from the read-only list of running processes; full paths are reduced to the file name, `.exe` is appended when missing, duplicates are rejected. Each rule can be enabled/disabled, reassigned and reordered (the first enabled matching rule wins). While a bound application is running its profile is applied; when it exits, the previous state is restored if no other rule is active. Running executables are enumerated with a read-only ToolHelp32 snapshot; the open picker takes a frozen snapshot of its own and keeps a stable scroll area, so its rows do not reorder or jump back to the top while you browse. No hooks or background services are installed.
- **Schedules:** up to 8 rules with per-day chips (Mon–Sun), start/end time, profile and enable toggle. An example rule is 23:00–08:00 every day → Quiet. Overnight ranges (`start > end`) are supported and the day mask refers to the day the range starts; `start == end` never matches.
- **Priority and restore:** when rules overlap the fixed order is **application rule → schedule → power source**. When the first rule takes over, the full previous state is captured — the selected ready-made profile, or the custom fan mode/fixed speed/curves/independent curves, Windows power mode and PL1/PL2 targets. Switching between rules keeps that original baseline; when no rule is active any more the baseline is restored and a toast reports it. Manual clicks keep working while a rule is active and become the new restore baseline.
- **Safety deferral:** automation does not touch hardware while control is blocked by the GCC guard, the fans feature test has not passed, a startup/resume restore is in progress, the thermal-alert emergency override is active, the controller snapshot is not valid or the hardware manager is unavailable. Pending transitions run on the next 1-second tick once the condition clears; automation calls the same MTA worker path as manual actions.
- **Transparency:** the Overview page shows an active-automation pill, the Automation page shows the current rule and source, and diagnostics (`--diagnose` and the diagnostics bundle) include the automation settings and active rule. Transitions are written to the log.
- **Settings and compatibility:** settings schema moved from 6 to **7** with new PascalCase fields `AutomationEnabled`, `AutoAcEnabled`, `AutoAcProfile`, `AutoBatteryProfile`, `AppProfileRules`, `ScheduleRules`; migration shifts only the old Settings page (7 → 8) and keeps all earlier pages and values. The 47 new interface strings were translated into all 16 languages (481 keys in total). Version `V1.1` / `1.1.0.0`, AUMID `GigabyteLite.V1.1`; the installer/task name (`GigabyteLite`) and data folder (`%ProgramData%\GigabyteLite`) are unchanged (V1.1.1 bumps the version identifiers to `V1.1.1` / `1.1.1.0` / `GigabyteLite.V1.1.1`).
- **Validation in V1.1:** 67 passing unit tests at that release (15 new: 12 for automation rules, schedules, restore capture and process-picker snapshots, plus 3 for settings v7 migration/serialization); the V1.1.1 suite has 105 tests.

## ✨ Features

- **Rust desktop application with a CPU software renderer:** a single native Windows executable built with Rust, egui 0.34.3, `egui_software_backend`, `softbuffer` and `winit`; no web view, no runtime, no separate background service and no GPU driver DLLs loaded by the renderer.
- **Low memory and CPU:** direct CPU rasterization with no large texture cache, hidden/minimized windows skipping rasterization, event-driven frames, tray listeners on dedicated threads, and live sampling once per second. Measured on the reference laptop: about **37–39 MB working set / 18–20 MB private bytes** in the idle window, **28.6 MB / 10.2 MB** when started hidden in the tray, and **1.25–2.81 % of one core** at idle (0 % while hidden in the tray, within sampling resolution).
- **Redesigned visual interface:** dark navy gradient background with warm and cool glows, an illuminated sidebar, rounded cards with soft shadows, orange accent highlights, custom-painted icons and controls, hover/selection animations, animated page fade-and-slide transitions and a slide-in/fade-out toast. Decorative effects are static at rest so idle CPU stays low.
- **16 interface languages** with live switching and complete translation coverage (no bundled fonts). Russian, Simplified Chinese, Japanese and Korean were visually checked for glyph coverage; all 16 are checked automatically for key and placeholder completeness.
- **Nine pages:** Overview, Telemetry, Fans, Power, Battery, Disk, Lighting, Automation and Settings.
- **Overview profiles:** Quiet, Balanced, Gaming and Turbo. In the classic fan mode a profile combines fan mode, Windows power mode and the model-specific PL1/PL2 target; in the independent fan mode a profile changes only the Windows power mode and PL1/PL2, while the fans keep following their CPU/GPU curves.
- **Automation (V1.1, opt-in):**
  - **Power source:** automatically applies an AC profile and a battery profile when the charger is connected or removed.
  - **Application profiles:** up to 16 executable-name rules; the first enabled rule whose `.exe` is running wins. The profile is applied when the app starts and the previous state is restored when it exits. A running-process picker helps fill in the executable name.
  - **Schedules:** up to 8 weekday/time-range rules, including overnight ranges such as 23:00–08:00 → Quiet; the selected days refer to the day the range starts.
  - **Priority:** application rule → schedule → power source. The previous profile or custom fan/power/PL state is captured before the first rule takes over and restored when no rule is active any more; switching between rules keeps the original baseline.
  - **Manual control stays in charge:** clicking a profile or changing fan/power/PL settings while a rule is active is respected and becomes the new restore baseline; automation only acts when a rule starts or ends. It defers while GCC is active, the fans feature test has not passed, a restore is running, the thermal-alert override is active or the controller snapshot is invalid.
- **Telemetry and thermal alerts:** live history charts for temperatures, fan RPM and fan duty; session minimum/average/maximum statistics; CSV export; a CPU temperature alert with a 5 °C hysteresis and an optional emergency 100% fan override that restores the previous fan mode automatically.
- **Fans — two selectable fan-control types:**
  - **Classic (as in GCC):** Quiet, Normal, Gaming, Turbo, fixed percentage and 15-point custom EC curve modes; live CPU/GPU temperatures and fan RPM. This is the default and matches the original behavior.
  - **Independent fans (CPU/GPU):** closed-loop control where the CPU fan follows only CPU temperature and the GPU fan follows only GPU temperature. Each fan has its own 15-point curve (30–100 °C, 25–100%). Duties are interpolated linearly and written to the EC smoothly every 0.5 s only when the target changes — there is no stepped EC curve. On models with more than two fans, Fan3/Fan4 receive the higher of the CPU/GPU duties.
  - **Saved curve presets:** up to 8 named presets store both independent CPU/GPU curves and can be applied or deleted with one click.
- **Power:** Windows power mode selection and CPU power-limit targets (PL1/PL2) where the GIGABYTE power driver is available, plus MUX read-only detection and safe switching with a reboot prompt.
- **Battery:** charge limit 60%, 80% or 100%, with the limit restored after reboot.
- **Disk (read-only):** drive temperature, health, life remaining and free space; drive identity; the NVMe SMART / Health log; volumes with usage bars; and live read/write/activity/queue counters. The page only reads data — it never writes to the drive or changes its settings — and works independently of the hardware feature tests and the GCC write block.
- **Lighting:** keyboard RGB, lightbar RGB where supported, effects, colors, speed, brightness, direction and zone selection. The off state is restored after reboot and disabled lighting is explicitly switched off.
- **Resilient GPU temperature:** 0 °C and out-of-range readings from the EC/WMI `getGpuTemp1` sensor are treated as unavailable; the app automatically falls back to NVIDIA NVML (from the installed NVIDIA driver) and periodically reconnects WMI so the EC sensor can recover without rebooting Windows. If neither source is valid, the UI shows “—” and independent mode runs the GPU fan at 100% for safety.
- **Diagnostics bundle:** one click packages logs, settings, GCC state, hardware snapshot, disk summary and telemetry history (and, since V1.1, the automation configuration and active rule) into a ZIP for bug reports. A read-only `--diagnose` command-line mode creates the same bundle without opening the main window.
- **Updates:** manual and automatic checks (at most once per 24 hours), GitHub Releases first with the `update.json` fallback, HTTPS-only GitHub hosts, installer size and SHA-256 verification.
- **GCC management:** runtime GCC guard (re-checked every second and before every hardware write, including legacy 32-bit autostart entries) with a permanent banner while GCC is active, after-confirmation cleanup (which now also terminates running GCC processes), and a **Restore GCC** button on the Settings page to re-enable GCC services and startup entries that Gigabyte Lite disabled earlier.
- **Tray and hotkeys:** tray menu with optional live CPU/GPU temperature tooltip, single-instance protection with wake-up of the existing window, global hotkeys (Ctrl+Alt+1…4 for classic cooling presets and Ctrl+Alt+P for the Windows power mode), autostart through Task Scheduler with the highest available privileges, resume-from-sleep restore and safe EC auto-restore on exit.
- **Per-model support:** two-, three- and four-fan models, keyboard-only lighting, lightbar models and AORUS 16X projection-light models.
- **Installer and uninstaller:** a native Rust `GigabyteLiteSetup.exe` built from the same crate; it embeds the exact application binary as payload, needs no .NET runtime or C# compiler, and requires no PowerShell scripts from the user.
- **No USB charging while asleep:** the option was removed completely and is not present in V1.1.1.

## 💻 Primary test device

| Component | Configuration |
| --- | --- |
| Model | AORUS 15 9KF (`X5LBVF`) |
| CPU | Intel Core i5-12500H |
| GPU | NVIDIA GeForce RTX 4060 8 GB / Intel Iris Xe |
| RAM | 16 GB DDR5-4800 |
| Display | 15.6" 360 Hz |
| Storage | GIGABYTE AG4512G-SI B10 512 GB NVMe SSD (one physical drive with `C:` and `D:` volumes) |

Earlier hardware builds were physically tested on this laptop: EC reads, fan modes, independent CPU/GPU fan control, charge limit, MUX reads, keyboard and lightbar RGB, profile application, restart restore, resume from sleep, and GCC conflict blocking. V1.1 added the Automation page; V1.1.1 adds the GCC process-termination fix, GCC 26.12.14.01 recognition and the Rust installer. V1.1.1 is covered by unit tests and a clean release build; live verification of V1.1.1 is performed by the user.

On the AORUS 15 9KF the independent-mode tachometer channels are swapped (the first EC RPM channel reports the GPU fan and the second reports the CPU fan); the app maps them correctly for this model. PL1/PL2 writes require the GIGABYTE `YccDrvv3` driver, which is normally installed by official GCC; they are not available on a clean Windows installation without that driver. The GPU fallback path was verified on V0.3 with a forced `getGpuTemp1 = 0` test build (the interface showed the live NVML temperature instead of 0 °C and logged the fallback). The Disk page was verified on the same laptop's single NVMe SSD in Russian and English, including live read activity under an unbuffered read load.

## 🌀 Independent fan control in detail

- **Isolation:** the CPU fan is driven only by CPU temperature and the CPU curve; the GPU fan is driven only by GPU temperature and the GPU curve. Neither curve reads the other temperature.
- **GPU temperature source:** the primary reading is the EC/WMI `getGpuTemp1` method. Values of 0 °C or outside 1–125 °C are rejected; if the EC sensor is stuck, the controller uses the NVIDIA NVML reading (when available) or 100% GPU fan duty for safety until a valid reading returns.
- **Curves:** 15 monotonic points per fan, temperatures 30–100 °C and duties 25–100%. Points can be dragged on the chart or reset to the default curve. Both curves can be saved as named presets (up to 8) and re-applied later.
- **Smooth regulation:** the target duty is linearly interpolated and the closed-loop controller runs in the background every ~0.5 s, writing the EC only when the duty changes, so fan speed changes are smooth instead of following a stepped EC curve.
- **Switching modes:** selecting "Classic" stops the independent loop and restores the classic fan controls. Selecting "Independent" starts the closed-loop controller with the saved CPU/GPU curves.
- **Profiles in independent mode:** Overview profile cards keep setting the Windows power mode and PL1/PL2 target, but do not replace the fan curves. Classic presets, fixed speed, the 15-point EC curve and fan-preset hotkeys are disabled while independent control is active.
- **Startup:** when "Restore fan profile on start" is enabled, the saved independent controller starts automatically with the saved curves. If restoring was skipped (for example, by a test snapshot) or disabled, the Fans page shows that independent control is not running and offers "Apply curves".
- **Sleep and exit safety:** after resume from sleep the app reapplies the settings and resumes the independent loop. On a normal exit or Windows shutdown the fans are returned to automatic EC control (`SetFixedFanStatus=0`, `SetStepFanStatus=0`, `SetAutoFanStatus=1`, `SetNvThermalTarget=0`) if the independent loop was active. If GCC is active (or EC writes fail), the automatic restore is skipped and the GCC guard stays in control.
- **GCC conflict:** while GCC is active, the independent loop pauses and all EC writes remain blocked; if GCC starts while the app is running, the guard blocks writes and pauses the independent loop within about a second (or immediately before the next action); when GCC is deactivated, control resumes with the saved curves.
- **Thermal override interaction:** if the emergency fan override triggers while independent control is active, both fans run at 100% using flat curves; when the CPU cools by 5 °C below the threshold, the saved independent curves are restarted automatically.
- **Settings migration:** older settings are upgraded automatically through schema versions 4 → 5 → 6 → 7: when the Telemetry and Automation pages were inserted, the old Settings page shifted accordingly, every earlier page keeps its index, and new fields take their inactive defaults. V1.1 and V1.1.1 use schema version 7.

## 📋 Supported models

The list below is an **allowlist**. If your model is not present, both the installer and the app will block operation. Model detection is normalized for case, extra spaces and common BIOS suffixes.

<details>
<summary><b>Expand the supported-model list</b></summary>

### AORUS

- AORUS 15 9KF, AORUS 15 9MF, AORUS 15 9SF
- AORUS 15 BKF, AORUS 15 BMF, AORUS 15 BSF
- AORUS 15 BKG 2024
- AORUS 15 KE4, AORUS 15 KE5, AORUS 15 XE4, AORUS 15 XE5, AORUS 15 YE4, AORUS 15 YE5
- AORUS 15X AKF, AORUS 15X ASF
- AORUS 16 BKF, AORUS 16 BSF
- AORUS 16X 9KG 2024, AORUS 16X 9SG 2024, AORUS 16X AKG 2024, AORUS 16X ASG 2024
- AORUS 17 9KF, AORUS 17 9MF, AORUS 17 9SF
- AORUS 17 BKF, AORUS 17 BSF, AORUS 17 BKG 2024, AORUS 17 BSG 2024
- AORUS 17 KE4, AORUS 17 KE5, AORUS 17 XE4, AORUS 17 XE5, AORUS 17 YE4, AORUS 17 YE5
- AORUS 17H BXF
- AORUS 17X AXF, AORUS 17X AZF
- AORUS 17X AXG 2024, AORUS 17X AZG 2024
- AORUS 17X XES, AORUS 17X YES
- AORUS 5 KE4, AORUS 5 SE4, AORUS 5 XE4
- AORUS 7 9KF, AORUS 7 9MF

### AERO

- AERO 14 OLED 9MF, AERO 14 OLED BMF
- AERO 16 KE4, AERO 16 KE5, AERO 16 XE4, AERO 16 XE5, AERO 16 YE4, AERO 16 YE5
- AERO 16 OLED (2023), AERO 16 OLED BSF, AERO 16 OLED BKF
- AERO 17 KE5, AERO 17 XE5, AERO 17 YE5
- AERO 5 KE4, AERO 5 XE4

</details>

> **Fan and lighting capabilities** are assigned per model in the built-in catalog. Three-fan models, lightbar models and tachometer/RPM channel mappings are listed there. AORUS 16X 2024 models use the projection-light layout; the exact projection HID protocol has not been verified on physical hardware yet.

## 🌐 Languages

Gigabyte Lite includes 16 left-to-right interface languages:

| Code | Language | Code | Language |
| --- | --- | --- | --- |
| `en` | English (default, fallback) | `uk` | Українська |
| `ru` | Русский | `tr` | Türkçe |
| `de` | Deutsch | `zh-CN` | 简体中文 |
| `fr` | Français | `ja` | 日本語 |
| `es` | Español | `ko` | 한국어 |
| `it` | Italiano | `vi` | Tiếng Việt |
| `pt-BR` | Português (Brasil) | `id` | Bahasa Indonesia |
| `pl` | Polski | `nl` | Nederlands |

- The language can be changed in **Settings → Interface language** (or in the first-run language chooser) and applies immediately to the main window, dialogs and tray menu without a restart.
- Translations are stored as `key=value` text files in `rust/i18n/` and embedded at compile time. English is the base language (481 keys, including 47 Automation strings added in V1.1); any missing key falls back to English. Unit tests verify that every language covers every English key with matching `{}` placeholders and line-break counts.
- Fonts are not bundled. At runtime the app loads Segoe UI regular and bold from `%WINDIR%\Fonts` (falling back to Arial if Segoe UI is missing). For Simplified Chinese, Japanese or Korean it additionally loads one CJK face (`msyh.ttc`, `YuGothR.ttc` or `malgun.ttf`) and reuses it for bold text; `seguisym.ttf` is not loaded. The font set is rebuilt when the language changes. If a system font is missing, egui's built-in fonts are used as the final fallback.
- Right-to-left languages (for example Arabic) are not included because the egui text engine does not implement bidirectional text layout.

## 🧭 Setup details

After you launch `GigabyteLiteSetup.exe` and confirm the administrator prompt, the installer proceeds as follows:

1. The installer checks the laptop model **before** touching WMI, drivers or the network. An unsupported model is blocked and nothing is changed.
2. The environment check verifies the GIGABYTE WMI classes and locates `acpimof.dll` and `YccDrvv3.dll` without modifying them.
3. If the required GIGABYTE components are missing, the installer offers:
   - automatic download of the official GCC package from GIGABYTE;
   - manual selection of a GCC ZIP file;
   - opening the official GIGABYTE support page;
   - cancelling without changes.
   If WMI and `acpimof.dll` are present but `YccDrvv3.dll` is missing, the same dialog is shown because PL1/PL2 need that driver. In this case **Continue without GCC** installs Gigabyte Lite with fans, power mode, battery, lighting, disk monitoring and MUX working; PL1/PL2 remain unavailable until official GCC is installed.
4. Before running an official GCC installer, its Authenticode signature and publisher are verified. Unsigned or untrusted files are not launched.
5. If GCC requires a reboot, the installer registers a one-time continuation and resumes cleanup after the next sign-in.
6. After installation, the app starts and offers language selection and the hardware test on first run.

`GigabyteLiteSetup.exe` is a native Rust executable built from the same crate as the application (egui software-rendered UI). It needs no .NET Framework and no C# compiler, embeds the exact `GigabyteLite.exe` bytes at build time with verification, and has its own `requireAdministrator` manifest and `1.1.1.0` version resource. The setup UI text is in Russian, matching the original installer. Setup and app share the model allowlist, GCC state format and GCC cleanup code, so cleanup performed during setup and the runtime GCC guard stay synchronised. The preflight always runs the GCC check and offers cleanup before the driver consent step. Installation paths and the scheduled task name (`GigabyteLite`) are unchanged. Settings in `%ProgramData%\GigabyteLite` are preserved and migrated on first launch. Do not run different versions of Gigabyte Lite at the same time because they share the single-instance mutex and the EC.

### GCC cleanup during setup

If GCC components are detected, setup can disable its services and autostart **after confirmation**. Detection runs on every install, even when the drivers are not ready yet, so a missing driver no longer causes cleanup to be skipped. The cleanup:

- stops and disables GCC services, including GCC 26.12.14.01 services;
- removes GCC scheduled tasks (the task XML is backed up as UTF-16LE with BOM so it can be restored), `Run`/`RunOnce` entries (HKLM/HKCU, both 64-bit and 32-bit `WOW6432Node` views) and shortcuts;
- terminates running GCC processes, including `OSDwindow.exe` and GCC 26.12.14.01 companion components, after the services, tasks and autostart entries are disabled, and reports an error if any process cannot be stopped or reappears;
- preserves driver files, driver folders and GCC's entry in **Programs and Features**;
- stores the previous state in `%ProgramData%\GigabyteLite\state.json`;
- logs every step to `%ProgramData%\GigabyteLite\install.log`.

No cleanup happens silently. If the user leaves GCC enabled, Gigabyte Lite starts in read-only/blocked mode and explains why. If cleanup was performed, the Settings page in the app offers **Restore GCC** to re-enable the saved components later (restoring re-enables services — starting those that were running before — tasks, autostart entries and shortcuts; it does not launch GCC application processes).

## 🗑️ Uninstallation

Use **Settings → Apps → Installed apps → Gigabyte Lite → Uninstall**, or run the installed `GigabyteLiteSetup.exe /uninstall`. The Rust uninstaller also accepts `/uninstall-run`, `/uninstall-silent`, `/silent` (or `/S`, `/install-silent`) and `/post-gcc-cleanup` switches used by the installer itself.

The uninstaller removes Gigabyte Lite files, its scheduled task, shortcuts (including a stray `Programs\Programs` Start Menu entry left by the earlier build) and registry entry. It never deletes GIGABYTE driver files or `acpimof.dll`.

If Gigabyte Lite previously disabled GCC, the uninstaller reads `state.json` and offers:

- **Restore GCC** — restore the saved services, tasks and autostart entries;
- **Keep GCC disabled (recommended)** — do not touch GCC files, services or drivers;
- **Remove GCC completely** — launch the official GIGABYTE uninstaller after an explicit warning;
- **Cancel** — keep Gigabyte Lite installed.

The uninstall log is copied to `%TEMP%\GigabyteLite-uninstall.log` before local app data is removed.

## 🛠️ Technical details

- **Stack:** Rust (edition 2021), egui 0.34.3, `egui_software_backend` 0.0.3, `softbuffer` 0.4.8, `winit` 0.30.13, `bytemuck`, `tray-icon` 0.21, `image`, `wmi` 0.18.4, `windows-sys` 0.59, `serde`/`serde_json`, `sha2` 0.11, `quick-xml` 0.43, `zip` 2.4 and `flate2` 1.1 (build dependency: `winresource` 0.1.34). No web view, no runtime, no separate background service, and the renderer does not load GPU driver DLLs.
- **Rendering and frame policy (`rust/src/runner.rs`):** the window is hosted directly with `winit`. `EguiSoftwareRender::new(ColorFieldOrder::Bgra).with_caching(false)` rasterizes each frame on the CPU into a `softbuffer` surface (GDI `BitBlt` on Windows). No native OpenGL/D3D/Vulkan context is created. Hidden or minimized windows still run frames for background work, but skip rasterization and presentation. Tray and second-instance events wake the loop immediately. Pointer/keyboard-driven redraws are spaced by at least `INPUT_FRAME_INTERVAL = 33 ms`; animations request their own frames; Ready mode samples once per second and sleeps until the next sample (`wait = (1000 - since + 30).clamp(80, 1030)` to compensate for egui's fixed predicted frame time). This is what keeps idle CPU low with the direct CPU rasterizer.
- **EC access and threading (`rust/src/hardware.rs`, `rust/src/wmi_gb.rs`):** `root\WMI` classes `GB_WMIACPI_Get` and `GB_WMIACPI_Set`, through the official GIGABYTE ACPI-WMI provider. The shared controller connection belongs to the multithreaded COM apartment (MTA). The window thread is a single-threaded apartment (STA), so every hardware-manager call reachable from the UI runs on a short-lived MTA worker thread; `hw-poll`, `independent-fans`, `startup-restore` and `hardware-test` workers initialize COM as MTA explicitly.
- **Timeouts:** every EC/WMI command has a bounded timeout; the app never waits indefinitely. Live polling runs on a background thread with periodic full reads.
- **Snapshot and restore:** before hardware tests, fan/PWM state, charge limit, RGB on/off state, RGB color/details and PL1/PL2 values are captured. Failed tests are rolled back, and a pending restore is applied on the next launch. Disabled keyboard or light bar lighting is explicitly switched off during restore. Independent-mode snapshots hold the EC in a safe state during tests and the saved settings reapply the independent curves afterwards.
- **Feature gates:** Unknown → test offered; Passed → feature enabled; Failed → feature permanently blocked. **Reset settings** keeps the hardware test results and the current language, stops independent fan control, clears the active automation rule and returns other options to their defaults. Automation ticks are skipped until the fans feature test has passed.
- **GCC runtime guard (`rust/src/gcc.rs`, `rust/src/ui_app.rs`):** checked on every app launch, once per second in the Ready loop, and freshly before every hardware action (including lighting-off applies and the MUX switch confirmation); the independent fan worker calls the same guard before every write. Detection covers running GCC processes, GCC services, scheduled tasks, shortcuts and both the 64-bit and explicit 32-bit (`WOW6432Node`) HKLM/HKCU `Run`/`RunOnce` keys, so a legacy `GCCOSD` → `OSDwindow.exe` entry is found. While GCC is active, all write actions are blocked, hotkeys are disabled, the blocked flag is persisted in `state.json` and a permanent banner is shown. After a successful disable from the main window, control is unlocked immediately, hotkeys are re-enabled, the active profile is applied again, and the same cleanup path terminates GCC processes. Overview, Telemetry, Disk, Automation and Settings remain viewable; read-only data stays available, and writes (including emergency fan override and automation transitions) are refused until GCC is deactivated.
- **GCC process termination (`rust/src/gcc.rs`):** confirmed cleanup disables services, removes tasks/autostart/shortcuts, then calls `terminate_gcc_processes()`. It enumerates processes with a ToolHelp32 snapshot, matches known GCC process names (GCC 26.12.14.01 components included), path-checks ambiguous names (`GCC`, `ControlCenter`, `MSIV`), excludes Gigabyte Lite itself, posts `WM_CLOSE` to the process's top-level windows, waits up to 1 s, calls `TerminateProcess` and waits up to 5 s, then re-enumerates and returns an error for any process that is still running or was respawned. Services/tasks/autostart/shortcuts (64-bit and 32-bit `Run`/`RunOnce`) are disabled first so GCC cannot restart its processes. The installer uses the same `gcc::disable` path.
- **Installer (`rust/src/setup_main.rs`, `setup_ui.rs`, `setup_core.rs`, `setup_install.rs`, `setup_gcc.rs`, `setup_win.rs`):** a second binary (`GigabyteLiteSetup`) in the same crate. `build.rs` reads the `GIGABYTELITE_PAYLOAD` environment variable pointing at the freshly built `GigabyteLite.exe`, generates `payload_generated.rs` with `include_bytes!`, and embeds separate icon/manifest/version resources for both binaries (`requireAdministrator`, PerMonitorV2). `setup_install.rs` extracts the exact payload into `Program Files\GigabyteLite`, registers the Task Scheduler task `GigabyteLite` (interactive token, highest privileges), Start Menu/Desktop shortcuts (icon location set explicitly, stray `Programs\Programs` Start Menu entries removed, shell change notification sent) and the uninstall registry entry, and implements uninstall and temporary self-relaunch. `setup_gcc.rs` provides the environment probe (always including the GCC check), official GCC download via WinHTTP, ZIP extraction, installer selection, GIGABYTE publisher verification, and the post-reboot RunOnce continuation (`/post-gcc-cleanup`, reboot prompt `/r /t 15`). `setup_win.rs` wraps COM/shell/Win32 helpers.
- **Console tool decoding and task XML backups (`rust/src/autostart.rs`, `rust/src/gcc.rs`):** `schtasks.exe` and `sc.exe` output is decoded by `decode_console_output` with BOM detection for UTF-16LE, UTF-16BE and UTF-8 (lossy UTF-8 fallback), matching .NET `StreamReader`. Task Scheduler XML backups are stored as UTF-16LE with a BOM so `schtasks /Create /XML` accepts restored files.
- **Automation engine (`rust/src/automation.rs`, `rust/src/page_automation.rs`, wiring in `rust/src/ui_app.rs`):** pure rule evaluation runs once per second on the existing live-poll tick. Priority is fixed: first enabled matching application rule → first active schedule → power-source rule. Application matching compares the normalized executable base name case-insensitively against a cached ToolHelp32 process snapshot refreshed every 2 seconds only while automation is enabled and at least one enabled app rule exists; no hooks, drivers or services are involved. The running-process picker uses a separate frozen `picker_names` snapshot taken only when the picker is opened (never touched by the periodic poll) and a `ScrollArea` with a stable `id_salt` that starts at offset 0 on each open, so the visible list stays still and keeps its scroll position while browsing. Schedules use local time (`GetLocalTime`) with a 7-bit weekday mask where bits 0–6 are Monday–Sunday and refer to the range's start day; overnight ranges (`start > end`) cover the start day's evening and the next morning, and `start == end` is ignored. Before the first active rule is applied, `RestoreTarget` captures either the selected profile index or a full custom snapshot (fan control type, classic fan mode/fixed speed/classic curve, independent CPU/GPU curves, Windows power mode, PL1/PL2 targets); switching rules keeps the baseline, and the baseline is restored when no rule matches. Manual profile/fan/power/PL changes while a rule is active replace the baseline so manual choices are not overridden (charge-limit and lighting changes do not affect it). Rules are stored in schema v7 (`AppProfileRules` capped at 16 with normalized names, `ScheduleRules` capped at 8 with clamped times/masks and profile range 1–4).
- **Automation safety guards:** a tick does nothing while the phase is not Ready, control is blocked (EC probe failed or GCC active), the startup/resume restore is busy, the thermal-alert emergency override is active, the hardware manager is missing, or the controller snapshot is not valid. Process enumeration is read-only and only reads executable names. Automation transitions call the same hardware-manager methods (and therefore the same short-lived MTA worker threads) as manual actions, and failed applies/restores are logged and reported with a toast.
- **Independent fan controller:** runs in the background (about every 0.5 s), reads CPU/GPU temperature and PWM, calculates the 15-point curve target with linear interpolation, and writes only changed duties. On AORUS 15 9KF (`X5LBVF`) the two EC RPM channels are swapped, so the app maps them to the correct CPU/GPU fan. Exit and shutdown return the fans to automatic EC control; `WM_POWERBROADCAST` resume reapplies the saved settings.
- **GPU temperature (`rust/src/hardware.rs`):** primary source is EC/WMI `getGpuTemp1`; 0 °C is invalid. If the primary value is unavailable, the app tries NVIDIA NVML (`nvml.dll`) and reconnects WMI after repeated failures (at most once every 15 s) so the EC sensor can recover without a reboot. Source changes are written to the log; the independent controller uses the same reader and falls back to 100% GPU duty when no valid temperature exists.
- **Telemetry (`rust/src/telemetry.rs`, `rust/src/page_telemetry.rs`):** samples are collected once per second while the app is running with a healthy controller snapshot. History is kept in memory only (up to 3,600 samples) and is not sent anywhere; the session statistics accumulate until the app exits or the history is cleared. CSV export goes to `%ProgramData%\GigabyteLite\exports`.
- **Thermal alert (`rust/src/telemetry.rs`, `rust/src/ui_app.rs`):** the state machine triggers when CPU temperature ≥ threshold and clears at ≤ threshold − 5 °C. In classic mode the override applies a fixed 100% fan preset; in independent mode it starts the closed-loop controller with flat 100% CPU/GPU curves. The previous settings are captured and restored when the alert clears. The override state is not persisted across restarts.
- **Disk monitoring (`rust/src/disk.rs`, `rust/src/page_disk.rs`):** read-only. Physical drives and volumes are opened with `CreateFileW` desired access `0`; the storage descriptor and NVMe SMART / Health log (log page 0x02) are read with `IOCTL_STORAGE_QUERY_PROPERTY`; non-NVMe drives are queried with `IOCTL_STORAGE_PREDICT_FAILURE`; volumes use `GetDiskFreeSpaceExW`/`GetVolumeInformationW` and `IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS`; model, capacity, status and serial fallbacks come from WMI `Win32_DiskDrive`; live activity comes from WMI `Win32_PerfFormattedData_PerfDisk_PhysicalDisk`. The page does not require a feature test, does not use external tools and is not affected by the GCC write block.
- **Diagnostics (`rust/src/diagnostics.rs`):** the bundle is a stored (uncompressed) ZIP written by a built-in writer using CRC-32. Contents: `README.txt`, `app-info.txt`, `hardware.txt`, `disks.txt`, `gcc.txt`, optional `telemetry.csv`, `logs/GigabyteLite.log`, `logs/runtime.log`, `logs/install.log`, `settings.json`, `state.json`; each copied file is capped at the last 1 MB. Since V1.1 `app-info.txt` also contains an `Automation:` line (enabled, power switch, AC/battery profiles, rule counts and the active rule source/profile). Exports are saved to `%ProgramData%\GigabyteLite\exports`.
- **Updates (`rust/src/update.rs`):** GitHub Releases API (`api.github.com/repos/bydbi-opt/Gigabyte-Lite-Control-Center/releases?per_page=10`) first, raw `https://raw.githubusercontent.com/bydbi-opt/Gigabyte-Lite-Control-Center/main/update.json` fallback. Only HTTPS on `github.com`, `*.github.com` and `*.githubusercontent.com` is trusted. Asset priority: exact `GigabyteLiteSetup.exe`, other `*setup*.exe`, any `.exe`. Download requires at least 100,000 bytes and verifies size and SHA-256 when supplied. Version comparison uses the running application version (`1.1.1.0` in V1.1.1); a published release older than or equal to the running version is not offered, and a beta build is superseded by a stable release of the same numeric version.
- **State files:** runtime settings live in `%ProgramData%\GigabyteLite\settings.json` (`SettingsVersion` 7 since V1.1, unchanged in V1.1.1; the PascalCase JSON layout is kept and earlier settings are migrated automatically through the `LastPage` shifts for earlier page insertions and the old Settings page 7→8 for the V1.1 Automation insert); shared GCC state lives in `state.json`; logs are written to `GigabyteLite.log` (rotated to `GigabyteLite.log.old` when larger than 2 MB on start); test snapshots in `test-snapshot.json`; exports in `exports\`.
- **Settings writing:** settings are saved atomically (`.json.tmp` then rename) with a `.json.bak` copy and several retries if another process briefly holds the file.
- **Privileges:** the app runs elevated through the `GigabyteLite` scheduled task with `RunLevel Highest` and an interactive token; the manifest requests administrator rights. `GigabyteLiteSetup.exe` has its own `requireAdministrator` manifest. `--diagnose` does not require elevation.
- **Single instance:** mutex `Global\GigabyteLite.SingleInstance`; a second launch wakes the existing window (including a hidden tray instance). The tray instance starts with `--tray`.
- **Command-line flags:** the app accepts `--tray` (starts minimized to the notification area) and `--diagnose` (writes a read-only diagnostics bundle and exits, showing a message box in release builds). The setup accepts `/uninstall`, `/uninstall-run`, `/uninstall-silent`, `/silent` (`/S`, `/install-silent`) and `/post-gcc-cleanup`.
- **No hidden changes:** Gigabyte Lite does not disable UAC or Defender, does not install telemetry, and does not execute unsigned installers.

## 🔨 Building from source

Requirements:

- Windows 10/11;
- Rust stable toolchain with the GNU target environment (`x86_64-pc-windows-gnu`) and a MinGW-w64 `gcc` plus `windres` (with `cc1`/`libexec`) available in `PATH`;
- PowerShell 5.1 or newer.

.NET Framework and the bundled C# compiler are **not** required for V1.1.1: both `GigabyteLite.exe` and `GigabyteLiteSetup.exe` are built by Cargo from the Rust crate.

From the repository root:

```powershell
powershell -ExecutionPolicy Bypass -File .\build-v1.1.1.ps1
```

`build-v1.1.1.ps1` adds Cargo's bin directory (and, if present, a portable MinGW-w64 `bin` folder) to `PATH`, builds the application with `GIGABYTELITE_PAYLOAD` cleared, copies `GigabyteLite.exe` to the output folder and verifies version `1.1.1.0`, then builds `GigabyteLiteSetup.exe` with `GIGABYTELITE_PAYLOAD` pointing at that copy. After the second build it verifies that the setup executable contains the exact application bytes as one contiguous slice, restores the environment, and writes `GigabyteLite.exe`, `GigabyteLiteSetup.exe` and `SHA256SUMS.txt` (CRLF, UTF-8 without BOM) to `dist\V1.1.1`. `-SkipSetup` rebuilds only the application, and `-OutputDir <path>` writes elsewhere; the script refuses output paths equal to, inside or above `dist` or any of the published release folders, and never modifies published or older artifacts. `build.ps1` builds the legacy .NET V0.3 BETA application.

Crate tests (no real HID/EC hardware is touched; 105 tests: 74 for the app and 31 for the setup/shared modules):

```powershell
cargo test --manifest-path .\rust\Cargo.toml --bins
```

Source layout highlights:

- `rust/src/main.rs` — entry point, elevation/single-instance checks, `--diagnose`, `--tray`, message window and tray listener startup;
- `rust/src/runner.rs` — custom `winit` + `softbuffer` window host, event-driven frame policy and hidden-window handling;
- `rust/src/ui_app.rs`, `ui_dialogs.rs`, `ui_theme.rs`, `ui_widgets.rs` — egui application shell, pages routing, dialogs, theme, fonts, animations and custom widgets;
- `rust/src/page_*.rs` — Overview, Telemetry, Fans, Power, Battery, Disk, Lighting, Automation, Settings;
- `rust/src/settings.rs` — schema v7 settings, migration and normalization;
- `rust/src/automation.rs` — pure V1.1 automation rule engine (app matching, schedules, priority evaluation, restore-target capture, process-name snapshot) with unit tests;
- `rust/src/i18n.rs`, `i18n_data.rs`, `rust/i18n/*.txt` — localization (16 languages, 481 keys);
- `rust/src/hardware.rs`, `rgb.rs`, `cpu_power.rs`, `cpu_profiles.rs`, `power.rs`, `wmi_gb.rs`, `model.rs` — hardware layer;
- `rust/src/gcc.rs`, `autostart.rs`, `winmsg.rs`, `tray.rs`, `log.rs` — Windows integration, GCC guard/cleanup/process termination and BOM-aware console decoding;
- `rust/src/telemetry.rs`, `diagnostics.rs`, `update.rs`, `disk.rs`, `hardware_test.rs`, `test_snapshot.rs` — Telemetry, diagnostics, updates, Disk and safety tools;
- `rust/src/setup_main.rs`, `setup_ui.rs`, `setup_core.rs`, `setup_install.rs`, `setup_gcc.rs`, `setup_win.rs` — native Rust installer/uninstaller (`GigabyteLiteSetup`);
- `rust/setup.manifest` — installer manifest (`requireAdministrator`, PerMonitorV2); `rust/app.manifest` — application manifest;
- `rust/build.rs` — embeds the icon, manifest and version resource into both executables, generates the embedded CPU-profile table and the `GIGABYTELITE_PAYLOAD` payload module. On the GNU target it also shadows MinGW's default manifest object so each executable gets one manifest;
- `src/`, `setup/`, `tools/csc/` — legacy .NET sources and compiler retained for reference and the legacy V0.3 BETA build; not used by V1.1.1.

The application and setup share the GCC state format, the model allowlist and the GCC cleanup code, so setup-time GCC cleanup and runtime GCC guarding stay synchronized.

## 🐞 Bug reports and feedback

Please use the [GitHub Issues](https://github.com/bydbi-opt/Gigabyte-Lite-Control-Center/issues) page and include:

- laptop model and BIOS version;
- Windows version;
- Gigabyte Lite version (V1.1.1) and fan-control type (Classic or Independent);
- installed GCC version if the report concerns GCC detection/cleanup;
- storage configuration (drive model, NVMe/SATA/USB/RAID) if the report concerns the Disk page;
- steps to reproduce;
- a **diagnostics bundle** exported from **Settings → Tools → Export diagnostics bundle** (or `GigabyteLite.exe --diagnose`), saved in `%ProgramData%\GigabyteLite\exports\`;
- the relevant log files if the bundle cannot be created:
  - `%ProgramData%\GigabyteLite\GigabyteLite.log`
  - `%ProgramData%\GigabyteLite\install.log`
  - `%ProgramData%\GigabyteLite\uninstall.log`
  - `%TEMP%\GigabyteLite-uninstall.log`

The diagnostics bundle contains only application logs, settings, GCC state, hardware/disk summaries and telemetry history; it does not collect personal files.

## ⚠️ Known limitations in V1.1.1

- **Live validation scope.** V1.1.1 fixes GCC process termination, adds GCC 26.12.14.01 components, detects legacy 32-bit autostart entries, keeps the runtime GCC guard active while running, fixes shortcut icons and Start Menu paths, and replaces the installer with a native Rust executable. The changes are covered by 105 passing unit tests (74 app + 31 setup), a warning-free check and a clean release build with metadata, manifest and payload verification, but the new release executables were not launched during preparation and the live GUI, EC, real GCC cleanup and shortcut behaviour of V1.1.1 are left to the user. Close the old app (returning fans to EC auto) before installing; do not run two versions of Gigabyte Lite at the same time.
- **GCC cleanup scope.** Process termination matches the built-in list of known GCC process names (including GCC 26.12.14.01 components) and path-checks ambiguous names (`GCC`, `ControlCenter`, and `MSIV` when its path is readable; `MSIV` matches if the path cannot be read). GCC components with unknown executable names, processes restarted by something else, or protected processes cannot be stopped; cleanup then reports the remaining processes as an error. Running processes are terminated only during confirmed GCC cleanup (in the app or setup); the runtime GCC guard itself never kills processes automatically. **Restore GCC** re-enables saved services (starting those that were running before), tasks, autostart entries and shortcuts, but does not launch GCC application processes. Restoring a task from the UTF-16LE with BOM backup is covered by a unit test, not by a live restore-after-reboot test.
- **Rust installer.** The installer reproduces the setup flow, dialogs, palette, fonts, icon, GCC workflow, uninstall choices, logging and reboot continuation of the previous installer, but its live GUI flow, automatic GCC download/install, reboot continuation and full install/uninstall cycle have not been exercised end-to-end yet. The installer window is Russian-only (as before). Automatic parsing of the GIGABYTE support page may fail because the site can reject automated requests; manual ZIP selection and the "Open website" option are the fallbacks. If Windows restarts during official GCC setup before the continuation is registered, launch Gigabyte Lite or re-run setup afterwards to finish GCC cleanup; the app also blocks EC writes while GCC is active.
- **Automation detection and latency:** application rules match only the executable file name (case-insensitive) from a read-only process snapshot refreshed every 2 seconds and evaluated once per second while the app is running. Window titles, command lines, launch arguments, child processes and launcher chains are not inspected: if a launcher starts a game with a different `.exe` name, bind the game's own executable; two different programs with the same executable name match the same rule. Expect roughly 1–3 seconds between an app start/exit (or a schedule boundary) and the profile transition. Rules are capped at 16 application rules and 8 schedules.
- **Automation state across restarts:** the active rule itself is not persisted. If Gigabyte Lite is closed while a rule is active, the rule's profile is what the normal startup restore reapplies on the next launch, and automation acts again only on the next rule start/end transition (or when a rule is already active at startup). Automation also pauses while GCC is active, the fans feature test has not passed, a startup/resume restore is in progress, the emergency thermal override is active or the controller snapshot is invalid; pending transitions are evaluated once the condition clears.
- **Automation and manual changes:** manual profile/fan/power/PL changes made while a rule is active are not fought by automation; they replace the restore baseline so that the manual state is restored when the rule ends. Reset settings clears the active rule and returns all automation options to their defaults (master switch on, no rules).
- **Hardware coverage:** only **AORUS 15 9KF** has been physically tested for hardware control. Other models may have incomplete fan, lighting or battery support. V1.1.1 keeps the existing MUX detection and reboot-prompted switching; it does not add a separate mode that leaves the discrete GPU disabled while running on integrated graphics.
- **Disk monitoring** was physically tested only on the single NVMe SSD (`GIGABYTE AG4512G-SI B10`) of the AORUS 15 9KF. The multi-drive selector, non-NVMe/ATA-only drives and the SMART-unavailable fallback paths are implemented and reviewed in code but have not been tested on physical hardware. The volumes card displays up to four mounted volumes per drive; additional volumes are counted in the summary. Some USB, RAID and virtual drives may not report health or SMART data. On the tested NVMe drive `IOCTL_DISK_PERFORMANCE` is unavailable, so live activity relies on WMI `Win32_PerfFormattedData_PerfDisk_PhysicalDisk`; if those counters are unavailable the activity cards show “—”.
- **GPU temperature fallback** uses NVIDIA NVML and therefore covers NVIDIA GPUs. If the EC sensor returns 0 on a non-NVIDIA GPU, the GPU temperature is shown as “—” and the independent GPU fan runs at 100% for safety. The fallback was verified with V0.3 using a forced `getGpuTemp1 = 0` test build; the original stuck-sensor scenario has not been replayed with V1.x builds, and the V1.x code path is covered by unit tests.
- **Extra fans and tachometer mapping:** on models with more than two fans, the Fan3/Fan4 duties in independent mode (the higher of the CPU and GPU duties) have not been verified on hardware. The RPM channel swap is enabled only for the AORUS 15 9KF (`X5LBVF`); the direct mapping assumed for other models is unverified.
- **Telemetry and alerts:** history is in memory and covers at most one hour (3,600 one-second samples); statistics persist only for the running session and reset on exit. The thermal alert is evaluated only while the app runs with a valid controller snapshot. When the emergency override is triggered, the previous fan mode is restored automatically only if GCC is not active and control is not locked; a failed EC write leaves the fans in whatever state the controller accepted and is reported as a toast/log error.
- **Independent mode** drives the fans through EC fixed-duty commands. A normal exit, Windows shutdown or resume from sleep restores automatic EC control, but if the process is killed forcibly that cleanup is skipped — start Gigabyte Lite again to restore saved control.
- **AORUS 16X projection-light support** is implemented using the lightbar HID path and is not yet verified on hardware.
- **PL1/PL2 writes** require the GIGABYTE `YccDrvv3` power driver installed by official GCC. Without it, profiles still apply fan mode and Windows power mode, but PL values are not changed.
- **Localization:** translation files are checked automatically for complete key coverage, placeholders and line breaks; Russian, Simplified Chinese, Japanese and Korean were visually inspected. The 47 Automation strings added in V1.1 were translated for all 16 languages and validated automatically, but their on-screen layout was not individually reviewed. The remaining language layouts were not all individually re-inspected. Right-to-left languages are not supported.
- **Updates:** releases are published on GitHub Releases and update checks compare against `1.1.1.0`. Older releases are not offered as updates; downloading and running an update from inside the app has not been exercised against a live newer release.
- **Rendering:** the software renderer intentionally favors low memory and CPU over high-frame-rate effects. Animations are short and lightweight, screen-update latency is bound by the 1 s live-sampling cadence and the 33 ms input throttle, and very large 4K/high-DPI windows cost more CPU per frame than the 125 % 1500×975 reference window. The GUI remains fully usable; there is no GPU acceleration fallback.
- The app is not affiliated with GIGABYTE and does not bypass Windows security features.

## 🛡️ Trademark and affiliation notice

- This is an independent project. It is **not affiliated with, endorsed by, sponsored by, or officially connected to** GIGABYTE Technology Co., Ltd.
- “GIGABYTE”, “AORUS”, “AERO”, “GCC” and related names are trademarks or registered trademarks of GIGABYTE Technology Co., Ltd. They are used here only to describe compatibility.
- No proprietary GIGABYTE code, binaries or drivers are bundled or redistributed. Official drivers must be obtained from GIGABYTE, or installed by the official GCC package after explicit user consent.

## ⚖️ Disclaimer

This software is provided **“as is”**, without warranty of any kind, express or implied, including but not limited to the warranties of merchantability, fitness for a particular purpose and noninfringement.

By using this software, you acknowledge that you are interacting with low-level hardware components (the Embedded Controller) and, if you choose automatic driver setup, with third-party software downloaded from GIGABYTE's official sources. In no event shall the authors or copyright holders be liable for any claim, damages or other liability arising from, out of, or in connection with the software or its use.

## 📄 License

MIT License. See [LICENSE](LICENSE) for the full text.
