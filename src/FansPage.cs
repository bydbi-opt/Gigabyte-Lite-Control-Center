using System;
using System.Collections.Generic;
using System.Drawing;
using System.Windows.Forms;

namespace GigabyteLite
{
    internal sealed class FansPage : AppPage
    {
        private readonly MetricCard _cpu;
        private readonly MetricCard _gpu;
        private readonly MetricCard _fan1;
        private readonly MetricCard _fan2;
        private readonly MetricCard _fan3;
        private readonly MetricCard _fan4;
        private readonly FlatButton[] _presetButtons;
        private readonly FlatButton _tabFixed;
        private readonly FlatButton _tabCurve;
        private readonly Panel _fixedPanel;
        private readonly Panel _curvePanel;
        private readonly Slider _fixedSlider;
        private readonly Label _fixedValue;
        private readonly FanCurveEditor _editor;

        public FansPage(MainForm host)
            : base(host, Loc.T("Fans", "Вентиляторы"), Loc.T("Cooling modes and a custom curve", "Режимы охлаждения и пользовательская кривая"))
        {
            AddFeatureGate(Feature.Fans);

            var metrics = new TableLayoutPanel();
            metrics.RowCount = 1;
            metrics.Dock = DockStyle.Fill;
            metrics.BackColor = Theme.Bg;
            metrics.Margin = new Padding(0);

            _cpu = new MetricCard(Loc.T("CPU", "Процессор"));
            _gpu = new MetricCard(Loc.T("GPU", "Видеокарта"));
            _fan1 = new MetricCard(Loc.T("Fan 1", "Вентилятор 1"));
            _fan2 = new MetricCard(Loc.T("Fan 2", "Вентилятор 2"));
            _fan3 = Host.FanCount > 2 ? new MetricCard(Loc.T("Fan 3", "Вентилятор 3")) : null;
            _fan4 = Host.FanCount > 3 ? new MetricCard(Loc.T("Fan 4", "Вентилятор 4")) : null;

            var cards = new List<MetricCard> { _cpu, _gpu, _fan1, _fan2 };
            if (_fan3 != null) cards.Add(_fan3);
            if (_fan4 != null) cards.Add(_fan4);
            metrics.ColumnCount = cards.Count;
            for (int i = 0; i < cards.Count; i++)
                metrics.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 100f / cards.Count));
            for (int i = 0; i < cards.Count; i++)
            {
                cards[i].Dock = DockStyle.Fill;
                cards[i].Margin = new Padding(i == 0 ? 0 : 6, 0, i == cards.Count - 1 ? 0 : 6, 0);
                metrics.Controls.Add(cards[i]);
            }
            AddControl(metrics, 118);

            var presetCard = new CardPanel();
            var presetTitle = Theme.Title(Loc.T("Cooling profile", "Профиль охлаждения"));
            presetTitle.Location = new Point(16, 14);
            presetCard.Controls.Add(presetTitle);
            var presetHint = Theme.Caption(Loc.T(
                "The profile applies immediately. Turbo enables maximum fan speed.",
                "Профиль применяется сразу. Турбо включает максимальные обороты."));
            presetHint.Location = new Point(16, 106);
            presetCard.Controls.Add(presetHint);

            string[] names =
            {
                Loc.T("Normal", "Обычный"),
                Loc.T("Quiet", "Тихий"),
                Loc.T("Gaming", "Игровой"),
                Loc.T("Turbo", "Турбо"),
                Loc.T("Fixed speed", "Фикс. скорость"),
                Loc.T("Custom curve", "Своя кривая")
            };
            _presetButtons = new FlatButton[6];
            var row = new TableLayoutPanel();
            row.ColumnCount = 6;
            row.RowCount = 1;
            row.BackColor = Theme.Card;
            row.Location = new Point(16, 48);
            row.Size = new Size(700, 42);
            for (int i = 0; i < 6; i++) row.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 16.66f));
            for (int i = 0; i < 6; i++)
            {
                var b = new FlatButton();
                b.Text = names[i];
                b.Dock = DockStyle.Fill;
                b.Margin = new Padding(i == 0 ? 0 : 4, 0, i == 5 ? 0 : 4, 0);
                int idx = i;
                b.Click += delegate { OnPresetClicked(idx); };
                _presetButtons[i] = b;
                row.Controls.Add(b, i, 0);
            }
            presetCard.Controls.Add(row);
            Theme.BindWidth(presetCard, row, 16, 16);
            AddControl(presetCard, 138);

            var customCard = new CardPanel();
            var customTitle = Theme.Title(Loc.T("Custom mode", "Пользовательский режим"));
            customTitle.Location = new Point(16, 14);
            customCard.Controls.Add(customTitle);

            _tabFixed = new FlatButton();
            _tabFixed.Text = Loc.T("Fixed speed", "Фиксированная скорость");
            _tabFixed.Size = new Size(190, 32);
            _tabFixed.Location = new Point(16, 48);
            _tabFixed.Click += delegate { ShowTab(false); };
            customCard.Controls.Add(_tabFixed);

            _tabCurve = new FlatButton();
            _tabCurve.Text = Loc.T("Custom curve", "Своя кривая");
            _tabCurve.Size = new Size(150, 32);
            _tabCurve.Location = new Point(214, 48);
            _tabCurve.Click += delegate { ShowTab(true); };
            customCard.Controls.Add(_tabCurve);

            _fixedPanel = new Panel();
            _fixedPanel.BackColor = Theme.Card;
            _fixedPanel.Location = new Point(16, 96);
            _fixedPanel.Size = new Size(700, 170);
            customCard.Controls.Add(_fixedPanel);

            var fixedCaption = Theme.Caption(Loc.T("Speed of all fans, %", "Обороты всех вентиляторов, %"));
            fixedCaption.Location = new Point(0, 6);
            _fixedPanel.Controls.Add(fixedCaption);

            _fixedSlider = new Slider();
            _fixedSlider.Minimum = 25;
            _fixedSlider.Maximum = 100;
            _fixedSlider.Step = 5;
            _fixedSlider.Value = Host.Settings.FanFixedPercent;
            _fixedSlider.Location = new Point(0, 32);
            _fixedSlider.Size = new Size(440, 30);
            _fixedSlider.ValueChanged += delegate { UpdateFixedLabel(); };
            _fixedPanel.Controls.Add(_fixedSlider);

            _fixedValue = new Label();
            _fixedValue.Font = new Font("Segoe UI Semibold", 17f, FontStyle.Regular);
            _fixedValue.ForeColor = Theme.Text;
            _fixedValue.BackColor = Color.Transparent;
            _fixedValue.AutoSize = false;
            _fixedValue.TextAlign = ContentAlignment.MiddleRight;
            _fixedValue.Location = new Point(450, 28);
            _fixedValue.Size = new Size(100, 36);
            _fixedPanel.Controls.Add(_fixedValue);

            var applyFixed = new FlatButton();
            applyFixed.Text = Loc.T("Apply", "Применить");
            applyFixed.Selected = true;
            applyFixed.Size = new Size(130, 36);
            applyFixed.Location = new Point(0, 80);
            applyFixed.Click += delegate { Host.ApplyFanFixed(_fixedSlider.Value); };
            _fixedPanel.Controls.Add(applyFixed);

            var fixedHint = Theme.Caption(Loc.T(
                "Minimum 25%: the laptop does not go lower. The value is saved in the profile.",
                "Минимум 25%: ниже ноутбук не опускает обороты. Значение сохраняется в профиль."));
            fixedHint.Location = new Point(0, 128);
            _fixedPanel.Controls.Add(fixedHint);

            _curvePanel = new Panel();
            _curvePanel.BackColor = Theme.Card;
            _curvePanel.Location = new Point(16, 96);
            _curvePanel.Size = new Size(700, 330);
            _curvePanel.Visible = false;
            customCard.Controls.Add(_curvePanel);
            Theme.BindWidth(customCard, _fixedPanel, 16, 16);
            Theme.BindWidth(customCard, _curvePanel, 16, 16);

            _editor = new FanCurveEditor();
            _editor.Location = new Point(0, 0);
            _editor.Size = new Size(700, 270);
            _editor.SetCurve(Host.Settings.CurveTemps, Host.Settings.CurveDuties);
            _curvePanel.Controls.Add(_editor);
            Theme.BindWidth(_curvePanel, _editor, 0, 0);

            var applyCurve = new FlatButton();
            applyCurve.Text = Loc.T("Apply curve", "Применить кривую");
            applyCurve.Selected = true;
            applyCurve.Size = new Size(160, 36);
            applyCurve.Location = new Point(0, 280);
            applyCurve.Click += delegate { Host.ApplyFanCurve(_editor.GetTemps(), _editor.GetDuties()); };
            _curvePanel.Controls.Add(applyCurve);

            var resetCurve = new FlatButton();
            resetCurve.Text = Loc.T("Reset", "Сбросить");
            resetCurve.Size = new Size(110, 36);
            resetCurve.Location = new Point(168, 280);
            resetCurve.Click += delegate { _editor.ResetCurve(); };
            _curvePanel.Controls.Add(resetCurve);

            var readCurve = new FlatButton();
            readCurve.Text = Loc.T("Read from EC", "Считать из EC");
            readCurve.Size = new Size(140, 36);
            readCurve.Location = new Point(286, 280);
            readCurve.Click += delegate { Host.ReadCurrentCurve(_editor); };
            _curvePanel.Controls.Add(readCurve);

            AddControl(customCard, 438);

            var noteCard = new CardPanel();
            var note = Theme.Caption(Loc.T(
                "Curve points: temperature (°C) and fan speed (%). The curve must increase — the application will not allow a dangerous profile. Settings are stored in ProgramData\\GigabyteLite.",
                "Точки кривой: температура (°C) и обороты (%). Кривая должна возрастать — приложение не позволит задать опасный профиль. Настройки хранятся в ProgramData\\GigabyteLite."));
            note.Location = new Point(16, 14);
            note.AutoSize = false;
            note.Size = new Size(700, 40);
            noteCard.Controls.Add(note);
            Theme.BindWidth(noteCard, note, 16, 16);
            AddControl(noteCard, 68);

            ShowTab(Host.Settings.FanMode == 5);
            UpdateFixedLabel();
        }

        private void OnPresetClicked(int index)
        {
            switch (index)
            {
                case 0: Host.ApplyFanPreset(FanPreset.Normal); break;
                case 1: Host.ApplyFanPreset(FanPreset.Quiet); break;
                case 2: Host.ApplyFanPreset(FanPreset.Gaming); break;
                case 3: Host.ApplyFanPreset(FanPreset.Turbo); break;
                case 4:
                    ShowTab(false);
                    Host.ApplyFanFixed(_fixedSlider.Value);
                    break;
                case 5:
                    ShowTab(true);
                    Host.ApplyFanCurve(_editor.GetTemps(), _editor.GetDuties());
                    break;
            }
        }

        private void ShowTab(bool curve)
        {
            _fixedPanel.Visible = !curve;
            _curvePanel.Visible = curve;
            _tabFixed.Selected = !curve;
            _tabCurve.Selected = curve;
        }

        private void UpdateFixedLabel()
        {
            _fixedValue.Text = _fixedSlider.Value + "%";
        }

        public void LoadCurve(int[] temps, int[] duties)
        {
            _editor.SetCurve(temps, duties);
        }

        public void SyncFromSettings()
        {
            _fixedSlider.Value = Host.Settings.FanFixedPercent;
            _editor.SetCurve(Host.Settings.CurveTemps, Host.Settings.CurveDuties);
            ShowTab(Host.Settings.FanMode == 5);
            UpdateFixedLabel();
        }

        public override void UpdateSnapshot(Snapshot s)
        {
            _cpu.SetValue(s.CpuTemp >= 0 ? s.CpuTemp.ToString() : "—", "°C", Theme.TempColor(s.CpuTemp),
                Loc.T("Core temperature", "Температура ядер"));
            _gpu.SetValue(s.GpuTemp >= 0 ? s.GpuTemp.ToString() : "—", "°C", Theme.TempColor(s.GpuTemp),
                Loc.T("GPU temperature", "Температура GPU"));
            _fan1.SetValue(s.Fan1Rpm.ToString(), Loc.T("rpm", "об/мин"), Theme.Text, Loc.T("PWM ", "ШИМ ") + s.CpuDuty);
            _fan2.SetValue(s.Fan2Rpm.ToString(), Loc.T("rpm", "об/мин"), Theme.Text, Loc.T("PWM ", "ШИМ ") + s.GpuDuty);
            if (_fan3 != null)
                _fan3.SetValue(s.Fan3Rpm.ToString(), Loc.T("rpm", "об/мин"), Theme.Text,
                    Loc.T("PWM ", "ШИМ ") + (s.Fan3Duty > 0 ? s.Fan3Duty.ToString() : "—"));
            if (_fan4 != null)
                _fan4.SetValue(s.Fan4Rpm.ToString(), Loc.T("rpm", "об/мин"), Theme.Text,
                    Loc.T("PWM ", "ШИМ ") + (s.Fan4Duty > 0 ? s.Fan4Duty.ToString() : "—"));

            FanPreset preset = s.DetectPreset();
            for (int i = 0; i < _presetButtons.Length; i++)
                _presetButtons[i].Selected = (int)preset == i;
        }
    }
}
