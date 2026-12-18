# Gigabyte Lite — V0.2 BETA

A lightweight, native Windows alternative to GIGABYTE Control Center (GCC) for supported AORUS and AERO laptops. Gigabyte Lite controls the Embedded Controller (EC) directly through the official GIGABYTE ACPI/WMI interface and does not keep GCC background services running.

> **V0.2 BETA** adds two selectable fan-control types: the classic GCC-like control and independent closed-loop CPU/GPU fan curves. Core hardware control, including the independent fan mode, has been physically tested only on **AORUS 15 9KF**. Other listed models are supported by the built-in model catalog but remain untested by the developer. Please read the warning and known limitations below.

## ⚠️ Important warning

This software sends low-level commands to the Embedded Controller. **Use it at your own risk.** The author is not responsible for hardware damage, data loss, system instability, or warranty issues. Do not bypass the model check or the first-run hardware tests.

> **Automatic protection**
>
> 1. **Model allowlist.** The installer and the app check the laptop model before sending any EC write command. An unsupported model is blocked with a blocking dialog.
> 2. **Active GCC conflict.** If GCC services, scheduled tasks, autostart entries, processes, or shortcuts are detected, every write action is blocked while read-only telemetry remains available. Gigabyte Lite offers to disable GCC background components after explicit confirmation; GCC files and drivers are preserved.
> 3. **Feature tests.** On first run, Gigabyte Lite offers a hardware test. A feature that fails its test is permanently blocked for safety until the app is reinstalled.

## ✨ What is included in V0.2 BETA

- Native .NET Framework 4.8 WinForms application, one executable, no GCC background services.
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

## 💻 Primary test device

| Component | Configuration |
| --- | --- |
| Model | AORUS 15 9KF (`X5LBVF`) |
| CPU | Intel Core i5-12500H |
| GPU | NVIDIA GeForce RTX 4060 8 GB / Intel Iris Xe |
| RAM | 16 GB DDR5-4800 |
| Display | 15.6" 360 Hz |

The physical tests covered EC reads, fan modes, independent CPU/GPU fan control, charge limit, MUX reads, keyboard and lightbar RGB, profile application, restart restore, resume from sleep, and GCC conflict blocking. On the AORUS 15 9KF the independent-mode tachometer channels are swapped (the first EC RPM channel reports the GPU fan and the second reports the CPU fan); the app maps them correctly for this model. PL1/PL2 writes require the GIGABYTE `YccDrvv3` driver, which is normally installed by official GCC; they are not available on a clean Windows installation without that driver.

## 🌀 Independent fan control in detail

- **Isolation:** the CPU fan is driven only by CPU temperature and the CPU curve; the GPU fan is driven only by GPU temperature and the GPU curve. Neither curve reads the other temperature.
- **Curves:** 15 monotonic points per fan, temperatures 30–100 °C and duties 25–100%. Points can be dragged on the chart or reset to the default curve.
- **Smooth regulation:** the target duty is linearly interpolated and the closed-loop controller runs in the background every ~0.5 s, writing the EC only when the duty changes, so fan speed changes are smooth instead of following a stepped EC curve.
- **Switching modes:** selecting "Classic" stops the independent loop and restores the classic fan controls. Selecting "Independent" starts the closed-loop controller with the saved CPU/GPU curves.
- **Profiles in independent mode:** Overview profile cards keep setting the Windows power mode and PL1/PL2 target, but do not replace the fan curves. Classic presets, fixed speed, the 15-point EC curve and fan-preset hotkeys are disabled while independent control is active.
- **Startup:** when "Restore fan profile on start" is enabled, the saved independent controller starts automatically with the saved curves. If restoring was skipped (for example, by a test snapshot) or disabled, the Fans page shows that independent control is not running and offers "Apply curves".
- **Sleep and exit safety:** after resume from sleep the app reapplies the settings and resumes the independent loop. On a normal exit or Windows shutdown the fans are returned to automatic EC control (`SetFixedFanStatus=0`, `SetStepFanStatus=0`, `SetAutoFanStatus=1`, `SetNvThermalTarget=0`) if the independent loop was active. If GCC is active (or EC writes fail), the automatic restore is skipped and the GCC guard stays in control.
- **GCC conflict:** while GCC is active, the independent loop pauses and all EC writes remain blocked; when GCC is deactivated, control resumes with the saved curves.
- **Settings migration:** existing V0.1 settings are upgraded automatically (`SettingsVersion` 4) and stay in the classic GCC-like fan mode until you select the independent mode.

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

The language can be changed in Settings and applies immediately to the main window and menus. More languages are planned after V0.2 BETA.

## 📥 Installation

1. Run `GigabyteLiteSetup.exe` as administrator.
2. The installer checks the laptop model **before** touching WMI, drivers or the network. An unsupported model is blocked and nothing is changed.
3. The environment check verifies the GIGABYTE WMI classes and locates `acpimof.dll` and `YccDrvv3.dll` without modifying them.
4. If the required GIGABYTE components are missing, the installer offers:
   - automatic download of the official GCC package from GIGABYTE;
   - manual selection of a GCC ZIP file;
   - opening the official GIGABYTE support page;
   - cancelling without changes.
   If WMI and `acpimof.dll` are present but `YccDrvv3.dll` is missing, the same dialog is shown because PL1/PL2 need that driver. In this case **Continue without GCC** installs Gigabyte Lite with fans, power mode, battery, lighting and MUX working; PL1/PL2 remain unavailable until official GCC is installed.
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
- **GCC runtime guard:** checked on every app launch and before hardware actions. While GCC is active, all write actions are blocked and a permanent banner is shown. After a successful disable, the active profile is applied again.
- **Independent fan controller:** runs in the background (about every 0.5 s), reads CPU/GPU temperature and PWM, calculates the 15-point curve target with linear interpolation, and writes only changed duties. On AORUS 15 9KF (`X5LBVF`) the two EC RPM channels are swapped, so the app maps them to the correct CPU/GPU fan. Exit and shutdown return the fans to automatic EC control; `WM_POWERBROADCAST` resume reapplies the saved settings.
- **State files:** runtime settings live in `%ProgramData%\GigabyteLite\settings.json` (`SettingsVersion` 4 in V0.2); shared GCC state lives in `state.json`; logs are written to the same folder.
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
- Gigabyte Lite version (V0.2 BETA) and fan-control type (Classic or Independent);
- steps to reproduce;
- the relevant log file:
  - `%ProgramData%\GigabyteLite\GigabyteLite.log`
  - `%ProgramData%\GigabyteLite\install.log`
  - `%ProgramData%\GigabyteLite\uninstall.log`
  - `%TEMP%\GigabyteLite-uninstall.log`

## ⚠️ Known limitations in V0.2 BETA

- Only **AORUS 15 9KF** has been physically tested, including classic and independent fan control. Other models may have incomplete fan, lighting or battery support.
- On models with more than two fans, the Fan3/Fan4 duties in independent mode (the higher of the CPU and GPU duties) have not been verified on hardware. The RPM channel swap is enabled only for the AORUS 15 9KF (`X5LBVF`); the direct mapping assumed for other models is unverified.
- Independent mode drives the fans through EC fixed-duty commands. A normal exit, Windows shutdown or resume from sleep restores automatic EC control, but if the process is killed forcibly that cleanup is skipped — start Gigabyte Lite again to restore saved control.
- AORUS 16X projection-light support is implemented using the lightbar HID path and is not yet verified on hardware.
- PL1/PL2 writes require the GIGABYTE `YccDrvv3` power driver installed by official GCC. Without it, profiles still apply fan mode and Windows power mode, but PL values are not changed.
- Automatic parsing of the GIGABYTE support page may fail because the site can reject automated requests; the manual ZIP and "Open website" options are the fallback.
- Continuation of setup after a GCC-triggered reboot has not been verified end-to-end. If Windows restarts during official GCC setup, launch Gigabyte Lite or re-run setup afterwards to finish GCC cleanup; the app also blocks EC writes while GCC is active.
- The GitHub repository's latest published release is `V0.1-BETA`; V0.2 BETA source and release assets must be published separately. Until then update checks compare against the versions published on GitHub.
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

The developer is a femboy, btw.
