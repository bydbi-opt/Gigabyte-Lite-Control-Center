using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.IO;
using System.Threading;
using System.Threading.Tasks;
using System.Windows.Forms;

namespace GigabyteLite
{
    internal enum GccBlockDecision
    {
        Disable,
        Leave,
        Exit
    }

    internal sealed class GccBlockDialog : Form
    {
        private GccBlockDecision _decision = GccBlockDecision.Exit;

        public GccBlockDialog(List<GccEvidence> evidence)
        {
            Text = Loc.T("Active GCC services detected", "Обнаружены активные службы GCC");
            ClientSize = new Size(640, 380);
            StartPosition = FormStartPosition.CenterScreen;
            FormBorderStyle = FormBorderStyle.FixedDialog;
            MaximizeBox = false;
            MinimizeBox = false;
            BackColor = Theme.Bg;
            ForeColor = Theme.Text;
            Font = Theme.FontNormal;
            ShowInTaskbar = true;

            var title = new Label();
            title.Text = Loc.T("Active GCC services detected", "Обнаружены активные службы GCC");
            title.Font = new Font("Segoe UI Semibold", 15f, FontStyle.Regular);
            title.ForeColor = Theme.Accent;
            title.BackColor = Color.Transparent;
            title.AutoSize = false;
            title.Location = new Point(24, 20);
            title.Size = new Size(592, 32);
            Controls.Add(title);

            var body = new Label();
            body.Text = Loc.T(
                "Services and/or autostart of the official GIGABYTE Control Center are active. " +
                "They may conflict with Gigabyte Lite and overwrite fan, power and lighting settings. " +
                "While GCC is active, control in Gigabyte Lite is blocked.",
                "Службы и/или автозапуск официального GCC активны. Они могут конфликтовать с Gigabyte Lite " +
                "и перезаписывать настройки вентиляторов, питания и подсветки. Пока GCC активен, " +
                "управление в Gigabyte Lite заблокировано.");
            body.Font = new Font("Segoe UI", 9.5f, FontStyle.Regular);
            body.ForeColor = Theme.Text;
            body.BackColor = Color.Transparent;
            body.AutoSize = false;
            body.Location = new Point(26, 64);
            body.Size = new Size(588, 96);
            Controls.Add(body);

            var details = new Label();
            details.Text = Loc.T("Detected: ", "Найдено: ") + (evidence == null ? 0 : evidence.Count) +
                Loc.T(" active GCC item(s).", " активных признак(ов) GCC.");
            details.Font = Theme.FontSmall;
            details.ForeColor = Theme.Muted;
            details.BackColor = Color.Transparent;
            details.AutoSize = false;
            details.Location = new Point(26, 166);
            details.Size = new Size(588, 22);
            Controls.Add(details);

            var disable = MakeButton(Loc.T("Disable GCC and continue", "Отключить GCC и продолжить"), true);
            disable.Location = new Point(26, 206);
            disable.Size = new Size(250, 42);
            disable.Click += delegate { _decision = GccBlockDecision.Disable; Close(); };
            Controls.Add(disable);

            var leave = MakeButton(Loc.T("Leave GCC", "Оставить GCC"), false);
            leave.Location = new Point(288, 206);
            leave.Size = new Size(170, 42);
            leave.Click += delegate { _decision = GccBlockDecision.Leave; Close(); };
            Controls.Add(leave);

            var exit = MakeButton(Loc.T("Exit", "Выход"), false);
            exit.Location = new Point(470, 206);
            exit.Size = new Size(144, 42);
            exit.Click += delegate { _decision = GccBlockDecision.Exit; Close(); };
            Controls.Add(exit);

            var note = new Label();
            note.Text = Loc.T(
                "Driver files and the GCC entry in Programs and Features are not removed.",
                "Файлы драйверов и запись GCC в «Программах и компонентах» не удаляются.");
            note.Font = new Font("Segoe UI", 8.25f, FontStyle.Regular);
            note.ForeColor = Color.FromArgb(105, 114, 133);
            note.BackColor = Color.Transparent;
            note.AutoSize = false;
            note.Location = new Point(26, 300);
            note.Size = new Size(588, 40);
            Controls.Add(note);
        }

        private static Button MakeButton(string text, bool accent)
        {
            var button = new Button();
            button.Text = text;
            button.Font = new Font("Segoe UI Semibold", 9.5f, FontStyle.Regular);
            button.FlatStyle = FlatStyle.Flat;
            button.FlatAppearance.BorderSize = accent ? 0 : 1;
            button.FlatAppearance.BorderColor = Theme.Border;
            button.BackColor = accent ? Theme.Accent : Theme.Surface;
            button.ForeColor = accent ? Color.White : Theme.Text;
            button.Cursor = Cursors.Hand;
            return button;
        }

        public static GccBlockDecision Show(IWin32Window owner, List<GccEvidence> evidence)
        {
            using (var form = new GccBlockDialog(evidence))
            {
                form.ShowDialog(owner);
                return form._decision;
            }
        }
    }

    internal enum GccErrorDecision
    {
        Retry,
        OpenLog,
        Exit
    }

    internal sealed class GccErrorDialog : Form
    {
        private GccErrorDecision _decision = GccErrorDecision.Exit;

        public GccErrorDialog(string text)
        {
            Text = Loc.T("Could not disable GCC", "Не удалось отключить GCC");
            ClientSize = new Size(620, 300);
            StartPosition = FormStartPosition.CenterScreen;
            FormBorderStyle = FormBorderStyle.FixedDialog;
            MaximizeBox = false;
            MinimizeBox = false;
            BackColor = Theme.Bg;
            ForeColor = Theme.Text;
            Font = Theme.FontNormal;
            ShowInTaskbar = true;

            var title = new Label();
            title.Text = Loc.T("Could not disable GCC", "Не удалось отключить GCC");
            title.Font = new Font("Segoe UI Semibold", 15f, FontStyle.Regular);
            title.ForeColor = Theme.Red;
            title.BackColor = Color.Transparent;
            title.AutoSize = false;
            title.Location = new Point(24, 20);
            title.Size = new Size(572, 32);
            Controls.Add(title);

            var body = new Label();
            body.Text = text + "\r\n\r\n" + Loc.T(
                "Control remains blocked. Check the log and try again.",
                "Управление остаётся заблокированным. Проверьте журнал и повторите попытку.");
            body.Font = new Font("Segoe UI", 9.5f, FontStyle.Regular);
            body.ForeColor = Theme.Text;
            body.BackColor = Color.Transparent;
            body.AutoSize = false;
            body.Location = new Point(26, 64);
            body.Size = new Size(568, 120);
            Controls.Add(body);

            var retry = MakeButton(Loc.T("Retry", "Повторить"), true);
            retry.Location = new Point(26, 212);
            retry.Size = new Size(140, 40);
            retry.Click += delegate { _decision = GccErrorDecision.Retry; Close(); };
            Controls.Add(retry);

            var log = MakeButton(Loc.T("Open log", "Открыть лог"), false);
            log.Location = new Point(182, 212);
            log.Size = new Size(150, 40);
            log.Click += delegate { _decision = GccErrorDecision.OpenLog; Close(); };
            Controls.Add(log);

            var exit = MakeButton(Loc.T("Exit", "Выход"), false);
            exit.Location = new Point(500, 212);
            exit.Size = new Size(94, 40);
            exit.Click += delegate { _decision = GccErrorDecision.Exit; Close(); };
            Controls.Add(exit);
        }

        private static Button MakeButton(string text, bool accent)
        {
            var button = new Button();
            button.Text = text;
            button.Font = new Font("Segoe UI Semibold", 9.5f, FontStyle.Regular);
            button.FlatStyle = FlatStyle.Flat;
            button.FlatAppearance.BorderSize = accent ? 0 : 1;
            button.FlatAppearance.BorderColor = Theme.Border;
            button.BackColor = accent ? Theme.Accent : Theme.Surface;
            button.ForeColor = accent ? Color.White : Theme.Text;
            button.Cursor = Cursors.Hand;
            return button;
        }

        public static GccErrorDecision Show(IWin32Window owner, string text)
        {
            using (var form = new GccErrorDialog(text))
            {
                form.ShowDialog(owner);
                return form._decision;
            }
        }
    }

    internal sealed class GccProgressDialog : Form
    {
        private readonly Label _status;
        private readonly Action<Action<string>> _work;
        private Exception _error;

        private GccProgressDialog(string title, Action<Action<string>> work)
        {
            Text = title;
            ClientSize = new Size(560, 180);
            StartPosition = FormStartPosition.CenterScreen;
            FormBorderStyle = FormBorderStyle.FixedDialog;
            MaximizeBox = false;
            MinimizeBox = false;
            ControlBox = false;
            BackColor = Theme.Bg;
            ForeColor = Theme.Text;
            Font = Theme.FontNormal;
            ShowInTaskbar = true;
            _work = work;

            var heading = new Label();
            heading.Text = title;
            heading.Font = new Font("Segoe UI Semibold", 14f, FontStyle.Regular);
            heading.ForeColor = Theme.Accent;
            heading.BackColor = Color.Transparent;
            heading.AutoSize = false;
            heading.Location = new Point(24, 20);
            heading.Size = new Size(512, 30);
            Controls.Add(heading);

            _status = new Label();
            _status.Text = Loc.T("Working…", "Выполняется…");
            _status.Font = new Font("Segoe UI", 9.5f, FontStyle.Regular);
            _status.ForeColor = Theme.Text;
            _status.BackColor = Color.Transparent;
            _status.AutoSize = false;
            _status.Location = new Point(26, 62);
            _status.Size = new Size(508, 48);
            Controls.Add(_status);

            var progress = new ProgressBar();
            progress.Location = new Point(26, 124);
            progress.Size = new Size(508, 14);
            progress.Style = ProgressBarStyle.Marquee;
            Controls.Add(progress);
        }

        protected override void OnShown(EventArgs e)
        {
            base.OnShown(e);
            Task.Factory.StartNew(delegate
            {
                try
                {
                    _work(delegate(string text)
                    {
                        try
                        {
                            if (IsDisposed) return;
                            BeginInvoke((MethodInvoker)delegate
                            {
                                if (!IsDisposed) _status.Text = text;
                            });
                        }
                        catch { }
                    });
                }
                catch (Exception ex)
                {
                    _error = ex;
                    Log.Error("GCC operation", ex);
                }
                finally
                {
                    try
                    {
                        if (!IsDisposed)
                        {
                            BeginInvoke((MethodInvoker)delegate
                            {
                                if (!IsDisposed) Close();
                            });
                        }
                    }
                    catch { }
                }
            });
        }

        public static Exception Run(IWin32Window owner, string title, Action<Action<string>> work)
        {
            using (var form = new GccProgressDialog(title, work))
            {
                form.ShowDialog(owner);
                return form._error;
            }
        }
    }
}
