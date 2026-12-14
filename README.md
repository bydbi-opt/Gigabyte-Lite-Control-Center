# Gigabyte Lite — Lightweight Gigabyte Control Center (GCC) Alternative

A lightweight, fast, and safe alternative to the original Gigabyte Control Center (GCC). 
The application communicates directly with the Embedded Controller (EC) via ACPI/WMI, bypassing GCC's heavy background services.

![Overview Screenshot](screenshot1.png)

## 🚧 Project Status: Active Development
**Estimated BETA release date: December 15 - 17.**
The project is currently in active development. Features are being added and tested daily.

## ⚠️ IMPORTANT WARNING
This software uses low-level commands to the Embedded Controller (EC). 
**Use at your own risk.** The author is not responsible for any potential hardware damage, system instability, or voiding of your manufacturer's warranty. Please read the full disclaimer at the bottom of this page.

> [!CAUTION]
> **Automatic Blocking: Model Allowlist + Active GCC Conflict**
> 
> **1) Model Allowlist (Installer + App):** The compatibility list in this README is an **allowlist**. If your laptop model is **not listed**, **both the installer and the application** will block usage automatically. The installer checks the model **before** downloading GCC, copying files, or making any system changes. The app checks it again at startup. No EC write commands will be sent on unsupported hardware.
> 
> **2) Active GCC Conflict:** If official GCC background services, autostart entries, scheduled tasks, or processes are detected at app startup, **all write actions and profile application are blocked**. The app shows a modal warning and offers to disable GCC again or leave it. If you leave GCC active, Gigabyte Lite remains read-only (monitoring only) and shows a persistent banner until GCC is disabled. This prevents GCC and Gigabyte Lite from fighting over fan, power, and lighting control.
> 
> This is intentional to prevent unsafe low-level commands on untested hardware and to avoid conflicts with official GCC services.

## 💻 Primary Test Device
All core functionality has been fully tested on:
*   **Model:** AORUS 15 9KF
*   **CPU:** Intel Core i5-12500H
*   **GPU:** NVIDIA GeForce RTX 4060 (8GB) / Intel Iris Xe
*   **RAM:** 16GB DDR5 4800MHz
*   **Display:** 15.6" 360Hz

## ✨ Supported Features (Roadmap)
- [x] CPU & GPU Temperature and Fan Speed monitoring
- [x] Fan profiles (Quiet, Normal, Gaming, Turbo)
- [x] MUX Switch toggling (iGPU / dGPU)
- [x] Battery charge limits (60%, 80%, 100%)
- [x] RGB Keyboard/Aura lighting control
- [x] Ready-made system profiles: Quiet, Balanced, Gaming, Turbo — one-click presets that apply fan mode, Windows power mode, and PL1/PL2 power limits
- [x] PL1/PL2 (Power Limits) configuration — applied automatically when selecting ready-made system profiles
- [x] Multi-model support (see list below)
- [ ] Advanced Smooth Fan Control (FanControl-like, no steps) & Independent CPU/GPU Curves
- [ ] Storage / Drive Health & Temperature monitoring (SMART)
- [ ] Windows System Tweaks & Optimization
- [ ] **Support for newer 2025+ models (GiMATE ecosystem) — Currently under research (feasibility unconfirmed)**

## 🌐 Localization (Translations)

- [x] 🇬🇧 English (`en`)
- [x] 🇷🇺 Russian (`ru`)
- [ ] 🇨🇳 Chinese (Simplified) (`zh-CN`)
- [ ] 🇪🇸 Spanish (`es`)
- [ ] 🇧🇷 Portuguese (Brazil) (`pt-BR`)
- [ ] 🇩🇪 German (`de`)
- [ ] 🇫🇷 French (`fr`)
- [ ] 🇯🇵 Japanese (`ja`)
- [ ] 🇰🇷 Korean (`ko`)
- [ ] 🇵🇱 Polish (`pl`)
- [ ] 🇹🇷 Turkish (`tr`)
- [ ] 🇺🇦 Ukrainian (`uk`)
- [ ] 🇰🇿 Kazakh (`kk`)
- [ ] 🇧🇾 Belarusian (`be`)

## 📋 Compatibility & Model Allowlist

> [!WARNING]
> **NO GUARANTEE OF FULL FUNCTIONALITY + AUTOMATIC BLOCKING**
> The developer currently owns **only one laptop (AORUS 15 9KF)**. All other models listed below are **UNTESTED**. 
> Because Gigabyte uses different Embedded Controller (EC) implementations and WMI offsets across generations, some functions (RGB, fans, battery) might not work on your specific model. 
>
> **The list below is an allowlist.** If your model is **not present in this list**, the installer will abort immediately and the app will **automatically block usage at startup**. No EC write commands will be sent. Do not attempt to bypass this check.

*Note: The application uses dynamic EC probing. If your model is listed below, the app will attempt to read your hardware, but specific write commands (like fan control) may fail or may be safely blocked by the app's test wizard. If your model is **not listed below**, functional usage is automatically blocked at startup.*

<details>
<summary><b>Click to expand the list of theoretically compatible models</b></summary>

### AORUS Series
- AORUS 17 YE5, AORUS 17 XE5, AORUS 17 KE5
- AORUS 17 YE4, AORUS 17 XE4, AORUS 17 KE4
- AORUS 15 YE5, AORUS 15 XE5, AORUS 15 KE5
- AORUS 15 YE4, AORUS 15 XE4, AORUS 15 KE4
- AORUS 5 SE4, AORUS 5 KE4, AORUS 5 XE4
- AORUS 17X YES, AORUS 17X XES
- AORUS 17X AZF, AORUS 17X AXF
- AORUS 15X ASF, AORUS 15X AKF
- AORUS 17 BSF, AORUS 17 BKF, AORUS 17 9SF, AORUS 17 9KF, AORUS 17 9MF
- AORUS 15 BSF, AORUS 15 BKF, AORUS 15 BMF, AORUS 15 9SF, AORUS 15 9KF, AORUS 15 9MF
- AORUS 17H BXF
- AORUS 7 9KF, AORUS 7 9MF
- AORUS 16 BSF, AORUS 16 BKF
- AORUS 17 BSG 2024, AORUS 17 BKG 2024
- AORUS 15 BKG 2024
- AORUS 17X AZG 2024, AORUS 17X AXG 2024
- AORUS 16X ASG 2024, AORUS 16X AKG 2024, AORUS 16X 9SG 2024, AORUS 16X 9KG 2024

### AERO Series
- AERO 16 YE5, AERO 16 XE5, AERO 16 KE5
- AERO 5 XE4, AERO 5 KE4
- AERO 17 YE5, AERO 17 XE5, AERO 17 KE5
- AERO 16 YE4, AERO 16 XE4, AERO 16 KE4
- AERO 16 OLED (2023), AERO 16 OLED BSF, AERO 16 OLED BKF
- AERO 14 OLED BMF, AERO 14 OLED 9MF
</details>

## 🛠 Technical Details
- Communicates via the **Gigabyte ACPI WMI interface** (`GB_WMIACPI_Get` / `GB_WMIACPI_Set` in `root\WMI`), registered by the official Gigabyte MOF/ACPI driver.
- Does **not** directly load or redistribute proprietary GIGABYTE binaries such as `acpimof.dll` or `YccDrvv3.dll`.
- **Timeout Protection:** Max 1–2 second wait for EC/WMI responses to prevent hard freezes.
- **Safe Testing:** On first launch, the app runs safe read/write tests to verify hardware support.
- **State Rollback:** Saves PWM, battery limits, and RGB state in RAM. If a crash occurs, settings are reverted on next boot.
- **Model Allowlist / Auto-Block:** Both the installer and the app check the laptop model against the same allowlist. Unsupported models are blocked without sending any EC write commands.
- **Transparent Setup & Cleanup:** The installer checks the model first. If supported, it checks for required Gigabyte drivers. If missing, it asks for consent to download/install official GCC, verifies the digital signature, and after reboot only disables GCC background services/autostart. If GCC is already installed, it offers to disable GCC background services/autostart (with backup for uninstallation).

## 📥 Installation & Driver Setup

### ⚠️ Driver Requirement
Gigabyte Lite relies on the official **GIGABYTE ACPI WMI driver** (normally installed with GIGABYTE Control Center / GCC). Without it, communication with the Embedded Controller (EC) is unavailable.

The application itself does **not** bundle or redistribute proprietary GIGABYTE drivers or installers.

### How the Installer Works
1. **Model Allowlist Check (Very First Step)**
   - Reads the laptop model via WMI (`Win32_ComputerSystem.Model`).
   - Compares it against the built-in supported models allowlist (synchronized with the app).
   - If the model is **not** in the allowlist: installation aborts immediately, shows an “Unsupported device” message, and **nothing** is downloaded, copied, or changed in the system.
   - If supported → proceeds to the environment check.

2. **Environment Check on Startup**
   - Checks availability of `GB_WMIACPI_Get` / `GB_WMIACPI_Set` in `root\WMI` (1–2 sec timeout).
   - Checks for `acpimof.dll` and `YccDrvv3.dll` and logs their locations.

3. **If Drivers/WMI Are Already Present**
   - Checks whether official GCC is installed (services, scheduled tasks, `Run`/`RunOnce` entries, processes).
   - If GCC is **not** detected → proceeds with standard Gigabyte Lite installation.
   - If GCC **is** detected → asks user consent: *“Official GCC is installed. Gigabyte Lite replaces its functions. Disable GCC autostart and background services? (Files and drivers will be kept; you can restore them on uninstall.)”*
     - **Disable GCC (recommended):** stops GCC services, sets them to Disabled, removes scheduled tasks, `Run`/`RunOnce` entries and shortcuts. Does **not** delete driver files or the “Programs and Features” entry. Saves backup to `%ProgramData%\GigabyteLite\state.json` and sets `gcc_cleanup_performed: true`.
     - **Leave GCC as is:** no changes to GCC.
   - Then proceeds with standard Gigabyte Lite installation.

4. **If Drivers / WMI Are Missing**
   - Shows a clear consent dialog: *“Official Gigabyte drivers are required. Download and install GCC automatically (~800 MB)?”*
   - Options: **Download automatically**, **Select ZIP manually**, **Open Gigabyte website**, or **Cancel**.
   - Automatic download obtains the current official GCC ZIP from Gigabyte (by parsing the official support/utility page; manual ZIP selection as fallback if the page/link changes).
   - The extracted GCC installer is checked for a valid digital signature belonging to **GIGABYTE Technology Co., Ltd.** before launch. Invalid/untrusted files are aborted.

5. **Installing Official GCC**
   - Runs the verified official GCC installer.
   - If a reboot is required, the installer saves state and registers a `RunOnce` continuation (`Setup.exe /post-gcc-cleanup`).

6. **After Reboot (`/post-gcc-cleanup`)**
   - Waits for WMI to become available and verifies `GB_WMIACPI_Get` responds.
   - Stops and disables GCC background services (sets startup to Disabled) without removing required driver files.
   - Removes GCC scheduled tasks, `Run` / `RunOnce` entries, and Start Menu/Desktop shortcuts.
   - Saves cleanup backup to `state.json` for future uninstallation.
   - Verifies Gigabyte Lite can access WMI/EC and completes installation.

7. **Transparency**
   - No hidden actions are performed without user consent.
   - All download, signature verification, model checks, and cleanup steps are logged to `%ProgramData%\GigabyteLite\install.log`.

### 🗑️ Uninstallation
The Gigabyte Lite uninstaller removes only its own files, services, tasks, and shortcuts. It does **not** automatically remove GIGABYTE Control Center (GCC) or required drivers (`acpimof.dll`, `YccDrvv3.dll`).

If the installer disabled GCC background services/autostart (with user consent), the uninstaller offers:
- **Restore GCC autostart/services** — restores the state saved before Gigabyte Lite setup.
- **Leave GCC disabled** — keeps GCC services/autostart off (useful if GCC was installed only for drivers).
- **Remove GCC completely** — launches the official GIGABYTE uninstaller only after explicit confirmation and a warning that drivers may be removed.

---

## 🛡️ Trademark & Affiliation Notice

- **No Affiliation:** This project is an independent, open-source initiative. It is **not** affiliated with, endorsed by, sponsored by, or officially connected to GIGABYTE Technology Co., Ltd.
- **Trademarks:** “GIGABYTE”, “AORUS”, “AERO”, “GCC”, and related logos/product names are trademarks or registered trademarks of GIGABYTE Technology Co., Ltd. Their use here is for **descriptive and compatibility identification purposes only**.
- **No Proprietary Code:** This project is written from scratch. It does **not** contain, bundle, or distribute proprietary GIGABYTE code, binaries, or drivers (`acpimof.dll`, `YccDrvv3.dll`, GCC executables, etc.). Official drivers must be obtained from GIGABYTE by the user (or via the installer’s consented download of official GCC).
- **Purpose:** Created for educational purposes and as a free, lightweight alternative for owners of compatible hardware. Distributed under the MIT License without commercial intent.

## ⚖️ Disclaimer

This software is provided **“as is”**, without warranty of any kind, express or implied, including but not limited to the warranties of merchantability, fitness for a particular purpose, and noninfringement.

By using this software, you acknowledge that you are interacting with low-level hardware components (Embedded Controller) and, if you choose the automatic driver setup, with third-party software downloaded from GIGABYTE’s official sources. In no event shall the authors or copyright holders be liable for any claim, damages, or other liability arising from, out of, or in connection with the software or its use.

Unsupported laptop models are automatically blocked by both the installer and the application. Attempts to bypass the model check or force EC commands on unsupported hardware are done entirely at your own risk.

The installer only disables GCC autostart/services after obtaining user consent; it does not hide GCC from Windows “Programs and Features” and does not remove required driver files. Full removal of GCC can be performed by the user through standard Windows tools.

## 🐞 Bug Reports & Feedback

Bug reports and feedback are welcome. If you find a bug, please open an issue via the **Issues** tab:

👉 [Open an Issue](../../issues)

When reporting a bug, please include:
- Your laptop model
- App version
- Steps to reproduce the issue
- Screenshots or logs (if available)

## 📄 License
This project is licensed under the MIT License - see the [LICENSE](LICENSE) file for details.
