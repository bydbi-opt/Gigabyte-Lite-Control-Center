using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.IO;
using System.Runtime.InteropServices;
using System.Threading;
using System.Threading.Tasks;
using System.Windows.Forms;

namespace GigabyteLite
{
    internal sealed class MainForm : Form
    {
        private const int WmHotkey = 0x0312;
        private const int WmPowerBroadcast = 0x0218;
        private const int PbtApmResumeSuspend = 0x07;
        private const int PbtApmResumeAutomatic = 0x12;
        private const int HotkeyBase = 0x4100;
        private const int HotkeyPower = 0x4110;
        private const uint ModAlt = 0x0001;
        private const uint ModControl = 0x0002;

        private Settings _settings;
        private readonly HardwareManager _hardware;
        private readonly KeyboardRgb _rgb = new KeyboardRgb();
        private readonly LightBarRgb _lightBar = new LightBarRgb();

        private Panel _sidebar;
        private Panel _content;
        private Panel _statusBar;
        private Label _statusLabel;
        private Panel _connDot;
        private Label _connLabel;
        private Label _versionLabel;
        private Label _modelLabel;
        private NavButton[] _navButtons;
        private AppPage[] _pages;
        private OverviewPage _overviewPage;
        private FansPage _fansPage;
        private SettingsPage _settingsPage;
        private RgbPage _rgbPage;

        private NotifyIcon _tray;
        private ContextMenuStrip _menu;
        private ToolStripMenuItem[] _fanMenuItems;
        private ToolStripMenuItem[] _powerMenuItems;
        private ToolStripMenuItem[] _chargeMenuItems;
        private Icon _appIcon;

        private bool _exiting;
        private bool _startHidden;
        private bool _trayHintShown;
        private bool _hotkeysRegistered;
        private int _actionBusy;
        private readonly object _actionQueueLock = new object();
        private Action _queuedAction;
        private string _queuedMessage;
        private Action _queuedAfterSuccess;
        private string _queuedWorkingMessage;
        private Action _queuedFailure;
        private int _pendingProfile = -1;
        private int _restoreBusy;
        private int _testBusy;
        private bool _ecLocked;
        private CpuProfileSet _cpuProfiles;
        private int _currentPage;
        private string _lastTrayText;
        private string _lastConnState;
        private UpdateInfo _updateInfo;
        private string _updateStatusText;
        private int _updateBusy;
        private bool _gccBlocked;
        private Panel _gccBanner;
        private Label _gccBannerLabel;
        private Button _gccBannerButton;
        private Button _gccDetailsButton;
        private ToolStripMenuItem _rgbOffMenuItem;
        private ToolStripMenuItem _settingsMenuItem;

        public Settings Settings { get { return _settings; } }
        public bool RgbAvailable { get { return _rgb.IsAvailable; } }
        public bool LightBarAvailable { get { return _lightBar.IsAvailable; } }
        public string WmiInstance { get { return _hardware.InstanceName ?? "—"; } }
        public bool HardwareConnected { get { return _hardware.HasHardware; } }
        public CpuProfileSet CpuProfiles { get { return _cpuProfiles; } }
        public bool EcLocked { get { return _ecLocked; } }
        public bool GccBlocked { get { return _gccBlocked; } }
        public int FanCount { get { return _hardware.FanCount; } }
        public int ExtraFanCount { get { return Math.Max(0, _hardware.FanCount - 2); } }
        public int PendingProfile { get { return Volatile.Read(ref _pendingProfile); } }
        public bool ProjectionLight { get { return ModelCatalog.Current != null && ModelCatalog.Current.HasProjectionLight; } }
        public bool LightBarSupported
        {
            get
            {
                return ModelCatalog.Current != null &&
                    (ModelCatalog.Current.HasLightBar || ModelCatalog.Current.HasProjectionLight);
            }
        }
        public UpdateInfo AvailableUpdate { get { return _updateInfo; } }
        public string UpdateStatusText { get { return _updateStatusText; } }
        public bool FeaturePassed(Feature feature) { return _settings.IsFeaturePassed(feature); }
        public FeatureState GetFeatureState(Feature feature) { return _settings.GetFeatureState(feature); }

        public MainForm(Settings settings, bool startHidden, bool gccBlocked)
        {
            _settings = settings;
            _startHidden = startHidden;
            _gccBlocked = gccBlocked;

            Text = "Gigabyte Lite";
            ClientSize = new Size(1080, 720);
            MinimumSize = new Size(1040, 660);
            StartPosition = FormStartPosition.CenterScreen;
            BackColor = Theme.Bg;
            ForeColor = Theme.Text;
            Font = Theme.FontNormal;
            AutoScaleMode = AutoScaleMode.Dpi;

            ShowIcon = true;
            try
            {
                _appIcon = AppIcon.Load();
                if (_appIcon != null) Icon = _appIcon;
            }
            catch { }

            _ecLocked = !HardwareProbe.Result;
            try
            {
                _cpuProfiles = CpuProfileData.Load(ModelCatalog.Current == null ? null : ModelCatalog.Current.Code,
                    SystemInfo.CpuName);
            }
            catch (Exception ex)
            {
                Log.Error("CPU profile load", ex);
            }

            _hardware = new HardwareManager();
            _hardware.Updated += OnHardwareUpdated;
            _hardware.ConnectionError += OnHardwareError;

            BuildSidebar();
            BuildContent();
            BuildStatusBar();
            BuildGccBanner();
            BuildTray();
            ApplyGccBlockToPages();

            Controls.Add(_content);
            Controls.Add(_sidebar);
            Controls.Add(_statusBar);
            Controls.Add(_gccBanner);

            LayoutSidebar();
            SwitchPage(Settings.Clamp(_settings.LastPage, 0, 5));
            SetConnectionState(Loc.T("Connecting…", "Подключение…"), Theme.Yellow);
            SetStatus(Loc.T("Ready. Gigabyte Lite communicates directly with the laptop controller.",
                "Готово. Gigabyte Lite работает напрямую с контроллером ноутбука."));
        }

        #region Построение интерфейса

        private void BuildSidebar()
        {
            _sidebar = new Panel();
            _sidebar.Dock = DockStyle.Left;
            _sidebar.Width = 214;
            _sidebar.BackColor = Theme.Sidebar;

            var logo = new Label();
            logo.Text = "GIGABYTE";
            logo.Font = new Font("Segoe UI Semibold", 17f, FontStyle.Regular);
            logo.ForeColor = Theme.Accent;
            logo.BackColor = Color.Transparent;
            logo.AutoSize = true;
            logo.Location = new Point(20, 18);
            _sidebar.Controls.Add(logo);

            var lite = new Label();
            lite.Text = "LITE";
            lite.Font = new Font("Segoe UI Semibold", 10.5f, FontStyle.Regular);
            lite.ForeColor = Theme.Text;
            lite.BackColor = Color.Transparent;
            lite.AutoSize = true;
            lite.Location = new Point(21, 50);
            _sidebar.Controls.Add(lite);

            _modelLabel = new Label();
            _modelLabel.Text = ModelCatalog.DisplayName;
            _modelLabel.Font = Theme.FontSmall;
            _modelLabel.ForeColor = Theme.Muted;
            _modelLabel.BackColor = Color.Transparent;
            _modelLabel.AutoSize = true;
            _modelLabel.Location = new Point(21, 74);
            _sidebar.Controls.Add(_modelLabel);

            var divider = new Panel();
            divider.BackColor = Theme.Border;
            divider.Location = new Point(20, 102);
            divider.Size = new Size(174, 1);
            _sidebar.Controls.Add(divider);

            string[] names = NavNames();
            _navButtons = new NavButton[names.Length];
            for (int i = 0; i < names.Length; i++)
            {
                var nav = new NavButton(names[i]);
                nav.Location = new Point(20, 118 + i * 46);
                nav.Size = new Size(174, 40);
                int index = i;
                nav.Click += delegate { SwitchPage(index); };
                _navButtons[i] = nav;
                _sidebar.Controls.Add(nav);
            }

            var bottomDivider = new Panel();
            bottomDivider.Name = "BottomDivider";
            bottomDivider.BackColor = Theme.Border;
            bottomDivider.Size = new Size(174, 1);
            _sidebar.Controls.Add(bottomDivider);

            _connDot = new Panel();
            _connDot.Size = new Size(8, 8);
            _connDot.BackColor = Theme.Yellow;
            _sidebar.Controls.Add(_connDot);

            _connLabel = new Label();
            _connLabel.Text = Loc.T("Connecting…", "Подключение…");
            _connLabel.Font = Theme.FontSmall;
            _connLabel.ForeColor = Theme.Muted;
            _connLabel.BackColor = Color.Transparent;
            _connLabel.AutoSize = true;
            _sidebar.Controls.Add(_connLabel);

            _versionLabel = new Label();
            _versionLabel.Text = AppInfo.Version + Loc.T(" · no GCC services", " · без служб GCC");
            _versionLabel.Font = new Font("Segoe UI", 7.75f, FontStyle.Regular);
            _versionLabel.ForeColor = Color.FromArgb(105, 114, 133);
            _versionLabel.BackColor = Color.Transparent;
            _versionLabel.AutoSize = true;
            _sidebar.Controls.Add(_versionLabel);

            _sidebar.Resize += delegate { LayoutSidebar(); };
        }

        private static string[] NavNames()
        {
            return new[]
            {
                Loc.T("Overview", "Обзор"),
                Loc.T("Fans", "Вентиляторы"),
                Loc.T("Power", "Питание"),
                Loc.T("Battery", "Батарея"),
                Loc.T("Lighting", "Подсветка"),
                Loc.T("Settings", "Настройки")
            };
        }

        private void UpdateSidebarTexts()
        {
            if (_navButtons == null) return;
            string[] names = NavNames();
            for (int i = 0; i < _navButtons.Length && i < names.Length; i++)
            {
                _navButtons[i].Text = names[i];
                _navButtons[i].Invalidate();
            }
            if (_versionLabel != null)
                _versionLabel.Text = AppInfo.Version + Loc.T(" · no GCC services", " · без служб GCC");
            if (_modelLabel != null)
                _modelLabel.Text = ModelCatalog.DisplayName;
        }

        private void LayoutSidebar()
        {
            if (_sidebar == null || _connDot == null) return;
            int h = _sidebar.Height;
            Control divider = _sidebar.Controls["BottomDivider"];
            if (divider != null) divider.Location = new Point(20, h - 106);
            _connDot.Location = new Point(22, h - 78);
            _connLabel.Location = new Point(38, h - 83);
            _versionLabel.Location = new Point(22, h - 54);
        }

        private void BuildContent()
        {
            _content = new Panel();
            _content.Dock = DockStyle.Fill;
            _content.BackColor = Theme.Bg;

            RebuildPages();
        }

        private void RebuildPages()
        {
            if (_pages != null)
            {
                foreach (AppPage page in _pages)
                {
                    _content.Controls.Remove(page);
                    page.Dispose();
                }
            }

            _overviewPage = new OverviewPage(this);
            _fansPage = new FansPage(this);
            var powerPage = new PowerPage(this);
            var batteryPage = new BatteryPage(this);
            _rgbPage = new RgbPage(this);
            _settingsPage = new SettingsPage(this);

            _pages = new AppPage[] { _overviewPage, _fansPage, powerPage, batteryPage, _rgbPage, _settingsPage };
            foreach (AppPage page in _pages)
            {
                page.Visible = false;
                _content.Controls.Add(page);
            }
        }

        private void BuildStatusBar()
        {
            _statusBar = new Panel();
            _statusBar.Dock = DockStyle.Bottom;
            _statusBar.Height = 30;
            _statusBar.BackColor = Theme.Sidebar;
            _statusBar.Paint += delegate(object sender, PaintEventArgs e)
            {
                using (var pen = new Pen(Theme.Border))
                    e.Graphics.DrawLine(pen, 0, 0, _statusBar.Width, 0);
            };

            _statusLabel = new Label();
            _statusLabel.Dock = DockStyle.Fill;
            _statusLabel.TextAlign = ContentAlignment.MiddleLeft;
            _statusLabel.Padding = new Padding(14, 0, 14, 0);
            _statusLabel.Font = Theme.FontSmall;
            _statusLabel.ForeColor = Theme.Muted;
            _statusLabel.BackColor = Color.Transparent;
            _statusLabel.AutoEllipsis = true;
            _statusBar.Controls.Add(_statusLabel);
        }

        /// <summary>
        /// Постоянный баннер на время, пока активен GCC. Управление
        /// заблокировано, но телеметрия продолжает обновляться.
        /// </summary>
        private void BuildGccBanner()
        {
            _gccBanner = new Panel();
            _gccBanner.Dock = DockStyle.Top;
            _gccBanner.Height = 48;
            _gccBanner.BackColor = Color.FromArgb(54, 27, 31);
            _gccBanner.Visible = _gccBlocked;

            _gccBannerLabel = new Label();
            _gccBannerLabel.Dock = DockStyle.Fill;
            _gccBannerLabel.TextAlign = ContentAlignment.MiddleLeft;
            _gccBannerLabel.Padding = new Padding(18, 0, 8, 0);
            _gccBannerLabel.Font = new Font("Segoe UI Semibold", 9.25f, FontStyle.Regular);
            _gccBannerLabel.ForeColor = Color.FromArgb(255, 168, 176);
            _gccBannerLabel.BackColor = Color.Transparent;
            _gccBanner.Controls.Add(_gccBannerLabel);

            _gccDetailsButton = new Button();
            _gccDetailsButton.Dock = DockStyle.Right;
            _gccDetailsButton.Width = 110;
            _gccDetailsButton.FlatStyle = FlatStyle.Flat;
            _gccDetailsButton.FlatAppearance.BorderSize = 1;
            _gccDetailsButton.FlatAppearance.BorderColor = Color.FromArgb(120, 62, 68);
            _gccDetailsButton.BackColor = Color.FromArgb(68, 33, 38);
            _gccDetailsButton.ForeColor = Color.White;
            _gccDetailsButton.Font = new Font("Segoe UI Semibold", 9f, FontStyle.Regular);
            _gccDetailsButton.Cursor = Cursors.Hand;
            _gccDetailsButton.Click += delegate { ShowGccDetails(); };
            _gccBanner.Controls.Add(_gccDetailsButton);

            _gccBannerButton = new Button();
            _gccBannerButton.Dock = DockStyle.Right;
            _gccBannerButton.Width = 168;
            _gccBannerButton.FlatStyle = FlatStyle.Flat;
            _gccBannerButton.FlatAppearance.BorderSize = 1;
            _gccBannerButton.FlatAppearance.BorderColor = Color.FromArgb(120, 62, 68);
            _gccBannerButton.BackColor = Color.FromArgb(84, 38, 44);
            _gccBannerButton.ForeColor = Color.White;
            _gccBannerButton.Font = new Font("Segoe UI Semibold", 9f, FontStyle.Regular);
            _gccBannerButton.Cursor = Cursors.Hand;
            _gccBannerButton.Click += delegate { EnsureGccUnblocked(); };
            _gccBanner.Controls.Add(_gccBannerButton);

            UpdateGccBannerText();
        }

        private void UpdateGccBannerText()
        {
            if (_gccBannerLabel != null)
                _gccBannerLabel.Text = Loc.T(
                    "GCC is active. Control is blocked. Disable GCC first.",
                    "GCC активен. Управление заблокировано. Сначала отключите GCC.");
            if (_gccBannerButton != null)
                _gccBannerButton.Text = Loc.T("Disable GCC…", "Отключить GCC…");
            if (_gccDetailsButton != null)
                _gccDetailsButton.Text = Loc.T("Details", "Подробнее");
        }

        private void ShowGccDetails()
        {
            List<GccEvidence> evidence = GccManager.DetectActive();
            var lines = new List<string>();
            foreach (GccEvidence item in evidence)
                lines.Add("• " + item.ToString());
            string text = Loc.T(
                "GIGABYTE Control Center services, tasks, autostart entries, processes or shortcuts are active. " +
                "While GCC is active, Gigabyte Lite blocks every write command: profiles, fans, power limits, " +
                "battery charge limit, MUX and lighting. Read-only telemetry keeps working.\r\n\r\n" +
                "Files and drivers of GCC are not touched. Use “Disable GCC” to stop its services and autostart " +
                "with a backup in state.json, or close GCC and restart Gigabyte Lite.",
                "Службы, задачи, автозапуск, процессы или ярлыки официального GCC активны. Пока GCC активен, " +
                "Gigabyte Lite блокирует все команды записи: профили, вентиляторы, лимиты мощности, лимит " +
                "зарядки, MUX и подсветку. Просмотр телеметрии продолжает работать.\r\n\r\n" +
                "Файлы и драйверы GCC не изменяются. Нажмите «Отключить GCC», чтобы остановить его службы и " +
                "автозапуск с резервной копией в state.json, либо закройте GCC и перезапустите Gigabyte Lite.");
            if (lines.Count > 0)
                text += "\r\n\r\n" + Loc.T("Detected:", "Найдено:") + "\r\n" + string.Join("\r\n", lines.ToArray());
            text += "\r\n\r\n" + Loc.T("Log: ", "Журнал: ") + GccManager.RuntimeLogPath;
            MessageBox.Show(this, text, Loc.T("GCC is active", "GCC активен"),
                MessageBoxButtons.OK, MessageBoxIcon.Information);
        }

        private void ApplyGccBlockToPages()
        {
            if (_pages == null) return;
            foreach (AppPage page in _pages)
            {
                // Настройки не управляют железом: язык, журнал и обновления
                // должны оставаться доступными, пока GCC блокирует запись.
                if (page is SettingsPage) continue;
                try { page.SetGccBlocked(_gccBlocked); }
                catch (Exception ex) { Log.Error("GCC page block", ex); }
            }
        }

        private void BuildTray()
        {
            Icon icon = _appIcon;
            if (icon == null) icon = SystemIcons.Application;

            _tray = new NotifyIcon();
            _tray.Icon = icon;
            _tray.Text = "Gigabyte Lite";
            _tray.Visible = true;
            _tray.DoubleClick += delegate { ShowFromTray(); };
            _tray.BalloonTipClicked += delegate { ShowFromTray(); };

            BuildTrayMenu();
        }

        private void BuildTrayMenu()
        {
            var menu = new ContextMenuStrip();
            menu.Font = new Font("Segoe UI", 9f, FontStyle.Regular);
            menu.BackColor = Theme.Card;
            menu.ForeColor = Theme.Text;
            menu.ShowImageMargin = false;
            menu.ShowCheckMargin = true;
            menu.Padding = new Padding(2);
            menu.Renderer = new DarkMenuRenderer();

            var open = new ToolStripMenuItem(Loc.T("Open Gigabyte Lite", "Открыть Gigabyte Lite"));
            open.Font = new Font("Segoe UI Semibold", 9f, FontStyle.Regular);
            open.Click += delegate { ShowFromTray(); };
            menu.Items.Add(open);
            menu.Items.Add(new ToolStripSeparator());

            var fanRoot = new ToolStripMenuItem(Loc.T("Cooling", "Охлаждение"));
            string[] fanNames =
            {
                Loc.T("Normal", "Обычный"),
                Loc.T("Quiet", "Тихий"),
                Loc.T("Gaming", "Игровой"),
                Loc.T("Turbo", "Турбо")
            };
            _fanMenuItems = new ToolStripMenuItem[fanNames.Length];
            for (int i = 0; i < fanNames.Length; i++)
            {
                var item = new ToolStripMenuItem(fanNames[i]);
                item.ShortcutKeyDisplayString = "Ctrl+Alt+" + (i + 1);
                int preset = i;
                item.Click += delegate { ApplyFanPreset((FanPreset)preset); };
                _fanMenuItems[i] = item;
                fanRoot.DropDownItems.Add(item);
            }
            menu.Items.Add(fanRoot);

            var powerRoot = new ToolStripMenuItem(Loc.T("Power", "Питание"));
            _powerMenuItems = new ToolStripMenuItem[3];
            for (int i = 0; i < 3; i++)
            {
                var item = new ToolStripMenuItem(PowerPlan.Name(i));
                int mode = i;
                item.Click += delegate { ApplyPowerMode(mode); };
                _powerMenuItems[i] = item;
                powerRoot.DropDownItems.Add(item);
            }
            menu.Items.Add(powerRoot);

            var chargeRoot = new ToolStripMenuItem(Loc.T("Charge limit", "Лимит заряда"));
            int[] limits = { 60, 80, 100 };
            _chargeMenuItems = new ToolStripMenuItem[limits.Length];
            for (int i = 0; i < limits.Length; i++)
            {
                var item = new ToolStripMenuItem(limits[i] + "%");
                int limit = limits[i];
                item.Click += delegate { ApplyChargeLimit(limit); };
                _chargeMenuItems[i] = item;
                chargeRoot.DropDownItems.Add(item);
            }
            menu.Items.Add(chargeRoot);

            menu.Items.Add(new ToolStripSeparator());

            var rgbOff = new ToolStripMenuItem(Loc.T("Turn off all lighting", "Выключить всю подсветку"));
            rgbOff.Click += delegate { TurnOffAllRgb(); };
            _rgbOffMenuItem = rgbOff;
            menu.Items.Add(rgbOff);

            var settingsItem = new ToolStripMenuItem(Loc.T("Settings…", "Настройки…"));
            settingsItem.Click += delegate { ShowPage(5); };
            _settingsMenuItem = settingsItem;
            menu.Items.Add(settingsItem);

            menu.Items.Add(new ToolStripSeparator());

            var exit = new ToolStripMenuItem(Loc.T("Exit", "Выход"));
            exit.Click += delegate { ExitApp(); };
            menu.Items.Add(exit);

            menu.Opening += delegate { UpdateMenuChecks(); };

            ContextMenuStrip old = null;
            if (_tray != null)
            {
                old = _tray.ContextMenuStrip;
                _tray.ContextMenuStrip = menu;
            }
            _menu = menu;
            if (old != null && old != menu)
            {
                try { old.Dispose(); } catch { }
            }
        }

        #endregion

        #region Навигация и состояние

        public void SwitchPage(int index)
        {
            if (_pages == null || index < 0 || index >= _pages.Length) return;
            _currentPage = index;
            for (int i = 0; i < _pages.Length; i++)
            {
                _pages[i].Visible = i == index;
                _navButtons[i].Selected = i == index;
            }
            _pages[index].OnActivated();
            _settings.LastPage = index;
            _settings.Save();
        }

        public void ShowPage(int index)
        {
            SwitchPage(index);
            ShowFromTray();
        }

        public void ShowFromTray()
        {
            if (IsDisposed) return;
            Show();
            if (WindowState == FormWindowState.Minimized) WindowState = FormWindowState.Normal;
            Activate();
            BringToFront();
        }

        public void SetLanguage(string language)
        {
            string normalized = string.Equals(language, Loc.Russian, StringComparison.OrdinalIgnoreCase)
                ? Loc.Russian
                : Loc.English;
            _settings.Language = normalized;
            _settings.Save();

            if (Loc.Language == normalized) return;
            Loc.Set(normalized);
            ApplyLanguage();
        }

        private void ApplyLanguage()
        {
            int page = _currentPage;
            _lastConnState = null;
            UpdateSidebarTexts();
            UpdateGccBannerText();
            BuildTrayMenu();
            RebuildPages();
            ApplyGccBlockToPages();
            SwitchPage(Settings.Clamp(page, 0, 5));

            Snapshot last = _hardware.Last;
            if (last != null) ApplySnapshot(last);
            else SetConnectionState(Loc.T("Connecting…", "Подключение…"), Theme.Yellow);

            SetStatus(Loc.T("Interface language: English.", "Язык интерфейса: русский."));
        }

        public void SetStatus(string text)
        {
            if (IsDisposed) return;
            if (InvokeRequired)
            {
                try { BeginInvoke((MethodInvoker)delegate { SetStatus(text); }); } catch { }
                return;
            }
            _statusLabel.Text = text ?? "";
        }

        private void SetConnectionState(string text, Color color)
        {
            if (IsDisposed) return;
            if (InvokeRequired)
            {
                try { BeginInvoke((MethodInvoker)delegate { SetConnectionState(text, color); }); } catch { }
                return;
            }
            if (_lastConnState == text) return;
            _lastConnState = text;
            _connDot.BackColor = color;
            _connLabel.Text = text;
            _connLabel.ForeColor = color == Theme.Green ? Theme.Muted : color;
        }

        private void OnHardwareUpdated(object sender, Snapshot snapshot)
        {
            if (IsDisposed) return;
            try
            {
                BeginInvoke((MethodInvoker)delegate { ApplySnapshot(snapshot); });
            }
            catch { }
        }

        private void OnHardwareError(object sender, string message)
        {
            if (IsDisposed) return;
            try
            {
                BeginInvoke((MethodInvoker)delegate
                {
                    SetConnectionState(Loc.T("No connection", "Нет связи"), Theme.Red);
                    SetStatus(Loc.T("Hardware error: ", "Ошибка оборудования: ") + message);
                });
            }
            catch { }
        }

        private void ApplySnapshot(Snapshot s)
        {
            if (IsDisposed) return;
            SetConnectionState(s.HardwareOk ? Loc.T("Connected", "Подключено") : Loc.T("No connection", "Нет связи"),
                s.HardwareOk ? Theme.Green : Theme.Red);

            foreach (AppPage page in _pages)
            {
                try { page.UpdateSnapshot(s); } catch (Exception ex) { Log.Error("Page update", ex); }
            }
            UpdateTrayText(s);
        }

        private void UpdateTrayText(Snapshot s)
        {
            if (_tray == null) return;
            string text = "Gigabyte Lite";
            if (_settings.ShowTempsInTray && s.HardwareOk)
            {
                text = "CPU " + (s.CpuTemp >= 0 ? s.CpuTemp + "°C" : "—") +
                       " · GPU " + (s.GpuTemp >= 0 ? s.GpuTemp + "°C" : "—") +
                       " · " + s.Fan1Rpm + "/" + s.Fan2Rpm + " " + Loc.T("rpm", "об/мин");
                if (text.Length > 63) text = text.Substring(0, 63);
            }
            if (text != _lastTrayText)
            {
                _lastTrayText = text;
                try { _tray.Text = text; } catch { }
            }
        }

        private void UpdateMenuChecks()
        {
            Snapshot s = _hardware.Last;
            FanPreset preset = s != null && s.HardwareOk ? s.DetectPreset() : FanPreset.Normal;
            for (int i = 0; i < _fanMenuItems.Length; i++)
            {
                _fanMenuItems[i].Checked = (int)preset == i;
                _fanMenuItems[i].Enabled = !_gccBlocked;
            }

            int power = PowerPlan.Get();
            for (int i = 0; i < _powerMenuItems.Length; i++)
            {
                _powerMenuItems[i].Checked = power == i;
                _powerMenuItems[i].Enabled = !_gccBlocked;
            }

            int limit = s != null && s.HardwareOk ? s.ChargeLimit : _settings.ChargeLimit;
            int[] limits = { 60, 80, 100 };
            for (int i = 0; i < _chargeMenuItems.Length; i++)
            {
                _chargeMenuItems[i].Checked = limits[i] == limit;
                _chargeMenuItems[i].Enabled = !_gccBlocked;
            }

            if (_rgbOffMenuItem != null) _rgbOffMenuItem.Enabled = !_gccBlocked;
        }

        #endregion

        #region Действия с оборудованием

        /// <summary>
        /// Показывает блокирующий диалог GCC и пытается отключить GCC по
        /// выбору пользователя. Возвращает true, если управление разрешено.
        /// </summary>
        public bool EnsureGccUnblocked()
        {
            if (!_gccBlocked) return true;
            if (IsDisposed) return false;

            while (true)
            {
                List<GccEvidence> evidence = GccManager.DetectActive();
                if (evidence.Count == 0)
                {
                    ClearGccBlock();
                    SetStatus(Loc.T("GCC is no longer active. Control unlocked.",
                        "GCC больше не активен. Управление разблокировано."));
                    return true;
                }

                GccBlockDecision decision = GccBlockDialog.Show(this, evidence);
                if (decision == GccBlockDecision.Exit)
                {
                    try { BeginInvoke((MethodInvoker)delegate { ExitApp(); }); } catch { }
                    return false;
                }
                if (decision == GccBlockDecision.Leave)
                {
                    GccManager.SetUserPreference("left_as_is", true);
                    GccManager.LogRuntime("user left GCC active from main window");
                    SetStatus(Loc.T("GCC is active. Control remains blocked.",
                        "GCC активен. Управление остаётся заблокированным."));
                    return false;
                }

                Exception error = GccProgressDialog.Run(this,
                    Loc.T("Disabling GCC…", "Отключение GCC…"),
                    delegate(Action<string> report)
                    {
                        string disableError;
                        if (!GccManager.Disable(report, out disableError))
                            throw new InvalidOperationException(disableError ??
                                Loc.T("Could not disable GCC.", "Не удалось отключить GCC."));
                    });

                if (error == null)
                {
                    GccManager.SetUserPreference("disabled", false);
                    GccManager.LogRuntime("GCC disabled from main window; control unlocked");
                    ClearGccBlock();
                    SetStatus(Loc.T("GCC disabled. Control unlocked.",
                        "GCC отключён. Управление разблокировано."));
                    ReapplyActiveProfile();
                    return true;
                }

                GccManager.LogRuntime("disable from main window failed: " + error.Message);
                GccErrorDecision action = GccErrorDialog.Show(this, error.Message);
                if (action == GccErrorDecision.Retry) continue;
                if (action == GccErrorDecision.OpenLog)
                {
                    try { Process.Start("notepad.exe", "\"" + GccManager.RuntimeLogPath + "\""); } catch { }
                    continue;
                }
                return false;
            }
        }

        private void ClearGccBlock()
        {
            _gccBlocked = false;
            if (_gccBanner != null) _gccBanner.Visible = false;
            ApplyGccBlockToPages();
            SetHotkeysEnabled(_settings.HotkeysEnabled && !_gccBlocked);
            try
            {
                GccState state = GccManager.LoadState();
                if (state.GccBlocked)
                {
                    state.GccBlocked = false;
                    GccManager.SaveState(state);
                }
            }
            catch (Exception ex) { Log.Error("GCC state update", ex); }
        }

        private void ReapplyActiveProfile()
        {
            if (_settings == null) return;
            if (!_settings.IsFeaturePassed(Feature.Fans)) return;
            int index = _settings.ActiveProfile;
            if (index < 1) return;
            try { ApplyProfile(index); }
            catch (Exception ex) { Log.Error("Reapply profile after GCC", ex); }
        }

        private bool RequireFeature(Feature feature)
        {
            if (_ecLocked)
            {
                MessageBox.Show(this,
                    Loc.T("Could not communicate with the controller. Control functions are blocked. Restart the laptop.",
                        "Не удалось связаться с контроллером. Функции управления заблокированы. Перезагрузите ноутбук."),
                    "Gigabyte Lite", MessageBoxButtons.OK, MessageBoxIcon.Error);
                return false;
            }

            if (!EnsureGccUnblocked()) return false;

            FeatureState state = _settings.GetFeatureState(feature);
            if (state == FeatureState.Passed) return true;

            MessageBox.Show(this,
                FeatureCatalog.Name(feature) + "\r\n\r\n" + FeatureCatalog.GateMessage(feature, state),
                "Gigabyte Lite", MessageBoxButtons.OK,
                state == FeatureState.Failed ? MessageBoxIcon.Stop : MessageBoxIcon.Information);
            return false;
        }

        public void RunFeatureTest(Feature feature)
        {
            if (Interlocked.CompareExchange(ref _testBusy, 1, 0) != 0)
            {
                SetStatus(Loc.T("Wait for the current operation to finish…", "Дождитесь завершения текущей операции…"));
                return;
            }

            try
            {
                if (!EnsureGccUnblocked()) return;
                if (_ecLocked)
                {
                    RequireFeature(feature);
                    return;
                }
                if (_settings.IsFeatureFailed(feature))
                {
                    RequireFeature(feature);
                    return;
                }
                if (_settings.IsFeaturePassed(feature))
                {
                    SetStatus(Loc.T("This function has already passed its test.", "Эта функция уже прошла тест."));
                    return;
                }

                _hardware.Pause();
                TestReport report;
                try
                {
                    report = HardwareTestRunner.RunSingle(this, _settings, feature);
                }
                finally
                {
                    _hardware.Resume();
                }

                RefreshFeatureGates();
                if (report != null) FirstRunDialogs.ShowTestReport(this, report);
            }
            finally
            {
                Interlocked.Exchange(ref _testBusy, 0);
            }
        }

        private void RefreshFeatureGates()
        {
            if (_pages == null) return;
            foreach (AppPage page in _pages)
            {
                try { page.RefreshFeatureGates(); }
                catch (Exception ex) { Log.Error("Feature gate refresh", ex); }
            }
        }

        /// <summary>
        /// Применяет готовый профиль: вентиляторы + режим питания Windows +
        /// (по возможности) PL1/PL2 конкретной модели.
        /// </summary>
        public void ApplyProfile(int index)
        {
            if (!RequireFeature(Feature.Fans)) return;

            ProfileDefinition[] profiles = ProfileCatalog.Build(_cpuProfiles);
            ProfileDefinition profile = null;
            foreach (ProfileDefinition p in profiles)
                if (p.Index == index) profile = p;
            if (profile == null) return;

            // Последний выбранный профиль важнее всех предыдущих: если
            // пользователь быстро щёлкает по карточкам, применится последний.
            Interlocked.Exchange(ref _pendingProfile, profile.Index);

            string plError = null;
            RunBackground(delegate
            {
                _hardware.ApplyFanPreset(profile.Fan, _settings.FanFixedPercent,
                    _settings.CurveTemps, _settings.CurveDuties);
                PowerPlan.Set(profile.PowerMode);
                if (profile.Limit != null)
                {
                    CpuPowerLimit.TryApply(profile.Limit, out plError);
                }
            },
            Loc.T("Profile applied: ", "Профиль применён: ") + profile.Name,
            delegate
            {
                Interlocked.CompareExchange(ref _pendingProfile, -1, profile.Index);
                _settings.ActiveProfile = profile.Index;
                _settings.FanMode = (int)profile.Fan;
                _settings.PowerMode = profile.PowerMode;
                if (profile.Limit != null)
                {
                    _settings.Pl1Target = profile.Limit.Pl1;
                    _settings.Pl2Target = profile.Limit.Pl2;
                }
                _settings.Save();
                if (!string.IsNullOrEmpty(plError))
                    SetStatus(Loc.T("Profile applied, but PL1/PL2 were not changed: ",
                        "Профиль применён, но PL1/PL2 не изменены: ") + plError);
            },
            Loc.T("Applying profile: ", "Применение профиля: ") + profile.Name,
            delegate { Interlocked.CompareExchange(ref _pendingProfile, -1, profile.Index); });
        }

        private void RunBackground(Action action, string successMessage, Action afterSuccess)
        {
            RunBackground(action, successMessage, afterSuccess, null, null);
        }

        private void RunBackground(Action action, string successMessage, Action afterSuccess,
            string workingMessage, Action onFailure)
        {
            lock (_actionQueueLock)
            {
                if (Interlocked.CompareExchange(ref _actionBusy, 1, 0) != 0)
                {
                    // Не теряем нажатие: запоминаем последнюю операцию и
                    // выполняем её сразу после текущей.
                    _queuedAction = action;
                    _queuedMessage = successMessage;
                    _queuedAfterSuccess = afterSuccess;
                    _queuedWorkingMessage = workingMessage;
                    _queuedFailure = onFailure;
                    SetStatus(workingMessage ?? Loc.T(
                        "Waiting for the current operation to finish…",
                        "Ожидание завершения текущей операции…"));
                    return;
                }
            }
            StartBackground(action, successMessage, afterSuccess, workingMessage, onFailure);
        }

        private void StartBackground(Action action, string successMessage, Action afterSuccess,
            string workingMessage, Action onFailure)
        {
            SetStatus(workingMessage ?? Loc.T("Working…", "Выполняется…"));
            Task.Factory.StartNew(delegate
            {
                Exception failure = null;
                try
                {
                    action();
                }
                catch (Exception ex)
                {
                    failure = ex;
                    Log.Error(successMessage, ex);
                }

                if (!IsDisposed)
                {
                    try
                    {
                        BeginInvoke((MethodInvoker)delegate
                        {
                            if (failure != null)
                            {
                                if (onFailure != null)
                                {
                                    try { onFailure(); } catch { }
                                }
                                SetStatus(Loc.T("Error: ", "Ошибка: ") + failure.Message);
                                MessageBox.Show(this, failure.Message, "Gigabyte Lite",
                                    MessageBoxButtons.OK, MessageBoxIcon.Warning);
                            }
                            else
                            {
                                try
                                {
                                    if (afterSuccess != null) afterSuccess();
                                }
                                catch (Exception ex)
                                {
                                    Log.Error("After action", ex);
                                }
                                SetStatus(successMessage);
                                _hardware.RefreshNow();
                            }
                        });
                    }
                    catch { }
                }

                // Следующая операция из очереди. _actionBusy остаётся
                // занятым, чтобы между операциями не проскочил новый клик.
                Action nextAction = null;
                string nextMessage = null;
                Action nextAfterSuccess = null;
                string nextWorkingMessage = null;
                Action nextFailure = null;
                lock (_actionQueueLock)
                {
                    if (_queuedAction != null)
                    {
                        nextAction = _queuedAction;
                        nextMessage = _queuedMessage;
                        nextAfterSuccess = _queuedAfterSuccess;
                        nextWorkingMessage = _queuedWorkingMessage;
                        nextFailure = _queuedFailure;
                        _queuedAction = null;
                        _queuedMessage = null;
                        _queuedAfterSuccess = null;
                        _queuedWorkingMessage = null;
                        _queuedFailure = null;
                    }
                    else
                    {
                        Interlocked.Exchange(ref _actionBusy, 0);
                    }
                }

                if (nextAction != null)
                {
                    try
                    {
                        BeginInvoke((MethodInvoker)delegate
                        {
                            StartBackground(nextAction, nextMessage, nextAfterSuccess,
                                nextWorkingMessage, nextFailure);
                        });
                    }
                    catch
                    {
                        Interlocked.Exchange(ref _actionBusy, 0);
                    }
                }
            });
        }

        public void ApplyFanPreset(FanPreset preset)
        {
            if (!RequireFeature(Feature.Fans)) return;
            if (preset == FanPreset.Fixed)
            {
                ApplyFanFixed(_settings.FanFixedPercent);
                return;
            }
            if (preset == FanPreset.Curve)
            {
                ApplyFanCurve(_settings.CurveTemps, _settings.CurveDuties);
                return;
            }
            string name = HardwareManager.PresetName(preset);
            RunBackground(delegate { _hardware.ApplyFanPreset(preset, 0, null, null); },
                Loc.T("Cooling profile: ", "Профиль охлаждения: ") + name,
                delegate
                {
                    _settings.FanMode = (int)preset;
                    _settings.Save();
                });
        }

        public void ApplyFanFixed(int percent)
        {
            if (!RequireFeature(Feature.Fans)) return;
            percent = Settings.Clamp(percent, 25, 100);
            RunBackground(delegate { _hardware.ApplyFanPreset(FanPreset.Fixed, percent, null, null); },
                Loc.T("Fixed fan speed: ", "Фиксированные обороты: ") + percent + "%",
                delegate
                {
                    _settings.FanMode = (int)FanPreset.Fixed;
                    _settings.FanFixedPercent = percent;
                    _settings.Save();
                });
        }

        public void ApplyFanCurve(int[] temps, int[] duties)
        {
            if (!RequireFeature(Feature.Fans)) return;
            if (temps == null || duties == null || temps.Length != 15 || duties.Length != 15)
            {
                MessageBox.Show(this, Loc.T("The curve must contain 15 points.", "Кривая должна содержать 15 точек."),
                    "Gigabyte Lite", MessageBoxButtons.OK, MessageBoxIcon.Warning);
                return;
            }
            int[] t = (int[])temps.Clone();
            int[] d = (int[])duties.Clone();
            try
            {
                HardwareManager.ValidateCurve(t, d);
            }
            catch (ArgumentException ex)
            {
                MessageBox.Show(this, ex.Message, "Gigabyte Lite", MessageBoxButtons.OK, MessageBoxIcon.Warning);
                return;
            }
            RunBackground(delegate { _hardware.ApplyFanPreset(FanPreset.Curve, 0, t, d); },
                Loc.T("Custom curve applied", "Пользовательская кривая применена"),
                delegate
                {
                    _settings.FanMode = (int)FanPreset.Curve;
                    _settings.CurveTemps = t;
                    _settings.CurveDuties = d;
                    _settings.Save();
                });
        }

        public void ReadCurrentCurve(FanCurveEditor editor)
        {
            RunBackground(delegate
            {
                int[] temps;
                int[] duties;
                _hardware.ReadCurve(out temps, out duties);
                try
                {
                    BeginInvoke((MethodInvoker)delegate { editor.SetCurve(temps, duties); });
                }
                catch { }
            }, Loc.T("Curve read from the controller", "Кривая считана из контроллера"), null);
        }

        public void ApplyPowerMode(int mode)
        {
            if (!EnsureGccUnblocked()) return;
            mode = Settings.Clamp(mode, 0, 2);
            RunBackground(delegate { PowerPlan.Set(mode); },
                Loc.T("Power mode: ", "Режим питания: ") + PowerPlan.Name(mode),
                delegate
                {
                    _settings.PowerMode = mode;
                    _settings.Save();
                });
        }

        public void ApplyChargeLimit(int limit)
        {
            if (!RequireFeature(Feature.Battery)) return;
            if (limit != 60 && limit != 80 && limit != 100) return;
            RunBackground(delegate { _hardware.SetChargeLimit(limit); },
                Loc.T("Charge limit: ", "Лимит заряда: ") + limit + "%",
                delegate
                {
                    _settings.ChargeLimit = limit;
                    _settings.Save();
                });
        }

        public void ApplyMux(bool discrete)
        {
            if (!RequireFeature(Feature.Mux)) return;
            if (MessageBox.Show(this,
                Loc.T("Switching the graphics mode changes the display output and takes effect after a reboot.\r\n\r\nContinue?",
                    "Переключение режима графики меняет вывод изображения и вступает в силу после перезагрузки.\r\n\r\nПродолжить?"),
                "MUX Switch", MessageBoxButtons.YesNo, MessageBoxIcon.Question) != DialogResult.Yes)
                return;

            RunBackground(delegate { _hardware.SetMux(discrete); },
                Loc.T("Graphics mode changed. Reboot the laptop.", "Режим графики изменён. Перезагрузите ноутбук."),
                delegate
                {
                    if (MessageBox.Show(this, Loc.T("Reboot the laptop now?", "Перезагрузить ноутбук сейчас?"), "Gigabyte Lite",
                        MessageBoxButtons.YesNo, MessageBoxIcon.Question) == DialogResult.Yes)
                    {
                        try
                        {
                            Process.Start("shutdown", "/r /t 10 /c \"" +
                                Loc.T("Graphics mode change in Gigabyte Lite", "Смена режима MUX в Gigabyte Lite") + "\"");
                        }
                        catch (Exception ex) { Log.Error("Reboot", ex); }
                    }
                });
        }

        public void ApplyRgb()
        {
            if (!RequireFeature(Feature.Lighting)) return;
            _settings.KeyboardRgbEnabled = true;
            _settings.Save();
            Settings copy = BuildRgbSettings();
            RunBackground(delegate
            {
                if (!_rgb.ApplyFromSettings(copy))
                    throw new InvalidOperationException(_rgb.LastError ?? Loc.T("Keyboard RGB is not responding.", "Клавиатура RGB не отвечает."));
            }, Loc.T("Keyboard lighting updated", "Подсветка клавиатуры обновлена"), null);
        }

        public void ApplyLightBar()
        {
            if (!RequireFeature(Feature.Lighting)) return;
            if (!LightBarSupported) return;
            Settings s = _settings;
            if (!s.LightBarEnabled)
            {
                s.LightBarEnabled = true;
                s.Save();
            }
            var copy = new Settings();
            copy.LightBarEnabled = s.LightBarEnabled;
            copy.LightBarEffect = s.LightBarEffect;
            copy.LightBarColor = s.LightBarColor;
            copy.LightBarBrightness = s.LightBarBrightness;
            copy.LightBarSpeed = s.LightBarSpeed;
            copy.LightBarDirection = s.LightBarDirection;
            copy.LightBarCustomR = s.LightBarCustomR;
            copy.LightBarCustomG = s.LightBarCustomG;
            copy.LightBarCustomB = s.LightBarCustomB;

            RunBackground(delegate
            {
                if (!_lightBar.ApplyFromSettings(copy))
                    throw new InvalidOperationException(_lightBar.LastError ?? Loc.T("Light bar is not responding.", "Планка подсветки не отвечает."));
            }, Loc.T("Light bar updated", "Планка подсветки обновлена"), null);
        }

        private Settings BuildRgbSettings()
        {
            Settings s = _settings;
            var copy = new Settings();
            copy.KeyboardRgbEnabled = s.KeyboardRgbEnabled;
            copy.RgbEffect = s.RgbEffect;
            copy.RgbColor = s.RgbColor;
            copy.RgbBrightness = s.RgbBrightness;
            copy.RgbSpeed = s.RgbSpeed;
            copy.RgbDirection = s.RgbDirection;
            copy.ZoneLeftR = s.ZoneLeftR; copy.ZoneLeftG = s.ZoneLeftG; copy.ZoneLeftB = s.ZoneLeftB;
            copy.ZoneCenterR = s.ZoneCenterR; copy.ZoneCenterG = s.ZoneCenterG; copy.ZoneCenterB = s.ZoneCenterB;
            copy.ZoneRightR = s.ZoneRightR; copy.ZoneRightG = s.ZoneRightG; copy.ZoneRightB = s.ZoneRightB;
            copy.ZoneBrightness = s.ZoneBrightness;
            return copy;
        }

        public void TurnOffRgb()
        {
            if (!RequireFeature(Feature.Lighting)) return;
            _settings.KeyboardRgbEnabled = false;
            _settings.Save();
            RunBackground(delegate
            {
                if (!_rgb.SetOff())
                    throw new InvalidOperationException(_rgb.LastError ?? Loc.T("Keyboard RGB is not responding.", "Клавиатура RGB не отвечает."));
            }, Loc.T("Keyboard lighting turned off", "Подсветка клавиатуры выключена"), null);
        }

        public void TurnOffLightBar()
        {
            if (!RequireFeature(Feature.Lighting)) return;
            if (!LightBarSupported) return;
            _settings.LightBarEnabled = false;
            _settings.Save();
            RunBackground(delegate
            {
                if (!_lightBar.SetOff())
                    throw new InvalidOperationException(_lightBar.LastError ?? Loc.T("Light bar is not responding.", "Планка подсветки не отвечает."));
            }, Loc.T("Light bar turned off", "Планка подсветки выключена"), null);
        }

        public void TurnOffAllRgb()
        {
            if (!RequireFeature(Feature.Lighting)) return;
            _settings.LightBarEnabled = false;
            _settings.KeyboardRgbEnabled = false;
            _settings.Save();
            RunBackground(delegate
            {
                bool a = _rgb.SetOff();
                bool b = !LightBarSupported || _lightBar.SetOff();
                if (!a && !b)
                    throw new InvalidOperationException(_rgb.LastError ?? _lightBar.LastError ??
                        Loc.T("Lighting devices are not responding.", "Устройства подсветки не отвечают."));
            }, Loc.T("All lighting turned off", "Вся подсветка выключена"), null);
        }

        public void SetAutostart(bool enabled)
        {
            string error;
            if (Autostart.SetEnabled(enabled, Application.ExecutablePath, out error))
            {
                SetStatus(enabled
                    ? Loc.T("Autostart enabled (scheduled task)", "Автозапуск включён (задача планировщика)")
                    : Loc.T("Autostart disabled", "Автозапуск отключён"));
                _settingsPage.RefreshToggles();
            }
            else
            {
                MessageBox.Show(this, Loc.T("Failed to configure autostart:\r\n", "Не удалось настроить автозапуск:\r\n") + error,
                    "Gigabyte Lite", MessageBoxButtons.OK, MessageBoxIcon.Warning);
                _settingsPage.RefreshToggles();
            }
        }

        #endregion

        #region Сервисные действия

        public void OpenLog()
        {
            try
            {
                if (!File.Exists(Log.FilePath)) Log.Write(Loc.T("Log opened by the user", "Журнал открыт пользователем"));
                Process.Start("notepad.exe", "\"" + Log.FilePath + "\"");
            }
            catch (Exception ex)
            {
                MessageBox.Show(this, ex.Message, "Gigabyte Lite", MessageBoxButtons.OK, MessageBoxIcon.Warning);
            }
        }

        public void OpenDataFolder()
        {
            try { Process.Start("explorer.exe", "\"" + Log.RootDir + "\""); }
            catch (Exception ex)
            {
                MessageBox.Show(this, ex.Message, "Gigabyte Lite", MessageBoxButtons.OK, MessageBoxIcon.Warning);
            }
        }

        public void ResetSettings()
        {
            if (MessageBox.Show(this, Loc.T(
                    "Reset all Gigabyte Lite settings to their defaults?\r\nHardware profiles will remain unchanged.",
                    "Сбросить все настройки Gigabyte Lite к значениям по умолчанию?\r\nАппаратные профили останутся как есть."),
                "Gigabyte Lite", MessageBoxButtons.YesNo, MessageBoxIcon.Question) != DialogResult.Yes)
                return;

            try { File.Delete(Log.SettingsPath); } catch { }
            try { File.Delete(Log.SettingsPath + ".bak"); } catch { }
            try { File.Delete(Log.SettingsPath + ".tmp"); } catch { }
            _settings = new Settings();
            _settings.Save();
            _settingsPage.RefreshToggles();
            _rgbPage.OnActivated();
            _fansPage.SyncFromSettings();
            SetStatus(Loc.T("Settings reset. Hardware profiles were not changed.", "Настройки сброшены. Аппаратные профили не изменялись."));
        }

        public void ExitApp()
        {
            _exiting = true;
            try { _settings.Save(); } catch { }
            Close();
        }

        public void RefreshTrayText()
        {
            if (_hardware.Last != null) UpdateTrayText(_hardware.Last);
            else if (_tray != null) _tray.Text = "Gigabyte Lite";
        }

        public void CheckForUpdates(bool interactive)
        {
            if (Interlocked.CompareExchange(ref _updateBusy, 1, 0) != 0)
            {
                if (interactive)
                    MessageBox.Show(this, Loc.T("The update check is already running.", "Проверка обновлений уже выполняется."),
                        "Gigabyte Lite", MessageBoxButtons.OK, MessageBoxIcon.Information);
                return;
            }

            _updateStatusText = Loc.T("Checking for updates…", "Проверяю обновления…");
            NotifyUpdateState();

            Task.Factory.StartNew(delegate
            {
                UpdateCheckResult result;
                try
                {
                    result = UpdateService.Check();
                }
                catch (Exception ex)
                {
                    Log.Error("Update check", ex);
                    result = UpdateCheckResult.Fail(ex.Message);
                }

                try
                {
                    BeginInvoke((MethodInvoker)delegate
                    {
                        Interlocked.Exchange(ref _updateBusy, 0);
                        if (!result.Success)
                        {
                            _updateInfo = null;
                            _updateStatusText = Loc.T("Update check failed: ", "Не удалось проверить обновления: ") +
                                (result.Error ?? "");
                            SetStatus(_updateStatusText);
                            NotifyUpdateState();
                            if (interactive)
                                MessageBox.Show(this, _updateStatusText, "Gigabyte Lite",
                                    MessageBoxButtons.OK, MessageBoxIcon.Warning);
                            return;
                        }

                        _updateInfo = result.HasUpdate ? result.Info : null;
                        _settings.LastUpdateCheckUtc = DateTime.UtcNow;
                        _settings.Save();

                        if (result.HasUpdate)
                        {
                            _updateStatusText = Loc.T("Update available: ", "Доступно обновление: ") +
                                result.Info.Version;
                            SetStatus(_updateStatusText);
                            NotifyUpdateState();

                            if (interactive)
                            {
                                if (MessageBox.Show(this,
                                        Loc.T("A new version is available: ", "Доступна новая версия: ") +
                                        result.Info.Version + ".\r\n\r\n" +
                                        Loc.T("Download and install it now?", "Скачать и установить сейчас?"),
                                        "Gigabyte Lite", MessageBoxButtons.YesNo,
                                        MessageBoxIcon.Information) == DialogResult.Yes)
                                    InstallUpdate();
                            }
                            else if (_tray != null)
                            {
                                try
                                {
                                    _tray.BalloonTipTitle = "Gigabyte Lite";
                                    _tray.BalloonTipText =
                                        Loc.T("Update available: ", "Доступно обновление: ") + result.Info.Version +
                                        Loc.T(". Open Settings to install.", ". Откройте настройки для установки.");
                                    _tray.ShowBalloonTip(5000);
                                }
                                catch { }
                            }
                        }
                        else
                        {
                            _updateStatusText = Loc.T("You have the latest version.",
                                "У вас последняя версия.");
                            SetStatus(_updateStatusText);
                            NotifyUpdateState();
                            if (interactive)
                                MessageBox.Show(this, _updateStatusText, "Gigabyte Lite",
                                    MessageBoxButtons.OK, MessageBoxIcon.Information);
                        }
                    });
                }
                catch { }
            });
        }

        public void InstallUpdate()
        {
            UpdateInfo info = _updateInfo;
            if (info == null)
            {
                CheckForUpdates(true);
                return;
            }

            if (string.IsNullOrEmpty(info.DownloadUrl))
            {
                if (MessageBox.Show(this,
                        Loc.T("The release has no installer to download. Open the GitHub releases page?",
                            "В релизе нет установщика. Открыть страницу релизов на GitHub?"),
                        "Gigabyte Lite", MessageBoxButtons.YesNo, MessageBoxIcon.Question) == DialogResult.Yes)
                    UpdateService.OpenReleasesPage();
                return;
            }

            if (MessageBox.Show(this,
                    Loc.T("Download Gigabyte Lite ", "Скачать Gigabyte Lite ") + info.Version +
                    Loc.T(" and start the installer?\r\nThe application will close during the update.",
                        " и запустить установщик?\r\nВо время обновления приложение будет закрыто."),
                    "Gigabyte Lite", MessageBoxButtons.YesNo, MessageBoxIcon.Question) != DialogResult.Yes)
                return;

            if (Interlocked.CompareExchange(ref _updateBusy, 1, 0) != 0) return;
            _updateStatusText = Loc.T("Downloading the installer…", "Скачиваю установщик…");
            NotifyUpdateState();

            Task.Factory.StartNew(delegate
            {
                try
                {
                    string path = UpdateService.Download(info, delegate(int percent)
                    {
                        if (percent <= 0 || percent >= 100) return;
                        BeginInvoke((MethodInvoker)delegate
                        {
                            _updateStatusText = Loc.T("Downloading the installer… ",
                                "Скачиваю установщик… ") + percent + "%";
                            NotifyUpdateState();
                        });
                    });

                    BeginInvoke((MethodInvoker)delegate
                    {
                        Interlocked.Exchange(ref _updateBusy, 0);
                        _updateStatusText = Loc.T("Installer downloaded. Starting…",
                            "Установщик скачан. Запускаю…");
                        NotifyUpdateState();
                        try
                        {
                            UpdateService.RunInstaller(path);
                        }
                        catch (Exception ex)
                        {
                            Log.Error("Run installer", ex);
                            _updateStatusText = Loc.T("Could not start the installer: ",
                                "Не удалось запустить установщик: ") + ex.Message;
                            NotifyUpdateState();
                            MessageBox.Show(this, _updateStatusText, "Gigabyte Lite",
                                MessageBoxButtons.OK, MessageBoxIcon.Error);
                            return;
                        }
                        ExitApp();
                    });
                }
                catch (Exception ex)
                {
                    Log.Error("Update download", ex);
                    try
                    {
                        BeginInvoke((MethodInvoker)delegate
                        {
                            Interlocked.Exchange(ref _updateBusy, 0);
                            _updateStatusText = Loc.T("Update download failed: ",
                                "Не удалось скачать обновление: ") + ex.Message;
                            NotifyUpdateState();
                            MessageBox.Show(this, _updateStatusText, "Gigabyte Lite",
                                MessageBoxButtons.OK, MessageBoxIcon.Error);
                        });
                    }
                    catch { }
                }
            });
        }

        public void SetAutoCheckUpdates(bool enabled)
        {
            _settings.AutoCheckUpdates = enabled;
            _settings.Save();
        }

        private void NotifyUpdateState()
        {
            if (_settingsPage == null) return;
            try { _settingsPage.RefreshUpdateState(); }
            catch (Exception ex) { Log.Error("Update UI", ex); }
        }

        #endregion

        #region Горячие клавиши и окно

        public void SetHotkeysEnabled(bool enabled)
        {
            if (!IsHandleCreated) return;
            if (enabled && !_hotkeysRegistered)
            {
                bool ok = true;
                for (int i = 0; i < 4; i++)
                    ok &= NativeMethods.RegisterHotKey(Handle, HotkeyBase + i, ModControl | ModAlt, (uint)('1' + i));
                ok &= NativeMethods.RegisterHotKey(Handle, HotkeyPower, ModControl | ModAlt, (uint)'P');
                _hotkeysRegistered = true;
                if (!ok) SetStatus(Loc.T("Failed to register some hotkeys", "Не удалось зарегистрировать часть горячих клавиш"));
            }
            else if (!enabled && _hotkeysRegistered)
            {
                for (int i = 0; i < 4; i++)
                    NativeMethods.UnregisterHotKey(Handle, HotkeyBase + i);
                NativeMethods.UnregisterHotKey(Handle, HotkeyPower);
                _hotkeysRegistered = false;
            }
        }

        protected override void OnHandleCreated(EventArgs e)
        {
            base.OnHandleCreated(e);
            try
            {
                int dark = 1;
                NativeMethods.DwmSetWindowAttribute(Handle, 20, ref dark, sizeof(int));
                NativeMethods.DwmSetWindowAttribute(Handle, 19, ref dark, sizeof(int));
            }
            catch { }
        }

        protected override void OnShown(EventArgs e)
        {
            base.OnShown(e);
            if (_startHidden)
            {
                Hide();
            }
            SetHotkeysEnabled(_settings.HotkeysEnabled && !_gccBlocked);
            _hardware.Start();
            RestoreStartupState();

            if (_settings.AutoCheckUpdates &&
                (DateTime.UtcNow - _settings.LastUpdateCheckUtc).TotalHours >= 24)
            {
                Task.Factory.StartNew(delegate
                {
                    Thread.Sleep(4000);
                    try
                    {
                        BeginInvoke((MethodInvoker)delegate { CheckForUpdates(false); });
                    }
                    catch { }
                });
            }
        }

        private void RestoreStartupState()
        {
            BeginRestore(false);
        }

        private void BeginRestore(bool afterResume)
        {
            if (Interlocked.CompareExchange(ref _restoreBusy, 1, 0) != 0) return;
            if (_ecLocked)
            {
                Interlocked.Exchange(ref _restoreBusy, 0);
                Log.Write(Loc.T("Startup restore skipped: the controller is locked",
                    "Восстановление при запуске пропущено: контроллер заблокирован"));
                return;
            }
            if (_gccBlocked)
            {
                Interlocked.Exchange(ref _restoreBusy, 0);
                Log.Write(Loc.T("Startup restore skipped: GCC is active",
                    "Восстановление при запуске пропущено: GCC активен"));
                return;
            }

            FanPreset preset = (FanPreset)_settings.FanMode;
            int fixedPercent = _settings.FanFixedPercent;
            int[] temps = (int[])_settings.CurveTemps.Clone();
            int[] duties = (int[])_settings.CurveDuties.Clone();
            bool restoreFan = _settings.RestoreFanOnStart;
            int powerMode = _settings.PowerMode;
            int chargeLimit = _settings.ChargeLimit;
            bool restoreRgb = _settings.ApplyRgbOnStart;
            Settings rgbCopy = BuildRgbSettings();
            Settings barCopy = BuildLightBarSettings();

            // Непроверенные и заблокированные функции не трогаем даже при
            // автоматическом восстановлении после запуска или выхода из сна.
            bool allowFans = _settings.IsFeaturePassed(Feature.Fans);
            bool allowBattery = _settings.IsFeaturePassed(Feature.Battery);
            bool allowLighting = _settings.IsFeaturePassed(Feature.Lighting);

            Task.Factory.StartNew(delegate
            {
                try
                {
                    // После выхода из сна контроллеру нужно время, чтобы снова подняться.
                    if (afterResume) Thread.Sleep(3000);

                    if (restoreFan)
                    {
                        if (allowFans)
                        {
                            try
                            {
                                _hardware.ApplyFanPreset(preset, fixedPercent, temps, duties);
                                Log.Write(Loc.T("Restored fan profile: ", "Восстановлен профиль вентиляторов: ") + HardwareManager.PresetName(preset));
                            }
                            catch (Exception ex) { Log.Error("Fan profile restore", ex); }
                        }
                        else
                        {
                            Log.Write(Loc.T("Fan profile restore skipped: the fan test has not passed",
                                "Профиль вентиляторов не восстановлен: тест вентиляторов не пройден"));
                        }

                        try
                        {
                            PowerPlan.Set(powerMode);
                        }
                        catch (Exception ex) { Log.Error("Power mode restore", ex); }
                    }

                    // PL1/PL2 прошлого профиля применяем только если для
                    // этого есть драйвер. Иначе значения остаются целевыми.
                    if (_settings.ActiveProfile > 0 && _settings.Pl1Target > 0 && _settings.Pl2Target > 0)
                    {
                        try
                        {
                            string plError;
                            if (!CpuPowerLimit.TryApply(new CpuLimit(_settings.Pl1Target, _settings.Pl2Target, 56), out plError))
                                Log.Write(Loc.T("PL1/PL2 not restored: ", "PL1/PL2 не восстановлены: ") + (plError ?? ""));
                        }
                        catch (Exception ex) { Log.Error("PL restore", ex); }
                    }

                    // Лимит зарядки восстанавливаем только после успешного
                    // теста батареи: после перезагрузки контроллер может
                    // сбросить его на 100%.
                    if (allowBattery)
                    {
                        try
                        {
                            _hardware.SetChargeLimit(chargeLimit);
                            Log.Write(Loc.T("Restored charge limit: ", "Восстановлен лимит зарядки: ") + chargeLimit + "%");
                        }
                        catch (Exception ex) { Log.Error("Charge limit restore", ex); }
                    }
                    else
                    {
                        Log.Write(Loc.T("Charge limit restore skipped: the battery test has not passed",
                            "Лимит зарядки не восстановлен: тест батареи не пройден"));
                    }

                    if (!allowLighting)
                    {
                        Log.Write(Loc.T("Lighting restore skipped: the lighting test has not passed",
                            "Подсветка не восстановлена: тест подсветки не пройден"));
                    }
                    else if (restoreRgb)
                    {
                        try
                        {
                            if (rgbCopy.KeyboardRgbEnabled)
                            {
                                if (_rgb.ApplyFromSettings(rgbCopy)) Log.Write(Loc.T("Keyboard lighting restored", "Подсветка клавиатуры восстановлена"));
                                else Log.Write(Loc.T("Failed to restore keyboard lighting: ", "Не удалось восстановить подсветку клавиатуры: ") + (_rgb.LastError ?? Loc.T("no connection", "нет связи")));
                            }
                            else
                            {
                                if (_rgb.SetOff()) Log.Write(Loc.T("Keyboard lighting turned off", "Подсветка клавиатуры выключена"));
                                else Log.Write(Loc.T("Failed to turn off keyboard lighting: ", "Не удалось выключить подсветку клавиатуры: ") + (_rgb.LastError ?? Loc.T("no connection", "нет связи")));
                            }
                        }
                        catch (Exception ex) { Log.Error("Keyboard lighting restore", ex); }

                        if (LightBarSupported)
                        {
                            try
                            {
                                if (barCopy.LightBarEnabled)
                                {
                                    if (_lightBar.ApplyFromSettings(barCopy)) Log.Write(Loc.T("Light bar restored", "Планка подсветки восстановлена"));
                                    else Log.Write(Loc.T("Failed to restore the light bar: ", "Не удалось восстановить планку подсветки: ") + (_lightBar.LastError ?? Loc.T("no connection", "нет связи")));
                                }
                                else
                                {
                                    if (_lightBar.SetOff()) Log.Write(Loc.T("Light bar turned off", "Планка подсветки выключена"));
                                    else Log.Write(Loc.T("Failed to turn off the light bar: ", "Не удалось выключить планку подсветки: ") + (_lightBar.LastError ?? Loc.T("no connection", "нет связи")));
                                }
                            }
                            catch (Exception ex) { Log.Error("Light bar restore", ex); }
                        }
                    }
                    else
                    {
                        // Пользователь отключил «применять подсветку при запуске»,
                        // но выключенная подсветка всё равно должна оставаться
                        // выключенной после перезагрузки.
                        try
                        {
                            if (!rgbCopy.KeyboardRgbEnabled && _rgb.SetOff())
                                Log.Write(Loc.T("Keyboard lighting kept off", "Подсветка клавиатуры оставлена выключенной"));
                        }
                        catch (Exception ex) { Log.Error("Keyboard off restore", ex); }

                        if (LightBarSupported)
                        {
                            try
                            {
                                if (!barCopy.LightBarEnabled && _lightBar.SetOff())
                                    Log.Write(Loc.T("Light bar kept off", "Планка подсветки оставлена выключенной"));
                            }
                            catch (Exception ex) { Log.Error("Light bar off restore", ex); }
                        }
                    }
                }
                finally
                {
                    Interlocked.Exchange(ref _restoreBusy, 0);
                }
            });
        }

        private Settings BuildLightBarSettings()
        {
            Settings s = _settings;
            var copy = new Settings();
            copy.LightBarEnabled = s.LightBarEnabled;
            copy.LightBarEffect = s.LightBarEffect;
            copy.LightBarColor = s.LightBarColor;
            copy.LightBarBrightness = s.LightBarBrightness;
            copy.LightBarSpeed = s.LightBarSpeed;
            copy.LightBarDirection = s.LightBarDirection;
            copy.LightBarCustomR = s.LightBarCustomR;
            copy.LightBarCustomG = s.LightBarCustomG;
            copy.LightBarCustomB = s.LightBarCustomB;
            return copy;
        }

        protected override void OnFormClosing(FormClosingEventArgs e)
        {
            if (!_exiting && _settings.MinimizeToTray)
            {
                e.Cancel = true;
                Hide();
                if (!_trayHintShown)
                {
                    _trayHintShown = true;
                    try
                    {
                        _tray.BalloonTipTitle = "Gigabyte Lite";
                        _tray.BalloonTipText = Loc.T(
                            "The application is minimized to the tray and keeps monitoring the laptop. Double-click to open the window.",
                            "Приложение свёрнуто в трей и продолжает следить за ноутбуком. Двойной щелчок откроет окно.");
                        _tray.ShowBalloonTip(3000);
                    }
                    catch { }
                }
                return;
            }
            _exiting = true;
            base.OnFormClosing(e);
        }

        protected override void OnFormClosed(FormClosedEventArgs e)
        {
            SetHotkeysEnabled(false);
            try { _hardware.Dispose(); } catch { }
            try { _rgb.Dispose(); } catch { }
            try { _lightBar.Dispose(); } catch { }
            if (_tray != null)
            {
                _tray.Visible = false;
                _tray.Dispose();
                _tray = null;
            }
            try { _settings.Save(); } catch { }
            base.OnFormClosed(e);
        }

        protected override void WndProc(ref Message m)
        {
            if (m.Msg == Program.ShowWindowMessage)
            {
                ShowFromTray();
                return;
            }
            if (m.Msg == WmPowerBroadcast)
            {
                int evt = m.WParam.ToInt32();
                if (evt == PbtApmResumeSuspend || evt == PbtApmResumeAutomatic)
                {
                    Log.Write(Loc.T("Resume from sleep: restoring hardware settings", "Выход из сна: восстанавливаю настройки оборудования"));
                    BeginRestore(true);
                }
            }
            if (m.Msg == WmHotkey)
            {
                int id = m.WParam.ToInt32();
                if (id >= HotkeyBase && id < HotkeyBase + 4)
                {
                    ApplyFanPreset((FanPreset)(id - HotkeyBase));
                    return;
                }
                if (id == HotkeyPower)
                {
                    ApplyPowerMode((PowerPlan.Get() + 1) % 3);
                    return;
                }
            }
            base.WndProc(ref m);
        }

        #endregion
    }

    internal sealed class DarkMenuColorTable : ProfessionalColorTable
    {
        public override Color ToolStripDropDownBackground { get { return Theme.Card; } }
        public override Color ImageMarginGradientBegin { get { return Theme.Card; } }
        public override Color ImageMarginGradientMiddle { get { return Theme.Card; } }
        public override Color ImageMarginGradientEnd { get { return Theme.Card; } }
        public override Color MenuBorder { get { return Theme.Border; } }
        public override Color MenuItemBorder { get { return Theme.Surface; } }
        public override Color MenuItemSelected { get { return Theme.Surface; } }
        public override Color MenuItemSelectedGradientBegin { get { return Theme.Surface; } }
        public override Color MenuItemSelectedGradientEnd { get { return Theme.Surface; } }
        public override Color MenuItemPressedGradientBegin { get { return Theme.Surface; } }
        public override Color MenuItemPressedGradientEnd { get { return Theme.Surface; } }
        public override Color SeparatorDark { get { return Theme.Border; } }
        public override Color SeparatorLight { get { return Theme.Border; } }
        public override Color CheckBackground { get { return Theme.Card; } }
        public override Color CheckSelectedBackground { get { return Theme.Surface; } }
    }

    internal sealed class DarkMenuRenderer : ToolStripProfessionalRenderer
    {
        public DarkMenuRenderer()
            : base(new DarkMenuColorTable())
        {
            RoundedEdges = false;
        }

        protected override void OnRenderItemText(ToolStripItemTextRenderEventArgs e)
        {
            if (!e.Item.Enabled) e.TextColor = Theme.Muted;
            else if (e.Item.Selected) e.TextColor = Color.White;
            else e.TextColor = Theme.Text;
            base.OnRenderItemText(e);
        }

        protected override void OnRenderArrow(ToolStripArrowRenderEventArgs e)
        {
            e.ArrowColor = Theme.Muted;
            base.OnRenderArrow(e);
        }

        protected override void OnRenderItemCheck(ToolStripItemImageRenderEventArgs e)
        {
            Graphics g = e.Graphics;
            g.SmoothingMode = SmoothingMode.AntiAlias;
            Rectangle r = e.ImageRectangle;
            using (var pen = new Pen(Theme.Accent, 2f))
            {
                g.DrawLines(pen, new Point[]
                {
                    new Point(r.Left + 2, r.Top + r.Height / 2),
                    new Point(r.Left + r.Width / 2 - 1, r.Bottom - 3),
                    new Point(r.Right - 1, r.Top + 3)
                });
            }
        }
    }

    internal static class NativeMethods
    {
        [DllImport("user32.dll")]
        internal static extern bool RegisterHotKey(IntPtr hWnd, int id, uint fsModifiers, uint vk);

        [DllImport("user32.dll")]
        internal static extern bool UnregisterHotKey(IntPtr hWnd, int id);

        [DllImport("user32.dll")]
        internal static extern bool PostMessage(IntPtr hWnd, int msg, IntPtr wParam, IntPtr lParam);

        [DllImport("user32.dll")]
        internal static extern int RegisterWindowMessage(string lpString);

        [DllImport("dwmapi.dll")]
        internal static extern int DwmSetWindowAttribute(IntPtr hwnd, int attribute, ref int value, int size);

        [DllImport("shell32.dll", CharSet = CharSet.Unicode)]
        internal static extern int SetCurrentProcessExplicitAppUserModelID(string appID);

        [DllImport("user32.dll", SetLastError = true)]
        internal static extern bool SetProcessDPIAware();

        [DllImport("user32.dll", SetLastError = true)]
        internal static extern bool SetProcessDpiAwarenessContext(IntPtr value);
    }
}
