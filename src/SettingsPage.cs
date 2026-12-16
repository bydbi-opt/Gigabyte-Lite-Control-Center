using System;
using System.Diagnostics;
using System.Drawing;
using System.Windows.Forms;

namespace GigabyteLite
{
    internal sealed class SettingsPage : AppPage
    {
        private readonly ToggleSwitch _autostart;
        private readonly ToggleSwitch _minimize;
        private readonly ToggleSwitch _trayTemps;
        private readonly ToggleSwitch _hotkeys;
        private readonly ToggleSwitch _applyRgb;
        private readonly ToggleSwitch _restoreFan;
        private readonly ToggleSwitch _autoUpdates;
        private readonly FlatButton _langEnglish;
        private readonly FlatButton _langRussian;
        private readonly Label _about;
        private readonly Label _updateStatus;
        private readonly FlatButton _checkUpdates;
        private readonly FlatButton _installUpdate;
        private bool _updating;

        public SettingsPage(MainForm host)
            : base(host, Loc.T("Settings", "Настройки"), Loc.T("Application behavior and autostart", "Поведение приложения и автозапуск"))
        {
            var languageCard = new CardPanel();
            var languageTitle = Theme.Title(Loc.T("Interface language", "Язык интерфейса"));
            languageTitle.Location = new Point(16, 14);
            languageCard.Controls.Add(languageTitle);

            var languageHint = Theme.Caption(Loc.T(
                "English is the default language. Switching applies immediately and is saved.",
                "Английский язык используется по умолчанию. Переключение применяется сразу и сохраняется."));
            languageHint.Location = new Point(16, 44);
            languageCard.Controls.Add(languageHint);

            _langEnglish = new FlatButton();
            _langEnglish.Text = "English";
            _langEnglish.Size = new Size(140, 36);
            _langEnglish.Location = new Point(16, 72);
            _langEnglish.Click += delegate { ChooseLanguage(Loc.English); };
            languageCard.Controls.Add(_langEnglish);

            _langRussian = new FlatButton();
            _langRussian.Text = "Русский";
            _langRussian.Size = new Size(140, 36);
            _langRussian.Location = new Point(164, 72);
            _langRussian.Click += delegate { ChooseLanguage(Loc.Russian); };
            languageCard.Controls.Add(_langRussian);
            AddControl(languageCard, 124);

            var togglesCard = new CardPanel();
            var title = Theme.Title(Loc.T("Application", "Приложение"));
            title.Location = new Point(16, 14);
            togglesCard.Controls.Add(title);

            string[] names =
            {
                Loc.T("Launch at Windows sign-in", "Запускать при входе в Windows"),
                Loc.T("Minimize to tray on close", "Сворачивать в трей при закрытии"),
                Loc.T("Show temperatures in the tray", "Показывать температуры в трее"),
                Loc.T("Global hotkeys", "Глобальные горячие клавиши"),
                Loc.T("Apply lighting at startup", "Применять подсветку при запуске"),
                Loc.T("Restore the fan profile", "Восстанавливать профиль вентиляторов")
            };
            string[] descs =
            {
                Loc.T("Scheduled task with administrator rights, no UAC prompt", "Задача планировщика с правами администратора, без запроса UAC"),
                Loc.T("The close button hides the window; the application keeps running", "Кнопка закрытия прячет окно, приложение продолжает работать"),
                Loc.T("Tray tooltip: CPU/GPU temperature and fan speed", "Подсказка значка: температура CPU, GPU и обороты"),
                Loc.T("Ctrl+Alt+1…4 — cooling profiles, Ctrl+Alt+P — power mode", "Ctrl+Alt+1…4 — профили охлаждения, Ctrl+Alt+P — режим питания"),
                Loc.T("At startup, resend the saved colors to the keyboard", "При старте заново отправлять сохранённые цвета в клавиатуру"),
                Loc.T("At startup, apply the last fan profile", "При старте применять последний профиль вентиляторов")
            };

            _autostart = AddRow(togglesCard, 0, names[0], descs[0]);
            _minimize = AddRow(togglesCard, 1, names[1], descs[1]);
            _trayTemps = AddRow(togglesCard, 2, names[2], descs[2]);
            _hotkeys = AddRow(togglesCard, 3, names[3], descs[3]);
            _applyRgb = AddRow(togglesCard, 4, names[4], descs[4]);
            _restoreFan = AddRow(togglesCard, 5, names[5], descs[5]);

            _autostart.CheckedChanged += delegate
            {
                if (_updating) return;
                Host.SetAutostart(_autostart.Checked);
            };
            _minimize.CheckedChanged += delegate
            {
                if (_updating) return;
                Host.Settings.MinimizeToTray = _minimize.Checked;
                Host.Settings.Save();
            };
            _trayTemps.CheckedChanged += delegate
            {
                if (_updating) return;
                Host.Settings.ShowTempsInTray = _trayTemps.Checked;
                Host.Settings.Save();
                Host.RefreshTrayText();
            };
            _hotkeys.CheckedChanged += delegate
            {
                if (_updating) return;
                Host.Settings.HotkeysEnabled = _hotkeys.Checked;
                Host.Settings.Save();
                Host.SetHotkeysEnabled(_hotkeys.Checked);
            };
            _applyRgb.CheckedChanged += delegate
            {
                if (_updating) return;
                Host.Settings.ApplyRgbOnStart = _applyRgb.Checked;
                Host.Settings.Save();
            };
            _restoreFan.CheckedChanged += delegate
            {
                if (_updating) return;
                Host.Settings.RestoreFanOnStart = _restoreFan.Checked;
                Host.Settings.Save();
            };
            AddControl(togglesCard, 316);

            var actionsCard = new CardPanel();
            var actionsTitle = Theme.Title(Loc.T("Tools", "Сервис"));
            actionsTitle.Location = new Point(16, 14);
            actionsCard.Controls.Add(actionsTitle);

            var openLog = new FlatButton();
            openLog.Text = Loc.T("Open log", "Открыть журнал");
            openLog.Location = new Point(16, 48);
            openLog.Size = new Size(150, 36);
            openLog.Click += delegate { Host.OpenLog(); };
            actionsCard.Controls.Add(openLog);

            var openData = new FlatButton();
            openData.Text = Loc.T("Data folder", "Папка данных");
            openData.Location = new Point(174, 48);
            openData.Size = new Size(140, 36);
            openData.Click += delegate { Host.OpenDataFolder(); };
            actionsCard.Controls.Add(openData);

            var reset = new FlatButton();
            reset.Text = Loc.T("Reset settings", "Сбросить настройки");
            reset.Location = new Point(322, 48);
            reset.Size = new Size(170, 36);
            reset.Click += delegate { Host.ResetSettings(); };
            actionsCard.Controls.Add(reset);

            var exit = new FlatButton();
            exit.Text = Loc.T("Exit", "Выход");
            exit.Location = new Point(500, 48);
            exit.Size = new Size(110, 36);
            exit.Click += delegate { Host.ExitApp(); };
            actionsCard.Controls.Add(exit);
            AddControl(actionsCard, 100);

            var updateCard = new CardPanel();
            var updateTitle = Theme.Title(Loc.T("Updates", "Обновления"));
            updateTitle.Location = new Point(16, 14);
            updateCard.Controls.Add(updateTitle);

            _updateStatus = Theme.Caption("");
            _updateStatus.AutoSize = false;
            _updateStatus.Size = new Size(700, 34);
            _updateStatus.Location = new Point(16, 44);
            updateCard.Controls.Add(_updateStatus);
            Theme.BindWidth(updateCard, _updateStatus, 16, 16);

            _checkUpdates = new FlatButton();
            _checkUpdates.Text = Loc.T("Check for updates", "Проверить обновления");
            _checkUpdates.Size = new Size(190, 36);
            _checkUpdates.Location = new Point(16, 82);
            _checkUpdates.Click += delegate { Host.CheckForUpdates(true); };
            updateCard.Controls.Add(_checkUpdates);

            _installUpdate = new FlatButton();
            _installUpdate.Text = Loc.T("Download and install", "Скачать и установить");
            _installUpdate.Selected = true;
            _installUpdate.Size = new Size(200, 36);
            _installUpdate.Location = new Point(214, 82);
            _installUpdate.Visible = false;
            _installUpdate.Click += delegate { Host.InstallUpdate(); };
            updateCard.Controls.Add(_installUpdate);

            var releases = new FlatButton();
            releases.Text = Loc.T("GitHub releases", "Релизы на GitHub");
            releases.Size = new Size(170, 36);
            releases.Location = new Point(422, 82);
            releases.Click += delegate { UpdateService.OpenReleasesPage(); };
            updateCard.Controls.Add(releases);

            var autoLabel = Theme.MakeLabel(Loc.T("Check for updates automatically",
                "Проверять обновления автоматически"), 9.5f, FontStyle.Regular, Theme.Text);
            autoLabel.AutoSize = true;
            autoLabel.Location = new Point(16, 132);
            updateCard.Controls.Add(autoLabel);

            _autoUpdates = new ToggleSwitch();
            _autoUpdates.Location = new Point(660, 126);
            _autoUpdates.CheckedChanged += delegate
            {
                if (_updating) return;
                Host.SetAutoCheckUpdates(_autoUpdates.Checked);
            };
            updateCard.Controls.Add(_autoUpdates);
            updateCard.Resize += delegate
            {
                int x = updateCard.ClientSize.Width - _autoUpdates.Width - 16;
                if (x < 0) x = 0;
                _autoUpdates.Left = x;
            };
            AddControl(updateCard, 172);

            var aboutCard = new CardPanel();
            var aboutTitle = Theme.Title(Loc.T("About", "О программе"));
            aboutTitle.Location = new Point(16, 14);
            aboutCard.Controls.Add(aboutTitle);

            _about = Theme.Caption("");
            _about.AutoSize = false;
            _about.Size = new Size(700, 90);
            _about.Location = new Point(16, 46);
            aboutCard.Controls.Add(_about);
            Theme.BindWidth(aboutCard, _about, 16, 16);
            AddControl(aboutCard, 150);

            RefreshToggles();
        }

        private ToggleSwitch AddRow(CardPanel card, int index, string name, string description)
        {
            var row = new Panel();
            row.BackColor = Theme.Card;
            row.Location = new Point(16, 46 + index * 44);
            row.Size = new Size(700, 40);

            var label = Theme.MakeLabel(name, 9.5f, FontStyle.Regular, Theme.Text);
            label.Location = new Point(0, 1);
            row.Controls.Add(label);

            var desc = Theme.Caption(description);
            desc.Location = new Point(0, 20);
            row.Controls.Add(desc);

            var toggle = new ToggleSwitch();
            toggle.Location = new Point(660, 10);
            row.Controls.Add(toggle);

            card.Controls.Add(row);
            Theme.BindWidth(card, row, 16, 16);
            row.SizeChanged += delegate
            {
                int x = row.ClientSize.Width - toggle.Width;
                if (x < 0) x = 0;
                toggle.Left = x;
            };
            return toggle;
        }

        private void ChooseLanguage(string language)
        {
            if (Loc.Language == language) return;
            // Перестраиваем интерфейс после возврата из обработчика текущей страницы.
            Host.BeginInvoke((MethodInvoker)delegate { Host.SetLanguage(language); });
        }

        public void RefreshToggles()
        {
            _updating = true;
            try
            {
                Settings s = Host.Settings;
                _autostart.Checked = Autostart.IsEnabled();
                _minimize.Checked = s.MinimizeToTray;
                _trayTemps.Checked = s.ShowTempsInTray;
                _hotkeys.Checked = s.HotkeysEnabled;
                _applyRgb.Checked = s.ApplyRgbOnStart;
                _restoreFan.Checked = s.RestoreFanOnStart;
                _autoUpdates.Checked = s.AutoCheckUpdates;
                _langEnglish.Selected = !Loc.IsRussian;
                _langRussian.Selected = Loc.IsRussian;
            }
            finally
            {
                _updating = false;
            }
            UpdateAbout();
            RefreshUpdateState();
        }

        public void RefreshUpdateState()
        {
            if (_updateStatus == null || IsDisposed) return;
            UpdateInfo info = Host.AvailableUpdate;
            string status = Host.UpdateStatusText;
            if (string.IsNullOrEmpty(status))
                status = Loc.T("Installed version: ", "Установленная версия: ") + AppInfo.Version +
                    Loc.T(". Updates are downloaded only from the project's GitHub repository.",
                        ". Обновления загружаются только из GitHub-репозитория проекта.");
            _updateStatus.Text = status;
            _updateStatus.ForeColor = info != null ? Theme.Accent : Theme.Muted;
            _installUpdate.Visible = info != null;
            _installUpdate.Enabled = info != null;
            _installUpdate.Text = info != null
                ? Loc.T("Install ", "Установить ") + info.Version
                : Loc.T("Download and install", "Скачать и установить");
        }

        private void UpdateAbout()
        {
            _about.Text =
                AppInfo.Name + " " + AppInfo.Version + Loc.T(" — a lightweight replacement for GIGABYTE Control Center.\r\n",
                    " — лёгкая замена GIGABYTE Control Center.\r\n") +
                Loc.T("Model: ", "Модель: ") + ModelCatalog.DisplayName + " · " +
                Loc.T("interface: ", "интерфейс: ") + Host.WmiInstance + "\r\n" +
                "WMI: " + Loc.T(Host.HardwareConnected ? "connected" : "no connection", Host.HardwareConnected ? "подключено" : "нет связи") +
                " · " + Loc.T("keyboard RGB: ", "клавиатура RGB: ") + Loc.T(Host.RgbAvailable ? "connected" : "not found", Host.RgbAvailable ? "подключена" : "не найдена") +
                (Host.LightBarSupported
                    ? " · " + (Host.ProjectionLight ? Loc.T("projection light: ", "проекционная подсветка: ") : Loc.T("light bar: ", "планка: ")) +
                      Loc.T(Host.LightBarAvailable ? "connected" : "not found", Host.LightBarAvailable ? "подключена" : "не найдена")
                    : "") + "\r\n" +
                Loc.T("Works directly with ACPI WMI and HID, without GCC background services or Electra.",
                    "Работает напрямую с ACPI WMI и HID, без фоновых служб GCC и без Electra.");
        }

        public override void OnActivated()
        {
            RefreshToggles();
        }

        public override void UpdateSnapshot(Snapshot s)
        {
        }
    }
}
