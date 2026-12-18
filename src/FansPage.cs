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
        private readonly MetricCard _fanCpu;
        private readonly MetricCard _fanGpu;
        private readonly MetricCard _fan3;
        private readonly MetricCard _fan4;

        private readonly FlatButton _typeClassic;
        private readonly FlatButton _typeIndependent;
        private readonly Panel _classicPanel;
        private readonly CardPanel _independentCard;

        private readonly FlatButton[] _presetButtons;
        private readonly FlatButton _tabFixed;
        private readonly FlatButton _tabCurve;
        private readonly Panel _fixedPanel;
        private readonly Panel _curvePanel;
        private readonly Slider _fixedSlider;
        private readonly Label _fixedValue;
        private readonly FanCurveEditor _editor;

        private readonly FanCurveEditor _cpuEditor;
        private readonly FanCurveEditor _gpuEditor;
        private readonly Label _cpuLive1;
        private readonly Label _cpuLive2;
        private readonly Label _gpuLive1;
        private readonly Label _gpuLive2;
        private readonly Label _indTitle;
        private readonly Label _indDetail;
        private readonly Label _indError;

        private Snapshot _snapshot;
        private IndependentFanStatus _independentState = new IndependentFanStatus();

        public FansPage(MainForm host)
            : base(host, Loc.T("Fans", "Вентиляторы"), Loc.T("Cooling modes, independent CPU/GPU curves and live fan status",
                "Режимы охлаждения, независимые кривые CPU/GPU и состояние вентиляторов"))
        {
            AddFeatureGate(Feature.Fans);

            var metrics = new TableLayoutPanel();
            metrics.RowCount = 1;
            metrics.Dock = DockStyle.Fill;
            metrics.BackColor = Theme.Bg;
            metrics.Margin = new Padding(0);

            _cpu = new MetricCard(Loc.T("CPU", "Процессор"));
            _gpu = new MetricCard(Loc.T("GPU", "Видеокарта"));
            _fanCpu = new MetricCard(Loc.T("CPU fan", "Вентилятор CPU"));
            _fanGpu = new MetricCard(Loc.T("GPU fan", "Вентилятор GPU"));
            _fan3 = Host.FanCount > 2 ? new MetricCard(Loc.T("Fan 3", "Вентилятор 3")) : null;
            _fan4 = Host.FanCount > 3 ? new MetricCard(Loc.T("Fan 4", "Вентилятор 4")) : null;

            var cards = new List<MetricCard> { _cpu, _gpu, _fanCpu, _fanGpu };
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

            // Выбор типа управления вентиляторами.
            var typeCard = new CardPanel();
            var typeTitle = Theme.Title(Loc.T("Fan control type", "Тип управления вентиляторами"));
            typeTitle.Location = new Point(16, 14);
            typeCard.Controls.Add(typeTitle);

            var typeHint = Theme.Caption(Loc.T(
                "Classic keeps the GCC-like presets, fixed speed and 15-point EC curve. Independent drives the CPU fan only from CPU temperature and the GPU fan only from GPU temperature, smoothly updating twice per second.",
                "«Классический» сохраняет режимы GCC, фиксированную скорость и 15-точечную кривую EC. «Независимые» управляют вентилятором CPU только по температуре CPU, а вентилятором GPU — только по температуре GPU, плавно обновляя обороты дважды в секунду."));
            typeHint.AutoSize = false;
            typeHint.Size = new Size(700, 50);
            typeHint.Location = new Point(16, 38);
            typeCard.Controls.Add(typeHint);
            Theme.BindWidth(typeCard, typeHint, 16, 16);

            _typeClassic = new FlatButton();
            _typeClassic.Text = Loc.T("Classic (as in GCC)", "Классический (как в GCC)");
            _typeClassic.Size = new Size(270, 36);
            _typeClassic.Location = new Point(16, 96);
            _typeClassic.Click += delegate { Host.ApplyFanControlType((int)FanControlKind.Classic); };
            typeCard.Controls.Add(_typeClassic);

            _typeIndependent = new FlatButton();
            _typeIndependent.Text = Loc.T("Independent fans (CPU/GPU)", "Независимые вентиляторы (CPU/GPU)");
            _typeIndependent.Size = new Size(290, 36);
            _typeIndependent.Location = new Point(298, 96);
            _typeIndependent.Click += delegate { Host.ApplyFanControlType((int)FanControlKind.Independent); };
            typeCard.Controls.Add(_typeIndependent);
            AddControl(typeCard, 146);

            var modePanel = new Panel();
            modePanel.BackColor = Theme.Bg;
            modePanel.Size = new Size(700, 612);

            _classicPanel = new Panel();
            _classicPanel.BackColor = Theme.Bg;
            _classicPanel.Location = new Point(0, 0);
            _classicPanel.Size = new Size(700, 612);
            modePanel.Controls.Add(_classicPanel);
            Theme.BindWidth(modePanel, _classicPanel, 0, 0);

            var presetCard = new CardPanel();
            presetCard.Location = new Point(0, 0);
            presetCard.Size = new Size(700, 138);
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
            _classicPanel.Controls.Add(presetCard);
            Theme.BindWidth(_classicPanel, presetCard, 0, 0);

            var customCard = new CardPanel();
            customCard.Location = new Point(0, 152);
            customCard.Size = new Size(700, 438);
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

            _classicPanel.Controls.Add(customCard);
            Theme.BindWidth(_classicPanel, customCard, 0, 0);

            // Независимый режим: две отдельные кривые CPU и GPU + живой статус.
            _independentCard = new CardPanel();
            _independentCard.Location = new Point(0, 0);
            _independentCard.Size = new Size(700, 612);
            _independentCard.Visible = false;
            modePanel.Controls.Add(_independentCard);
            Theme.BindWidth(modePanel, _independentCard, 0, 0);

            var indTitle = Theme.Title(Loc.T("Independent fan control", "Независимое управление вентиляторами"));
            indTitle.Location = new Point(16, 14);
            _independentCard.Controls.Add(indTitle);

            var indIntro = Theme.Caption(Loc.T(
                "The CPU fan follows only CPU temperature, the GPU fan follows only GPU temperature. Duties are interpolated continuously and written every 0.5 s — there is no stepped EC curve. Range: 30–100 °C and 25–100%.",
                "Вентилятор CPU следует только за температурой CPU, вентилятор GPU — только за температурой GPU. ШИМ интерполируется непрерывно и записывается каждые 0,5 с — без ступенчатой кривой EC. Диапазон: 30–100 °C и 25–100%."));
            indIntro.AutoSize = false;
            indIntro.Size = new Size(700, 50);
            indIntro.Location = new Point(16, 40);
            _independentCard.Controls.Add(indIntro);
            Theme.BindWidth(_independentCard, indIntro, 16, 16);

            var columns = new TableLayoutPanel();
            columns.ColumnCount = 2;
            columns.RowCount = 1;
            columns.BackColor = Theme.Card;
            columns.Location = new Point(16, 94);
            columns.Size = new Size(700, 354);
            columns.Margin = new Padding(0);
            columns.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 50f));
            columns.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 50f));
            columns.RowStyles.Add(new RowStyle(SizeType.Percent, 100f));
            _independentCard.Controls.Add(columns);
            Theme.BindWidth(_independentCard, columns, 16, 16);

            var cpuCol = new Panel();
            cpuCol.Dock = DockStyle.Fill;
            cpuCol.Margin = new Padding(0, 0, 8, 0);
            cpuCol.BackColor = Theme.Card;
            columns.Controls.Add(cpuCol, 0, 0);

            var cpuBar = new Panel();
            cpuBar.BackColor = Theme.Accent;
            cpuBar.Location = new Point(0, 4);
            cpuBar.Size = new Size(4, 16);
            cpuCol.Controls.Add(cpuBar);

            var cpuColTitle = new Label();
            cpuColTitle.Text = Loc.T("CPU fan · only CPU temperature", "Вентилятор CPU · только температура CPU");
            cpuColTitle.Font = Theme.FontBold;
            cpuColTitle.ForeColor = Theme.Text;
            cpuColTitle.BackColor = Color.Transparent;
            cpuColTitle.AutoSize = false;
            cpuColTitle.AutoEllipsis = true;
            cpuColTitle.Location = new Point(10, 2);
            cpuColTitle.Size = new Size(300, 20);
            cpuCol.Controls.Add(cpuColTitle);
            Theme.BindWidth(cpuCol, cpuColTitle, 10, 0);

            _cpuEditor = new FanCurveEditor();
            _cpuEditor.Location = new Point(0, 26);
            _cpuEditor.Size = new Size(330, 246);
            _cpuEditor.CurveColor = Theme.Accent;
            _cpuEditor.SetDefaultCurve(Settings.DefaultIndependentCpuTemps(), Settings.DefaultIndependentCpuDuties());
            _cpuEditor.SetCurve(Host.Settings.IndependentCpuTemps, Host.Settings.IndependentCpuDuties);
            cpuCol.Controls.Add(_cpuEditor);
            Theme.BindWidth(cpuCol, _cpuEditor, 0, 0);

            var cpuReset = new FlatButton();
            cpuReset.Text = Loc.T("Reset curve", "Сбросить кривую");
            cpuReset.Size = new Size(124, 30);
            cpuReset.Location = new Point(0, 276);
            cpuReset.Click += delegate { _cpuEditor.ResetCurve(); };
            cpuCol.Controls.Add(cpuReset);

            var cpuHint = Theme.Caption(Loc.T("Drag points · 30–100 °C, 25–100%", "Тяните точки · 30–100 °C, 25–100%"));
            cpuHint.AutoSize = false;
            cpuHint.AutoEllipsis = true;
            cpuHint.Location = new Point(132, 283);
            cpuHint.Size = new Size(210, 18);
            cpuCol.Controls.Add(cpuHint);
            Theme.BindWidth(cpuCol, cpuHint, 132, 0);

            _cpuLive1 = new Label();
            _cpuLive1.Font = Theme.FontBold;
            _cpuLive1.ForeColor = Theme.Text;
            _cpuLive1.BackColor = Color.Transparent;
            _cpuLive1.AutoSize = false;
            _cpuLive1.AutoEllipsis = true;
            _cpuLive1.Location = new Point(0, 310);
            _cpuLive1.Size = new Size(330, 18);
            cpuCol.Controls.Add(_cpuLive1);
            Theme.BindWidth(cpuCol, _cpuLive1, 0, 0);

            _cpuLive2 = new Label();
            _cpuLive2.Font = Theme.FontSmall;
            _cpuLive2.ForeColor = Theme.Muted;
            _cpuLive2.BackColor = Color.Transparent;
            _cpuLive2.AutoSize = false;
            _cpuLive2.AutoEllipsis = true;
            _cpuLive2.Location = new Point(0, 329);
            _cpuLive2.Size = new Size(330, 18);
            cpuCol.Controls.Add(_cpuLive2);
            Theme.BindWidth(cpuCol, _cpuLive2, 0, 0);

            var gpuCol = new Panel();
            gpuCol.Dock = DockStyle.Fill;
            gpuCol.Margin = new Padding(8, 0, 0, 0);
            gpuCol.BackColor = Theme.Card;
            columns.Controls.Add(gpuCol, 1, 0);

            var gpuBar = new Panel();
            gpuBar.BackColor = Theme.Blue;
            gpuBar.Location = new Point(0, 4);
            gpuBar.Size = new Size(4, 16);
            gpuCol.Controls.Add(gpuBar);

            var gpuColTitle = new Label();
            gpuColTitle.Text = Loc.T("GPU fan · only GPU temperature", "Вентилятор GPU · только температура GPU");
            gpuColTitle.Font = Theme.FontBold;
            gpuColTitle.ForeColor = Theme.Text;
            gpuColTitle.BackColor = Color.Transparent;
            gpuColTitle.AutoSize = false;
            gpuColTitle.AutoEllipsis = true;
            gpuColTitle.Location = new Point(10, 2);
            gpuColTitle.Size = new Size(300, 20);
            gpuCol.Controls.Add(gpuColTitle);
            Theme.BindWidth(gpuCol, gpuColTitle, 10, 0);

            _gpuEditor = new FanCurveEditor();
            _gpuEditor.Location = new Point(0, 26);
            _gpuEditor.Size = new Size(330, 246);
            _gpuEditor.CurveColor = Theme.Blue;
            _gpuEditor.SetDefaultCurve(Settings.DefaultIndependentGpuTemps(), Settings.DefaultIndependentGpuDuties());
            _gpuEditor.SetCurve(Host.Settings.IndependentGpuTemps, Host.Settings.IndependentGpuDuties);
            gpuCol.Controls.Add(_gpuEditor);
            Theme.BindWidth(gpuCol, _gpuEditor, 0, 0);

            var gpuReset = new FlatButton();
            gpuReset.Text = Loc.T("Reset curve", "Сбросить кривую");
            gpuReset.Size = new Size(124, 30);
            gpuReset.Location = new Point(0, 276);
            gpuReset.Click += delegate { _gpuEditor.ResetCurve(); };
            gpuCol.Controls.Add(gpuReset);

            var gpuHint = Theme.Caption(Loc.T("Drag points · 30–100 °C, 25–100%", "Тяните точки · 30–100 °C, 25–100%"));
            gpuHint.AutoSize = false;
            gpuHint.AutoEllipsis = true;
            gpuHint.Location = new Point(132, 283);
            gpuHint.Size = new Size(210, 18);
            gpuCol.Controls.Add(gpuHint);
            Theme.BindWidth(gpuCol, gpuHint, 132, 0);

            _gpuLive1 = new Label();
            _gpuLive1.Font = Theme.FontBold;
            _gpuLive1.ForeColor = Theme.Text;
            _gpuLive1.BackColor = Color.Transparent;
            _gpuLive1.AutoSize = false;
            _gpuLive1.AutoEllipsis = true;
            _gpuLive1.Location = new Point(0, 310);
            _gpuLive1.Size = new Size(330, 18);
            gpuCol.Controls.Add(_gpuLive1);
            Theme.BindWidth(gpuCol, _gpuLive1, 0, 0);

            _gpuLive2 = new Label();
            _gpuLive2.Font = Theme.FontSmall;
            _gpuLive2.ForeColor = Theme.Muted;
            _gpuLive2.BackColor = Color.Transparent;
            _gpuLive2.AutoSize = false;
            _gpuLive2.AutoEllipsis = true;
            _gpuLive2.Location = new Point(0, 329);
            _gpuLive2.Size = new Size(330, 18);
            gpuCol.Controls.Add(_gpuLive2);
            Theme.BindWidth(gpuCol, _gpuLive2, 0, 0);

            var applyIndependent = new FlatButton();
            applyIndependent.Text = Loc.T("Apply curves", "Применить кривые");
            applyIndependent.Selected = true;
            applyIndependent.Size = new Size(190, 36);
            applyIndependent.Location = new Point(16, 458);
            applyIndependent.Click += delegate
            {
                Host.ApplyIndependentCurves(_cpuEditor.GetTemps(), _cpuEditor.GetDuties(),
                    _gpuEditor.GetTemps(), _gpuEditor.GetDuties());
            };
            _independentCard.Controls.Add(applyIndependent);

            var resetBoth = new FlatButton();
            resetBoth.Text = Loc.T("Reset both curves", "Сбросить обе кривые");
            resetBoth.Size = new Size(160, 36);
            resetBoth.Location = new Point(214, 458);
            resetBoth.Click += delegate
            {
                _cpuEditor.ResetCurve();
                _gpuEditor.ResetCurve();
            };
            _independentCard.Controls.Add(resetBoth);

            var liveHint = Theme.Caption(Loc.T("Closed loop updates every 0.5 s.", "Контур обновляется каждые 0,5 с."));
            liveHint.AutoSize = false;
            liveHint.AutoEllipsis = true;
            liveHint.Location = new Point(386, 467);
            liveHint.Size = new Size(300, 18);
            _independentCard.Controls.Add(liveHint);
            Theme.BindWidth(_independentCard, liveHint, 386, 16);

            _indTitle = new Label();
            _indTitle.Font = new Font("Segoe UI Semibold", 9.5f, FontStyle.Regular);
            _indTitle.ForeColor = Theme.Text;
            _indTitle.BackColor = Color.Transparent;
            _indTitle.AutoSize = false;
            _indTitle.AutoEllipsis = true;
            _indTitle.Location = new Point(16, 504);
            _indTitle.Size = new Size(660, 20);
            _independentCard.Controls.Add(_indTitle);
            Theme.BindWidth(_independentCard, _indTitle, 16, 16);

            _indDetail = Theme.Caption("");
            _indDetail.AutoSize = false;
            _indDetail.Location = new Point(16, 526);
            _indDetail.Size = new Size(660, 32);
            _independentCard.Controls.Add(_indDetail);
            Theme.BindWidth(_independentCard, _indDetail, 16, 16);

            _indError = Theme.Caption("");
            _indError.AutoSize = false;
            _indError.ForeColor = Theme.Yellow;
            _indError.Location = new Point(16, 560);
            _indError.Size = new Size(660, 40);
            _independentCard.Controls.Add(_indError);
            Theme.BindWidth(_independentCard, _indError, 16, 16);

            AddControl(modePanel, 612);

            var noteCard = new CardPanel();
            var note = Theme.Caption(Loc.T(
                "Curves use 15 points (temperature 30–100 °C, fan speed 25–100%). Both curves must increase — the application will not allow a dangerous profile. Settings are stored in ProgramData\\GigabyteLite.",
                "Кривые состоят из 15 точек (температура 30–100 °C, обороты 25–100%). Обе кривые должны возрастать — приложение не позволит задать опасный профиль. Настройки хранятся в ProgramData\\GigabyteLite."));
            note.Location = new Point(16, 14);
            note.AutoSize = false;
            note.Size = new Size(700, 40);
            noteCard.Controls.Add(note);
            Theme.BindWidth(noteCard, note, 16, 16);
            AddControl(noteCard, 68);

            ShowTab(Host.Settings.FanMode == 5);
            UpdateFixedLabel();
            SyncFromSettings();
        }

        private void OnPresetClicked(int index)
        {
            if (Host.IndependentFanMode) return;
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
            if (IsDisposed || Host.Settings == null) return;
            Settings s = Host.Settings;
            _fixedSlider.Value = s.FanFixedPercent;
            _editor.SetCurve(s.CurveTemps, s.CurveDuties);
            ShowTab(s.FanMode == 5);
            UpdateFixedLabel();

            _cpuEditor.SetCurve(s.IndependentCpuTemps, s.IndependentCpuDuties);
            _gpuEditor.SetCurve(s.IndependentGpuTemps, s.IndependentGpuDuties);

            bool independent = s.FanControlType == (int)FanControlKind.Independent;
            _typeClassic.Selected = !independent;
            _typeIndependent.Selected = independent;
            _classicPanel.Visible = !independent;
            _independentCard.Visible = independent;
            UpdateIndependentLive();
        }

        public void UpdateIndependentState(IndependentFanStatus status)
        {
            if (IsDisposed) return;
            if (InvokeRequired)
            {
                try { BeginInvoke((MethodInvoker)delegate { UpdateIndependentState(status); }); } catch { }
                return;
            }
            _independentState = status != null ? status.Clone() : new IndependentFanStatus();
            UpdateIndependentLive();
        }

        private static string FormatTemp(int temp)
        {
            return temp >= 0 ? temp + " °C" : "—";
        }

        private void UpdateIndependentLive()
        {
            if (_cpuLive1 == null) return;
            IndependentFanStatus st = _independentState ?? new IndependentFanStatus();
            Snapshot snap = _snapshot;
            Settings cfg = Host.Settings;

            int cpuTemp = st.Active && !st.Blocked && st.CpuTemp >= 0 ? st.CpuTemp
                : (snap != null ? snap.CpuTemp : (st.Active ? st.CpuTemp : -1));
            int gpuTemp = st.Active && !st.Blocked && st.GpuTemp >= 0 ? st.GpuTemp
                : (snap != null ? snap.GpuTemp : (st.Active ? st.GpuTemp : -1));

            int cpuDuty;
            int gpuDuty;
            int cpuPercent;
            int gpuPercent;
            int cpuActual;
            int gpuActual;
            int cpuRpm;
            int gpuRpm;

            if (st.Active)
            {
                cpuDuty = st.CpuDuty;
                gpuDuty = st.GpuDuty;
                cpuPercent = st.CpuPercent;
                gpuPercent = st.GpuPercent;
                cpuActual = st.CpuActualDuty > 0 ? st.CpuActualDuty : st.CpuDuty;
                gpuActual = st.GpuActualDuty > 0 ? st.GpuActualDuty : st.GpuDuty;
                cpuRpm = st.CpuRpm;
                gpuRpm = st.GpuRpm;
            }
            else
            {
                cpuDuty = cpuTemp >= 0 ? HardwareManager.CurveDutyAt(cpuTemp, cfg.IndependentCpuTemps, cfg.IndependentCpuDuties) : 0;
                gpuDuty = gpuTemp >= 0 ? HardwareManager.CurveDutyAt(gpuTemp, cfg.IndependentGpuTemps, cfg.IndependentGpuDuties) : 0;
                cpuPercent = cpuDuty > 0 ? HardwareManager.DutyToPercent(cpuDuty) : 0;
                gpuPercent = gpuDuty > 0 ? HardwareManager.DutyToPercent(gpuDuty) : 0;
                cpuActual = snap != null ? snap.CpuDuty : 0;
                gpuActual = snap != null ? snap.GpuDuty : 0;
                cpuRpm = snap != null ? snap.CpuFanRpm : 0;
                gpuRpm = snap != null ? snap.GpuFanRpm : 0;
            }

            string curveArrow = Loc.T(" → curve ", " → кривая ");
            string targetArrow = Loc.T(" → target ", " → цель ");
            string safetyArrow = Loc.T(" → safety ", " → безопасность ");
            string cpuArrow = !st.Active ? curveArrow : (st.CpuTemp < 0 ? safetyArrow : targetArrow);
            string gpuArrow = !st.Active ? curveArrow : (st.GpuTemp < 0 ? safetyArrow : targetArrow);

            _cpuLive1.Text = "CPU " + FormatTemp(cpuTemp) + cpuArrow + cpuPercent + "% · PWM " + cpuDuty;
            _gpuLive1.Text = "GPU " + FormatTemp(gpuTemp) + gpuArrow + gpuPercent + "% · PWM " + gpuDuty;
            _cpuLive2.Text = Loc.T("PWM now ", "ШИМ факт. ") + cpuActual + " · " + cpuRpm + " " + Loc.T("rpm", "об/мин");
            _gpuLive2.Text = Loc.T("PWM now ", "ШИМ факт. ") + gpuActual + " · " + gpuRpm + " " + Loc.T("rpm", "об/мин");

            if (st.Active && st.Blocked)
            {
                _indTitle.Text = Loc.T("Independent control is paused", "Независимое управление приостановлено");
                _indTitle.ForeColor = Theme.Red;
                _indDetail.Text = st.Error ?? Loc.T(
                    "GCC is active or control is locked. Fan writes are stopped until control is unlocked.",
                    "GCC активен или управление заблокировано. Запись в вентиляторы остановлена до разблокировки.");
                _indError.Text = "";
            }
            else if (st.Active)
            {
                _indTitle.Text = Loc.T("Independent fan control is active", "Независимое управление вентиляторами активно");
                _indTitle.ForeColor = Theme.Green;
                string detail = Loc.T("Targets: ", "Цели: ") + "CPU " + st.CpuPercent + "% (PWM " + st.CpuDuty + ")" +
                    " · GPU " + st.GpuPercent + "% (PWM " + st.GpuDuty + ")";
                if (Host.ExtraFanCount > 0)
                {
                    detail += " · " + Loc.T("extra fans take the higher duty (PWM ",
                        "доп. вентиляторы получают максимум (ШИМ ") + st.ExtraDuty + ")";
                }
                else
                {
                    detail += " · " + Loc.T("RPM is mapped to this model's CPU/GPU tach channels.",
                        "обороты сопоставлены каналам CPU/GPU этой модели.");
                }
                _indDetail.Text = detail;
                _indError.Text = st.Error ?? "";
            }
            else
            {
                if (Host.IndependentFanMode)
                {
                    _indTitle.Text = Loc.T("Independent control is not running", "Независимое управление не запущено");
                    _indTitle.ForeColor = Theme.Yellow;
                    _indDetail.Text = Loc.T(
                        "Press Apply curves to start the closed-loop fan control. If profile restore at startup is disabled or was skipped, independent control stays off until applied.",
                        "Нажмите «Применить кривые», чтобы запустить замкнутый контур. Если восстановление профиля при запуске отключено или было пропущено, независимое управление остаётся выключенным до применения.");
                }
                else
                {
                    _indTitle.Text = Loc.T("Independent control is off", "Независимое управление выключено");
                    _indTitle.ForeColor = Theme.Muted;
                    _indDetail.Text = Loc.T("The curve preview above follows the current temperatures.",
                        "Предпросмотр кривых выше следует за текущими температурами.");
                }
                _indError.Text = "";
            }
        }

        public override void UpdateSnapshot(Snapshot s)
        {
            _snapshot = s;
            _cpu.SetValue(s.CpuTemp >= 0 ? s.CpuTemp.ToString() : "—", "°C", Theme.TempColor(s.CpuTemp),
                Loc.T("Core temperature", "Температура ядер"));
            _gpu.SetValue(s.GpuTemp >= 0 ? s.GpuTemp.ToString() : "—", "°C", Theme.TempColor(s.GpuTemp),
                Loc.T("GPU temperature", "Температура GPU"));
            _fanCpu.SetValue(s.CpuFanRpm.ToString(), Loc.T("rpm", "об/мин"), Theme.Text, Loc.T("PWM ", "ШИМ ") + s.CpuDuty);
            _fanGpu.SetValue(s.GpuFanRpm.ToString(), Loc.T("rpm", "об/мин"), Theme.Text, Loc.T("PWM ", "ШИМ ") + s.GpuDuty);
            if (_fan3 != null)
                _fan3.SetValue(s.Fan3Rpm.ToString(), Loc.T("rpm", "об/мин"), Theme.Text,
                    Loc.T("PWM ", "ШИМ ") + (s.Fan3Duty > 0 ? s.Fan3Duty.ToString() : "—"));
            if (_fan4 != null)
                _fan4.SetValue(s.Fan4Rpm.ToString(), Loc.T("rpm", "об/мин"), Theme.Text,
                    Loc.T("PWM ", "ШИМ ") + (s.Fan4Duty > 0 ? s.Fan4Duty.ToString() : "—"));

            FanPreset preset = s.DetectPreset();
            bool classic = !Host.IndependentFanMode;
            for (int i = 0; i < _presetButtons.Length; i++)
                _presetButtons[i].Selected = classic && (int)preset == i;

            UpdateIndependentLive();
        }
    }
}
