using System;
using System.Collections.Generic;
using System.Drawing;
using System.Windows.Forms;

namespace GigabyteLite
{
    internal sealed class OverviewPage : AppPage
    {
        private readonly MetricCard _cpu;
        private readonly MetricCard _gpu;
        private readonly MetricCard _fanCpu;
        private readonly MetricCard _fanGpu;
        private readonly MetricCard _fan3;
        private readonly MetricCard _fan4;
        private readonly Label _subtitle;
        private readonly ProfileCard[] _profiles;
        private readonly Label _activeProfile;
        private readonly ProfileDefinition[] _definitions;

        public OverviewPage(MainForm host)
            : base(host, Loc.T("Overview", "Обзор"), Loc.T("Laptop status and ready-made performance profiles",
                "Состояние ноутбука и готовые профили производительности"))
        {
            AddFeatureGate(Feature.Fans);

            var metrics = new TableLayoutPanel();
            metrics.RowCount = 1;
            metrics.Height = 118;
            metrics.BackColor = Theme.Bg;
            metrics.Dock = DockStyle.Fill;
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

            var title = Theme.Title(Loc.T("Performance profiles", "Профили производительности"));
            title.Location = new Point(2, 0);
            AddControl(title, 24);

            _subtitle = Theme.Caption("");
            _subtitle.AutoSize = false;
            _subtitle.AutoEllipsis = true;
            _subtitle.Location = new Point(2, 0);
            AddControl(_subtitle, 22);
            UpdateSubtitle();

            _definitions = ProfileCatalog.Build(Host.CpuProfiles);
            _profiles = new ProfileCard[_definitions.Length];
            var row = new TableLayoutPanel();
            row.ColumnCount = _definitions.Length;
            row.RowCount = 1;
            row.BackColor = Theme.Bg;
            row.Dock = DockStyle.Fill;
            row.Margin = new Padding(0);
            for (int i = 0; i < _definitions.Length; i++)
            {
                row.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 100f / _definitions.Length));

                ProfileDefinition profile = _definitions[i];
                var card = new ProfileCard(profile);
                card.Dock = DockStyle.Fill;
                card.Margin = new Padding(i == 0 ? 0 : 5, 0, i == _definitions.Length - 1 ? 0 : 5, 0);
                int index = profile.Index;
                card.Click += delegate { Host.ApplyProfile(index); };
                _profiles[i] = card;
                row.Controls.Add(card);
            }
            AddControl(row, 212);

            _activeProfile = Theme.Caption("");
            _activeProfile.AutoSize = false;
            _activeProfile.AutoEllipsis = true;
            _activeProfile.Location = new Point(2, 0);
            AddControl(_activeProfile, 22);

            var noteCard = new CardPanel();
            var note = Theme.Caption(Loc.T(
                "PL1/PL2 are taken from the GIGABYTE Control Center table for this exact model. They are maximum targets: " +
                "the controller lowers them by itself only under the strongest overheating. If the optional GIGABYTE power driver " +
                "is not installed, PL1/PL2 are shown as targets. In independent fan mode a profile changes only the Windows power mode " +
                "and PL1/PL2; the fans keep following their own CPU/GPU curves.",
                "PL1/PL2 взяты из таблицы GIGABYTE Control Center для этой конкретной модели. Это максимальные целевые значения: " +
                "контроллер снижает их сам только при самом сильном перегреве. Если необязательный драйвер питания GIGABYTE не установлен, " +
                "PL1/PL2 показываются как целевые. В режиме независимых вентиляторов профиль меняет только режим питания Windows и PL1/PL2; " +
                "вентиляторы продолжают идти по своим кривым CPU/GPU."));
            note.Location = new Point(16, 14);
            note.AutoSize = false;
            note.Size = new Size(700, 76);
            noteCard.Controls.Add(note);
            Theme.BindWidth(noteCard, note, 16, 16);
            AddControl(noteCard, 104);
        }

        private void UpdateSubtitle()
        {
            if (_subtitle == null) return;
            _subtitle.Text = Host.IndependentFanMode
                ? Loc.T("One click sets the Windows power mode and CPU power limits. Fans keep their independent CPU/GPU curves.",
                    "Один клик задаёт режим питания Windows и лимиты мощности процессора. Вентиляторы продолжают идти по независимым кривым CPU/GPU.")
                : Loc.T("One click sets the fan mode, the Windows power mode and the CPU power limits for this laptop model.",
                    "Один клик задаёт режим вентиляторов, режим питания Windows и лимиты мощности процессора для этой модели.");
        }

        public override void UpdateSnapshot(Snapshot s)
        {
            _cpu.SetValue(s.CpuTemp >= 0 ? s.CpuTemp.ToString() : "—", "°C", Theme.TempColor(s.CpuTemp),
                Loc.T("Core temperature", "Температура ядер"));
            _gpu.SetValue(s.GpuTemp >= 0 ? s.GpuTemp.ToString() : "—", "°C", Theme.TempColor(s.GpuTemp),
                Loc.T("GPU temperature", "Температура GPU"));
            _fanCpu.SetValue(s.CpuFanRpm > 0 ? s.CpuFanRpm.ToString() : "0", Loc.T("rpm", "об/мин"), Theme.Text,
                Loc.T("PWM ", "ШИМ ") + s.CpuDuty);
            _fanGpu.SetValue(s.GpuFanRpm > 0 ? s.GpuFanRpm.ToString() : "0", Loc.T("rpm", "об/мин"), Theme.Text,
                Loc.T("PWM ", "ШИМ ") + s.GpuDuty);
            if (_fan3 != null)
                _fan3.SetValue(s.Fan3Rpm > 0 ? s.Fan3Rpm.ToString() : "0", Loc.T("rpm", "об/мин"), Theme.Text,
                    Loc.T("PWM ", "ШИМ ") + (s.Fan3Duty > 0 ? s.Fan3Duty.ToString() : "—"));
            if (_fan4 != null)
                _fan4.SetValue(s.Fan4Rpm > 0 ? s.Fan4Rpm.ToString() : "0", Loc.T("rpm", "об/мин"), Theme.Text,
                    Loc.T("PWM ", "ШИМ ") + (s.Fan4Duty > 0 ? s.Fan4Duty.ToString() : "—"));

            UpdateSubtitle();
            bool independent = Host.IndependentFanMode;
            int pending = Host.PendingProfile;
            int active = pending >= 0 ? pending : Host.Settings.ActiveProfile;
            FanPreset preset = s.DetectPreset();
            int power = PowerPlan.Get();
            if (pending < 0 && active == 0 && !independent)
            {
                foreach (ProfileDefinition profile in _definitions)
                {
                    if (profile.Fan == preset && profile.PowerMode == power)
                    {
                        active = profile.Index;
                        break;
                    }
                }
            }

            for (int i = 0; i < _profiles.Length; i++)
            {
                _profiles[i].SetIndependentMode(independent);
                _profiles[i].Selected = _profiles[i].Definition.Index == active;
            }

            ProfileDefinition current = null;
            foreach (ProfileDefinition profile in _definitions)
                if (profile.Index == active) current = profile;

            if (pending >= 0 && current != null)
            {
                _activeProfile.Text = Loc.T("Applying profile: ", "Применяется профиль: ") +
                    current.Name + "…";
            }
            else if (current != null)
            {
                _activeProfile.Text = Loc.T("Active profile: ", "Активный профиль: ") + current.Name +
                    " · " + (independent
                        ? Loc.T("fans independent", "вентиляторы независимые")
                        : Loc.T("fan ", "вентиляторы ") + HardwareManager.PresetName(preset)) +
                    " · " + Loc.T("power ", "питание ") + PowerPlan.Name(power) +
                    " · " + ProfileCatalog.LimitText(current.Limit);
            }
            else
            {
                _activeProfile.Text = independent
                    ? Loc.T("No ready-made profile is active. Power mode is custom; fans follow the independent CPU/GPU curves.",
                        "Готовый профиль не активен. Режим питания задан вручную; вентиляторы идут по независимым кривым CPU/GPU.")
                    : Loc.T("No ready-made profile is active. The current settings are custom.",
                        "Готовый профиль не активен. Текущие настройки заданы вручную.");
            }
        }
    }

    internal sealed class ProfileCard : CardPanel
    {
        private readonly Label _name;
        private readonly Label _description;
        private readonly Label _fan;
        private readonly Label _power;
        private readonly Label _limits;
        private bool _selected;

        public ProfileDefinition Definition { get; private set; }

        public void SetIndependentMode(bool independent)
        {
            string text = independent
                ? Loc.T("Fans: CPU/GPU curves", "Вентиляторы: кривые CPU/GPU")
                : Loc.T("Fan: ", "Вентиляторы: ") + HardwareManager.PresetName(Definition.Fan);
            if (_fan.Text != text) _fan.Text = text;
            Color color = independent ? Theme.Muted : Theme.Text;
            if (_fan.ForeColor != color) _fan.ForeColor = color;
        }

        public bool Selected
        {
            get { return _selected; }
            set
            {
                if (_selected == value) return;
                _selected = value;
                AccentBorder = value;
                Invalidate();
            }
        }

        public ProfileCard(ProfileDefinition definition)
        {
            Definition = definition;
            Cursor = Cursors.Hand;
            Padding = new Padding(16);

            _name = new Label();
            _name.Text = definition.Name;
            _name.Font = new Font("Segoe UI Semibold", 13f, FontStyle.Regular);
            _name.ForeColor = Theme.Text;
            _name.BackColor = Color.Transparent;
            _name.AutoSize = false;
            _name.AutoEllipsis = true;
            _name.Location = new Point(16, 14);
            _name.Size = new Size(200, 26);
            Controls.Add(_name);
            ForwardClick(_name);

            _description = new Label();
            _description.Text = definition.Description;
            _description.Font = Theme.FontSmall;
            _description.ForeColor = Theme.Muted;
            _description.BackColor = Color.Transparent;
            _description.AutoSize = false;
            _description.Location = new Point(16, 44);
            _description.Size = new Size(200, 46);
            Controls.Add(_description);
            ForwardClick(_description);

            _fan = MakeLine(94);
            _fan.Text = Loc.T("Fan: ", "Вентиляторы: ") + HardwareManager.PresetName(definition.Fan);
            _power = MakeLine(116);
            _power.Text = Loc.T("Power: ", "Питание: ") + PowerPlan.Name(definition.PowerMode);
            _limits = MakeLine(148);
            _limits.Text = ProfileCatalog.LimitText(definition.Limit);
            _limits.ForeColor = Theme.Accent;

            Resize += delegate { LayoutChildren(); };
            LayoutChildren();
        }

        /// <summary>
        /// Дочерние Label перехватывают клик, поэтому карточка не получала
        /// нажатия по тексту. Передаём клик с любой подписи самой карточке.
        /// </summary>
        private void ForwardClick(Control control)
        {
            control.Cursor = Cursors.Hand;
            control.Click += delegate { OnClick(EventArgs.Empty); };
        }

        private Label MakeLine(int y)
        {
            var label = new Label();
            label.Font = Theme.FontSmall;
            label.ForeColor = Theme.Text;
            label.BackColor = Color.Transparent;
            label.AutoSize = false;
            label.AutoEllipsis = true;
            label.Location = new Point(16, y);
            label.Size = new Size(200, 18);
            Controls.Add(label);
            ForwardClick(label);
            return label;
        }

        private void LayoutChildren()
        {
            int width = Math.Max(80, ClientSize.Width - 32);
            _name.Width = width;
            _description.Width = width;
            _fan.Width = width;
            _power.Width = width;
            _limits.Width = width;
        }

        protected override void OnPaint(PaintEventArgs e)
        {
            base.OnPaint(e);
            if (!_selected) return;
            using (var brush = new SolidBrush(Theme.Accent))
                e.Graphics.FillRectangle(brush, 0, 12, 3, Height - 24);
        }
    }
}
