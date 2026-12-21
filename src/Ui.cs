using System;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Windows.Forms;

namespace GigabyteLite
{
    internal static class Theme
    {
        public static readonly Color Bg = Color.FromArgb(15, 17, 21);
        public static readonly Color Sidebar = Color.FromArgb(19, 23, 31);
        public static readonly Color Card = Color.FromArgb(26, 31, 41);
        public static readonly Color Surface = Color.FromArgb(35, 42, 56);
        public static readonly Color SurfaceHover = Color.FromArgb(45, 54, 71);
        public static readonly Color Border = Color.FromArgb(39, 47, 62);
        public static readonly Color Text = Color.FromArgb(232, 236, 243);
        public static readonly Color Muted = Color.FromArgb(139, 148, 167);
        public static readonly Color Accent = Color.FromArgb(255, 106, 0);
        public static readonly Color AccentHover = Color.FromArgb(255, 132, 43);
        public static readonly Color AccentSoft = Color.FromArgb(52, 34, 19);
        public static readonly Color Green = Color.FromArgb(65, 209, 122);
        public static readonly Color Yellow = Color.FromArgb(255, 194, 75);
        public static readonly Color Red = Color.FromArgb(255, 77, 94);
        public static readonly Color Blue = Color.FromArgb(76, 154, 255);

        public static readonly Font FontNormal = new Font("Segoe UI", 9f, FontStyle.Regular);
        public static readonly Font FontSmall = new Font("Segoe UI", 8.25f, FontStyle.Regular);
        public static readonly Font FontBold = new Font("Segoe UI Semibold", 9f, FontStyle.Regular);
        public static readonly Font FontTitle = new Font("Segoe UI Semibold", 15f, FontStyle.Regular);
        public static readonly Font FontBig = new Font("Segoe UI Light", 24f, FontStyle.Regular);
        public static readonly Font FontBigBold = new Font("Segoe UI Semibold", 20f, FontStyle.Regular);
        public static readonly Font FontStatus = new Font("Segoe UI Semibold", 17f, FontStyle.Regular);
        public static readonly Font FontSubtitle = new Font("Segoe UI", 10f, FontStyle.Regular);

        public static Color TempColor(int temp)
        {
            if (temp < 0) return Muted;
            if (temp < 60) return Green;
            if (temp < 75) return Yellow;
            if (temp < 85) return Color.FromArgb(255, 150, 60);
            return Red;
        }

        public static Label MakeLabel(string text, float size, FontStyle style, Color color)
        {
            return new Label
            {
                Text = text,
                Font = new Font("Segoe UI", size, style),
                ForeColor = color,
                BackColor = Color.Transparent,
                AutoSize = true,
                Margin = new Padding(0)
            };
        }

        public static Label Caption(string text)
        {
            return MakeLabel(text, 8.25f, FontStyle.Regular, Muted);
        }

        public static Label Title(string text)
        {
            var l = MakeLabel(text, 10.5f, FontStyle.Regular, Text);
            l.Font = new Font("Segoe UI Semibold", 10.5f, FontStyle.Regular);
            return l;
        }

        public static void BindWidth(Control parent, Control child, int left, int right)
        {
            EventHandler apply = delegate
            {
                int w = parent.ClientSize.Width - left - right;
                if (w > 20 && child.Width != w) child.Width = w;
            };
            parent.SizeChanged += apply;
            apply(null, EventArgs.Empty);
        }

        public static void BindRight(Control parent, Control child, int right)
        {
            EventHandler apply = delegate
            {
                int x = parent.ClientSize.Width - right - child.Width;
                if (x < 0) x = 0;
                if (child.Left != x) child.Left = x;
            };
            parent.SizeChanged += apply;
            apply(null, EventArgs.Empty);
        }

        public static GraphicsPath RoundRect(Rectangle rect, int radius)
        {
            var path = new GraphicsPath();
            int d = radius * 2;
            if (d <= 0) { path.AddRectangle(rect); return path; }
            path.AddArc(rect.X, rect.Y, d, d, 180, 90);
            path.AddArc(rect.Right - d, rect.Y, d, d, 270, 90);
            path.AddArc(rect.Right - d, rect.Bottom - d, d, d, 0, 90);
            path.AddArc(rect.X, rect.Bottom - d, d, d, 90, 90);
            path.CloseFigure();
            return path;
        }
    }

    internal class CardPanel : Panel
    {
        public int Radius { get; set; }
        public Color FillColor { get; set; }
        public Color BorderColor { get; set; }
        public bool AccentBorder { get; set; }

        public CardPanel()
        {
            Radius = 12;
            FillColor = Theme.Card;
            BorderColor = Theme.Border;
            BackColor = Theme.Card;
            SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer | ControlStyles.ResizeRedraw, true);
        }

        protected override void OnPaint(PaintEventArgs e)
        {
            Graphics g = e.Graphics;
            g.SmoothingMode = SmoothingMode.AntiAlias;
            g.Clear(Theme.Bg);
            Rectangle rect = new Rectangle(0, 0, Width - 1, Height - 1);
            using (GraphicsPath path = Theme.RoundRect(rect, Radius))
            using (var brush = new SolidBrush(FillColor))
            {
                g.FillPath(brush, path);
                Color border = AccentBorder ? Theme.Accent : BorderColor;
                using (var pen = new Pen(border, AccentBorder ? 1.6f : 1f))
                    g.DrawPath(pen, path);
            }
            base.OnPaint(e);
        }
    }

    internal class FlatButton : Button
    {
        private bool _hover;
        private bool _pressed;
        private bool _selected;

        public int Radius { get; set; }
        public Color NormalColor { get; set; }
        public Color HoverColor { get; set; }
        public Color PressedColor { get; set; }
        public Color OutlineColor { get; set; }
        public Color SelectedColor { get; set; }
        public Color SelectedTextColor { get; set; }

        public bool Selected
        {
            get { return _selected; }
            set { if (_selected != value) { _selected = value; Invalidate(); } }
        }

        public FlatButton()
        {
            Radius = 8;
            NormalColor = Theme.Surface;
            HoverColor = Theme.SurfaceHover;
            PressedColor = Theme.Border;
            OutlineColor = Theme.Border;
            SelectedColor = Theme.Accent;
            SelectedTextColor = Color.White;
            FlatStyle = FlatStyle.Flat;
            FlatAppearance.BorderSize = 0;
            UseVisualStyleBackColor = false;
            BackColor = Theme.Surface;
            ForeColor = Theme.Text;
            Font = new Font("Segoe UI Semibold", 9f, FontStyle.Regular);
            Cursor = Cursors.Hand;
            SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer | ControlStyles.ResizeRedraw, true);
        }

        protected override void OnMouseEnter(EventArgs e) { _hover = true; Invalidate(); base.OnMouseEnter(e); }
        protected override void OnMouseLeave(EventArgs e) { _hover = false; _pressed = false; Invalidate(); base.OnMouseLeave(e); }
        protected override void OnMouseDown(MouseEventArgs e) { _pressed = true; Invalidate(); base.OnMouseDown(e); }
        protected override void OnMouseUp(MouseEventArgs e) { _pressed = false; Invalidate(); base.OnMouseUp(e); }
        protected override void OnEnabledChanged(EventArgs e) { Invalidate(); base.OnEnabledChanged(e); }

        protected override void OnPaint(PaintEventArgs e)
        {
            Graphics g = e.Graphics;
            g.SmoothingMode = SmoothingMode.AntiAlias;
            g.Clear(Parent != null ? Parent.BackColor : Theme.Bg);

            Color fill;
            Color text;
            if (_selected)
            {
                fill = SelectedColor;
                text = SelectedTextColor;
            }
            else
            {
                fill = !Enabled ? Theme.Card : (_pressed ? PressedColor : (_hover ? HoverColor : NormalColor));
                text = !Enabled ? Theme.Muted : ForeColor;
            }

            Rectangle rect = new Rectangle(0, 0, Width - 1, Height - 1);
            using (GraphicsPath path = Theme.RoundRect(rect, Radius))
            {
                using (var brush = new SolidBrush(fill)) g.FillPath(brush, path);
                if (OutlineColor.A > 0 && !_selected)
                {
                    using (var pen = new Pen(OutlineColor)) g.DrawPath(pen, path);
                }
            }

            TextRenderer.DrawText(g, Text, Font, rect, text,
                TextFormatFlags.HorizontalCenter | TextFormatFlags.VerticalCenter | TextFormatFlags.EndEllipsis | TextFormatFlags.NoPrefix);
        }
    }

    internal class NavButton : Control
    {
        private bool _hover;
        private bool _selected;

        public bool Selected
        {
            get { return _selected; }
            set { if (_selected != value) { _selected = value; Invalidate(); } }
        }

        public NavButton(string text)
        {
            Text = text;
            Height = 40;
            Cursor = Cursors.Hand;
            Font = new Font("Segoe UI", 9.75f, FontStyle.Regular);
            SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer | ControlStyles.ResizeRedraw, true);
        }

        protected override void OnMouseEnter(EventArgs e) { _hover = true; Invalidate(); base.OnMouseEnter(e); }
        protected override void OnMouseLeave(EventArgs e) { _hover = false; Invalidate(); base.OnMouseLeave(e); }

        protected override void OnPaint(PaintEventArgs e)
        {
            Graphics g = e.Graphics;
            g.SmoothingMode = SmoothingMode.AntiAlias;
            g.Clear(Theme.Sidebar);

            if (_selected)
            {
                Rectangle r = new Rectangle(0, 2, Width - 8, Height - 4);
                using (GraphicsPath p = Theme.RoundRect(r, 8))
                using (var b = new SolidBrush(Theme.Surface)) g.FillPath(b, p);
                using (var b = new SolidBrush(Theme.Accent)) g.FillRectangle(b, 0, Height / 2 - 9, 3, 18);
            }
            else if (_hover)
            {
                Rectangle r = new Rectangle(0, 2, Width - 8, Height - 4);
                using (GraphicsPath p = Theme.RoundRect(r, 8))
                using (var b = new SolidBrush(Color.FromArgb(26, 31, 41))) g.FillPath(b, p);
            }

            Color color = _selected ? Theme.Text : Theme.Muted;
            TextRenderer.DrawText(g, Text, Font, new Rectangle(18, 0, Width - 22, Height), color,
                TextFormatFlags.Left | TextFormatFlags.VerticalCenter | TextFormatFlags.NoPrefix);
        }
    }

    internal class ToggleSwitch : Control
    {
        private bool _checked;

        public event EventHandler CheckedChanged;

        public bool Checked
        {
            get { return _checked; }
            set
            {
                if (_checked == value) return;
                _checked = value;
                Invalidate();
                var h = CheckedChanged;
                if (h != null) h(this, EventArgs.Empty);
            }
        }

        public ToggleSwitch()
        {
            Size = new Size(44, 24);
            Cursor = Cursors.Hand;
            SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer | ControlStyles.ResizeRedraw, true);
        }

        protected override void OnClick(EventArgs e)
        {
            Checked = !Checked;
            base.OnClick(e);
        }

        protected override void OnPaint(PaintEventArgs e)
        {
            Graphics g = e.Graphics;
            g.SmoothingMode = SmoothingMode.AntiAlias;
            g.Clear(Parent != null ? Parent.BackColor : Theme.Card);
            Rectangle track = new Rectangle(1, (Height - 20) / 2, Width - 2, 20);
            using (GraphicsPath p = Theme.RoundRect(track, 10))
            using (var b = new SolidBrush(_checked ? Theme.Accent : Theme.Surface))
                g.FillPath(b, p);
            int knob = 16;
            int x = _checked ? Width - knob - 3 : 3;
            int y = (Height - knob) / 2;
            using (var b = new SolidBrush(_checked ? Color.White : Color.FromArgb(170, 180, 196)))
                g.FillEllipse(b, x, y, knob, knob);
        }
    }

    internal class Slider : Control
    {
        private int _min;
        private int _max = 100;
        private int _value;
        private bool _dragging;
        private int _step;

        public event EventHandler ValueChanged;

        public int Minimum { get { return _min; } set { _min = value; Value = _value; } }
        public int Maximum { get { return _max; } set { _max = value; Value = _value; } }
        public int Step { get { return _step; } set { _step = value; } }

        public int Value
        {
            get { return _value; }
            set
            {
                int v = Math.Max(_min, Math.Min(_max, value));
                if (_step > 1) v = (int)(Math.Round((double)v / _step) * _step);
                if (v == _value) { Invalidate(); return; }
                _value = v;
                Invalidate();
                var h = ValueChanged;
                if (h != null) h(this, EventArgs.Empty);
            }
        }

        public Slider()
        {
            Height = 28;
            Cursor = Cursors.Hand;
            SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer | ControlStyles.ResizeRedraw, true);
        }

        private int KnobWidth { get { return 14; } }

        protected override void OnMouseDown(MouseEventArgs e)
        {
            _dragging = true;
            SetFromMouse(e.X);
            base.OnMouseDown(e);
        }

        protected override void OnMouseMove(MouseEventArgs e)
        {
            if (_dragging) SetFromMouse(e.X);
            base.OnMouseMove(e);
        }

        protected override void OnMouseUp(MouseEventArgs e)
        {
            _dragging = false;
            base.OnMouseUp(e);
        }

        private void SetFromMouse(int x)
        {
            int left = KnobWidth / 2;
            int width = Width - KnobWidth;
            if (width <= 0) return;
            int v = _min + (int)Math.Round((double)(x - left) / width * (_max - _min));
            Value = v;
        }

        protected override void OnPaint(PaintEventArgs e)
        {
            Graphics g = e.Graphics;
            g.SmoothingMode = SmoothingMode.AntiAlias;
            g.Clear(Parent != null ? Parent.BackColor : Theme.Card);

            int cy = Height / 2;
            int left = KnobWidth / 2;
            int width = Width - KnobWidth;
            using (var b = new SolidBrush(Theme.Surface))
                g.FillRectangle(b, left, cy - 2, width, 4);

            double t = _max == _min ? 0 : (double)(_value - _min) / (_max - _min);
            int fillWidth = (int)Math.Round(width * t);
            using (var b = new SolidBrush(Theme.Accent))
                g.FillRectangle(b, left, cy - 2, fillWidth, 4);

            int kx = left + fillWidth - KnobWidth / 2;
            using (var b = new SolidBrush(Color.White))
                g.FillEllipse(b, kx, cy - KnobWidth / 2, KnobWidth, KnobWidth);
            using (var p = new Pen(Theme.Accent, 2f))
                g.DrawEllipse(p, kx, cy - KnobWidth / 2, KnobWidth, KnobWidth);
        }
    }

    internal class Separator : Control
    {
        public Separator()
        {
            Height = 1;
            SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer, true);
        }

        protected override void OnPaint(PaintEventArgs e)
        {
            e.Graphics.Clear(Parent != null ? Parent.BackColor : Theme.Card);
            using (var pen = new Pen(Theme.Border))
                e.Graphics.DrawLine(pen, 0, 0, Width, 0);
        }
    }

    internal class SwatchButton : Control
    {
        public Color SwatchColor { get; set; }
        public bool Selected { get; set; }

        public SwatchButton()
        {
            Size = new Size(30, 30);
            Cursor = Cursors.Hand;
            SwatchColor = Color.Gray;
            SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer | ControlStyles.ResizeRedraw, true);
        }

        protected override void OnPaint(PaintEventArgs e)
        {
            Graphics g = e.Graphics;
            g.SmoothingMode = SmoothingMode.AntiAlias;
            g.Clear(Parent != null ? Parent.BackColor : Theme.Card);
            Rectangle r = new Rectangle(4, 4, Width - 9, Height - 9);
            using (GraphicsPath p = Theme.RoundRect(r, 6))
            using (var b = new SolidBrush(SwatchColor)) g.FillPath(b, p);
            using (GraphicsPath p2 = Theme.RoundRect(r, 6))
            using (var pen = new Pen(Selected ? Theme.Text : Theme.Border, Selected ? 2f : 1f)) g.DrawPath(pen, p2);
        }
    }

    internal class OptionCard : CardPanel
    {
        private readonly Label _title;
        private readonly Label _desc;
        private bool _selected;

        public event EventHandler Activated;

        public string OptionTitle { get { return _title.Text; } set { _title.Text = value; } }
        public string OptionDescription { get { return _desc.Text; } set { _desc.Text = value; } }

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

        public OptionCard(string title, string description)
        {
            Cursor = Cursors.Hand;
            Padding = new Padding(16);
            Height = 90;

            _title = new Label();
            _title.Text = title;
            _title.Font = new Font("Segoe UI Semibold", 10.5f, FontStyle.Regular);
            _title.ForeColor = Theme.Text;
            _title.BackColor = Color.Transparent;
            _title.AutoSize = true;
            _title.Location = new Point(18, 16);
            Controls.Add(_title);

            _desc = new Label();
            _desc.Text = description;
            _desc.Font = Theme.FontSmall;
            _desc.ForeColor = Theme.Muted;
            _desc.BackColor = Color.Transparent;
            _desc.AutoSize = true;
            _desc.Location = new Point(18, 44);
            Controls.Add(_desc);

            Click += delegate { if (Activated != null) Activated(this, EventArgs.Empty); };
            _title.Click += delegate { if (Activated != null) Activated(this, EventArgs.Empty); };
            _desc.Click += delegate { if (Activated != null) Activated(this, EventArgs.Empty); };
        }

        protected override void OnPaint(PaintEventArgs e)
        {
            base.OnPaint(e);
            Graphics g = e.Graphics;
            g.SmoothingMode = SmoothingMode.AntiAlias;
            int cx = Width - 30;
            int cy = 28;
            using (var pen = new Pen(_selected ? Theme.Accent : Theme.Border, 2f))
                g.DrawEllipse(pen, cx - 8, cy - 8, 16, 16);
            if (_selected)
                using (var b = new SolidBrush(Theme.Accent))
                    g.FillEllipse(b, cx - 4, cy - 4, 8, 8);
        }
    }

    internal class MetricCard : CardPanel
    {
        private readonly Label _value;
        private readonly Label _unit;
        private readonly Label _caption;
        private readonly Label _extra;

        public MetricCard(string caption)
        {
            Padding = new Padding(16);
            _caption = Theme.Caption(caption);
            _caption.Location = new Point(16, 14);
            Controls.Add(_caption);

            _value = new Label();
            _value.AutoSize = true;
            _value.Font = Theme.FontBig;
            _value.ForeColor = Theme.Text;
            _value.BackColor = Color.Transparent;
            _value.Location = new Point(13, 38);
            Controls.Add(_value);

            _unit = new Label();
            _unit.AutoSize = true;
            _unit.Font = new Font("Segoe UI", 10f, FontStyle.Regular);
            _unit.ForeColor = Theme.Muted;
            _unit.BackColor = Color.Transparent;
            _unit.Location = new Point(16, 84);
            Controls.Add(_unit);

            _extra = new Label();
            _extra.AutoSize = true;
            _extra.Font = Theme.FontSmall;
            _extra.ForeColor = Theme.Muted;
            _extra.BackColor = Color.Transparent;
            _extra.Location = new Point(16, 104);
            Controls.Add(_extra);
        }

        public void SetValue(string value, string unit, Color color, string extra)
        {
            _value.Text = value;
            _value.ForeColor = color;
            _unit.Text = unit;
            _extra.Text = extra ?? "";
            _unit.Location = new Point(_value.Right + 4, 58);
        }

        public void SetValueFont(Font font)
        {
            if (font != null) _value.Font = font;
        }

        public void SetCaption(string caption)
        {
            _caption.Text = caption;
        }
    }
}
