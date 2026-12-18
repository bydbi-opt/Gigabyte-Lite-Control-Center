using System;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Windows.Forms;

namespace GigabyteLite
{
    internal sealed class FanCurveEditor : Control
    {
        private readonly int[] _temps = new int[15];
        private readonly int[] _duties = new int[15];
        private readonly int[] _defaultTemps = new int[15];
        private readonly int[] _defaultDuties = new int[15];
        private int _selected = -1;
        private bool _dragging;
        private Color _curveColor = Theme.Accent;

        public event EventHandler CurveChanged;

        public Color CurveColor
        {
            get { return _curveColor; }
            set { _curveColor = value; Invalidate(); }
        }

        public FanCurveEditor()
        {
            DoubleBuffered = true;
            SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer | ControlStyles.ResizeRedraw, true);
            Height = 280;
            Cursor = Cursors.Cross;
            Array.Copy(Settings.DefaultCurveTemps(), _defaultTemps, 15);
            Array.Copy(Settings.DefaultCurveDuties(), _defaultDuties, 15);
            Array.Copy(_defaultTemps, _temps, 15);
            Array.Copy(_defaultDuties, _duties, 15);
        }

        public void SetDefaultCurve(int[] temps, int[] duties)
        {
            if (temps == null || duties == null || temps.Length != 15 || duties.Length != 15) return;
            Array.Copy(temps, _defaultTemps, 15);
            Array.Copy(duties, _defaultDuties, 15);
        }

        public int[] GetTemps() { return (int[])_temps.Clone(); }
        public int[] GetDuties() { return (int[])_duties.Clone(); }

        public void SetCurve(int[] temps, int[] duties)
        {
            if (temps == null || duties == null || temps.Length != 15 || duties.Length != 15) return;
            Array.Copy(temps, _temps, 15);
            Array.Copy(duties, _duties, 15);
            _selected = -1;
            Invalidate();
        }

        public void ResetCurve()
        {
            SetCurve(_defaultTemps, _defaultDuties);
            var h = CurveChanged;
            if (h != null) h(this, EventArgs.Empty);
        }

        private Rectangle PlotRect
        {
            get
            {
                return new Rectangle(46, 18, Math.Max(10, Width - 64), Math.Max(10, Height - 48));
            }
        }

        private float XForTemp(int temp)
        {
            Rectangle r = PlotRect;
            return r.Left + (float)(temp - 30) / 70f * r.Width;
        }

        private float YForDuty(int duty)
        {
            Rectangle r = PlotRect;
            return r.Bottom - (float)(duty - 25) / 75f * r.Height;
        }

        private int TempForX(float x)
        {
            Rectangle r = PlotRect;
            return (int)Math.Round(30 + (x - r.Left) / r.Width * 70f);
        }

        private int DutyForY(float y)
        {
            Rectangle r = PlotRect;
            return (int)Math.Round(25 + (r.Bottom - y) / r.Height * 75f);
        }

        protected override void OnPaint(PaintEventArgs e)
        {
            Graphics g = e.Graphics;
            g.SmoothingMode = SmoothingMode.AntiAlias;
            g.TextRenderingHint = System.Drawing.Text.TextRenderingHint.ClearTypeGridFit;
            g.Clear(Parent != null ? Parent.BackColor : Theme.Card);

            Rectangle plot = PlotRect;

            using (var grid = new Pen(Color.FromArgb(38, 46, 60)))
            {
                for (int t = 30; t <= 100; t += 10)
                {
                    float x = XForTemp(t);
                    g.DrawLine(grid, x, plot.Top, x, plot.Bottom);
                    string label = t == 100 ? "100°" : t.ToString();
                    TextRenderer.DrawText(g, label, Theme.FontSmall,
                        new Rectangle((int)x - 16, plot.Bottom + 6, 32, 16), Theme.Muted,
                        TextFormatFlags.HorizontalCenter | TextFormatFlags.NoPrefix);
                }
                for (int d = 25; d <= 100; d += 15)
                {
                    float y = YForDuty(d);
                    g.DrawLine(grid, plot.Left, y, plot.Right, y);
                    TextRenderer.DrawText(g, d + "%", Theme.FontSmall,
                        new Rectangle(2, (int)y - 8, 40, 16), Theme.Muted,
                        TextFormatFlags.Right | TextFormatFlags.NoPrefix);
                }
            }

            // Заполнение под кривой
            using (var path = new GraphicsPath())
            {
                path.AddLine(XForTemp(_temps[0]), plot.Bottom, XForTemp(_temps[0]), YForDuty(_duties[0]));
                for (int i = 1; i < 15; i++)
                    path.AddLine(XForTemp(_temps[i - 1]), YForDuty(_duties[i - 1]), XForTemp(_temps[i]), YForDuty(_duties[i]));
                path.AddLine(XForTemp(_temps[14]), YForDuty(_duties[14]), XForTemp(_temps[14]), plot.Bottom);
                path.CloseFigure();
                using (var brush = new SolidBrush(Color.FromArgb(36, _curveColor)))
                    g.FillPath(brush, path);
            }

            // Линия кривой
            using (var pen = new Pen(_curveColor, 2f))
            {
                for (int i = 1; i < 15; i++)
                    g.DrawLine(pen, XForTemp(_temps[i - 1]), YForDuty(_duties[i - 1]), XForTemp(_temps[i]), YForDuty(_duties[i]));
            }

            // Точки
            for (int i = 0; i < 15; i++)
            {
                float x = XForTemp(_temps[i]);
                float y = YForDuty(_duties[i]);
                int size = i == _selected ? 12 : 9;
                using (var brush = new SolidBrush(i == _selected ? _curveColor : Color.White))
                    g.FillEllipse(brush, x - size / 2f, y - size / 2f, size, size);
                using (var pen = new Pen(i == _selected ? Color.White : _curveColor, 1.6f))
                    g.DrawEllipse(pen, x - size / 2f, y - size / 2f, size, size);
            }

            // Подсказка выбранной точки
            if (_selected >= 0)
            {
                string text = _temps[_selected] + " °C  ·  " + _duties[_selected] + " %";
                Size sz = TextRenderer.MeasureText(text, Theme.FontBold);
                Rectangle box = new Rectangle(plot.Right - sz.Width - 18, plot.Top + 6, sz.Width + 14, sz.Height + 8);
                using (var path = Theme.RoundRect(box, 6))
                using (var b = new SolidBrush(Color.FromArgb(220, Theme.Surface))) g.FillPath(b, path);
                TextRenderer.DrawText(g, text, Theme.FontBold, box, Theme.Text,
                    TextFormatFlags.HorizontalCenter | TextFormatFlags.VerticalCenter | TextFormatFlags.NoPrefix);
            }
        }

        protected override void OnMouseDown(MouseEventArgs e)
        {
            int best = -1;
            double bestDist = 14 * 14;
            for (int i = 0; i < 15; i++)
            {
                double dx = e.X - XForTemp(_temps[i]);
                double dy = e.Y - YForDuty(_duties[i]);
                double dist = dx * dx + dy * dy;
                if (dist < bestDist)
                {
                    bestDist = dist;
                    best = i;
                }
            }
            if (best >= 0)
            {
                _selected = best;
                _dragging = true;
                Capture = true;
                Invalidate();
            }
            base.OnMouseDown(e);
        }

        protected override void OnMouseMove(MouseEventArgs e)
        {
            if (_dragging && _selected >= 0)
            {
                int newTemp = TempForX(e.X);
                int newDuty = DutyForY(e.Y);

                int minTemp = _selected == 0 ? 30 : _temps[_selected - 1] + 1;
                int maxTemp = _selected == 14 ? 100 : _temps[_selected + 1] - 1;
                if (minTemp > maxTemp) minTemp = maxTemp;
                _temps[_selected] = Settings.Clamp(newTemp, minTemp, maxTemp);

                int minDuty = _selected == 0 ? 25 : _duties[_selected - 1];
                int maxDuty = _selected == 14 ? 100 : _duties[_selected + 1];
                if (minDuty > maxDuty) minDuty = maxDuty;
                _duties[_selected] = Settings.Clamp(newDuty, minDuty, maxDuty);

                Invalidate();
                var h = CurveChanged;
                if (h != null) h(this, EventArgs.Empty);
            }
            base.OnMouseMove(e);
        }

        protected override void OnMouseUp(MouseEventArgs e)
        {
            _dragging = false;
            Capture = false;
            base.OnMouseUp(e);
        }
    }
}
