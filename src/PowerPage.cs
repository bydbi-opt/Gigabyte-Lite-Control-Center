using System;
using System.Drawing;
using System.Windows.Forms;

namespace GigabyteLite
{
    internal sealed class PowerPage : AppPage
    {
        private readonly OptionCard[] _modes;
        private readonly FlatButton _muxHybrid;
        private readonly FlatButton _muxDiscrete;
        private readonly Label _muxStatus;
        private readonly FeatureGate _muxGate;

        public PowerPage(MainForm host)
            : base(host, Loc.T("Power", "Питание"), Loc.T("Windows mode and laptop graphics", "Режим Windows и графика ноутбука"))
        {
            var modesTitle = Theme.Title(Loc.T("Power mode", "Режим питания"));
            modesTitle.Location = new Point(2, 0);
            AddControl(modesTitle, 24);

            _modes = new OptionCard[3];
            string[] names =
            {
                Loc.T("Balanced", "Сбалансированный"),
                Loc.T("Performance", "Производительность"),
                Loc.T("Power saving", "Экономия энергии")
            };
            for (int i = 0; i < 3; i++)
            {
                var card = new OptionCard(names[i], PowerPlan.Description(i));
                int idx = i;
                card.Activated += delegate { Host.ApplyPowerMode(idx); };
                _modes[i] = card;
                AddControl(card, 80);
            }

            _muxGate = new FeatureGate(Host, Feature.Mux, delegate { ApplyMuxGate(); });
            AddControl(_muxGate, FeatureGate.GateHeight);

            var muxCard = new CardPanel();
            var muxTitle = Theme.Title(Loc.T("Graphics (MUX Switch)", "Графика (MUX Switch)"));
            muxTitle.Location = new Point(16, 14);
            muxCard.Controls.Add(muxTitle);

            var muxDesc = Theme.Caption(Loc.T(
                "Hybrid mode saves battery; discrete mode delivers maximum FPS. Switching requires a reboot.",
                "Гибридный режим экономит батарею, дискретный даёт максимум FPS. Переключение требует перезагрузки."));
            muxDesc.Location = new Point(16, 44);
            muxCard.Controls.Add(muxDesc);

            _muxHybrid = new FlatButton();
            _muxHybrid.Text = Loc.T("Hybrid (iGPU)", "Гибридный (iGPU)");
            _muxHybrid.Location = new Point(16, 76);
            _muxHybrid.Size = new Size(190, 38);
            _muxHybrid.Click += delegate { Host.ApplyMux(false); };
            muxCard.Controls.Add(_muxHybrid);

            _muxDiscrete = new FlatButton();
            _muxDiscrete.Text = Loc.T("Discrete (dGPU)", "Дискретный (dGPU)");
            _muxDiscrete.Location = new Point(214, 76);
            _muxDiscrete.Size = new Size(190, 38);
            _muxDiscrete.Click += delegate { Host.ApplyMux(true); };
            muxCard.Controls.Add(_muxDiscrete);

            _muxStatus = Theme.Caption("");
            _muxStatus.Location = new Point(16, 126);
            muxCard.Controls.Add(_muxStatus);
            AddControl(muxCard, 156);

            var noteCard = new CardPanel();
            var note = Theme.Caption(Loc.T(
                "The power mode uses the Windows Overlay API — the same mechanism as GCC. It does not change the fan profile: cooling is configured separately.",
                "Режим питания использует Windows Overlay API — тот же механизм, что и GCC. Он не меняет профиль вентиляторов: охлаждение настраивается отдельно."));
            note.Location = new Point(16, 14);
            note.AutoSize = false;
            note.Size = new Size(700, 40);
            noteCard.Controls.Add(note);
            Theme.BindWidth(noteCard, note, 16, 16);
            AddControl(noteCard, 68);

            _muxGate.RefreshState();
        }

        private void ApplyMuxGate()
        {
            bool enabled = _muxGate != null && _muxGate.Passed;
            if (_muxHybrid != null) _muxHybrid.Enabled = enabled;
            if (_muxDiscrete != null) _muxDiscrete.Enabled = enabled;
        }

        public override void RefreshFeatureGates()
        {
            base.RefreshFeatureGates();
            if (_muxGate != null) _muxGate.RefreshState();
        }

        public override void UpdateSnapshot(Snapshot s)
        {
            int mode = PowerPlan.Get();
            for (int i = 0; i < _modes.Length; i++)
                _modes[i].Selected = mode == i;

            _muxHybrid.Selected = s.Mux != 1;
            _muxDiscrete.Selected = s.Mux == 1;
            _muxStatus.Text = Loc.T("Current mode: ", "Текущий режим: ") +
                (s.Mux == 1
                    ? Loc.T("discrete (PEG)", "дискретный (PEG)")
                    : Loc.T("hybrid (SG / Optimus)", "гибридный (SG / Optimus)"));
        }
    }
}
