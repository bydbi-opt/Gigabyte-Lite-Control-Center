using System;
using System.Collections.Generic;
using System.Drawing;
using System.Windows.Forms;

namespace GigabyteLite
{
    internal abstract class AppPage : Panel
    {
        protected readonly MainForm Host;
        private readonly TableLayoutPanel _content;
        private readonly Label _title;
        private readonly List<FeatureGate> _gates = new List<FeatureGate>();
        private bool _gccBlocked;
        private int _contentHeight;

        protected AppPage(MainForm host, string title, string subtitle)
        {
            Host = host;
            Dock = DockStyle.Fill;
            BackColor = Theme.Bg;
            AutoScroll = true;

            _title = new Label();
            _title.Text = title;
            _title.Font = new Font("Segoe UI Semibold", 19f, FontStyle.Regular);
            _title.ForeColor = Theme.Text;
            _title.BackColor = Color.Transparent;
            _title.AutoSize = true;
            _title.Location = new Point(28, 20);
            Controls.Add(_title);

            var sub = new Label();
            sub.Text = subtitle;
            sub.Font = new Font("Segoe UI", 9.5f, FontStyle.Regular);
            sub.ForeColor = Theme.Muted;
            sub.BackColor = Color.Transparent;
            sub.AutoSize = true;
            sub.Location = new Point(30, 58);
            Controls.Add(sub);

            _content = new TableLayoutPanel();
            _content.ColumnCount = 1;
            _content.RowCount = 0;
            _content.AutoSize = false;
            _content.BackColor = Theme.Bg;
            _content.Location = new Point(28, 92);
            _content.Width = 700;
            _content.Height = 1;
            _content.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 100f));
            Controls.Add(_content);

            Resize += delegate { LayoutContent(); };
        }

        private void LayoutContent()
        {
            int width = ClientSize.Width - 56;
            if (width < 240) width = 240;
            _content.Width = width;
        }

        protected void AddControl(Control control, int height)
        {
            control.Dock = DockStyle.Fill;
            control.Margin = new Padding(0, 0, 0, 14);
            _content.RowCount = _content.RowCount + 1;
            _content.RowStyles.Add(new RowStyle(SizeType.Absolute, height + 14));
            _content.Controls.Add(control);
            _contentHeight += height + 14;
            _content.Height = _contentHeight;
            if (_gates.Count > 0) ApplyGate();
        }

        /// <summary>
        /// Добавляет баннер аппаратного теста. Пока функция не прошла тест,
        /// элементы страницы заблокированы. Кнопка теста исчезает после
        /// успешной или неуспешной проверки.
        /// </summary>
        protected FeatureGate AddFeatureGate(Feature feature)
        {
            var gate = new FeatureGate(Host, feature, ApplyGate);
            _gates.Add(gate);
            AddControl(gate, FeatureGate.GateHeight);
            RefreshFeatureGates();
            return gate;
        }

        private void ApplyGate()
        {
            bool passed = true;
            foreach (FeatureGate gate in _gates)
            {
                if (!gate.Passed)
                {
                    passed = false;
                    break;
                }
            }
            foreach (Control control in _content.Controls)
            {
                if (control is FeatureGate)
                {
                    control.Enabled = !_gccBlocked;
                    continue;
                }
                control.Enabled = passed && !_gccBlocked;
            }
        }

        /// <summary>
        /// Пока активен GCC, все интерактивные элементы страницы выключены.
        /// Показания продолжают обновляться, но команды записи недоступны.
        /// </summary>
        public void SetGccBlocked(bool blocked)
        {
            _gccBlocked = blocked;
            ApplyGate();
        }

        public virtual void RefreshFeatureGates()
        {
            foreach (FeatureGate gate in _gates) gate.RefreshState();
            ApplyGate();
        }

        public virtual void UpdateSnapshot(Snapshot snapshot)
        {
        }

        public virtual void OnActivated()
        {
        }
    }
}
