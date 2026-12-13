# Gigabyte Lite (GCC Replacement)

A lightweight, fast, and safe alternative to the original Gigabyte Control Center (GCC). 
The application communicates directly with the Embedded Controller (EC) via ACPI/WMI, bypassing GCC's heavy background services.

## 🚧 Project Status: Active Development
**Estimated BETA release date: December 14 - 20.**
The project is currently in active development. Features are being added and tested daily. 

## ⚠️ IMPORTANT WARNING
This software uses low-level commands to the Embedded Controller (EC). 
**Use at your own risk.** The author is not responsible for any potential hardware damage, system instability, or voiding of your manufacturer's warranty. Please read the full disclaimer at the bottom of this page.

> [!CAUTION]
> **Model Allowlist / Automatic Blocking**
> The compatibility list in this README is an **allowlist**. If your laptop model is **not listed**, the application will **automatically block usage at startup**. It will show an “Unsupported device” message and exit without sending EC write commands. This is intentional to prevent unsafe low-level commands on untested or unsupported hardware.
>
> **Если вашей модели нет в списке совместимости ниже, использование приложения автоматически блокируется при запуске.** Приложение покажет сообщение о неподдерживаемом устройстве и завершится, не отправляя команды записи в EC. Это сделано намеренно для снижения риска на непроверенном/неподдерживаемом оборудовании.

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
- [ ] PL1/PL2 (Power Limits) configuration
- [ ] Multi-model support (see list below)
- [ ] Advanced Smooth Fan Control (FanControl-like, no steps) & Independent CPU/GPU Curves
- [ ] Storage / Drive Health & Temperature monitoring (SMART)
- [ ] Windows System Tweaks & Optimization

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
> **The list below is an allowlist.** If your model is **not present in this list**, the app will **automatically block usage at startup** and exit. No EC write commands will be sent. Do not attempt to bypass this check.
>
> **Список ниже является allowlist-списком.** Если вашей модели **нет в этом списке**, приложение **автоматически блокирует использование при запуске** и завершает работу. Команды записи в EC не отправляются. Не пытайтесь обойти эту проверку.
>
> **You use this software at your own risk.** If you own one of these models, your feedback and testing are highly appreciated!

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
- Works via the **Gigabyte ACPI WMI driver** (`acpimof.dll`). 
- **Timeout Protection:** Max 1-2 sec wait for EC response to prevent hard freezes.
- **Safe Testing:** On first launch, the app runs safe read/write tests to verify hardware support.
- **State Rollback:** Saves PWM, battery limits, and RGB state in RAM. If a crash occurs, settings are reverted on next boot.
- **Model Allowlist / Auto-Block:** On startup, the app checks the laptop model. If the model is not present in the compatibility list, functional usage is automatically blocked and the app exits without sending EC commands.
- **Allowlist моделей / автоблокировка:** при запуске приложение проверяет модель ноутбука. Если модели нет в списке совместимости, использование автоматически блокируется, приложение завершается без отправки EC-команд.

## 📥 Installation
*(Instructions and the `.exe` installer will be provided in the V0.1 BETA release).*

Before installing, check your laptop model in the compatibility list above. If your model is not listed, the application will automatically refuse to run.

Перед установкой проверьте модель ноутбука в списке совместимости выше. Если модели нет в списке, приложение автоматически откажется запускаться.

---

## ⚖️ Disclaimer
This software is provided **"as is"**, without warranty of any kind, express or implied, including but not limited to the warranties of merchantability, fitness for a particular purpose, and noninfringement. 

By using this software, you acknowledge that you are interacting with low-level hardware components (Embedded Controller). In no event shall the authors or copyright holders be liable for any claim, damages, or other liability, whether in an action of contract, tort, or otherwise, arising from, out of, or in connection with the software or the use or other dealings in the software. **You use this software entirely at your own risk.**

Unsupported laptop models are automatically blocked at startup. Attempts to bypass the model check or force EC commands on unsupported hardware are done entirely at your own risk.

Неподдерживаемые модели ноутбуков автоматически блокируются при запуске. Попытки обойти проверку модели или принудительно отправить EC-команды на неподдерживаемом оборудовании выполняются полностью на ваш риск.

## 📄 License
This project is licensed under the MIT License - see the [LICENSE](LICENSE) file for details.
