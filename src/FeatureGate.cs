using System;
using System.Drawing;
using System.Windows.Forms;

namespace GigabyteLite
{
    internal sealed class FeatureGate : CardPanel
    {
        public const int GateHeight = 108;

        private readonly MainForm _host;
        private readonly Feature _feature;
        private readonly Action _changed;
        private readonly Label _title;
        private readonly Label _caption;
        private readonly FlatButton _test;

        public FeatureGate(MainForm host, Feature feature, Action changed)
        {
            _host = host;
            _feature = feature;
            _changed = changed;

            Margin = new Padding(0);
            Padding = new Padding(16);

            _title = new Label();
            _title.Font = new Font("Segoe UI Semibold", 10.5f, FontStyle.Regular);
            _title.ForeColor = Theme.Text;
            _title.BackColor = Color.Transparent;
            _title.AutoSize = false;
            _title.AutoEllipsis = true;
            _title.Location = new Point(16, 12);
            _title.Size = new Size(520, 22);
            Controls.Add(_title);

            _caption = new Label();
            _caption.Font = Theme.FontSmall;
            _caption.ForeColor = Theme.Muted;
            _caption.BackColor = Color.Transparent;
            _caption.AutoSize = false;
            _caption.Location = new Point(16, 38);
            _caption.Size = new Size(600, 58);
            Controls.Add(_caption);

            _test = new FlatButton();
            _test.Text = Loc.T("Quick test", "Быстрый тест");
            _test.Font = new Font("Segoe UI Semibold", 9.5f, FontStyle.Regular);
            _test.Selected = true;
            _test.Size = new Size(154, 40);
            _test.Location = new Point(640, 32);
            _test.Click += delegate { _host.RunFeatureTest(_feature); };
            Controls.Add(_test);

            Resize += delegate { LayoutChildren(); };
            LayoutChildren();
            RefreshState();
        }

        public bool Passed
        {
            get { return _host.Settings.IsFeaturePassed(_feature); }
        }

        public void RefreshState()
        {
            FeatureState state = _host.Settings.GetFeatureState(_feature);
            string name = FeatureCatalog.Name(_feature);

            switch (state)
            {
                case FeatureState.Passed:
                    FillColor = Color.FromArgb(22, 38, 31);
                    BorderColor = Color.FromArgb(43, 94, 65);
                    _title.Text = Loc.T("Test passed: ", "Тест пройден: ") + name;
                    _title.ForeColor = Theme.Green;
                    _caption.Text = Loc.T("The function is unlocked and ready to use.",
                        "Функция разблокирована и готова к работе.");
                    _test.Visible = false;
                    break;

                case FeatureState.Failed:
                    FillColor = Color.FromArgb(44, 25, 29);
                    BorderColor = Color.FromArgb(105, 44, 53);
                    _title.Text = Loc.T("Permanently blocked: ", "Навсегда заблокировано: ") + name;
                    _title.ForeColor = Theme.Red;
                    _caption.Text = FeatureCatalog.GateMessage(_feature, state);
                    _test.Visible = false;
                    break;

                default:
                    FillColor = Color.FromArgb(43, 36, 24);
                    BorderColor = Color.FromArgb(112, 86, 34);
                    _title.Text = Loc.T("Test required: ", "Требуется тест: ") + name;
                    _title.ForeColor = Theme.Yellow;
                    _caption.Text = FeatureCatalog.Description(_feature) + " " +
                        Loc.T("The function stays locked until the test passes.",
                            "Функция заблокирована до успешного прохождения теста.");
                    _test.Visible = true;
                    break;
            }

            if (_changed != null) _changed();
            Invalidate();
        }

        private void LayoutChildren()
        {
            int buttonWidth = _test.Visible ? 154 : 0;
            _title.Width = Math.Max(120, ClientSize.Width - 32 - buttonWidth - 12);
            _caption.Width = Math.Max(120, ClientSize.Width - 32 - buttonWidth - 12);
            if (_test.Visible)
                _test.Location = new Point(Math.Max(16, ClientSize.Width - buttonWidth - 16), 32);
        }
    }
}
