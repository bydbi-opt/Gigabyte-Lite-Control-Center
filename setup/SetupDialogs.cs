using System;
using System.Diagnostics;
using System.Drawing;
using System.IO;
using System.Threading;
using System.Threading.Tasks;
using System.Windows.Forms;
using GigabyteLite;

namespace GigabyteLiteSetup
{
    internal static class SetupTheme
    {
        public static readonly Color Bg = Color.FromArgb(15, 17, 21);
        public static readonly Color Card = Color.FromArgb(26, 31, 41);
        public static readonly Color Surface = Color.FromArgb(35, 42, 56);
        public static readonly Color Border = Color.FromArgb(39, 47, 62);
        public static readonly Color Text = Color.FromArgb(232, 236, 243);
        public static readonly Color Muted = Color.FromArgb(139, 148, 167);
        public static readonly Color Accent = Color.FromArgb(255, 106, 0);
        public static readonly Color Green = Color.FromArgb(65, 209, 122);
        public static readonly Color Red = Color.FromArgb(255, 77, 94);

        public static void Style(Form form)
        {
            form.BackColor = Bg;
            form.ForeColor = Text;
            form.Font = new Font("Segoe UI", 9.5f, FontStyle.Regular);
            form.StartPosition = FormStartPosition.CenterParent;
            form.FormBorderStyle = FormBorderStyle.FixedDialog;
            form.MaximizeBox = false;
            form.MinimizeBox = false;
            form.ShowInTaskbar = false;
        }

        public static Label Label(string text, float size, FontStyle style, Color color)
        {
            var label = new Label();
            label.Text = text;
            label.Font = new Font("Segoe UI", size, style);
            label.ForeColor = color;
            label.BackColor = Color.Transparent;
            label.AutoSize = false;
            return label;
        }

        public static Button Button(string text, bool accent)
        {
            var button = new Button();
            button.Text = text;
            button.Font = new Font("Segoe UI Semibold", 9.5f, FontStyle.Regular);
            button.FlatStyle = FlatStyle.Flat;
            button.FlatAppearance.BorderSize = accent ? 0 : 1;
            button.FlatAppearance.BorderColor = Border;
            button.BackColor = accent ? Accent : Surface;
            button.ForeColor = accent ? Color.White : Text;
            button.Size = new Size(150, 40);
            button.Cursor = Cursors.Hand;
            return button;
        }

        public static void OpenUrl(string url)
        {
            try { Process.Start(new ProcessStartInfo(url) { UseShellExecute = true }); } catch { }
        }

        public static void OpenLog()
        {
            try
            {
                string path = GccManager.InstallLogPath;
                if (!File.Exists(path)) path = GccManager.UninstallLogPath;
                if (File.Exists(path))
                    Process.Start("notepad.exe", "\"" + path + "\"");
            }
            catch { }
        }
    }

    internal sealed class UnsupportedModelDialog : Form
    {
        public UnsupportedModelDialog(string model)
        {
            SetupTheme.Style(this);
            Text = "Неподдерживаемая модель";
            ClientSize = new Size(560, 260);
            ShowInTaskbar = true;

            var title = SetupTheme.Label("Неподдерживаемая модель", 15f, FontStyle.Bold, SetupTheme.Red);
            title.Location = new Point(24, 20);
            title.Size = new Size(512, 30);
            Controls.Add(title);

            var text = SetupTheme.Label(
                "Ваша модель ноутбука (" + (model ?? "не определена") + ") не входит в список " +
                "поддерживаемых. Gigabyte Lite не будет устанавливаться и не будет отправлять " +
                "команды в контроллер (EC) на неподдерживаемом оборудовании. Это сделано ради безопасности.",
                9.5f, FontStyle.Regular, SetupTheme.Text);
            text.Location = new Point(26, 64);
            text.Size = new Size(508, 100);
            Controls.Add(text);

            var list = SetupTheme.Button("Открыть список моделей", false);
            list.Location = new Point(26, 196);
            list.Size = new Size(220, 40);
            list.Click += delegate
            {
                SetupTheme.OpenUrl("https://github.com/bydbi-opt/Gigabyte-Lite-Control-Center#supported-models");
            };
            Controls.Add(list);

            var exit = SetupTheme.Button("Выход", true);
            exit.Location = new Point(390, 196);
            exit.Size = new Size(144, 40);
            exit.Click += delegate { Close(); };
            Controls.Add(exit);
        }
    }

    internal enum DriverChoice
    {
        Cancel,
        Download,
        Manual,
        Website
    }

    internal sealed class DriverConsentDialog : Form
    {
        private DriverChoice _choice = DriverChoice.Cancel;

        public DriverConsentDialog(bool plOnly)
        {
            SetupTheme.Style(this);
            Text = "Требуются драйверы Gigabyte";
            ClientSize = new Size(620, 330);

            var title = SetupTheme.Label("Требуются драйверы Gigabyte", 15f, FontStyle.Bold, SetupTheme.Accent);
            title.Location = new Point(24, 20);
            title.Size = new Size(572, 30);
            Controls.Add(title);

            string body = plOnly
                ? "WMI работает, основные драйверы найдены. Для записи лимитов PL1/PL2 нужен " +
                  "YccDrvv3.dll из состава официального Gigabyte Control Center (GCC).\r\n\r\n" +
                  "Скачать и установить GCC (~800 МБ) автоматически? Можно выбрать уже скачанный " +
                  "ZIP с сайта GIGABYTE."
                : "Для работы Gigabyte Lite нужны драйверы из состава официального Gigabyte Control Center (GCC).\r\n\r\n" +
                  "Автоматически скачать и установить GCC (~800 МБ)?\r\n" +
                  "Архив можно выбрать вручную, если он уже скачан с сайта GIGABYTE.";
            var text = SetupTheme.Label(body, 9.5f, FontStyle.Regular, SetupTheme.Text);
            text.Location = new Point(26, 62);
            text.Size = new Size(568, 110);
            Controls.Add(text);

            var download = SetupTheme.Button("Скачать автоматически", true);
            download.Location = new Point(26, 180);
            download.Size = new Size(200, 40);
            download.Click += delegate { _choice = DriverChoice.Download; Close(); };
            Controls.Add(download);

            var manual = SetupTheme.Button("Выбрать ZIP вручную", false);
            manual.Location = new Point(238, 180);
            manual.Size = new Size(180, 40);
            manual.Click += delegate { _choice = DriverChoice.Manual; Close(); };
            Controls.Add(manual);

            var site = SetupTheme.Button("Открыть сайт Gigabyte", false);
            site.Location = new Point(430, 180);
            site.Size = new Size(164, 40);
            site.Click += delegate { _choice = DriverChoice.Website; Close(); };
            Controls.Add(site);

            var cancel = SetupTheme.Button(plOnly ? "Продолжить без GCC" : "Отмена", false);
            cancel.Location = new Point(plOnly ? 404 : 430, 264);
            cancel.Size = new Size(plOnly ? 190 : 164, 40);
            cancel.Click += delegate { _choice = DriverChoice.Cancel; Close(); };
            Controls.Add(cancel);

            var note = SetupTheme.Label(
                "Gigabyte Lite не скачивает и не запускает файлы без вашего согласия. " +
                "Установщик GCC проверяется по цифровой подписи GIGABYTE.",
                8.5f, FontStyle.Regular, SetupTheme.Muted);
            note.Location = new Point(26, 238);
            note.Size = new Size(360, 56);
            Controls.Add(note);
        }

        public static DriverChoice Show(IWin32Window owner, bool plOnly)
        {
            using (var form = new DriverConsentDialog(plOnly))
            {
                form.ShowDialog(owner);
                return form._choice;
            }
        }
    }

    internal enum DriverFailureAction
    {
        Retry,
        Manual,
        Website,
        Exit
    }

    internal sealed class DriverFailureDialog : Form
    {
        private DriverFailureAction _action = DriverFailureAction.Exit;

        public DriverFailureDialog(string text)
        {
            SetupTheme.Style(this);
            Text = "Не удалось установить GCC";
            ClientSize = new Size(620, 330);

            var title = SetupTheme.Label("Не удалось установить GCC", 15f, FontStyle.Bold, SetupTheme.Red);
            title.Location = new Point(24, 20);
            title.Size = new Size(572, 30);
            Controls.Add(title);

            var body = SetupTheme.Label(text, 9.5f, FontStyle.Regular, SetupTheme.Text);
            body.Location = new Point(26, 62);
            body.Size = new Size(568, 96);
            Controls.Add(body);

            var note = SetupTheme.Label(
                "Повторите скачивание, выберите ZIP вручную или откройте сайт GIGABYTE. " +
                "Можно выйти — Gigabyte Lite останется установленным, но без драйверов.",
                8.5f, FontStyle.Regular, SetupTheme.Muted);
            note.Location = new Point(26, 160);
            note.Size = new Size(568, 44);
            Controls.Add(note);

            var retry = SetupTheme.Button("Повторить", true);
            retry.Location = new Point(26, 220);
            retry.Size = new Size(140, 40);
            retry.Click += delegate { _action = DriverFailureAction.Retry; Close(); };
            Controls.Add(retry);

            var manual = SetupTheme.Button("Выбрать ZIP", false);
            manual.Location = new Point(178, 220);
            manual.Size = new Size(150, 40);
            manual.Click += delegate { _action = DriverFailureAction.Manual; Close(); };
            Controls.Add(manual);

            var site = SetupTheme.Button("Открыть сайт", false);
            site.Location = new Point(340, 220);
            site.Size = new Size(150, 40);
            site.Click += delegate { _action = DriverFailureAction.Website; Close(); };
            Controls.Add(site);

            var exit = SetupTheme.Button("Выход", false);
            exit.Location = new Point(500, 220);
            exit.Size = new Size(94, 40);
            exit.Click += delegate { _action = DriverFailureAction.Exit; Close(); };
            Controls.Add(exit);
        }

        public static DriverFailureAction Show(IWin32Window owner, string text)
        {
            using (var form = new DriverFailureDialog(text))
            {
                form.ShowDialog(owner);
                return form._action;
            }
        }
    }

    internal enum GccFoundAction
    {
        Leave,
        Disable
    }

    internal sealed class GccFoundDialog : Form
    {
        private GccFoundAction _action = GccFoundAction.Leave;

        public GccFoundDialog(System.Collections.Generic.List<GccEvidence> evidence)
        {
            SetupTheme.Style(this);
            Text = "Обнаружен Gigabyte Control Center";
            ClientSize = new Size(620, 330);

            var title = SetupTheme.Label("Обнаружен Gigabyte Control Center", 15f, FontStyle.Bold, SetupTheme.Accent);
            title.Location = new Point(24, 20);
            title.Size = new Size(572, 30);
            Controls.Add(title);

            var text = SetupTheme.Label(
                "На вашем ноутбуке установлен официальный GCC. Gigabyte Lite заменяет его функции.\r\n\r\n" +
                "Отключить автозапуск и фоновые службы GCC, чтобы он не мешал работе и не расходовал ресурсы? " +
                "(Файлы и драйверы GCC будут сохранены; при желании вы сможете вернуть всё обратно при удалении Gigabyte Lite.)",
                9.5f, FontStyle.Regular, SetupTheme.Text);
            text.Location = new Point(26, 62);
            text.Size = new Size(568, 112);
            Controls.Add(text);

            var details = SetupTheme.Label("Найдено: " + (evidence == null ? 0 : evidence.Count) +
                " признак(ов) активного GCC.", 8.5f, FontStyle.Regular, SetupTheme.Muted);
            details.Location = new Point(26, 180);
            details.Size = new Size(568, 24);
            Controls.Add(details);

            var disable = SetupTheme.Button("Отключить GCC (рекомендуется)", true);
            disable.Location = new Point(26, 224);
            disable.Size = new Size(260, 40);
            disable.Click += delegate { _action = GccFoundAction.Disable; Close(); };
            Controls.Add(disable);

            var leave = SetupTheme.Button("Оставить GCC как есть", false);
            leave.Location = new Point(298, 224);
            leave.Size = new Size(200, 40);
            leave.Click += delegate { _action = GccFoundAction.Leave; Close(); };
            Controls.Add(leave);

            var cancel = SetupTheme.Button("Отмена", false);
            cancel.Location = new Point(510, 224);
            cancel.Size = new Size(84, 40);
            cancel.Click += delegate { Close(); };
            Controls.Add(cancel);
        }

        public static GccFoundAction Show(IWin32Window owner, System.Collections.Generic.List<GccEvidence> evidence)
        {
            using (var form = new GccFoundDialog(evidence))
            {
                form.ShowDialog(owner);
                return form._action;
            }
        }
    }

    internal enum UninstallGccChoice
    {
        Cancel,
        Restore,
        Keep,
        Remove
    }

    internal sealed class UninstallGccChoiceDialog : Form
    {
        private UninstallGccChoice _choice = UninstallGccChoice.Keep;

        public UninstallGccChoiceDialog()
        {
            SetupTheme.Style(this);
            Text = "Удаление Gigabyte Lite";
            ClientSize = new Size(620, 350);

            var title = SetupTheme.Label("Удаление Gigabyte Lite", 15f, FontStyle.Bold, SetupTheme.Accent);
            title.Location = new Point(24, 20);
            title.Size = new Size(572, 30);
            Controls.Add(title);

            var text = SetupTheme.Label(
                "Во время установки Gigabyte Lite службы и автозапуск официального GCC были отключены. " +
                "Что вы хотите сделать с GCC?",
                9.5f, FontStyle.Regular, SetupTheme.Text);
            text.Location = new Point(26, 62);
            text.Size = new Size(568, 50);
            Controls.Add(text);

            var restore = MakeRadio(
                "Восстановить автозапуск и службы GCC (вернуть как было до установки Gigabyte Lite)", 116);
            var keep = MakeRadio(
                "Оставить GCC отключённым (рекомендуется, если GCC нужен только для драйверов)", 164);
            var remove = MakeRadio(
                "Удалить GCC полностью (запустит официальный деинсталлятор GCC)", 212);
            keep.Checked = true;
            Controls.Add(restore);
            Controls.Add(keep);
            Controls.Add(remove);

            var next = SetupTheme.Button("Далее", true);
            next.Location = new Point(370, 286);
            next.Size = new Size(150, 40);
            next.Click += delegate
            {
                _choice = restore.Checked ? UninstallGccChoice.Restore :
                    remove.Checked ? UninstallGccChoice.Remove : UninstallGccChoice.Keep;
                Close();
            };
            Controls.Add(next);

            var cancel = SetupTheme.Button("Отмена", false);
            cancel.Location = new Point(500, 286);
            cancel.Size = new Size(94, 40);
            cancel.Click += delegate { _choice = UninstallGccChoice.Cancel; Close(); };
            Controls.Add(cancel);
        }

        private RadioButton MakeRadio(string text, int y)
        {
            var radio = new RadioButton();
            radio.Text = text;
            radio.ForeColor = SetupTheme.Text;
            radio.BackColor = Color.Transparent;
            radio.FlatStyle = FlatStyle.Flat;
            radio.AutoSize = false;
            radio.Location = new Point(28, y);
            radio.Size = new Size(560, 40);
            radio.Font = new Font("Segoe UI", 9f, FontStyle.Regular);
            return radio;
        }

        public static UninstallGccChoice Show(IWin32Window owner)
        {
            using (var form = new UninstallGccChoiceDialog())
            {
                form.ShowDialog(owner);
                return form._choice;
            }
        }
    }

    internal sealed class EnvironmentCheckDialog : Form
    {
        private readonly Label _status;
        private readonly CancellationTokenSource _cts = new CancellationTokenSource();
        private GccEnvironmentReport _report;
        private bool _cancelled;
        private bool _running;

        private EnvironmentCheckDialog()
        {
            SetupTheme.Style(this);
            Text = "Проверка окружения";
            ClientSize = new Size(540, 190);
            ShowInTaskbar = true;

            var title = SetupTheme.Label("Проверка окружения", 15f, FontStyle.Bold, SetupTheme.Accent);
            title.Location = new Point(24, 20);
            title.Size = new Size(492, 30);
            Controls.Add(title);

            _status = SetupTheme.Label("Проверка WMI-интерфейса…", 9.5f, FontStyle.Regular, SetupTheme.Text);
            _status.Location = new Point(26, 68);
            _status.Size = new Size(488, 44);
            Controls.Add(_status);

            var progress = new ProgressBar();
            progress.Location = new Point(26, 116);
            progress.Size = new Size(488, 14);
            progress.Style = ProgressBarStyle.Marquee;
            Controls.Add(progress);

            var cancel = SetupTheme.Button("Отмена", false);
            cancel.Location = new Point(364, 142);
            cancel.Size = new Size(150, 36);
            cancel.Click += delegate
            {
                _cancelled = true;
                _cts.Cancel();
                _status.Text = "Отмена проверки…";
                cancel.Enabled = false;
            };
            Controls.Add(cancel);
        }

        protected override void OnShown(EventArgs e)
        {
            base.OnShown(e);
            _running = true;
            Task.Factory.StartNew(delegate
            {
                GccEnvironmentReport report = null;
                try
                {
                    report = GccEnvironmentProbe.Check(
                        delegate(string text) { SafeStatus(text); }, _cts.Token);
                }
                catch (Exception ex)
                {
                    GccManager.LogInstall("preflight-error", ex.ToString());
                }
                finally
                {
                    _report = report;
                    _running = false;
                    SafeClose();
                }
            });
        }

        protected override void OnFormClosing(FormClosingEventArgs e)
        {
            if (_running)
            {
                _cancelled = true;
                _cts.Cancel();
            }
            base.OnFormClosing(e);
        }

        private void SafeStatus(string text)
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
        }

        private void SafeClose()
        {
            try
            {
                if (IsDisposed) return;
                BeginInvoke((MethodInvoker)delegate
                {
                    if (!IsDisposed) Close();
                });
            }
            catch { }
        }

        public static GccEnvironmentReport Run(IWin32Window owner, out bool cancelled)
        {
            using (var form = new EnvironmentCheckDialog())
            {
                form.ShowDialog(owner);
                cancelled = form._cancelled;
                return form._report;
            }
        }
    }

    internal sealed class ProgressDialog : Form
    {
        private readonly Label _status;
        private readonly ProgressBar _progress;
        private readonly Button _cancel;
        private readonly Action<SetupProgress> _work;
        private readonly string _confirmCancel;
        private readonly CancellationTokenSource _cts = new CancellationTokenSource();
        private Exception _error;
        private bool _cancelled;
        private volatile bool _finished;

        private ProgressDialog(string title, Action<SetupProgress> work, string confirmCancel)
        {
            SetupTheme.Style(this);
            Text = title;
            ClientSize = new Size(600, 210);
            ShowInTaskbar = true;
            _work = work;
            _confirmCancel = confirmCancel;

            var heading = SetupTheme.Label(title, 14f, FontStyle.Bold, SetupTheme.Accent);
            heading.Location = new Point(24, 20);
            heading.Size = new Size(552, 28);
            Controls.Add(heading);

            _status = SetupTheme.Label("Подготовка…", 9.5f, FontStyle.Regular, SetupTheme.Text);
            _status.Location = new Point(26, 62);
            _status.Size = new Size(548, 48);
            Controls.Add(_status);

            _progress = new ProgressBar();
            _progress.Location = new Point(26, 118);
            _progress.Size = new Size(548, 14);
            _progress.Style = ProgressBarStyle.Marquee;
            Controls.Add(_progress);

            _cancel = SetupTheme.Button("Отмена", false);
            _cancel.Location = new Point(424, 152);
            _cancel.Size = new Size(150, 38);
            _cancel.Click += delegate
            {
                if (!ConfirmCancel()) return;
                _cancelled = true;
                _cts.Cancel();
                _status.Text = "Отмена…";
                _cancel.Enabled = false;
            };
            Controls.Add(_cancel);
        }

        private bool ConfirmCancel()
        {
            if (string.IsNullOrEmpty(_confirmCancel)) return true;
            return MessageBox.Show(this, _confirmCancel, Program.Product,
                MessageBoxButtons.YesNo, MessageBoxIcon.Warning) == DialogResult.Yes;
        }

        protected override void OnShown(EventArgs e)
        {
            base.OnShown(e);
            var progress = new SetupProgress
            {
                Token = _cts.Token,
                Status = delegate(string text)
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
                },
                Percent = delegate(int percent)
                {
                    try
                    {
                        if (IsDisposed) return;
                        BeginInvoke((MethodInvoker)delegate
                        {
                            if (IsDisposed) return;
                            _progress.Style = ProgressBarStyle.Continuous;
                            _progress.Value = Math.Max(0, Math.Min(100, percent));
                        });
                    }
                    catch { }
                },
                SetCancelEnabled = delegate(bool enabled)
                {
                    try
                    {
                        if (IsDisposed) return;
                        BeginInvoke((MethodInvoker)delegate
                        {
                            if (!IsDisposed) _cancel.Enabled = enabled;
                        });
                    }
                    catch { }
                }
            };

            Task.Factory.StartNew(delegate
            {
                try
                {
                    _work(progress);
                }
                catch (OperationCanceledException)
                {
                    _cancelled = true;
                }
                catch (Exception ex)
                {
                    _error = ex;
                    GccManager.LogInstall("progress-error", ex.ToString());
                }
                finally
                {
                    _finished = true;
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

        protected override void OnFormClosing(FormClosingEventArgs e)
        {
            if (!_finished && e.CloseReason == CloseReason.UserClosing && _cancel.Enabled)
            {
                if (!ConfirmCancel())
                {
                    e.Cancel = true;
                    return;
                }
                _cancelled = true;
                _cts.Cancel();
            }
            else if (!_finished && e.CloseReason == CloseReason.UserClosing && !_cancel.Enabled)
            {
                // Установщик GCC уже запущен: закрывать окно нельзя, иначе
                // пользователь потеряет контроль над процессом.
                e.Cancel = true;
                return;
            }
            base.OnFormClosing(e);
        }

        public static void Run(IWin32Window owner, string title, Action<SetupProgress> work,
            out Exception error, out bool cancelled)
        {
            Run(owner, title, work, null, out error, out cancelled);
        }

        public static void Run(IWin32Window owner, string title, Action<SetupProgress> work,
            string confirmCancel, out Exception error, out bool cancelled)
        {
            using (var form = new ProgressDialog(title, work, confirmCancel))
            {
                form.ShowDialog(owner);
                error = form._error;
                cancelled = form._cancelled;
            }
        }
    }

    internal sealed class CompletionDialog : Form
    {
        private bool _launch;

        public CompletionDialog(string text, bool offerLaunch)
        {
            SetupTheme.Style(this);
            Text = "Настройка завершена";
            ClientSize = new Size(620, 260);
            ShowInTaskbar = true;

            var title = SetupTheme.Label("Настройка завершена", 15f, FontStyle.Bold, SetupTheme.Green);
            title.Location = new Point(24, 20);
            title.Size = new Size(572, 30);
            Controls.Add(title);

            var body = SetupTheme.Label(text, 9.5f, FontStyle.Regular, SetupTheme.Text);
            body.Location = new Point(26, 64);
            body.Size = new Size(568, 108);
            Controls.Add(body);

            var log = SetupTheme.Button("Открыть лог", false);
            log.Location = new Point(26, 196);
            log.Size = new Size(140, 38);
            log.Click += delegate { SetupTheme.OpenLog(); };
            Controls.Add(log);

            if (offerLaunch)
            {
                var launch = SetupTheme.Button("Запустить Gigabyte Lite", true);
                launch.Location = new Point(300, 196);
                launch.Size = new Size(190, 38);
                launch.Click += delegate { _launch = true; Close(); };
                Controls.Add(launch);
            }

            var close = SetupTheme.Button("Закрыть", false);
            close.Location = new Point(500, 196);
            close.Size = new Size(94, 38);
            close.Click += delegate { Close(); };
            Controls.Add(close);
        }

        public static bool Show(IWin32Window owner, string text, bool offerLaunch)
        {
            using (var form = new CompletionDialog(text, offerLaunch))
            {
                form.ShowDialog(owner);
                return form._launch;
            }
        }
    }
}
