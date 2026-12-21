using System;
using System.Collections.Generic;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Globalization;
using System.Text;
using System.Threading;
using System.Windows.Forms;

namespace GigabyteLite
{
    internal sealed class DiskPage : AppPage
    {
        private const int DriveInfoCount = 6;
        private const int SmartRows = 8;
        private const int SmartValueCount = SmartRows * 2;
        private const int VolumeRowCount = 4;

        private static readonly CultureInfo Invariant = CultureInfo.InvariantCulture;
        private static readonly CultureInfo Russian = CultureInfo.GetCultureInfo("ru-RU");

        private readonly TableLayoutPanel _driveRow;
        private readonly List<FlatButton> _driveButtons = new List<FlatButton>();
        private string _driveSignature = "";

        private readonly MetricCard _tempCard;
        private readonly MetricCard _healthCard;
        private readonly MetricCard _lifeCard;
        private readonly MetricCard _freeCard;

        private readonly CardPanel _driveCard;
        private readonly Label _driveName;
        private readonly Label _driveSub;
        private readonly Label[] _driveKeys = new Label[DriveInfoCount];
        private readonly Label[] _driveValues = new Label[DriveInfoCount];

        private readonly CardPanel _smartCard;
        private readonly Label _smartUnavailable;
        private readonly Label[] _smartKeys = new Label[SmartValueCount];
        private readonly Label[] _smartValues = new Label[SmartValueCount];

        private readonly CardPanel _volumesCard;
        private readonly Label _volumesSummary;
        private readonly VolumeRow[] _volumeRows = new VolumeRow[VolumeRowCount];

        private readonly MetricCard _readCard;
        private readonly MetricCard _writeCard;
        private readonly MetricCard _busyCard;
        private readonly MetricCard _queueCard;

        private readonly ToolTip _tips;
        private readonly System.Windows.Forms.Timer _timer;
        private int _tick;
        private int _busy;
        private volatile bool _disposed;
        private DiskSnapshot _snapshot;
        private int _selectedDisk = -1;
        private string _lastLoggedError = "";
        private bool _loggedFirstSummary;

        public DiskPage(MainForm host)
            : base(host, Loc.T("Disk", "Диск"),
                Loc.T("Drive health, SMART data, volumes and disk activity",
                    "Здоровье накопителя, данные SMART, тома и активность диска"))
        {
            _tips = new ToolTip();

            _tempCard = new MetricCard(Loc.T("Drive temperature", "Температура диска"));
            _healthCard = new MetricCard(Loc.T("Health", "Здоровье"));
            _healthCard.SetValueFont(Theme.FontStatus);
            _lifeCard = new MetricCard(Loc.T("Life remaining", "Остаток ресурса"));
            _freeCard = new MetricCard(Loc.T("Free space", "Свободно"));
            AddControl(MakeMetricRow(new MetricCard[] { _tempCard, _healthCard, _lifeCard, _freeCard }), 124);

            _driveRow = new TableLayoutPanel();
            _driveRow.ColumnCount = 1;
            _driveRow.RowCount = 1;
            _driveRow.Dock = DockStyle.Fill;
            _driveRow.BackColor = Theme.Bg;
            _driveRow.Margin = new Padding(0);
            _driveRow.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 100f));
            _driveRow.RowStyles.Add(new RowStyle(SizeType.Percent, 100f));
            AddControl(_driveRow, 38);

            _driveCard = new CardPanel();
            _driveName = new Label();
            _driveName.AutoSize = false;
            _driveName.AutoEllipsis = true;
            _driveName.Font = new Font("Segoe UI Semibold", 13.5f, FontStyle.Regular);
            _driveName.ForeColor = Theme.Text;
            _driveName.BackColor = Color.Transparent;
            _driveName.Location = new Point(16, 12);
            _driveName.Size = new Size(600, 26);
            _driveCard.Controls.Add(_driveName);
            Theme.BindWidth(_driveCard, _driveName, 16, 16);

            _driveSub = Theme.Caption("");
            _driveSub.AutoSize = false;
            _driveSub.AutoEllipsis = true;
            _driveSub.Location = new Point(16, 40);
            _driveSub.Size = new Size(600, 18);
            _driveCard.Controls.Add(_driveSub);
            Theme.BindWidth(_driveCard, _driveSub, 16, 16);

            for (int i = 0; i < DriveInfoCount; i++)
            {
                _driveKeys[i] = Theme.Caption("");
                _driveKeys[i].AutoSize = false;
                _driveKeys[i].AutoEllipsis = true;
                _driveKeys[i].Size = new Size(110, 18);
                _driveCard.Controls.Add(_driveKeys[i]);

                _driveValues[i] = new Label();
                _driveValues[i].AutoSize = false;
                _driveValues[i].AutoEllipsis = true;
                _driveValues[i].Font = Theme.FontSmall;
                _driveValues[i].ForeColor = Theme.Text;
                _driveValues[i].BackColor = Color.Transparent;
                _driveValues[i].Size = new Size(220, 18);
                _driveCard.Controls.Add(_driveValues[i]);
            }
            _driveCard.Resize += delegate { LayoutDriveCard(); };
            AddControl(_driveCard, 150);

            _smartCard = new CardPanel();
            var smartTitle = Theme.Title(Loc.T("NVMe health and SMART", "Здоровье NVMe и SMART"));
            smartTitle.Location = new Point(16, 14);
            _smartCard.Controls.Add(smartTitle);

            _smartUnavailable = Theme.Caption("");
            _smartUnavailable.AutoSize = false;
            _smartUnavailable.Location = new Point(16, 46);
            _smartUnavailable.Size = new Size(600, 60);
            _smartCard.Controls.Add(_smartUnavailable);
            Theme.BindWidth(_smartCard, _smartUnavailable, 16, 16);

            for (int i = 0; i < SmartValueCount; i++)
            {
                _smartKeys[i] = Theme.Caption("");
                _smartKeys[i].AutoSize = false;
                _smartKeys[i].AutoEllipsis = true;
                _smartCard.Controls.Add(_smartKeys[i]);

                _smartValues[i] = new Label();
                _smartValues[i].AutoSize = false;
                _smartValues[i].AutoEllipsis = true;
                _smartValues[i].Font = Theme.FontSmall;
                _smartValues[i].ForeColor = Theme.Text;
                _smartValues[i].BackColor = Color.Transparent;
                _smartCard.Controls.Add(_smartValues[i]);
            }
            _smartCard.Resize += delegate { LayoutSmartCard(); };
            AddControl(_smartCard, 250);

            _volumesCard = new CardPanel();
            var volumesTitle = Theme.Title(Loc.T("Volumes and free space", "Тома и свободное место"));
            volumesTitle.Location = new Point(16, 14);
            _volumesCard.Controls.Add(volumesTitle);

            _volumesSummary = Theme.Caption("");
            _volumesSummary.AutoSize = false;
            _volumesSummary.AutoEllipsis = true;
            _volumesSummary.Location = new Point(16, 38);
            _volumesSummary.Size = new Size(700, 18);
            _volumesCard.Controls.Add(_volumesSummary);
            Theme.BindWidth(_volumesCard, _volumesSummary, 16, 16);

            for (int i = 0; i < VolumeRowCount; i++)
            {
                var row = new VolumeRow();
                row.Location = new Point(16, 62 + i * 34);
                row.Size = new Size(700, 30);
                _volumesCard.Controls.Add(row);
                _volumeRows[i] = row;
            }
            _volumesCard.Resize += delegate
            {
                int width = _volumesCard.ClientSize.Width - 32;
                if (width < 100) width = 100;
                for (int i = 0; i < _volumeRows.Length; i++) _volumeRows[i].Width = width;
            };
            AddControl(_volumesCard, 206);

            _readCard = new MetricCard(Loc.T("Read", "Чтение"));
            _writeCard = new MetricCard(Loc.T("Write", "Запись"));
            _busyCard = new MetricCard(Loc.T("Activity", "Активность"));
            _queueCard = new MetricCard(Loc.T("Queue", "Очередь"));
            AddControl(MakeMetricRow(new MetricCard[] { _readCard, _writeCard, _busyCard, _queueCard }), 124);

            var noteCard = new CardPanel();
            var note = Theme.Caption(Loc.T(
                "Data is read directly from the drive using the NVMe SMART / Health log, Windows volume APIs and performance counters. " +
                "Monitoring is read-only: Gigabyte Lite never writes to the drive or changes its settings. " +
                "Some USB, RAID and virtual drives may not report health data.",
                "Данные читаются напрямую из накопителя через журнал NVMe SMART / Health, API томов Windows и счётчики производительности. " +
                "Мониторинг работает только на чтение: Gigabyte Lite не записывает данные на диск и не меняет его настройки. " +
                "Некоторые USB-, RAID- и виртуальные накопители могут не сообщать данные о здоровье."));
            note.AutoSize = false;
            note.Location = new Point(16, 14);
            note.Size = new Size(700, 66);
            noteCard.Controls.Add(note);
            Theme.BindWidth(noteCard, note, 16, 16);
            AddControl(noteCard, 94);

            _timer = new System.Windows.Forms.Timer();
            _timer.Interval = 2000;
            _timer.Tick += OnTick;
        }

        private static TableLayoutPanel MakeMetricRow(MetricCard[] cards)
        {
            var row = new TableLayoutPanel();
            row.RowCount = 1;
            row.ColumnCount = cards.Length;
            row.Dock = DockStyle.Fill;
            row.BackColor = Theme.Bg;
            row.Margin = new Padding(0);
            for (int i = 0; i < cards.Length; i++)
                row.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 100f / cards.Length));
            for (int i = 0; i < cards.Length; i++)
            {
                cards[i].Dock = DockStyle.Fill;
                cards[i].Margin = new Padding(i == 0 ? 0 : 6, 0, i == cards.Length - 1 ? 0 : 6, 0);
                row.Controls.Add(cards[i], i, 0);
            }
            return row;
        }

        private static CultureInfo Num
        {
            get { return Loc.IsRussian ? Russian : Invariant; }
        }

        private static string UnitName(string key)
        {
            if (key == "tb") return Loc.T("TB", "ТБ");
            if (key == "mb") return Loc.T("MB", "МБ");
            return Loc.T("GB", "ГБ");
        }

        private static double SizeValue(long bytes, out string unitKey)
        {
            double gb = bytes / (1024.0 * 1024.0 * 1024.0);
            if (gb >= 1024.0)
            {
                unitKey = "tb";
                return gb / 1024.0;
            }
            if (gb >= 1.0)
            {
                unitKey = "gb";
                return gb;
            }
            unitKey = "mb";
            return bytes / (1024.0 * 1024.0);
        }

        private static string FormatSize(long bytes)
        {
            if (bytes <= 0) return "—";
            string unitKey;
            double value = SizeValue(bytes, out unitKey);
            string format = unitKey == "tb" ? "0.00" : "0.0";
            return value.ToString(format, Num) + " " + UnitName(unitKey);
        }

        private static string FormatDataVolume(double bytes)
        {
            if (bytes <= 0) return "0 " + Loc.T("GB", "ГБ");
            if (bytes >= 1e12) return (bytes / 1e12).ToString("0.0", Num) + " " + Loc.T("TB", "ТБ");
            return (bytes / 1e9).ToString("0.0", Num) + " " + Loc.T("GB", "ГБ");
        }

        private static string N0(double value)
        {
            return value.ToString("N0", Num);
        }

        private static string N1(double value)
        {
            return value.ToString("N1", Num);
        }

        private static string CriticalWarningText(byte flags)
        {
            if (flags == 0) return Loc.T("None (0x00)", "Нет (0x00)");
            var parts = new List<string>();
            if ((flags & 0x01) != 0) parts.Add(Loc.T("available spare below threshold", "резерв ниже порога"));
            if ((flags & 0x02) != 0) parts.Add(Loc.T("temperature out of range", "температура вне нормы"));
            if ((flags & 0x04) != 0) parts.Add(Loc.T("reliability degraded", "надёжность снижена"));
            if ((flags & 0x08) != 0) parts.Add(Loc.T("read-only mode", "режим только чтения"));
            if ((flags & 0x10) != 0) parts.Add(Loc.T("volatile memory backup failed", "сбой резервного питания"));
            if ((flags & 0x20) != 0) parts.Add(Loc.T("persistent memory read-only", "энергонезависимая память только для чтения"));
            if (parts.Count == 0) parts.Add(Loc.T("unknown flag", "неизвестный флаг"));
            return "0x" + flags.ToString("X2") + " · " + string.Join(", ", parts.ToArray());
        }

        #region Обновление данных

        public override void OnActivated()
        {
            StartTimer();
            _tick = 0;
            RefreshNow(true);
        }

        protected override void OnVisibleChanged(EventArgs e)
        {
            base.OnVisibleChanged(e);
            if (_disposed || _timer == null) return;
            if (Visible) StartTimer();
            else StopTimer();
        }

        private void StartTimer()
        {
            if (_disposed || _timer == null) return;
            if (!_timer.Enabled) _timer.Start();
        }

        private void StopTimer()
        {
            if (_timer == null) return;
            if (_timer.Enabled) _timer.Stop();
        }

        private void OnTick(object sender, EventArgs e)
        {
            // Не опрашиваем диск, пока страница скрыта или окно свёрнуто в трей.
            if (_disposed || !Visible || !Host.Visible || Host.WindowState == FormWindowState.Minimized) return;
            _tick++;
            RefreshNow((_tick % 3) == 0);
        }

        private void RefreshNow(bool full)
        {
            if (_disposed) return;
            if (Interlocked.CompareExchange(ref _busy, 1, 0) != 0) return;
            try
            {
                ThreadPool.QueueUserWorkItem(delegate
                {
                    DiskSnapshot snapshot = null;
                    Dictionary<int, DiskPerfInfo> perf = null;
                    try
                    {
                        if (full) snapshot = DiskReader.Read();
                        else perf = DiskReader.ReadPerformance();
                    }
                    catch (Exception ex)
                    {
                        Log.Error("Disk monitor read", ex);
                    }

                    try
                    {
                        if (_disposed || IsDisposed)
                        {
                            Interlocked.Exchange(ref _busy, 0);
                            return;
                        }
                        BeginInvoke((MethodInvoker)delegate
                        {
                            Interlocked.Exchange(ref _busy, 0);
                            if (_disposed || IsDisposed) return;
                            if (full)
                            {
                                if (snapshot != null) ApplySnapshot(snapshot);
                            }
                            else
                            {
                                if (perf != null) ApplyPerformance(perf);
                            }
                        });
                    }
                    catch
                    {
                        Interlocked.Exchange(ref _busy, 0);
                    }
                });
            }
            catch
            {
                Interlocked.Exchange(ref _busy, 0);
            }
        }

        private void ApplySnapshot(DiskSnapshot snapshot)
        {
            if (_disposed || snapshot == null) return;
            _snapshot = snapshot;
            LogSnapshot(snapshot);

            if (snapshot.Disks.Count == 0) _selectedDisk = -1;
            else if (FindDisk(_selectedDisk) == null) _selectedDisk = snapshot.Disks[0].Index;

            RebuildDriveButtons();
            RenderSelected();
        }

        private void ApplyPerformance(Dictionary<int, DiskPerfInfo> perf)
        {
            if (_disposed || _snapshot == null || perf == null) return;
            foreach (DiskInfo disk in _snapshot.Disks)
            {
                DiskPerfInfo info;
                disk.Perf = perf.TryGetValue(disk.Index, out info) ? info : new DiskPerfInfo();
            }
            RenderActivity(FindDisk(_selectedDisk));
        }

        private DiskInfo FindDisk(int index)
        {
            if (_snapshot == null) return null;
            foreach (DiskInfo disk in _snapshot.Disks)
                if (disk.Index == index) return disk;
            return null;
        }

        private void LogSnapshot(DiskSnapshot snapshot)
        {
            if (snapshot.Errors.Count > 0)
            {
                string errors = string.Join("; ", snapshot.Errors.ToArray());
                if (errors != _lastLoggedError)
                {
                    _lastLoggedError = errors;
                    Log.Write("Disk monitor: " + errors);
                }
            }
            if (_loggedFirstSummary || snapshot.Disks.Count == 0) return;
            _loggedFirstSummary = true;
            var sb = new StringBuilder();
            sb.Append("Disk monitor: ");
            for (int i = 0; i < snapshot.Disks.Count; i++)
            {
                DiskInfo disk = snapshot.Disks[i];
                if (i > 0) sb.Append(" | ");
                sb.Append("disk ").Append(disk.Index).Append(": ").Append(disk.DisplayName);
                if (!string.IsNullOrEmpty(disk.BusType)) sb.Append(" (").Append(disk.BusType).Append(")");
                if (disk.SizeBytes > 0) sb.Append(", ").Append(FormatSize(disk.SizeBytes));
                if (disk.Smart != null && disk.Smart.Available)
                    sb.Append(", SMART ok, temp ").Append(disk.Smart.TemperatureC)
                      .Append(" C, used ").Append(disk.Smart.PercentageUsed)
                      .Append("%, health ").Append(disk.HealthLevel);
                else
                    sb.Append(", SMART unavailable, health ").Append(disk.HealthLevel);
                if (disk.Volumes.Count > 0)
                {
                    sb.Append(", volumes ");
                    for (int v = 0; v < disk.Volumes.Count; v++)
                    {
                        if (v > 0) sb.Append(",");
                        sb.Append(disk.Volumes[v].Letter);
                    }
                }
            }
            Log.Write(sb.ToString());
        }

        #endregion

        #region Отрисовка

        private void RebuildDriveButtons()
        {
            var sb = new StringBuilder();
            foreach (DiskInfo disk in _snapshot.Disks)
                sb.Append(disk.Index).Append(':').Append(disk.Model).Append(':').Append(disk.SizeBytes).Append('|');
            string signature = sb.ToString();
            if (signature != _driveSignature)
            {
                _driveSignature = signature;
                _driveRow.SuspendLayout();
                foreach (FlatButton old in _driveButtons)
                {
                    _driveRow.Controls.Remove(old);
                    old.Dispose();
                }
                _driveButtons.Clear();
                _driveRow.ColumnStyles.Clear();
                _driveRow.RowStyles.Clear();
                int count = Math.Max(1, _snapshot.Disks.Count);
                _driveRow.ColumnCount = count;
                _driveRow.RowCount = 1;
                _driveRow.RowStyles.Add(new RowStyle(SizeType.Percent, 100f));
                for (int i = 0; i < count; i++)
                    _driveRow.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 100f / count));

                for (int i = 0; i < _snapshot.Disks.Count; i++)
                {
                    DiskInfo disk = _snapshot.Disks[i];
                    var button = new FlatButton();
                    button.Dock = DockStyle.Fill;
                    button.Height = 36;
                    button.Margin = new Padding(i == 0 ? 0 : 4, 0, i == _snapshot.Disks.Count - 1 ? 0 : 4, 0);
                    button.NormalColor = Theme.Card;
                    button.HoverColor = Theme.Surface;
                    button.OutlineColor = Theme.Border;
                    button.SelectedColor = Theme.Accent;
                    button.SelectedTextColor = Color.White;
                    int index = disk.Index;
                    button.Click += delegate { SelectDisk(index); };
                    _driveRow.Controls.Add(button, i, 0);
                    _driveButtons.Add(button);
                }
                _driveRow.ResumeLayout();
            }
            UpdateDriveButtons();
        }

        private void UpdateDriveButtons()
        {
            if (_snapshot == null) return;
            for (int i = 0; i < _driveButtons.Count && i < _snapshot.Disks.Count; i++)
            {
                DiskInfo disk = _snapshot.Disks[i];
                string size = disk.SizeBytes > 0 ? " · " + FormatSize(disk.SizeBytes) : "";
                _driveButtons[i].Text = Loc.F("Disk {0}", "Диск {0}", disk.Index) + " · " + disk.DisplayName + size;
                _driveButtons[i].Selected = disk.Index == _selectedDisk;
                _driveButtons[i].Invalidate();
            }
        }

        private void SelectDisk(int index)
        {
            if (_selectedDisk == index) return;
            _selectedDisk = index;
            UpdateDriveButtons();
            RenderSelected();
            RefreshNow(false);
        }

        private void LayoutDriveCard()
        {
            int width = _driveCard.ClientSize.Width - 32;
            if (width < 100) width = 100;
            const int gap = 16;
            int colWidth = (width - gap) / 2;
            if (colWidth < 80) colWidth = 80;
            const int keyWidth = 112;
            int valueWidth = Math.Max(40, colWidth - keyWidth - 4);
            for (int col = 0; col < 2; col++)
            {
                int x = 16 + col * (colWidth + gap);
                for (int row = 0; row < 3; row++)
                {
                    int i = col * 3 + row;
                    int y = 68 + row * 26;
                    _driveKeys[i].Location = new Point(x, y);
                    _driveKeys[i].Size = new Size(keyWidth, 18);
                    _driveValues[i].Location = new Point(x + keyWidth, y);
                    _driveValues[i].Size = new Size(valueWidth, 18);
                }
            }
        }

        private void LayoutSmartCard()
        {
            int width = _smartCard.ClientSize.Width - 32;
            if (width < 100) width = 100;
            const int gap = 18;
            int colWidth = (width - gap) / 2;
            if (colWidth < 80) colWidth = 80;
            const int keyWidth = 150;
            int valueWidth = Math.Max(40, colWidth - keyWidth - 4);
            for (int col = 0; col < 2; col++)
            {
                int x = 16 + col * (colWidth + gap);
                for (int row = 0; row < SmartRows; row++)
                {
                    int i = col * SmartRows + row;
                    int y = 46 + row * 24;
                    _smartKeys[i].Location = new Point(x, y);
                    _smartKeys[i].Size = new Size(keyWidth, 18);
                    _smartValues[i].Location = new Point(x + keyWidth, y);
                    _smartValues[i].Size = new Size(valueWidth, 18);
                }
            }
        }

        private List<VolumeInfo> GetDisplayedVolumes(DiskInfo disk)
        {
            if (disk != null && disk.Volumes.Count > 0) return disk.Volumes;
            if (disk != null && _snapshot != null && _snapshot.UnassignedVolumes.Count > 0 &&
                _snapshot.Disks.Count > 0 && disk.Index == _snapshot.Disks[0].Index)
                return _snapshot.UnassignedVolumes;
            return new List<VolumeInfo>();
        }

        private void RenderSelected()
        {
            DiskInfo disk = FindDisk(_selectedDisk);
            RenderTop(disk);
            RenderDrive(disk);
            RenderSmart(disk);
            RenderVolumes(disk);
            RenderActivity(disk);
        }

        private void RenderTop(DiskInfo disk)
        {
            if (disk == null)
            {
                _tempCard.SetValue("—", "°C", Theme.Muted, Loc.T("No drives found", "Накопители не найдены"));
                _healthCard.SetValue("—", "", Theme.Muted, Loc.T("No drives found", "Накопители не найдены"));
                _lifeCard.SetValue("—", "%", Theme.Muted, Loc.T("No SMART data", "Нет данных SMART"));
                _freeCard.SetValue("—", "", Theme.Muted, Loc.T("No volumes", "Нет томов"));
                return;
            }

            DiskSmartInfo smart = disk.Smart;
            bool smartOk = smart != null && smart.Available;

            int temp = smartOk ? smart.TemperatureC : -1;
            _tempCard.SetValue(temp >= 0 ? temp.ToString(Num) : "—", "°C", Theme.TempColor(temp),
                smartOk ? Loc.T("NVMe composite", "Датчик NVMe") : Loc.T("No SMART data", "Нет данных SMART"));

            DiskHealthLevel level = disk.HealthLevel;
            string healthText;
            string healthExtra;
            Color healthColor;
            switch (level)
            {
                case DiskHealthLevel.Good:
                    healthText = Loc.T("Good", "Хорошо");
                    healthColor = Theme.Green;
                    if (smartOk)
                        healthExtra = Loc.T("SMART · no warnings", "SMART · без замечаний");
                    else if (disk.PredictChecked)
                        healthExtra = Loc.T("SMART · no failure predicted", "SMART · сбой не найден");
                    else
                        healthExtra = Loc.T("Windows · status OK", "Windows · статус OK");
                    break;
                case DiskHealthLevel.Warning:
                    healthText = Loc.T("Warning", "Внимание");
                    healthColor = Theme.Yellow;
                    if (smartOk && smart.PercentageUsed >= 95)
                        healthExtra = Loc.T("SMART · endurance limit", "SMART · ресурс исчерпан");
                    else if (smartOk && !smart.MediaErrors.IsZero)
                        healthExtra = Loc.T("SMART · media errors", "SMART · ошибки данных");
                    else if (smartOk)
                        healthExtra = Loc.T("SMART · check details", "SMART · проверьте SMART");
                    else
                        healthExtra = Loc.T("Windows · check status", "Windows · проверьте статус");
                    break;
                case DiskHealthLevel.Critical:
                    healthText = Loc.T("Critical", "Критично");
                    healthColor = Theme.Red;
                    healthExtra = smartOk
                        ? Loc.T("SMART · critical warning", "SMART · критический флаг")
                        : Loc.T("SMART · failure predicted", "SMART · прогноз сбоя");
                    break;
                default:
                    healthText = "—";
                    healthColor = Theme.Muted;
                    healthExtra = Loc.T("Health unavailable", "Здоровье недоступно");
                    break;
            }
            _healthCard.SetValue(healthText, "", healthColor, healthExtra);

            if (smartOk && smart.PercentageUsed >= 0)
            {
                int remaining = 100 - smart.PercentageUsed;
                if (remaining < 0) remaining = 0;
                if (remaining > 100) remaining = 100;
                Color lifeColor = remaining >= 30 ? Theme.Green : (remaining >= 10 ? Theme.Yellow : Theme.Red);
                _lifeCard.SetValue(remaining.ToString(Num), "%", lifeColor,
                    Loc.F("Wear used: {0}%", "Износ: {0}%", smart.PercentageUsed));
            }
            else
            {
                _lifeCard.SetValue("—", "%", Theme.Muted, Loc.T("No SMART data", "Нет данных SMART"));
            }

            List<VolumeInfo> volumes = GetDisplayedVolumes(disk);
            long total = 0;
            long free = 0;
            foreach (VolumeInfo volume in volumes)
            {
                total += volume.TotalBytes;
                free += volume.FreeBytes;
            }
            if (total > 0)
            {
                double freePercent = free * 100.0 / total;
                Color freeColor = freePercent >= 10 ? Theme.Green : (freePercent >= 5 ? Theme.Yellow : Theme.Red);
                string unitKey;
                double freeValue = SizeValue(free, out unitKey);
                string totalUnitKey;
                double totalValue = SizeValue(total, out totalUnitKey);
                _freeCard.SetValue(freeValue.ToString("0.0", Num), UnitName(unitKey), freeColor,
                    Loc.F("{0}% of {1} {2}", "{0}% от {1} {2}",
                        freePercent.ToString("0.#", Num),
                        totalValue.ToString("0.0", Num),
                        UnitName(totalUnitKey)));
            }
            else
            {
                _freeCard.SetValue("—", "", Theme.Muted, Loc.T("No mounted volumes", "Нет смонтированных томов"));
            }
        }

        private void RenderDrive(DiskInfo disk)
        {
            if (disk == null)
            {
                _driveName.Text = Loc.T("No drives detected", "Накопители не найдены");
                _driveSub.Text = Loc.T("Windows did not report any physical drives.", "Windows не сообщает о физических накопителях.");
                for (int i = 0; i < DriveInfoCount; i++)
                {
                    _driveKeys[i].Text = "";
                    _driveValues[i].Text = "";
                    _tips.SetToolTip(_driveValues[i], "");
                }
                return;
            }

            List<VolumeInfo> volumes = GetDisplayedVolumes(disk);
            var letters = new List<string>();
            foreach (VolumeInfo volume in volumes) letters.Add(volume.Letter);

            string[] keys =
            {
                Loc.T("Capacity", "Ёмкость"),
                Loc.T("Interface", "Интерфейс"),
                Loc.T("Firmware", "Прошивка"),
                Loc.T("Serial number", "Серийный номер"),
                Loc.T("Windows status", "Статус Windows"),
                Loc.T("Volumes", "Тома")
            };
            string[] values =
            {
                disk.SizeBytes > 0
                    ? FormatSize(disk.SizeBytes) + " (" + disk.SizeBytes.ToString("N0", Num) + " " + Loc.T("bytes", "байт") + ")"
                    : "—",
                string.IsNullOrEmpty(disk.BusType) ? "—" : disk.BusType,
                string.IsNullOrEmpty(disk.Firmware) ? "—" : disk.Firmware,
                string.IsNullOrEmpty(disk.Serial) ? "—" : disk.Serial,
                string.IsNullOrEmpty(disk.WindowsStatus) ? "—" : disk.WindowsStatus,
                letters.Count > 0 ? string.Join(", ", letters.ToArray()) : "—"
            };

            for (int i = 0; i < DriveInfoCount; i++)
            {
                _driveKeys[i].Text = keys[i];
                _driveValues[i].Text = values[i];
                _driveValues[i].ForeColor = i == 4 && disk.HealthLevel != DiskHealthLevel.Good && disk.HealthLevel != DiskHealthLevel.Unknown
                    ? Theme.Yellow
                    : Theme.Text;
                _tips.SetToolTip(_driveValues[i], values[i]);
            }

            _driveName.Text = disk.DisplayName;
            string sub = Loc.F("Disk {0}", "Диск {0}", disk.Index) + " · " +
                (string.IsNullOrEmpty(disk.BusType) ? Loc.T("drive", "накопитель") : disk.BusType) +
                (disk.SizeBytes > 0 ? " · " + FormatSize(disk.SizeBytes) : "");
            if (disk.Smart != null && disk.Smart.Available) sub += " · SMART";
            else if (disk.IsNvme) sub += " · " + Loc.T("SMART unavailable", "SMART недоступен");
            _driveSub.Text = sub;
        }

        private void RenderSmart(DiskInfo disk)
        {
            DiskSmartInfo smart = disk != null ? disk.Smart : null;
            bool smartOk = smart != null && smart.Available;
            if (!smartOk)
            {
                for (int i = 0; i < SmartValueCount; i++)
                {
                    _smartKeys[i].Visible = false;
                    _smartValues[i].Visible = false;
                }
                _smartUnavailable.Visible = true;
                if (disk == null)
                {
                    _smartUnavailable.Text = Loc.T("No drive selected.", "Накопитель не выбран.");
                }
                else if (disk.PredictChecked)
                {
                    _smartUnavailable.Text = disk.PredictFailure
                        ? Loc.T("NVMe SMART log is not available for this drive. ATA SMART failure prediction reports a failure.",
                            "Журнал NVMe SMART для этого накопителя недоступен. Прогноз сбоя ATA SMART сообщает об отказе.")
                        : Loc.T("NVMe SMART log is not available for this drive. ATA SMART failure prediction: no failure predicted.",
                            "Журнал NVMe SMART для этого накопителя недоступен. Прогноз сбоя ATA SMART: отказ не прогнозируется.");
                }
                else
                {
                    _smartUnavailable.Text = Loc.T("The NVMe SMART / Health log is not available for this drive. Windows status: ",
                        "Журнал NVMe SMART / Health для этого накопителя недоступен. Статус Windows: ") +
                        (string.IsNullOrEmpty(disk.WindowsStatus) ? "—" : disk.WindowsStatus);
                }
                return;
            }

            _smartUnavailable.Visible = false;
            string[] keys = new string[SmartValueCount];
            string[] values = new string[SmartValueCount];
            Color[] colors = new Color[SmartValueCount];
            for (int i = 0; i < SmartValueCount; i++)
            {
                _smartKeys[i].Visible = true;
                _smartValues[i].Visible = true;
                colors[i] = Theme.Text;
            }

            keys[0] = Loc.T("Critical warning", "Критический статус");
            values[0] = CriticalWarningText(smart.CriticalWarning);
            if (smart.CriticalWarning != 0) colors[0] = Theme.Red;

            keys[1] = Loc.T("Temperature", "Температура");
            if (smart.TemperatureC >= 0)
            {
                string text = smart.TemperatureC + " °C";
                if (smart.Sensor1C >= 0) text += " · " + Loc.T("sensor 1: ", "датчик 1: ") + smart.Sensor1C + " °C";
                if (smart.Sensor2C >= 0) text += " · " + Loc.T("sensor 2: ", "датчик 2: ") + smart.Sensor2C + " °C";
                values[1] = text;
                colors[1] = Theme.TempColor(smart.TemperatureC);
            }
            else values[1] = "—";

            keys[2] = Loc.T("Available spare", "Доступный резерв");
            if (smart.AvailableSpare >= 0)
            {
                values[2] = smart.AvailableSpare + "%" +
                    (smart.AvailableSpareThreshold >= 0
                        ? " (" + Loc.T("threshold ", "порог ") + smart.AvailableSpareThreshold + "%)"
                        : "");
                if (smart.AvailableSpareThreshold > 0 && smart.AvailableSpare <= smart.AvailableSpareThreshold)
                    colors[2] = Theme.Yellow;
            }
            else values[2] = "—";

            keys[3] = Loc.T("Life remaining", "Остаток ресурса");
            if (smart.PercentageUsed >= 0)
            {
                int remaining = Math.Max(0, Math.Min(100, 100 - smart.PercentageUsed));
                values[3] = remaining + "% (" + Loc.T("used ", "износ ") + smart.PercentageUsed + "%)";
                colors[3] = remaining >= 30 ? Theme.Green : (remaining >= 10 ? Theme.Yellow : Theme.Red);
            }
            else values[3] = "—";

            keys[4] = Loc.T("Data written", "Записано");
            values[4] = FormatDataVolume(smart.DataWrittenBytes);

            keys[5] = Loc.T("Data read", "Прочитано");
            values[5] = FormatDataVolume(smart.DataReadBytes);

            keys[6] = Loc.T("Power-on hours", "Наработка");
            double hours = smart.PowerOnHours.ToDouble();
            values[6] = N0(hours) + " " + Loc.T("h", "ч") +
                (hours >= 24 ? " (" + N0(Math.Floor(hours / 24.0)) + " " + Loc.T("days", "дн.") + ")" : "");

            keys[7] = Loc.T("Power cycles", "Циклы питания");
            values[7] = N0(smart.PowerCycles.ToDouble());

            keys[8] = Loc.T("Unsafe shutdowns", "Аварийные выключения");
            values[8] = N0(smart.UnsafeShutdowns.ToDouble());

            keys[9] = Loc.T("Media errors", "Ошибки данных");
            values[9] = N0(smart.MediaErrors.ToDouble());
            colors[9] = smart.MediaErrors.IsZero ? Theme.Green : Theme.Red;

            keys[10] = Loc.T("Error log", "Журнал ошибок");
            values[10] = N0(smart.ErrorLogEntries.ToDouble());

            keys[11] = Loc.T("Controller busy", "Занятость контроллера");
            values[11] = N0(smart.ControllerBusyMinutes.ToDouble()) + " " + Loc.T("min", "мин");

            keys[12] = Loc.T("Host reads", "Команды чтения");
            values[12] = N0(smart.HostReadCommands.ToDouble());

            keys[13] = Loc.T("Host writes", "Команды записи");
            values[13] = N0(smart.HostWriteCommands.ToDouble());

            keys[14] = Loc.T("Warning temp time", "Темп. выше порога");
            values[14] = N0(smart.WarningTempMinutes) + " " + Loc.T("min", "мин");
            colors[14] = smart.WarningTempMinutes > 0 ? Theme.Yellow : Theme.Text;

            keys[15] = Loc.T("Critical temp time", "Крит. перегрев");
            values[15] = N0(smart.CriticalTempMinutes) + " " + Loc.T("min", "мин");
            colors[15] = smart.CriticalTempMinutes > 0 ? Theme.Red : Theme.Text;

            for (int i = 0; i < SmartValueCount; i++)
            {
                _smartKeys[i].Text = keys[i];
                _smartValues[i].Text = values[i];
                _smartValues[i].ForeColor = colors[i];
                _tips.SetToolTip(_smartValues[i], values[i]);
            }
        }

        private void RenderVolumes(DiskInfo disk)
        {
            List<VolumeInfo> volumes = GetDisplayedVolumes(disk);
            long total = 0;
            long free = 0;
            foreach (VolumeInfo volume in volumes)
            {
                total += volume.TotalBytes;
                free += volume.FreeBytes;
            }
            if (volumes.Count == 0)
            {
                _volumesSummary.Text = Loc.T("No mounted volumes found for this drive.", "Смонтированные тома этого диска не найдены.");
                _volumesSummary.ForeColor = Theme.Muted;
                for (int i = 0; i < VolumeRowCount; i++) _volumeRows[i].Visible = false;
                return;
            }

            double freePercent = total > 0 ? free * 100.0 / total : 0;
            _volumesSummary.Text = Loc.F("Total: {0} free of {1} ({2}% free)", "Всего: свободно {0} из {1} ({2}% свободно)",
                FormatSize(free), FormatSize(total), freePercent.ToString("0.#", Num));
            _volumesSummary.ForeColor = freePercent >= 10 ? Theme.Muted : (freePercent >= 5 ? Theme.Yellow : Theme.Red);

            int shown = Math.Min(volumes.Count, VolumeRowCount);
            for (int i = 0; i < VolumeRowCount; i++)
            {
                if (i >= shown)
                {
                    _volumeRows[i].Visible = false;
                    continue;
                }
                VolumeInfo volume = volumes[i];
                _volumeRows[i].Visible = true;
                double usedPercent = volume.UsedPercent;
                Color barColor = usedPercent >= 95 ? Theme.Red : (usedPercent >= 88 ? Theme.Yellow : Theme.Accent);
                string name = volume.Letter +
                    (string.IsNullOrEmpty(volume.Label) ? "" : " · " + volume.Label) +
                    (string.IsNullOrEmpty(volume.FileSystem) ? "" : " · " + volume.FileSystem);
                string detail = Loc.F("{0} used of {1} · {2} free", "{0} из {1} · свободно {2}",
                    FormatSize(volume.UsedBytes), FormatSize(volume.TotalBytes), FormatSize(volume.FreeBytes));
                _volumeRows[i].SetVolume(name, detail, usedPercent, barColor);
            }
            if (volumes.Count > VolumeRowCount)
            {
                _volumesSummary.Text += " · " + Loc.F("+{0} more", "ещё {0}", volumes.Count - VolumeRowCount);
            }
        }

        private void RenderActivity(DiskInfo disk)
        {
            DiskPerfInfo perf = disk != null ? disk.Perf : null;
            if (perf == null || !perf.Available)
            {
                string extra = Loc.T("No performance data", "Нет данных о нагрузке");
                _readCard.SetValue("—", "", Theme.Muted, extra);
                _writeCard.SetValue("—", "", Theme.Muted, extra);
                _busyCard.SetValue("—", "", Theme.Muted, extra);
                _queueCard.SetValue("—", "", Theme.Muted, extra);
                return;
            }

            string mbs = Loc.T("MB/s", "МБ/с");
            double readMbs = perf.ReadBytesPerSec / (1024.0 * 1024.0);
            double writeMbs = perf.WriteBytesPerSec / (1024.0 * 1024.0);
            _readCard.SetValue(readMbs.ToString("0.0", Num), mbs, Theme.Blue, Loc.T("Physical disk read", "Чтение с диска"));
            _writeCard.SetValue(writeMbs.ToString("0.0", Num), mbs, Theme.Accent, Loc.T("Physical disk write", "Запись на диск"));

            double busy = Math.Max(0, Math.Min(100, perf.BusyPercent));
            Color busyColor = busy < 50 ? Theme.Green : (busy < 85 ? Theme.Yellow : Theme.Red);
            _busyCard.SetValue(busy.ToString("0", Num), "%", busyColor, Loc.T("Active time", "Время активности"));

            double queue = Math.Max(0, perf.QueueLength);
            Color queueColor = queue < 2 ? Theme.Text : (queue < 5 ? Theme.Yellow : Theme.Red);
            _queueCard.SetValue(queue.ToString("0.0", Num), "", queueColor, Loc.T("Average queue", "Средняя очередь"));
        }

        #endregion

        protected override void Dispose(bool disposing)
        {
            _disposed = true;
            if (disposing)
            {
                if (_timer != null)
                {
                    try
                    {
                        _timer.Stop();
                        _timer.Tick -= OnTick;
                        _timer.Dispose();
                    }
                    catch { }
                }
                if (_tips != null)
                {
                    try { _tips.Dispose(); } catch { }
                }
            }
            base.Dispose(disposing);
        }
    }

    internal sealed class VolumeRow : Panel
    {
        private readonly Label _name;
        private readonly Label _detail;
        private readonly UsageBar _bar;

        public VolumeRow()
        {
            BackColor = Theme.Card;
            SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer | ControlStyles.ResizeRedraw, true);

            _name = new Label();
            _name.AutoSize = false;
            _name.AutoEllipsis = true;
            _name.Font = Theme.FontBold;
            _name.ForeColor = Theme.Text;
            _name.BackColor = Theme.Card;
            _name.TextAlign = ContentAlignment.MiddleLeft;
            Controls.Add(_name);

            _detail = new Label();
            _detail.AutoSize = false;
            _detail.AutoEllipsis = true;
            _detail.Font = Theme.FontSmall;
            _detail.ForeColor = Theme.Muted;
            _detail.BackColor = Theme.Card;
            _detail.TextAlign = ContentAlignment.MiddleRight;
            Controls.Add(_detail);

            _bar = new UsageBar();
            _bar.Height = 6;
            _bar.BackColor = Theme.Card;
            Controls.Add(_bar);

            Resize += delegate { LayoutChildren(); };
            LayoutChildren();
        }

        public void SetVolume(string name, string detail, double percent, Color color)
        {
            _name.Text = name;
            _detail.Text = detail;
            _bar.Value = percent;
            _bar.BarColor = color;
        }

        private void LayoutChildren()
        {
            int width = Math.Max(10, ClientSize.Width);
            int half = width / 2;
            _name.Location = new Point(0, 0);
            _name.Size = new Size(Math.Max(40, half - 4), 18);
            _detail.Location = new Point(half, 0);
            _detail.Size = new Size(Math.Max(40, width - half), 18);
            _bar.Location = new Point(0, 22);
            _bar.Size = new Size(width, 6);
        }
    }

    internal sealed class UsageBar : Control
    {
        private double _value;
        private Color _barColor = Theme.Accent;

        public double Value
        {
            get { return _value; }
            set
            {
                double v = Math.Max(0, Math.Min(100, value));
                if (Math.Abs(v - _value) < 0.01) return;
                _value = v;
                Invalidate();
            }
        }

        public Color BarColor
        {
            get { return _barColor; }
            set
            {
                if (_barColor == value) return;
                _barColor = value;
                Invalidate();
            }
        }

        public UsageBar()
        {
            SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer | ControlStyles.ResizeRedraw, true);
            // Индикатор только отображает значение: не берёт фокус и не вызывает
            // прокрутку страницы при открытии.
            SetStyle(ControlStyles.Selectable, false);
            TabStop = false;
        }

        protected override void OnPaint(PaintEventArgs e)
        {
            Graphics g = e.Graphics;
            g.SmoothingMode = SmoothingMode.AntiAlias;
            g.Clear(Parent != null ? Parent.BackColor : Theme.Card);

            int width = Math.Max(2, Width);
            int height = Math.Max(2, Height);
            Rectangle trackRect = new Rectangle(0, 0, width - 1, height - 1);
            int radius = Math.Max(1, height / 2);
            using (GraphicsPath track = Theme.RoundRect(trackRect, radius))
            using (var brush = new SolidBrush(Theme.Surface))
                g.FillPath(brush, track);

            int fillWidth = (int)Math.Round((width - 1) * (_value / 100.0));
            if (fillWidth > 0)
            {
                fillWidth = Math.Max(fillWidth, Math.Min(height - 1, width - 1));
                Rectangle fillRect = new Rectangle(0, 0, Math.Min(fillWidth, width - 1), height - 1);
                using (GraphicsPath fill = Theme.RoundRect(fillRect, radius))
                using (var brush = new SolidBrush(_barColor))
                    g.FillPath(brush, fill);
            }
        }
    }
}
