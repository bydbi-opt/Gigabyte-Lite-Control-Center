using System;
using System.Drawing;
using System.Windows.Forms;

namespace GigabyteLite
{
    internal sealed class BatteryPage : AppPage
    {
        private readonly OptionCard[] _limits;
        private readonly Label _chargeNow;
        private readonly Label _chargeInfo;
        private int _chargePending;
        private DateTime _chargePendingAt;

        public BatteryPage(MainForm host)
            : base(host, Loc.T("Battery", "Батарея"), Loc.T("Charge limit and battery care", "Лимит зарядки и уход за аккумулятором"))
        {
            AddFeatureGate(Feature.Battery);

            var row = new TableLayoutPanel();
            row.ColumnCount = 3;
            row.RowCount = 1;
            row.Dock = DockStyle.Fill;
            row.BackColor = Theme.Bg;
            row.Margin = new Padding(0);
            for (int i = 0; i < 3; i++) row.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 33.33f));

            _limits = new OptionCard[3];
            string[] titles =
            {
                Loc.T("60% · health", "60% · здоровье"),
                Loc.T("80% · balance", "80% · баланс"),
                Loc.T("100% · full", "100% · полный")
            };
            string[] descs =
            {
                Loc.T("Maximum battery longevity", "Максимальный ресурс батареи"),
                Loc.T("Optimal for everyday work", "Оптимально для ежедневной работы"),
                Loc.T("Before a long trip", "Перед длительной поездкой")
            };
            int[] values = { 60, 80, 100 };
            for (int i = 0; i < 3; i++)
            {
                var card = new OptionCard(titles[i], descs[i]);
                int limit = values[i];
                card.Activated += delegate
                {
                    _chargePending = limit;
                    _chargePendingAt = DateTime.UtcNow;
                    Host.ApplyChargeLimit(limit);
                };
                card.Dock = DockStyle.Fill;
                card.Margin = new Padding(i == 0 ? 0 : 6, 0, i == 2 ? 0 : 6, 0);
                _limits[i] = card;
                row.Controls.Add(card);
            }
            AddControl(row, 108);

            var infoCard = new CardPanel();
            var infoTitle = Theme.Title(Loc.T("Battery status", "Состояние аккумулятора"));
            infoTitle.Location = new Point(16, 14);
            infoCard.Controls.Add(infoTitle);

            _chargeNow = new Label();
            _chargeNow.AutoSize = true;
            _chargeNow.Font = new Font("Segoe UI Light", 24f, FontStyle.Regular);
            _chargeNow.ForeColor = Theme.Text;
            _chargeNow.BackColor = Color.Transparent;
            _chargeNow.Location = new Point(16, 46);
            infoCard.Controls.Add(_chargeNow);

            _chargeInfo = Theme.Caption("");
            _chargeInfo.Location = new Point(180, 58);
            _chargeInfo.AutoSize = false;
            _chargeInfo.Size = new Size(560, 40);
            infoCard.Controls.Add(_chargeInfo);
            Theme.BindWidth(infoCard, _chargeInfo, 180, 16);
            AddControl(infoCard, 118);

            var noteCard = new CardPanel();
            var note = Theme.Caption(Loc.T(
                "The charge limit is set in the Embedded Controller and survives power-off. Full charge (100%) temporarily disables the limit.",
                "Лимит зарядки задаётся в контроллере Embedded Controller и сохраняется после выключения. Полная зарядка (100%) временно отключает ограничение."));
            note.Location = new Point(16, 14);
            note.AutoSize = false;
            note.Size = new Size(700, 40);
            noteCard.Controls.Add(note);
            Theme.BindWidth(noteCard, note, 16, 16);
            AddControl(noteCard, 68);
        }

        public override void UpdateSnapshot(Snapshot s)
        {
            if (_chargePending != 0 &&
                (s.ChargeLimit == _chargePending || (DateTime.UtcNow - _chargePendingAt).TotalSeconds > 6))
                _chargePending = 0;
            int limit = _chargePending != 0 ? _chargePending : s.ChargeLimit;

            int[] values = { 60, 80, 100 };
            for (int i = 0; i < 3; i++)
                _limits[i].Selected = limit == values[i];

            _chargeNow.Text = s.BatteryPercent + "%";
            _chargeNow.ForeColor = s.BatteryPercent < 20 ? Theme.Red : Theme.Text;
            string health = s.BatteryHealth == 1
                ? Loc.T("good", "хорошее")
                : (s.BatteryHealth == 0 ? Loc.T("no data", "нет данных") : s.BatteryHealth.ToString());
            _chargeInfo.Text = Loc.T(s.AcOnline ? "AC power" : "On battery", s.AcOnline ? "Питание от сети" : "Питание от батареи") +
                               " · " + Loc.T("health: ", "здоровье: ") + health +
                               (s.BatteryCycles > 0 ? " · " + Loc.T("cycles: ", "циклов: ") + s.BatteryCycles : "") +
                               " · " + Loc.T("limit set ", "установлен лимит ") + limit + "%";

        }
    }
}
