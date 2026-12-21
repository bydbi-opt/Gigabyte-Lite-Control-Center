# Gigabyte Lite — V0.3 BETA

A lightweight, native Windows alternative to GIGABYTE Control Center (GCC) for supported AORUS and AERO laptops. Gigabyte Lite controls the Embedded Controller (EC) directly through the official GIGABYTE ACPI/WMI interface and does not keep GCC background services running.

> **V0.3 BETA** adds a read-only **Disk** page with drive health, NVMe SMART data, volumes and live disk activity, and fixes the GPU temperature getting stuck at 0 °C after gaming. It keeps all V0.2 BETA functionality, including the two selectable fan-control types (classic GCC-like control and independent closed-loop CPU/GPU fan curves). Core hardware control and disk monitoring have been physically tested only on **AORUS 15 9KF** with its single NVMe SSD. Other listed models are supported by the built-in model catalog but remain untested by the developer, and the disk page's multi-drive, non-NVMe and SMART-unavailable paths were not physically tested. Please read the warning and known limitations below.

## ⚠️ Important warning

This software sends low-level commands to the Embedded Controller. **Use it at your own risk.** The author is not responsible for hardware damage, data loss, system instability, or warranty issues. Do not bypass the model check or the first-run hardware tests.

> **Automatic protection**
>
> 1. **Model allowlist.** The installer and the app check the laptop model before sending any EC write command. An unsupported model is blocked with a blocking dialog.
> 2. **Active GCC conflict.** If GCC services, scheduled tasks, autostart entries, processes, or shortcuts are detected, every write action is blocked while read-only telemetry remains available. Gigabyte Lite offers to disable GCC background components after explicit confirmation; GCC files and drivers are preserved.
> 3. **Feature tests.** On first run, Gigabyte Lite offers a hardware test. A feature that fails its test is permanently blocked for safety until the app is reinstalled.

## ✨ What is included in V0.3 BETA

- Native .NET Framework 4.8 WinForms application, one executable, no GCC background services.
- **Resilient GPU temperature:** 0 °C and out-of-range readings from the EC/WMI `getGpuTemp1` sensor are treated as unavailable; the app automatically falls back to NVIDIA NVML (from the installed NVIDIA driver) and periodically reconnects WMI so the EC sensor can recover without rebooting Windows. If neither source is valid, the UI shows “—” and independent mode runs the GPU fan at 100% for safety.
- **Disk (read-only):** drive temperature, health, life remaining and free space; drive identity; the NVMe SMART / Health log; volumes with usage bars; and live read/write/activity/queue counters. The page only reads data — it never writes to the drive or changes its settings — and works independently of the hardware feature tests and the GCC write block. Non-NVMe drives, drives without a SMART log and missing performance counters fall back to “no data” explanations instead of errors.
- Dark interface with English and Russian languages; switching language does not require a restart.
- First-run language selection and an optional guided hardware test.
- **Overview profiles:** Quiet, Balanced, Gaming and Turbo. In the classic fan mode a profile combines fan mode, Windows power mode and the model-specific PL1/PL2 target; in the independent fan mode a profile changes only the Windows power mode and PL1/PL2, while the fans keep following their CPU/GPU curves.
- **Fans — two selectable fan-control types:**
  - **Classic (as in GCC):** Quiet, Normal, Gaming, Turbo, fixed percentage and 15-point custom EC curve modes; live CPU/GPU temperatures and fan RPM. This is the default and matches the V0.1 behavior.
  - **Independent fans (CPU/GPU):** closed-loop control where the CPU fan follows only CPU temperature and the GPU fan follows only GPU temperature. Each fan has its own 15-point curve (30–100 °C, 25–100%). Duties are interpolated linearly and written to the EC smoothly every 0.5 s only when the target changes — there is no stepped EC curve. On models with more than two fans, Fan3/Fan4 receive the higher of the CPU/GPU duties.
- **Power:** Windows power mode selection and CPU power-limit targets where the GIGABYTE power driver is available.
- **Battery:** charge limit 60%, 80% or 100%, with the limit restored after reboot.
- **Lighting:** keyboard RGB, lightbar RGB where supported, effects, colors, speed, brightness, direction and zone selection. The off state is restored after reboot.
- **MUX:** read-only detection in tests and safe switching with a reboot prompt.
- **Tray and hotkeys:** tray menu, single-instance protection, profile hotkeys, autostart through Task Scheduler with the highest available privileges.
- **Per-model support:** two- or three-fan models, keyboard-only lighting, lightbar models and AORUS 16X projection-light models.
- **Automatic updates:** checks GitHub Releases first, with a fallback to the `update.json` file in the repository.
- **C# installer and uninstaller:** no PowerShell scripts are required from the user.
- **No USB charging while asleep:** the option was removed completely.

## 🆕 What's new in V0.3 BETA

- **Fixed GPU temperature stuck at 0 °C after gaming.** After gaming, the EC/WMI `getGpuTemp1` method could keep returning 0 until Windows was rebooted, so the app displayed 0 °C and the independent GPU fan curve used 0 °C. V0.3 treats 0 °C as invalid, reads the GPU temperature directly through the NVIDIA Management Library (`nvml.dll` from the installed NVIDIA driver) when the EC value is unavailable, retries the EC sensor and periodically reconnects WMI so it can recover without a reboot, and shows “—” with a 100% GPU fan safety duty if no valid source exists.
- **New read-only Disk page** between Battery and Lighting. Navigation order is now Overview, Fans, Power, Battery, Disk, Lighting, Settings.
  - **Top cards:** drive temperature, health (`Good` / `Warning` / `Critical` / `—`), life remaining (100% minus NVMe “percentage used”) and free space across the selected drive's volumes.
  - **Drive selector and identity card:** one tab per physical drive when more than one is present; model, disk index, interface/bus type, capacity (formatted and exact bytes), firmware, serial number, Windows status and assigned volumes.
  - **NVMe health and SMART card:** 16 fields from the NVMe SMART / Health log (log page 0x02) — critical warning flags, composite temperature and sensors 1/2, available spare and threshold, life remaining, data written, data read, power-on hours (with days), power cycles, unsafe shutdowns, media errors, error log entries, controller busy minutes, host read/write commands, warning and critical temperature time.
  - **Volumes and free space card:** up to four mounted volumes with letter, label, file system, used/total/free sizes and a usage bar, plus a total-free summary. Volumes are mapped to their physical drive through Windows volume disk extents.
  - **Live activity cards:** read and write throughput (MB/s), activity percentage and queue length from Windows physical-disk performance counters. The page refreshes performance every 2 s, does a full device/SMART/volume read every third tick (about 6 s) and immediately when the page is opened. The timer stops when the page is hidden and skips polling while the window is minimized or hidden; reads run on a background thread.
  - **Health logic:** NVMe critical warning flags → Critical; available spare at or below its threshold, non-zero media errors, or wear of 95% or more → Warning; otherwise Good. For non-NVMe drives the page uses ATA SMART failure prediction (`IOCTL_STORAGE_PREDICT_FAILURE`) and the Windows disk status; if no health source is available it shows “—”.
  - **Graceful fallbacks:** a drive without the NVMe SMART log shows an explanation with the ATA prediction or Windows status; drives with no mounted volumes, no performance counters or no detected drives show “—” and explanatory text instead of errors. Some USB, RAID and virtual drives may not report health data.
  - **Read-only by design:** device and volume handles are opened with desired access 0 (no read/write data access), only query IOCTLs and read-only WMI/`DriveInfo` calls are used, and no vendor tools or drive settings changes are involved. The page is not gated by the hardware feature tests and, like Settings, is not blocked while GCC is active.
  - **English / Russian live switch:** all labels, units and number formatting follow the selected language and update immediately, keeping the Disk page selected.
- **Settings migration:** `SettingsVersion` is now `5`. Existing settings are upgraded automatically; because the new page was inserted at index 4, the saved `LastPage` values for Lighting (4) and Settings (5) are shifted to 5 and 6 so existing users stay on the same page. `LastPage` is clamped to `0..6`, and the tray “Settings…” item opens page 6.
- **Version metadata updated everywhere** to V0.3 BETA / 0.3.0.0 (app, setup, manifests, AUMID `GigabyteLite.V0.3BETA` and documentation).
- **V0.2 BETA behavior preserved:** Classic/Independent fan control, safety gates, English/Russian live switch, no GCC background services and no bundled GIGABYTE drivers. The settings format is now `SettingsVersion` 5 because of the Disk page; earlier settings are migrated automatically (`LastPage` 4→5 and 5→6 so existing users stay on the same page).

## 💻 Primary test device

| Component | Configuration |
| --- | --- |
| Model | AORUS 15 9KF (`X5LBVF`) |
| CPU | Intel Core i5-12500H |
| GPU | NVIDIA GeForce RTX 4060 8 GB / Intel Iris Xe |
| RAM | 16 GB DDR5-4800 |
| Display | 15.6" 360 Hz |
| Storage | GIGABYTE AG4512G-SI B10 512 GB NVMe SSD (one physical drive with `C:` and `D:` volumes) |

The physical tests covered EC reads, fan modes, independent CPU/GPU fan control, charge limit, MUX reads, keyboard and lightbar RGB, profile application, restart restore, resume from sleep, and GCC conflict blocking. On the AORUS 15 9KF the independent-mode tachometer channels are swapped (the first EC RPM channel reports the GPU fan and the second reports the CPU fan); the app maps them correctly for this model. PL1/PL2 writes require the GIGABYTE `YccDrvv3` driver, which is normally installed by official GCC; they are not available on a clean Windows installation without that driver. For V0.3, the GPU fallback path was additionally verified on the AORUS 15 9KF with a forced `getGpuTemp1 = 0` test build: the interface showed the live NVML temperature instead of 0 °C and logged the fallback. The Disk page was verified on the same laptop's single NVMe SSD: the module test read the NVMe SMART log, volumes `C:`/`D:` and WMI performance data, and the live UI was checked in Russian and English, including live read activity under an unbuffered read load and reopening directly on the Disk page after restart.

## 🌀 Independent fan control in detail

- **Isolation:** the CPU fan is driven only by CPU temperature and the CPU curve; the GPU fan is driven only by GPU temperature and the GPU curve. Neither curve reads the other temperature.
- **GPU temperature source:** the primary reading is the EC/WMI `getGpuTemp1` method. Values of 0 °C or outside 1–125 °C are rejected; if the EC sensor is stuck, the controller uses the NVIDIA NVML reading (when available) or 100% GPU fan duty for safety until a valid reading returns.
- **Curves:** 15 monotonic points per fan, temperatures 30–100 °C and duties 25–100%. Points can be dragged on the chart or reset to the default curve.
- **Smooth regulation:** the target duty is linearly interpolated and the closed-loop controller runs in the background every ~0.5 s, writing the EC only when the duty changes, so fan speed changes are smooth instead of following a stepped EC curve.
- **Switching modes:** selecting "Classic" stops the independent loop and restores the classic fan controls. Selecting "Independent" starts the closed-loop controller with the saved CPU/GPU curves.
- **Profiles in independent mode:** Overview profile cards keep setting the Windows power mode and PL1/PL2 target, but do not replace the fan curves. Classic presets, fixed speed, the 15-point EC curve and fan-preset hotkeys are disabled while independent control is active.
- **Startup:** when "Restore fan profile on start" is enabled, the saved independent controller starts automatically with the saved curves. If restoring was skipped (for example, by a test snapshot) or disabled, the Fans page shows that independent control is not running and offers "Apply curves".
- **Sleep and exit safety:** after resume from sleep the app reapplies the settings and resumes the independent loop. On a normal exit or Windows shutdown the fans are returned to automatic EC control (`SetFixedFanStatus=0`, `SetStepFanStatus=0`, `SetAutoFanStatus=1`, `SetNvThermalTarget=0`) if the independent loop was active. If GCC is active (or EC writes fail), the automatic restore is skipped and the GCC guard stays in control.
- **GCC conflict:** while GCC is active, the independent loop pauses and all EC writes remain blocked; when GCC is deactivated, control resumes with the saved curves.
- **Settings migration:** existing V0.1 settings are upgraded automatically (`SettingsVersion` 4) and stay in the classic GCC-like fan mode until you select the independent mode; V0.3 then upgrades them to `SettingsVersion` 5 and shifts `LastPage` as described above.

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

> **Fan and lighting capabilities** are assigned per model in the built-in catalog. Three-fan models, lightbar models and tachometer/RPM channel mappings are listed in `src/ModelCatalog.cs`. AORUS 16X 2024 models use the projection-light layout; the exact projection HID protocol has not been verified on physical hardware yet.

## 🌐 Languages

- English (`en`) — default
- Russian (`ru`)

The language can be changed in Settings and applies immediately to the main window and menus. More languages are planned after V0.3 BETA.

## 📥 Installation

1. Run `GigabyteLiteSetup.exe` as administrator.
2. The installer checks the laptop model **before** touching WMI, drivers or the network. An unsupported model is blocked and nothing is changed.
3. The environment check verifies the GIGABYTE WMI classes and locates `acpimof.dll` and `YccDrvv3.dll` without modifying them.
4. If the required GIGABYTE components are missing, the installer offers:
   - automatic download of the official GCC package from GIGABYTE;
   - manual selection of a GCC ZIP file;
   - opening the official GIGABYTE support page;
   - cancelling without changes.
   If WMI and `acpimof.dll` are present but `YccDrvv3.dll` is missing, the same dialog is shown because PL1/PL2 need that driver. In this case **Continue without GCC** installs Gigabyte Lite with fans, power mode, battery, lighting, disk monitoring and MUX working; PL1/PL2 remain unavailable until official GCC is installed.
5. Before running an official GCC installer, its Authenticode signature and publisher are verified. Unsigned or untrusted files are not launched.
6. If GCC requires a reboot, the installer registers a one-time continuation and resumes cleanup after the next sign-in.
7. After installation, the app starts and offers language selection and the hardware test on first run.

The installer does **not** bundle, copy or redistribute `acpimof.dll`, `YccDrvv3.dll`, GCC executables or GIGABYTE drivers. Only the official GCC installer obtained from GIGABYTE can install those components, after user consent.

### GCC cleanup during setup

If official GCC is already installed, setup can disable its services and autostart **after confirmation**. The cleanup:

- stops and disables GCC services;
- removes GCC scheduled tasks, `Run`/`RunOnce` entries and shortcuts;
- preserves driver files, driver folders and GCC's entry in **Programs and Features**;
- stores the previous state in `%ProgramData%\GigabyteLite\state.json`;
- logs every step to `%ProgramData%\GigabyteLite\install.log`.

No cleanup happens silently. If the user leaves GCC enabled, Gigabyte Lite starts in read-only/blocked mode and explains why.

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

- **EC access:** `root\WMI` classes `GB_WMIACPI_Get` and `GB_WMIACPI_Set`.
- **Timeouts:** every EC/WMI command has a 1–2 second timeout; the app never waits indefinitely.
- **Snapshot and restore:** before hardware tests, fan/PWM state, charge limit, RGB color and PL1/PL2 values are captured. Failed tests are rolled back, and a pending restore is applied on the next launch. Independent-mode snapshots hold the EC in a safe state during tests and the saved settings reapply the independent curves afterwards.
- **Feature gates:** Unknown → test offered; Passed → feature enabled; Failed → feature permanently blocked.
- **GCC runtime guard:** checked on every app launch and before hardware actions. While GCC is active, all write actions are blocked and a permanent banner is shown. After a successful disable, the active profile is applied again. The Disk page and Settings remain available because they do not write hardware state.
- **Independent fan controller:** runs in the background (about every 0.5 s), reads CPU/GPU temperature and PWM, calculates the 15-point curve target with linear interpolation, and writes only changed duties. On AORUS 15 9KF (`X5LBVF`) the two EC RPM channels are swapped, so the app maps them to the correct CPU/GPU fan. Exit and shutdown return the fans to automatic EC control; `WM_POWERBROADCAST` resume reapplies the saved settings.
- **GPU temperature:** primary source is EC/WMI `getGpuTemp1`; 0 °C is invalid. If the primary value is unavailable, the app tries NVIDIA NVML (`nvml.dll`) and reconnects WMI after repeated failures (at most once every 15 s) so the EC sensor can recover without a reboot. Source changes are written to the log; the independent controller uses the same reader and falls back to 100% GPU duty when no valid temperature exists.
- **Disk monitoring (`src\DiskMonitor.cs`, `src\DiskPage.cs`):** read-only. Physical drives are opened with `CreateFileW` desired access `0`; the storage descriptor and NVMe SMART / Health log (log page 0x02) are read with `IOCTL_STORAGE_QUERY_PROPERTY`; non-NVMe drives are queried with `IOCTL_STORAGE_PREDICT_FAILURE`; volumes use `DriveInfo` and `IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS`; model, capacity, status and serial fallbacks come from WMI `Win32_DiskDrive`; live activity comes from WMI `Win32_PerfFormattedData_PerfDisk_PhysicalDisk`. The page does not require a feature test, does not use external tools and is not affected by the GCC write block.
- **State files:** runtime settings live in `%ProgramData%\GigabyteLite\settings.json` (`SettingsVersion` 5 in V0.3; earlier settings are migrated automatically, including the `LastPage` shift 4→5 and 5→6); shared GCC state lives in `state.json`; logs are written to the same folder.
- **Privileges:** the app runs elevated through the `GigabyteLite` scheduled task with `RunLevel Highest` and an interactive token.
- **Single instance:** `Global\GigabyteLite.SingleInstance`.
- **No hidden changes:** Gigabyte Lite does not disable UAC or Defender, does not install telemetry, and does not execute unsigned installers.

## 🔨 Building from source

Requirements:

- Windows 10/11;
- .NET Framework 4.8;
- the bundled Roslyn compiler in `tools\csc`;
- PowerShell 5.1 or newer.

From the source folder:

```powershell
powershell -ExecutionPolicy Bypass -File .\build.ps1
```

The build produces:

- `dist\GigabyteLite.exe`
- `dist\GigabyteLiteSetup.exe`

The `setup` folder contains the C# installer/uninstaller sources. The app and setup share `GccManager.cs`, `ModelCatalog.cs`, `Localization.cs` and `Logger.cs`, so the model allowlist and GCC state format stay synchronized.

## 🐞 Bug reports and feedback

Please include:

- laptop model and BIOS version;
- Windows version;
- Gigabyte Lite version (V0.3 BETA) and fan-control type (Classic or Independent);
- storage configuration (drive model, NVMe/SATA/USB/RAID) if the report concerns the Disk page;
- steps to reproduce;
- the relevant log file:
  - `%ProgramData%\GigabyteLite\GigabyteLite.log`
  - `%ProgramData%\GigabyteLite\install.log`
  - `%ProgramData%\GigabyteLite\uninstall.log`
  - `%TEMP%\GigabyteLite-uninstall.log`

## ⚠️ Known limitations in V0.3 BETA

- Only **AORUS 15 9KF** has been physically tested, including classic and independent fan control. Other models may have incomplete fan, lighting or battery support.
- Disk monitoring was physically tested only on the single NVMe SSD (`GIGABYTE AG4512G-SI B10`) of the AORUS 15 9KF. The multi-drive selector, non-NVMe/ATA-only drives and the SMART-unavailable fallback paths are implemented and reviewed in code but have not been tested on physical hardware.
- The Disk page's behavior while GCC is active was not visually tested (no active GCC was present); it is intentionally left unblocked because it is read-only. On the tested NVMe drive, `IOCTL_DISK_PERFORMANCE` is unavailable, so live activity relies on WMI `Win32_PerfFormattedData_PerfDisk_PhysicalDisk`; if those counters are unavailable the activity cards show “—”.
- The volumes card displays up to four mounted volumes per drive; additional volumes are counted in the summary as “+N more”. Some USB, RAID and virtual drives may not report health or SMART data.
- The GPU temperature fallback uses NVIDIA NVML and therefore covers NVIDIA GPUs. If the EC sensor returns 0 on a non-NVIDIA GPU, the GPU temperature is shown as “—” and the independent GPU fan runs at 100% for safety. The fallback was verified with a forced `getGpuTemp1 = 0` test build on the AORUS 15 9KF; the original post-game scenario has not been replayed with V0.3 in this build session.
- On models with more than two fans, the Fan3/Fan4 duties in independent mode (the higher of the CPU and GPU duties) have not been verified on hardware. The RPM channel swap is enabled only for the AORUS 15 9KF (`X5LBVF`); the direct mapping assumed for other models is unverified.
- Independent mode drives the fans through EC fixed-duty commands. A normal exit, Windows shutdown or resume from sleep restores automatic EC control, but if the process is killed forcibly that cleanup is skipped — start Gigabyte Lite again to restore saved control.
- AORUS 16X projection-light support is implemented using the lightbar HID path and is not yet verified on hardware.
- PL1/PL2 writes require the GIGABYTE `YccDrvv3` power driver installed by official GCC. Without it, profiles still apply fan mode and Windows power mode, but PL values are not changed.
- Automatic parsing of the GIGABYTE support page may fail because the site can reject automated requests; the manual ZIP and "Open website" options are the fallback.
- Continuation of setup after a GCC-triggered reboot has not been verified end-to-end. If Windows restarts during official GCC setup, launch Gigabyte Lite or re-run setup afterwards to finish GCC cleanup; the app also blocks EC writes while GCC is active.
- The GitHub repository's latest published release is older than V0.3 BETA; V0.3 BETA source and release assets must be published separately. Until then update checks compare against the versions published on GitHub.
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
