# Gigabyte Lite — V1.1

A lightweight, native Windows alternative to GIGABYTE Control Center (GCC) for supported AORUS and AERO laptops. Gigabyte Lite controls fans, CPU power limits, the battery charge limit, keyboard and lightbar lighting, and the MUX directly through the official GIGABYTE ACPI/WMI interface — without keeping GCC background services running. V1.1 adds optional automation: profiles that switch with the power source, follow your games and applications, or run on a schedule.

> **Current release: V1.1.** This update adds the **Automation** page on top of [V1.0.1](#-whats-new): automatic profile switching on AC/battery change, application profile rules (apply a profile when a chosen `.exe` starts and restore the previous state when it exits) and time schedules (for example 23:00–08:00 → Quiet). All automation rules are opt-in and existing settings are migrated automatically, so upgrading from V1.0.1, V1.0 or V0.3 BETA keeps your current behaviour and preferences.

## 📥 Download and install

1. Open the **[latest release](https://github.com/bydbi-opt/Gigabyte-Lite-Control-Center/releases/latest)** page.
2. Download **`GigabyteLiteSetup.exe`** from the release assets.
3. Run the installer and confirm the administrator prompt (UAC). It checks your laptop model before changing anything.
4. On the first launch, choose your language and complete the short hardware test.
5. Optionally, check the installer hash against `SHA256SUMS.txt` attached to the same release.

Requirements: Windows 10/11 on a [supported AORUS or AERO laptop](#-supported-models) and administrator rights.

**SHA-256 checksums for V1.1:**

- `GigabyteLiteSetup.exe` — `9A80A45F318DA510E11AD33B1881BC35FF1A7E94923BE61D757AE92CD8E454E1`
- `GigabyteLite.exe` (installed by setup) — `9A5058EB0B2DE7664A0A1E74886CEB245A259142A010838FBB80B2E79A765586`

<details>
<summary><b>SHA-256 checksums for previous releases</b></summary>

**V1.0.1:**

- `GigabyteLiteSetup.exe` — `DFD201679EDB1000E073FB34C50D6F1AE0DD8E2F75C6A6863D9DEBB519CB61AB`
- `GigabyteLite.exe` (installed by setup) — `CC90C0D57469880D8D901EA976611E4CE917411981E27D5B0F15512A20F82564`

**V1.0:**

- `GigabyteLiteSetup.exe` — `E900DB1D0F18CDF2B6B125D11DD8912F211617AE014C3EB8790072D03A4F292D`
- `GigabyteLite.exe` (installed by setup) — `389E9CD5A3CB3A61D5BF5710A3CBB8845DA0108292624BB77E30D30939D4EBD9`

</details>

> **Upgrading:** run the new `GigabyteLiteSetup.exe` over your existing installation — your settings in `%ProgramData%\GigabyteLite` are kept. Close Gigabyte Lite (use **Exit** in the tray menu so the fans return to automatic EC control) before installing, and do not run different versions of Gigabyte Lite at the same time. To remove the app, see the **Uninstallation** section below.

The installer does **not** bundle, copy or redistribute `acpimof.dll`, `YccDrvv3.dll`, GCC executables or GIGABYTE drivers. Only the official GCC installer obtained from GIGABYTE can install those components, after your consent.

## ⚠️ Important warning

This software sends low-level commands to the Embedded Controller. **Use it at your own risk.** The author is not responsible for hardware damage, data loss, system instability, or warranty issues. Do not bypass the model check or the first-run hardware tests.

> **Automatic protection**
>
> 1. **Model allowlist.** The installer and the app check the laptop model before sending any EC write command. An unsupported model is blocked with a blocking dialog.
> 2. **Active GCC conflict.** If GCC services, scheduled tasks, autostart entries, processes, or shortcuts are detected, every write action is blocked while read-only telemetry remains available. Gigabyte Lite offers to disable GCC background components after explicit confirmation; GCC files and drivers are preserved.
> 3. **Feature tests.** On first run, Gigabyte Lite offers a hardware test. A feature that fails its test is permanently blocked for safety until the app is reinstalled.

## 🆕 What's new

### V1.1 — Automation (current)

- **New Automation page** (sidebar index 7, between Lighting and Settings; Settings moves to index 8). All automation is **opt-in**: the master switch is on, but power-source switching is off and the application and schedule lists are empty by default, so upgrading users see no behaviour change until they add a rule.
- **Power-source switching:** applies a chosen profile when AC power is connected and another when running on battery. Defaults: Balanced on AC, Quiet on battery; both selectors are configurable. The current power source is shown on the page.
- **Application profiles:** bind a profile to up to 16 executable names (for example `Cyberpunk2077.exe`). Enter the name manually or pick it from the read-only list of running processes; full paths are reduced to the file name, `.exe` is appended when missing, duplicates are rejected. Each rule can be enabled/disabled, reassigned and reordered (the first enabled matching rule wins). While a bound application is running its profile is applied; when it exits, the previous state is restored if no other rule is active. Running executables are enumerated with a read-only ToolHelp32 snapshot; the open picker takes a frozen snapshot of its own and keeps a stable scroll area, so its rows do not reorder or jump back to the top while you browse. No hooks or background services are installed.
- **Schedules:** up to 8 rules with per-day chips (Mon–Sun), start/end time, profile and enable toggle. An example rule is 23:00–08:00 every day → Quiet. Overnight ranges (`start > end`) are supported and the day mask refers to the day the range starts; `start == end` never matches.
- **Priority and restore:** when rules overlap the fixed order is **application rule → schedule → power source**. When the first rule takes over, the full previous state is captured — the selected ready-made profile, or the custom fan mode/fixed speed/curves/independent curves, Windows power mode and PL1/PL2 targets. Switching between rules keeps that original baseline; when no rule is active any more the baseline is restored and a toast reports it. Manual clicks keep working while a rule is active and become the new restore baseline.
- **Safety deferral:** automation does not touch hardware while control is blocked by the GCC guard, the fans feature test has not passed, a startup/resume restore is in progress, the thermal-alert emergency override is active, the controller snapshot is not valid or the hardware manager is unavailable. Pending transitions run on the next 1-second tick once the condition clears; automation calls the same MTA worker path as manual actions.
- **Transparency:** the Overview page shows an active-automation pill, the Automation page shows the current rule and source, and diagnostics (`--diagnose` and the diagnostics bundle) include the automation settings and active rule. Transitions are written to the log.
- **Settings and compatibility:** settings schema moves from 6 to **7** with new PascalCase fields `AutomationEnabled`, `AutoAcEnabled`, `AutoAcProfile`, `AutoBatteryProfile`, `AppProfileRules`, `ScheduleRules`; migration shifts only the old Settings page (7 → 8) and keeps all earlier pages and values. The 47 new interface strings are translated into all 16 languages (481 keys in total). Version `V1.1` / `1.1.0.0`, AUMID `GigabyteLite.V1.1`; the installer/task name (`GigabyteLite`) and data folder (`%ProgramData%\GigabyteLite`) are unchanged.
- **Validation:** 67 passing unit tests (15 new: 12 for automation rules, schedules, restore capture and process-picker snapshots, plus 3 for settings v7 migration/serialization) and a clean release build; live GUI/EC verification is left to the user.

### V1.0.1 — bug-fix release (previous)

- **Fixed `HRESULT 0x8001010E` (`RPC_E_WRONG_THREAD`).** In V1.0, actions triggered from the app window could fail with a red error toast and leave the fans in their previous state — for example clicking a Classic fan preset, switching to Independent fan control, applying curves, changing the charge limit, using the MUX dialog, or triggering the thermal-alert emergency fan override.
- **Cause:** the window runs in a single-threaded COM apartment (STA), while the shared controller connection was created and used by background worker threads in the multithreaded apartment (MTA). V1.0 allowed the UI thread to call that MTA object directly.
- **Fix:** every hardware-manager call that touches the controller connection now runs on a short-lived MTA worker thread, and all hardware worker threads initialize COM explicitly. The same worker is used for AMD CPU power-limit writes.
- **Compatibility:** no interface or settings changes; settings schema stays at version 6 and upgrades from V1.0 are seamless. Validated by 52 passing unit tests and a clean release build.

### V1.0 — first stable release of the Rust rewrite

- **Release version.** V1.0 replaced the V0.4 preview (which was never published) and brought the Rust rewrite to a stable release. The scheduled task and installer identity remain `GigabyteLite`, and the settings schema remains version 6, so existing V0.4 settings load without migration or page shifts.
- **CPU software-rendered UI engine.** The previous OpenGL/D3D presentation path (`eframe`/`glow`) loaded a large GPU driver stack (about 60 MB of driver memory on the reference NVIDIA laptop) and pushed the window to about 100 MB. V1.0 uses egui 0.34.3 with `egui_software_backend` 0.0.3, `softbuffer` 0.4.8 and `winit` 0.30.13 through a custom window host (`rust/src/runner.rs`). Frames are rasterized on the CPU and presented through GDI; the renderer does not load OpenGL, D3D or Vulkan driver DLLs. NVML is still loaded only when the EC GPU temperature sensor is unavailable, and the GIGABYTE power driver is used only for PL1/PL2 when present.
- **Memory and CPU optimizations:**
  - the software renderer runs with its tile/primitive cache disabled (`with_caching(false)`), removing roughly 15–20 MB of private memory that was almost as large as a framebuffer;
  - hidden and minimized windows still process tray, hotkey and background events, but skip rasterization and presentation; tray-icon and tray-menu events are handled by two blocking listener threads that wake the UI loop through a Win32 message hook;
  - pointer and keyboard input repaints are throttled to about 30 fps, while real animations schedule their own frames;
  - the Overview ring gauges are drawn directly without a continuous 0.35 s tween; hover, selection, page-transition and toast animations repaint only while they are actually changing;
  - the toast animates its entrance and exit only and sleeps at a scheduled wake-up while it rests on screen; live values refresh once per second and Ready mode runs one frame per sampling interval instead of a fixed 60 fps redraw;
  - the font set loads Segoe UI regular/bold (Arial fallback) from Windows and only one CJK face when Simplified Chinese, Japanese or Korean is active; `seguisym.ttf` is no longer loaded, and bold text reuses the regular CJK face.
- **Redesigned interface.** The layout was restyled into a polished dark theme: gradient panel and sidebar, accent glows, shadowed cards, animated navigation selection with an accent bar, animated buttons/cards/toggles/tabs, 0.22 s page fade + upward slide, 4.5 s toast with 180 ms fade-in and 320 ms fade-out, and custom-painted vector navigation icons. All animations respect the low-CPU frame policy.
- **Tray and hidden-window reliability.** Tray listeners no longer rely on the UI frame loop to poll events; `tray-icon` and `muda` menu events are queued and wake the event loop immediately. This keeps `--tray`, minimize-to-tray, the tray menu, second-instance wake-up and clean tray Exit responsive while hidden.
- **Carried over from the Rust rewrite and included in V1.0:** Telemetry page with history charts, session statistics, CSV export and thermal alerts; saved independent-curve presets; diagnostics bundle and `--diagnose`; improved update checks; Restore GCC in Settings; lighting-off persistence across reboots; whole-area clickable cards; updater version fallback; the eight-preset cap in settings normalization; and 16 languages.
- **Bug fixes and hardening in V1.0:** clean exit through the tray restores automatic EC fan control; minimized/hidden CPU usage is effectively zero; the 30 fps input throttle and event-driven frames eliminate idle redraw storms; the application icon, single embedded manifest and version metadata were verified.

## ✨ Features

- **Rust desktop application with a CPU software renderer:** a single native Windows executable built with Rust, egui 0.34.3, `egui_software_backend`, `softbuffer` and `winit`; no web view, no runtime, no separate background service and no GPU driver DLLs loaded by the renderer.
- **Low memory and CPU:** direct CPU rasterization with no large texture cache, hidden/minimized windows skipping rasterization, event-driven frames, tray listeners on dedicated threads, and live sampling once per second. Measured on the reference laptop with V1.0: about **37–39 MB working set / 18–20 MB private bytes** in the idle window, **28.6 MB / 10.2 MB** when started hidden in the tray, and **1.25–2.81 % of one core** at idle (0 % while hidden in the tray, within sampling resolution).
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
- **GCC management:** runtime GCC guard with a permanent banner while GCC is active, after-confirmation cleanup, and a **Restore GCC** button on the Settings page to re-enable GCC services and startup entries that Gigabyte Lite disabled earlier.
- **Tray and hotkeys:** tray menu with optional live CPU/GPU temperature tooltip, single-instance protection with wake-up of the existing window, global hotkeys (Ctrl+Alt+1…4 for classic cooling presets and Ctrl+Alt+P for the Windows power mode), autostart through Task Scheduler with the highest available privileges, resume-from-sleep restore and safe EC auto-restore on exit.
- **Per-model support:** two-, three- and four-fan models, keyboard-only lighting, lightbar models and AORUS 16X projection-light models.
- **Installer and uninstaller:** built from the proven V0.3 BETA setup sources with the Rust executable as payload; no PowerShell scripts are required from the user.
- **No USB charging while asleep:** the option was removed completely and is not present in V1.0, V1.0.1 or V1.1.

## 💻 Primary test device

| Component | Configuration |
| --- | --- |
| Model | AORUS 15 9KF (`X5LBVF`) |
| CPU | Intel Core i5-12500H |
| GPU | NVIDIA GeForce RTX 4060 8 GB / Intel Iris Xe |
| RAM | 16 GB DDR5-4800 |
| Display | 15.6" 360 Hz |
| Storage | GIGABYTE AG4512G-SI B10 512 GB NVMe SSD (one physical drive with `C:` and `D:` volumes) |

V0.3 BETA was physically tested on this laptop: EC reads, fan modes, independent CPU/GPU fan control, charge limit, MUX reads, keyboard and lightbar RGB, profile application, restart restore, resume from sleep, and GCC conflict blocking. V1.0 was live-tested on the same laptop: all eight pages, live language switching, tray and launch modes, diagnostics, and EC auto-restore on exit. V1.0.1 is a targeted bug fix on top of V1.0 and is covered by unit tests and a clean release build; it was published on GitHub Releases on 27 December 2026. V1.1 adds the Automation page on top of V1.0.1 and is covered by unit tests and a clean release build; live verification of the Automation page is performed by the user.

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
- **GCC conflict:** while GCC is active, the independent loop pauses and all EC writes remain blocked; when GCC is deactivated, control resumes with the saved curves.
- **Thermal override interaction:** if the emergency fan override triggers while independent control is active, both fans run at 100% using flat curves; when the CPU cools by 5 °C below the threshold, the saved independent curves are restarted automatically.
- **Settings migration:** existing V0.1 settings are upgraded automatically (`SettingsVersion` 4) and stay in the classic GCC-like fan mode until you select the independent mode; V0.3 upgrades them to `SettingsVersion` 5 and the Rust rewrite (V0.4/V1.0/V1.0.1) upgrades them to `SettingsVersion` 6 with the `LastPage` shift. V1.1 upgrades them to `SettingsVersion` 7: the old Settings page (index 7) becomes index 8, every earlier page keeps its index, and the new automation fields take their inactive defaults. V0.4, V1.0 and V1.0.1 share schema version 6; V1.1 uses schema version 7.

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
- Translations are stored as `key=value` text files in `rust/i18n/` and embedded at compile time. English is the base language (481 keys, including 47 new Automation strings in V1.1); any missing key falls back to English. Unit tests verify that every language covers every English key with matching `{}` placeholders and line-break counts.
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

The setup is compiled from the same installer/uninstaller sources as V0.3 BETA in a temporary folder, with the version strings updated for each release and the Rust executable embedded as `GigabyteLiteSetup.Payload.exe`. Installation paths and the scheduled task name (`GigabyteLite`) are unchanged. Settings in `%ProgramData%\GigabyteLite` are preserved and migrated on first launch. Do not run different versions of Gigabyte Lite at the same time because they share the single-instance mutex and the EC.

### GCC cleanup during setup

If official GCC is already installed, setup can disable its services and autostart **after confirmation**. The cleanup:

- stops and disables GCC services;
- removes GCC scheduled tasks, `Run`/`RunOnce` entries and shortcuts;
- preserves driver files, driver folders and GCC's entry in **Programs and Features**;
- stores the previous state in `%ProgramData%\GigabyteLite\state.json`;
- logs every step to `%ProgramData%\GigabyteLite\install.log`.

No cleanup happens silently. If the user leaves GCC enabled, Gigabyte Lite starts in read-only/blocked mode and explains why. If cleanup was performed, the Settings page in the app offers **Restore GCC** to re-enable the saved components later.

## 🗑️ Uninstallation

Use **Settings → Apps → Installed apps → Gigabyte Lite → Uninstall**, or run the installed `GigabyteLiteSetup.exe /uninstall`.

The uninstaller removes Gigabyte Lite files, its scheduled task, shortcuts and registry entry. It never deletes GIGABYTE driver files or `acpimof.dll`.

If Gigabyte Lite previously disabled GCC, the uninstaller reads `state.json` and offers:

- **Restore GCC** — restore the saved services, tasks and autostart entries;
- **Keep GCC disabled (recommended)** — do not touch GCC files, services or drivers;
- **Remove GCC completely** — launch the official GIGABYTE uninstaller after an explicit warning;
- **Cancel** — keep Gigabyte Lite installed.

The uninstall log is copied to `%TEMP%\GigabyteLite-uninstall.log` before local app data is removed.

## 🛠️ Technical details

- **Stack:** Rust (edition 2021), egui 0.34.3, `egui_software_backend` 0.0.3, `softbuffer` 0.4.8, `winit` 0.30.13, `bytemuck`, `tray-icon` 0.21, `image`, `wmi`, `windows-sys`, `serde`/`serde_json`, `sha2`, `quick-xml`. No web view, no runtime, no separate background service, and the renderer does not load GPU driver DLLs.
- **Rendering and frame policy (`rust/src/runner.rs`):** the window is hosted directly with `winit`. `EguiSoftwareRender::new(ColorFieldOrder::Bgra).with_caching(false)` rasterizes each frame on the CPU into a `softbuffer` surface (GDI `BitBlt` on Windows). No native OpenGL/D3D/Vulkan context is created. Hidden or minimized windows still run frames for background work, but skip rasterization and presentation. Tray and second-instance events wake the loop immediately. Pointer/keyboard-driven redraws are spaced by at least `INPUT_FRAME_INTERVAL = 33 ms`; animations request their own frames; Ready mode samples once per second and sleeps until the next sample (`wait = (1000 - since + 30).clamp(80, 1030)` to compensate for egui's fixed predicted frame time). This is what keeps idle CPU low with the direct CPU rasterizer.
- **EC access and threading (`rust/src/hardware.rs`, `rust/src/wmi_gb.rs`):** `root\WMI` classes `GB_WMIACPI_Get` and `GB_WMIACPI_Set`, through the official GIGABYTE ACPI-WMI provider. The shared controller connection belongs to the multithreaded COM apartment (MTA). The window thread is a single-threaded apartment (STA), so every hardware-manager call reachable from the UI runs on a short-lived MTA worker thread; `hw-poll`, `independent-fans`, `startup-restore` and `hardware-test` workers initialize COM as MTA explicitly. This is the fix included in V1.0.1.
- **Timeouts:** every EC/WMI command has a bounded timeout; the app never waits indefinitely. Live polling runs on a background thread with periodic full reads.
- **Snapshot and restore:** before hardware tests, fan/PWM state, charge limit, RGB on/off state, RGB color/details and PL1/PL2 values are captured. Failed tests are rolled back, and a pending restore is applied on the next launch. Disabled keyboard or light bar lighting is explicitly switched off during restore. Independent-mode snapshots hold the EC in a safe state during tests and the saved settings reapply the independent curves afterwards.
- **Feature gates:** Unknown → test offered; Passed → feature enabled; Failed → feature permanently blocked. **Reset settings** keeps the hardware test results and the current language, stops independent fan control, clears the active automation rule and returns other options to their defaults. Automation ticks are skipped until the fans feature test has passed.
- **GCC runtime guard:** checked on every app launch and before hardware actions. While GCC is active, all write actions are blocked and a permanent banner is shown. After a successful disable, the active profile is applied again. Overview, Telemetry, Disk, Automation and Settings remain viewable; read-only data stays available, and writes (including emergency fan override and automation transitions) are refused until GCC is deactivated.
- **Automation engine (`rust/src/automation.rs`, `rust/src/page_automation.rs`, wiring in `rust/src/ui_app.rs`):** pure rule evaluation runs once per second on the existing live-poll tick. Priority is fixed: first enabled matching application rule → first active schedule → power-source rule. Application matching compares the normalized executable base name case-insensitively against a cached ToolHelp32 process snapshot refreshed every 2 seconds only while automation is enabled and at least one enabled app rule exists; no hooks, drivers or services are involved. The running-process picker uses a separate frozen `picker_names` snapshot taken only when the picker is opened (never touched by the periodic poll) and a `ScrollArea` with a stable `id_salt` that starts at offset 0 on each open, so the visible list stays still and keeps its scroll position while browsing. Schedules use local time (`GetLocalTime`) with a 7-bit weekday mask where bits 0–6 are Monday–Sunday and refer to the range's start day; overnight ranges (`start > end`) cover the start day's evening and the next morning, and `start == end` is ignored. Before the first active rule is applied, `RestoreTarget` captures either the selected profile index or a full custom snapshot (fan control type, classic fan mode/fixed speed/classic curve, independent CPU/GPU curves, Windows power mode, PL1/PL2 targets); switching rules keeps the baseline, and the baseline is restored when no rule matches. Manual profile/fan/power/PL changes while a rule is active replace the baseline so manual choices are not overridden (charge-limit and lighting changes do not affect it). Rules are stored in schema v7 (`AppProfileRules` capped at 16 with normalized names, `ScheduleRules` capped at 8 with clamped times/masks and profile range 1–4).
- **Automation safety guards:** a tick does nothing while the phase is not Ready, control is blocked (EC probe failed or GCC active), the startup/resume restore is busy, the thermal-alert emergency override is active, the hardware manager is missing, or the controller snapshot is not valid. Process enumeration is read-only and only reads executable names. Automation transitions call the same hardware-manager methods (and therefore the same short-lived MTA worker threads) as manual actions, and failed applies/restores are logged and reported with a toast.
- **Independent fan controller:** runs in the background (about every 0.5 s), reads CPU/GPU temperature and PWM, calculates the 15-point curve target with linear interpolation, and writes only changed duties. On AORUS 15 9KF (`X5LBVF`) the two EC RPM channels are swapped, so the app maps them to the correct CPU/GPU fan. Exit and shutdown return the fans to automatic EC control; `WM_POWERBROADCAST` resume reapplies the saved settings.
- **GPU temperature (`rust/src/hardware.rs`):** primary source is EC/WMI `getGpuTemp1`; 0 °C is invalid. If the primary value is unavailable, the app tries NVIDIA NVML (`nvml.dll`) and reconnects WMI after repeated failures (at most once every 15 s) so the EC sensor can recover without a reboot. Source changes are written to the log; the independent controller uses the same reader and falls back to 100% GPU duty when no valid temperature exists.
- **Telemetry (`rust/src/telemetry.rs`, `rust/src/page_telemetry.rs`):** samples are collected once per second while the app is running with a healthy controller snapshot. History is kept in memory only (up to 3,600 samples) and is not sent anywhere; the session statistics accumulate until the app exits or the history is cleared. CSV export goes to `%ProgramData%\GigabyteLite\exports`.
- **Thermal alert (`rust/src/telemetry.rs`, `rust/src/ui_app.rs`):** the state machine triggers when CPU temperature ≥ threshold and clears at ≤ threshold − 5 °C. In classic mode the override applies a fixed 100% fan preset; in independent mode it starts the closed-loop controller with flat 100% CPU/GPU curves. The previous settings are captured and restored when the alert clears. The override state is not persisted across restarts.
- **Disk monitoring (`rust/src/disk.rs`, `rust/src/page_disk.rs`):** read-only. Physical drives and volumes are opened with `CreateFileW` desired access `0`; the storage descriptor and NVMe SMART / Health log (log page 0x02) are read with `IOCTL_STORAGE_QUERY_PROPERTY`; non-NVMe drives are queried with `IOCTL_STORAGE_PREDICT_FAILURE`; volumes use `GetDiskFreeSpaceExW`/`GetVolumeInformationW` and `IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS`; model, capacity, status and serial fallbacks come from WMI `Win32_DiskDrive`; live activity comes from WMI `Win32_PerfFormattedData_PerfDisk_PhysicalDisk`. The page does not require a feature test, does not use external tools and is not affected by the GCC write block.
- **Diagnostics (`rust/src/diagnostics.rs`):** the bundle is a stored (uncompressed) ZIP written by a built-in writer using CRC-32. Contents: `README.txt`, `app-info.txt`, `hardware.txt`, `disks.txt`, `gcc.txt`, optional `telemetry.csv`, `logs/GigabyteLite.log`, `logs/runtime.log`, `logs/install.log`, `settings.json`, `state.json`; each copied file is capped at the last 1 MB. Since V1.1 `app-info.txt` also contains an `Automation:` line (enabled, power switch, AC/battery profiles, rule counts and the active rule source/profile). Exports are saved to `%ProgramData%\GigabyteLite\exports`.
- **Updates (`rust/src/update.rs`):** GitHub Releases API (`api.github.com/repos/bydbi-opt/Gigabyte-Lite-Control-Center/releases?per_page=10`) first, raw `https://raw.githubusercontent.com/bydbi-opt/Gigabyte-Lite-Control-Center/main/update.json` fallback. Only HTTPS on `github.com`, `*.github.com` and `*.githubusercontent.com` is trusted. Asset priority: exact `GigabyteLiteSetup.exe`, other `*setup*.exe`, any `.exe`. Download requires at least 100,000 bytes and verifies size and SHA-256 when supplied. Version comparison uses the running application version (`1.1.0.0` in V1.1); a published release older than or equal to the running version is not offered, and a beta build is superseded by a stable release of the same numeric version.
- **State files:** runtime settings live in `%ProgramData%\GigabyteLite\settings.json` (`SettingsVersion` 7 since V1.1; schema 6 in V0.4/V1.0/V1.0.1, schema 5 in V0.3; the PascalCase JSON layout is kept and earlier settings are migrated automatically through the `LastPage` shifts: old pages 4/5 in V0.1–V0.2, pages after Overview for the V0.4 Telemetry insert, and old Settings page 7→8 for the V1.1 Automation insert); shared GCC state lives in `state.json`; logs are written to `GigabyteLite.log` (rotated to `GigabyteLite.log.old` when larger than 2 MB on start); test snapshots in `test-snapshot.json`; exports in `exports\`.
- **Settings writing:** settings are saved atomically (`.json.tmp` then rename) with a `.json.bak` copy and several retries if another process briefly holds the file.
- **Privileges:** the app runs elevated through the `GigabyteLite` scheduled task with `RunLevel Highest` and an interactive token; the manifest requests administrator rights. `--diagnose` does not require elevation.
- **Single instance:** mutex `Global\GigabyteLite.SingleInstance`; a second launch wakes the existing window (including a hidden tray instance). The tray instance starts with `--tray`.
- **Command-line flags:** `--tray` starts minimized to the notification area; `--diagnose` writes a read-only diagnostics bundle and exits (showing a message box in release builds).
- **No hidden changes:** Gigabyte Lite does not disable UAC or Defender, does not install telemetry, and does not execute unsigned installers.

## 🔨 Building from source

Requirements:

- Windows 10/11;
- Rust stable toolchain with the GNU target environment (`x86_64-pc-windows-gnu`) and a MinGW-w64 `gcc` available in `PATH` (the GNU target's linker and `windres` are used);
- .NET Framework 4.8 and the bundled Roslyn compiler in `tools/csc` (for the installer/uninstaller wrapper);
- PowerShell 5.1 or newer.

From the repository root:

```powershell
powershell -ExecutionPolicy Bypass -File .\build-v1.1.ps1
```

`build-v1.1.ps1` adds `%USERPROFILE%\.cargo\bin` to `PATH`, runs `cargo build --release --manifest-path .\rust\Cargo.toml`, copies the Rust executable, recompiles the setup wrapper with V1.1 metadata and the Rust executable embedded as payload, and writes `GigabyteLite.exe`, `GigabyteLiteSetup.exe` and `SHA256SUMS.txt` to `dist\V1.1`. Use `-SkipSetup` to rebuild only the application, or `-OutputDir <path>` to write elsewhere. Earlier artifacts (`dist\V1.0.1`, `dist\V1.0` and the V0.3 BETA files in `dist`) are never touched. `build-v1.0.1.ps1` builds V1.0.1, `build-v1.ps1` builds V1.0 and `build.ps1` builds the V0.3 .NET application.

Crate tests (no real HID/EC hardware is touched):

```powershell
cargo test --manifest-path .\rust\Cargo.toml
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
- `rust/src/gcc.rs`, `autostart.rs`, `winmsg.rs`, `tray.rs`, `log.rs` — Windows integration;
- `rust/src/telemetry.rs`, `diagnostics.rs`, `update.rs`, `disk.rs`, `hardware_test.rs`, `test_snapshot.rs` — Telemetry, diagnostics, updates, Disk and safety tools;
- `setup/` and `src/GccManager.cs`, `ModelCatalog.cs`, `Localization.cs`, `Logger.cs` — shared C# installer/uninstaller sources;
- `rust/build.rs` — embeds the icon, manifest and version resource into the Rust executable and generates the embedded CPU-profile table. On the GNU target it also shadows MinGW's default manifest object so the executable gets one manifest.

The application and setup share the GCC state format and the model allowlist, so setup-time GCC cleanup and runtime GCC guarding stay synchronized.

## 🐞 Bug reports and feedback

Please use the [GitHub Issues](https://github.com/bydbi-opt/Gigabyte-Lite-Control-Center/issues) page and include:

- laptop model and BIOS version;
- Windows version;
- Gigabyte Lite version (V1.1) and fan-control type (Classic or Independent);
- storage configuration (drive model, NVMe/SATA/USB/RAID) if the report concerns the Disk page;
- steps to reproduce;
- a **diagnostics bundle** exported from **Settings → Tools → Export diagnostics bundle** (or `GigabyteLite.exe --diagnose`), saved in `%ProgramData%\GigabyteLite\exports\`;
- the relevant log files if the bundle cannot be created:
  - `%ProgramData%\GigabyteLite\GigabyteLite.log`
  - `%ProgramData%\GigabyteLite\install.log`
  - `%ProgramData%\GigabyteLite\uninstall.log`
  - `%TEMP%\GigabyteLite-uninstall.log`

The diagnostics bundle contains only application logs, settings, GCC state, hardware/disk summaries and telemetry history; it does not collect personal files.

## ⚠️ Known limitations in V1.1

- **Live validation scope.** V1.0 was live-tested on the AORUS 15 9KF (Windows 11, Russian UI): all eight pages, live language switching for Russian/Simplified Chinese/Japanese/Korean, toast behavior, minimize-to-tray, second-instance wake, `--tray`, tray Exit and startup/exit EC restore, plus `--diagnose` and metadata/icon/single-manifest checks. V1.0.1 is a targeted bug-fix release: the COM-threading changes are covered by unit tests (52 passing at that release) and a clean release build, but the full live GUI sweep was not repeated for V1.0.1. V1.1 adds the Automation page: its rule evaluation, schedules, restore capture, process-picker snapshot isolation and settings v7 migration are covered by unit tests (67 passing in total) and a clean release build, but the live GUI and EC behaviour of the Automation page (including the fixed running-process picker) had not been exercised on the laptop when this build was prepared; the user performs live testing. Do not run two versions of Gigabyte Lite at the same time; close the old app (returning fans to EC auto) first.
- **Automation detection and latency:** application rules match only the executable file name (case-insensitive) from a read-only process snapshot refreshed every 2 seconds and evaluated once per second while the app is running. Window titles, command lines, launch arguments, child processes and launcher chains are not inspected: if a launcher starts a game with a different `.exe` name, bind the game's own executable; two different programs with the same executable name match the same rule. Expect roughly 1–3 seconds between an app start/exit (or a schedule boundary) and the profile transition. Rules are capped at 16 application rules and 8 schedules.
- **Automation state across restarts:** the active rule itself is not persisted. If Gigabyte Lite is closed while a rule is active, the rule's profile is what the normal startup restore reapplies on the next launch, and automation acts again only on the next rule start/end transition (or when a rule is already active at startup). Automation also pauses while GCC is active, the fans feature test has not passed, a startup/resume restore is in progress, the emergency thermal override is active or the controller snapshot is invalid; pending transitions are evaluated once the condition clears.
- **Automation and manual changes:** manual profile/fan/power/PL changes made while a rule is active are not fought by automation; they replace the restore baseline so that the manual state is restored when the rule ends. Reset settings clears the active rule and returns all automation options to their defaults (master switch on, no rules).
- **Hardware coverage:** only **AORUS 15 9KF** has been physically tested (V0.2/V0.3 for hardware control, V1.0 for the GUI and integration checks above). Other models may have incomplete fan, lighting or battery support.
- **Disk monitoring** was physically tested only on the single NVMe SSD (`GIGABYTE AG4512G-SI B10`) of the AORUS 15 9KF. The multi-drive selector, non-NVMe/ATA-only drives and the SMART-unavailable fallback paths are implemented and reviewed in code but have not been tested on physical hardware. The volumes card displays up to four mounted volumes per drive; additional volumes are counted in the summary. Some USB, RAID and virtual drives may not report health or SMART data. On the tested NVMe drive `IOCTL_DISK_PERFORMANCE` is unavailable, so live activity relies on WMI `Win32_PerfFormattedData_PerfDisk_PhysicalDisk`; if those counters are unavailable the activity cards show “—”.
- **GPU temperature fallback** uses NVIDIA NVML and therefore covers NVIDIA GPUs. If the EC sensor returns 0 on a non-NVIDIA GPU, the GPU temperature is shown as “—” and the independent GPU fan runs at 100% for safety. The fallback was verified with V0.3 using a forced `getGpuTemp1 = 0` test build; the original stuck-sensor scenario has not been replayed with V1.x builds, and the V1.x code path is covered by unit tests.
- **Extra fans and tachometer mapping:** on models with more than two fans, the Fan3/Fan4 duties in independent mode (the higher of the CPU and GPU duties) have not been verified on hardware. The RPM channel swap is enabled only for the AORUS 15 9KF (`X5LBVF`); the direct mapping assumed for other models is unverified.
- **Telemetry and alerts:** history is in memory and covers at most one hour (3,600 one-second samples); statistics persist only for the running session and reset on exit. The thermal alert is evaluated only while the app runs with a valid controller snapshot. When the emergency override is triggered, the previous fan mode is restored automatically only if GCC is not active and control is not locked; a failed EC write leaves the fans in whatever state the controller accepted and is reported as a toast/log error. (The V1.0.1 fix addresses the `0x8001010E` wrong-thread failure that could previously reject these writes.)
- **Independent mode** drives the fans through EC fixed-duty commands. A normal exit, Windows shutdown or resume from sleep restores automatic EC control, but if the process is killed forcibly that cleanup is skipped — start Gigabyte Lite again to restore saved control.
- **AORUS 16X projection-light support** is implemented using the lightbar HID path and is not yet verified on hardware.
- **PL1/PL2 writes** require the GIGABYTE `YccDrvv3` power driver installed by official GCC. Without it, profiles still apply fan mode and Windows power mode, but PL values are not changed.
- **Installer:** automatic parsing of the GIGABYTE support page may fail because the site can reject automated requests; the manual ZIP and "Open website" options are the fallback. Continuation of setup after a GCC-triggered reboot has not been verified end-to-end. If Windows restarts during official GCC setup, launch Gigabyte Lite or re-run setup afterwards to finish GCC cleanup; the app also blocks EC writes while GCC is active. The installer is compiled from the proven V0.3 BETA setup sources; V1.1 changes are limited to the updated application payload and version metadata.
- **Localization:** translation files are checked automatically for complete key coverage, placeholders and line breaks; Russian, Simplified Chinese, Japanese and Korean were visually inspected in V1.0. The V1.1 automation strings were translated for all 16 languages and validated automatically, but their on-screen layout was not individually reviewed. The remaining language layouts were not all individually re-inspected. Right-to-left languages are not supported.
- **Updates:** releases are published on GitHub Releases and update checks compare against `1.1.0.0`. Because V1.1 compares as newer than V1.0.1, V1.0 and V0.3 BETA, those older releases are not offered. Downloading and running an update from inside the app has not been exercised against a live newer release.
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
