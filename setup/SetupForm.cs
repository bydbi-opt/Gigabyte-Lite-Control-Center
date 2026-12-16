using System;
using System.Diagnostics;
using System.Drawing;
using System.IO;
using System.Threading.Tasks;
using System.Windows.Forms;
using GigabyteLite;

namespace GigabyteLiteSetup
{
    internal sealed class SetupForm : Form
    {
        private readonly bool _autoUninstall;
        private readonly Label _status;
        private readonly ProgressBar _progress;
        private readonly Button _install;
        private readonly Button _uninstall;
        private readonly Button _close;
        private readonly CheckBox _launch;
        private bool _busy;
        private bool _preflightReady;
        private GccEnvironmentReport _environment;
        private DriverChoice _driverChoice = DriverChoice.Cancel;
        private string _zipPath;

        public SetupForm(bool autoUninstall)
        {
            _autoUninstall = autoUninstall;

            Text = "Gigabyte Lite " + Program.Version + " — установка";
            ClientSize = new Size(680, 470);
            FormBorderStyle = FormBorderStyle.FixedDialog;
            MaximizeBox = false;
            StartPosition = FormStartPosition.CenterScreen;
            BackColor = SetupTheme.Bg;
            ForeColor = SetupTheme.Text;
            Font = new Font("Segoe UI", 9.5f, FontStyle.Regular);

            var logo = SetupTheme.Label("GIGABYTE", 20f, FontStyle.Bold, SetupTheme.Accent);
            logo.AutoSize = true;
            logo.Location = new Point(26, 18);
            Controls.Add(logo);

            var lite = SetupTheme.Label("LITE  " + Program.Version, 11f, FontStyle.Bold, SetupTheme.Text);
            lite.AutoSize = true;
            lite.Location = new Point(28, 55);
            Controls.Add(lite);

            var card = new Panel();
            card.BackColor = SetupTheme.Card;
            card.Location = new Point(26, 96);
            card.Size = new Size(628, 190);
            Controls.Add(card);

            var heading = SetupTheme.Label(autoUninstall ? "Удаление Gigabyte Lite" : "Установка Gigabyte Lite",
                12f, FontStyle.Bold, SetupTheme.Text);
            heading.Location = new Point(18, 16);
            heading.Size = new Size(590, 24);
            card.Controls.Add(heading);

            var info = SetupTheme.Label(
                "Программа: " + Installer.TargetExe + "\r\n" +
                "Автозапуск: задача планировщика " + Program.TaskName + " (при входе в систему)\r\n" +
                "Данные: " + GccManager.DataDir + "\r\n" +
                "Драйверы GCC не встраиваются в установщик: при необходимости " +
                "он предлагает установить официальный GCC с проверкой подписи.",
                8.75f, FontStyle.Regular, SetupTheme.Muted);
            info.Location = new Point(20, 50);
            info.Size = new Size(588, 78);
            card.Controls.Add(info);

            _status = SetupTheme.Label(
                autoUninstall ? "Подготовка к удалению…" : "Проверка окружения…",
                8.75f, FontStyle.Regular, SetupTheme.Muted);
            _status.AutoEllipsis = true;
            _status.Location = new Point(20, 138);
            _status.Size = new Size(588, 36);
            card.Controls.Add(_status);

            _progress = new ProgressBar();
            _progress.Location = new Point(26, 302);
            _progress.Size = new Size(628, 14);
            _progress.Style = autoUninstall ? ProgressBarStyle.Marquee : ProgressBarStyle.Continuous;
            Controls.Add(_progress);

            _launch = new CheckBox();
            _launch.Text = "Запустить Gigabyte Lite после установки";
            _launch.ForeColor = SetupTheme.Text;
            _launch.BackColor = Color.Transparent;
            _launch.FlatStyle = FlatStyle.Flat;
            _launch.AutoSize = true;
            _launch.Location = new Point(28, 332);
            _launch.Checked = true;
            _launch.Visible = !autoUninstall;
            Controls.Add(_launch);

            _install = SetupTheme.Button("Установить", true);
            _install.Location = new Point(36, 372);
            _install.Size = new Size(190, 40);
            _install.Enabled = false;
            _install.Click += delegate { StartInstall(); };
            _install.Visible = !autoUninstall;
            Controls.Add(_install);

            _uninstall = SetupTheme.Button("Удалить", false);
            _uninstall.Location = new Point(248, 372);
            _uninstall.Size = new Size(160, 40);
            _uninstall.Visible = autoUninstall || Installer.IsInstalled;
            _uninstall.Click += delegate { StartUninstall(); };
            Controls.Add(_uninstall);

            _close = SetupTheme.Button("Закрыть", false);
            _close.Location = new Point(512, 372);
            _close.Size = new Size(142, 40);
            _close.Click += delegate { Close(); };
            Controls.Add(_close);

            var note = SetupTheme.Label(
                "Для работы нужны права администратора. Интерфейс приложения — английский или русский.",
                8f, FontStyle.Regular, Color.FromArgb(105, 114, 133));
            note.Location = new Point(28, 430);
            note.Size = new Size(626, 20);
            Controls.Add(note);
        }

        protected override void OnShown(EventArgs e)
        {
            base.OnShown(e);
            if (_autoUninstall)
            {
                BeginInvoke((MethodInvoker)delegate { StartUninstall(); });
            }
            else
            {
                BeginInvoke((MethodInvoker)delegate { RunPreflight(); });
            }
        }

        private void RunPreflight()
        {
            bool cancelled;
            _environment = EnvironmentCheckDialog.Run(this, out cancelled);
            if (cancelled)
            {
                GccManager.LogInstall("preflight", "cancelled by user");
                Close();
                return;
            }
            if (_environment == null)
            {
                MessageBox.Show(this, "Не удалось выполнить проверку окружения. Подробности в журнале.",
                    Program.Product, MessageBoxButtons.OK, MessageBoxIcon.Error);
                Close();
                return;
            }
            if (!_environment.ModelSupported)
            {
                using (var dialog = new UnsupportedModelDialog(_environment.Model))
                    dialog.ShowDialog(this);
                Close();
                return;
            }

            if (_environment.DriversReady)
            {
                if (_environment.GccEvidence.Count > 0)
                {
                    GccFoundAction action = GccFoundDialog.Show(this, _environment.GccEvidence);
                    if (action == GccFoundAction.Disable)
                    {
                        if (!RunDisableGcc())
                        {
                            // Отключение не удалось: установка может продолжиться,
                            // но приложение при запуске снова покажет блокировку.
                        }
                    }
                    else
                    {
                        GccManager.SetUserPreference("left_as_is", true);
                        GccManager.LogInstall("gcc-choice", "left_as_is");
                        _status.Text = "GCC оставлен как есть. Gigabyte Lite заблокирует управление при запуске.";
                    }
                }
                ReadyToInstall();
                return;
            }

            // Драйверы отсутствуют: спрашиваем пользователя.
            // Если WMI и acpimof.dll на месте, не хватает только YccDrvv3.dll:
            // без него недоступны лишь PL1/PL2, поэтому установку можно продолжить.
            bool plOnly = _environment.CoreReady;
            while (true)
            {
                DriverChoice choice = DriverConsentDialog.Show(this, plOnly);
                if (choice == DriverChoice.Cancel)
                {
                    if (plOnly)
                    {
                        DialogResult skip = MessageBox.Show(this,
                            "Продолжить установку без GCC?\r\n\r\n" +
                            "Вентиляторы, питание, батарея, подсветка и MUX будут работать. " +
                            "Запись PL1/PL2 останется недоступной до установки GCC.",
                            Program.Product, MessageBoxButtons.YesNo, MessageBoxIcon.Question);
                        if (skip == DialogResult.Yes)
                        {
                            GccManager.LogInstall("driver-choice", "skip_pl_only");
                            break;
                        }
                        continue;
                    }
                    DialogResult confirm = MessageBox.Show(this,
                        "Без драйверов Gigabyte Lite не сможет управлять железом. Выйти?",
                        Program.Product, MessageBoxButtons.YesNo, MessageBoxIcon.Question);
                    if (confirm == DialogResult.Yes)
                    {
                        GccManager.LogInstall("driver-choice", "cancel");
                        Close();
                        return;
                    }
                    continue;
                }
                if (choice == DriverChoice.Website)
                {
                    SetupTheme.OpenUrl("https://www.gigabyte.com/Support/Utility");
                    continue;
                }
                if (choice == DriverChoice.Manual)
                {
                    using (var dialog = new OpenFileDialog())
                    {
                        dialog.Title = "Выберите архив GCC";
                        dialog.Filter = "Архив GCC (*.zip)|*.zip|Все файлы (*.*)|*.*";
                        if (dialog.ShowDialog(this) == DialogResult.OK)
                        {
                            _driverChoice = DriverChoice.Manual;
                            _zipPath = dialog.FileName;
                            GccManager.LogInstall("driver-choice", "manual " + _zipPath);
                            break;
                        }
                    }
                    continue;
                }
                _driverChoice = DriverChoice.Download;
                GccManager.LogInstall("driver-choice", "download");
                break;
            }
            ReadyToInstall();
        }

        private void ReadyToInstall()
        {
            _preflightReady = true;
            _progress.Style = ProgressBarStyle.Continuous;
            _progress.Value = 0;
            _install.Enabled = !_busy;
            _status.ForeColor = SetupTheme.Text;
            if (_driverChoice == DriverChoice.Cancel)
            {
                _status.Text = _environment != null && _environment.CoreReady && !_environment.DriversReady
                    ? "Проверка завершена. Можно устанавливать — PL1/PL2 будут недоступны без GCC."
                    : "Проверка завершена. Можно устанавливать.";
            }
            else
            {
                _status.Text = "Проверка завершена. Драйверы будут установлены вместе с Gigabyte Lite.";
            }
        }

        private bool RunDisableGcc()
        {
            Exception error;
            bool cancelled;
            string disableError = null;
            ProgressDialog.Run(this, "Отключение GCC", delegate(SetupProgress progress)
            {
                progress.Report("Отключение служб и автозапуска GCC…");
                if (!GccManager.Disable(progress.Report, out disableError))
                    throw new InvalidOperationException(disableError ?? "Не удалось отключить GCC.");
            }, out error, out cancelled);

            if (error == null && !cancelled)
            {
                _status.Text = "Службы и автозапуск GCC отключены. Драйверы сохранены.";
                GccManager.LogInstall("gcc-disable", "OK");
                return true;
            }
            string text = cancelled ? "Отключение GCC отменено." : (error == null ? "" : error.Message);
            if (!string.IsNullOrEmpty(disableError)) text += "\r\n" + disableError;
            MessageBox.Show(this, text + "\r\n\r\nУправление будет заблокировано при запуске.",
                Program.Product, MessageBoxButtons.OK, MessageBoxIcon.Warning);
            GccManager.LogInstall("gcc-disable", "FAIL " + text);
            return false;
        }

        private void StartInstall()
        {
            if (_busy || !_preflightReady) return;
            SetBusy(true);
            _progress.Style = ProgressBarStyle.Marquee;

            try
            {
                Exception installError;
                bool installCancelled;
                ProgressDialog.Run(this, "Установка Gigabyte Lite", delegate(SetupProgress progress)
                {
                    Installer.Install(progress.Report);
                }, out installError, out installCancelled);

                if (installError != null)
                {
                    ShowError("Установка не завершена", installError);
                    SetBusy(false);
                    return;
                }
                if (installCancelled)
                {
                    GccManager.LogInstall("install", "cancelled");
                    SetBusy(false);
                    return;
                }
                GccManager.LogInstall("install", "files copied");

                _progress.Style = ProgressBarStyle.Continuous;
                _progress.Value = 60;
                _status.ForeColor = SetupTheme.Green;
                _status.Text = "Gigabyte Lite установлен.";
                _uninstall.Visible = true;

                if (_driverChoice != DriverChoice.Cancel)
                {
                    RunDriverWorkflow();
                    return;
                }

                FinishInstallation("Настройка завершена. Gigabyte Lite готов к работе.", true);
            }
            catch (Exception ex)
            {
                ShowError("Установка не завершена", ex);
                SetBusy(false);
            }
        }

        private void RunDriverWorkflow()
        {
            while (true)
            {
                GccInstallResult result = null;
                string driverError = null;
                Exception dialogError;
                bool cancelled;

                ProgressDialog.Run(this, "Установка официального GCC", delegate(SetupProgress progress)
                {
                    if (_driverChoice == DriverChoice.Manual)
                        result = GccSetupWorkflow.InstallFromZip(_zipPath, progress, out driverError);
                    else
                        result = GccSetupWorkflow.DownloadAndInstall(progress, out driverError);
                }, out dialogError, out cancelled);

                bool success = dialogError == null && result != null &&
                    !result.Cancelled && !cancelled && result.Success;
                if (success)
                {
                    if (result.RebootRequired)
                    {
                        FinishWithReboot();
                        return;
                    }
                    RunPostGccCleanup();
                    return;
                }

                string text;
                if (dialogError != null) text = dialogError.Message;
                else if (result == null) text = "Неизвестная ошибка установки GCC.";
                else if (result.Cancelled || cancelled) text = "Установка GCC отменена.";
                else text = result.Error ?? driverError ?? "Неизвестная ошибка установки GCC.";
                MarkGccInstallError(text);

                bool retry = false;
                while (!retry)
                {
                    DriverFailureAction action = DriverFailureDialog.Show(this,
                        text + "\r\n\r\nЖурнал: " + GccManager.InstallLogPath);
                    if (action == DriverFailureAction.Retry)
                    {
                        retry = true;
                        break;
                    }
                    if (action == DriverFailureAction.Manual)
                    {
                        if (TryPickZip()) retry = true;
                        continue;
                    }
                    if (action == DriverFailureAction.Website)
                    {
                        SetupTheme.OpenUrl("https://www.gigabyte.com/Support/Utility");
                        continue;
                    }
                    FinishInstallation("Gigabyte Lite установлен, но GCC не установлен. " +
                        "Управление железом может быть недоступно.", false);
                    return;
                }
            }
        }

        private bool TryPickZip()
        {
            using (var dialog = new OpenFileDialog())
            {
                dialog.Title = "Выберите архив GCC";
                dialog.Filter = "Архив GCC (*.zip)|*.zip|Все файлы (*.*)|*.*";
                if (dialog.ShowDialog(this) != DialogResult.OK) return false;
                _driverChoice = DriverChoice.Manual;
                _zipPath = dialog.FileName;
                GccManager.LogInstall("driver-choice", "manual " + _zipPath);
                return true;
            }
        }

        private void MarkGccInstallError(string message)
        {
            try
            {
                GccState state = GccManager.LoadState();
                state.Status = "gcc_install_error";
                state.LastSetupError = message;
                state.LastSetupStep = "gcc_install_error";
                state.GccInstallWaitingReboot = false;
                GccManager.SaveState(state);
            }
            catch (Exception ex) { GccManager.LogInstall("state-error", ex.Message); }
            GccManager.LogInstall("gcc-install-error", message ?? "");
        }

        private void RunPostGccCleanup()
        {
            while (true)
            {
                Exception error;
                bool cancelled;
                string disableError = null;
                ProgressDialog.Run(this, "Настройка драйверов и автозапуска", delegate(SetupProgress progress)
                {
                    progress.Report("Ожидание загрузки WMI…");
                    if (!GccEnvironmentProbe.WaitForWmi(60, progress.Report, progress.Token))
                        throw new InvalidOperationException(
                            "Не удалось связаться с WMI. Возможно, требуется перезагрузка.");

                    progress.Report("Отключение служб GCC…");
                    if (!GccManager.Disable(progress.Report, out disableError))
                        throw new InvalidOperationException(disableError ?? "Не удалось отключить GCC.");

                    progress.Report("Проверка Gigabyte Lite…");
                    if (!File.Exists(Installer.TargetExe))
                        Installer.Install(progress.Report);

                    GccState state = GccManager.LoadState();
                    state.Status = "completed";
                    state.GccInstallWaitingReboot = false;
                    state.LastSetupStep = "completed";
                    GccManager.SaveState(state);
                }, "Прервать очистку? Драйверы останутся, но GCC может снова запуститься в фоне.",
                    out error, out cancelled);

                if (error == null && !cancelled)
                {
                    GccManager.LogInstall("setup", "completed after GCC install");
                    FinishInstallation(
                        "Настройка завершена. Службы и автозапуск GCC отключены. " +
                        "Драйверы сохранены. Gigabyte Lite готов к работе.", true);
                    return;
                }

                string text = cancelled
                    ? "Очистка автозапуска GCC отменена."
                    : (error == null ? "Не удалось завершить настройку." : error.Message);
                if (!string.IsNullOrEmpty(disableError)) text += "\r\n" + disableError;
                CleanupErrorAction action = CleanupErrorDialog.Show(this, text);
                if (action == CleanupErrorAction.Retry) continue;
                if (action == CleanupErrorAction.OpenLog)
                {
                    SetupTheme.OpenLog();
                    continue;
                }
                FinishInstallation(
                    "Gigabyte Lite установлен, но автозапуск GCC не отключён. " +
                    "При запуске приложение покажет блокировку и предложит повторить.", false);
                return;
            }
        }

        private void FinishWithReboot()
        {
            GccState state = GccManager.LoadState();
            state.Status = "gcc_installed_waiting_reboot";
            state.GccInstallWaitingReboot = true;
            state.LastSetupStep = "waiting_reboot";
            state.GccInstallDir = GccManager.FindInstallDir();
            GccManager.SaveState(state);

            GccSetupWorkflow.RegisterPostGccCleanup(Installer.SetupExe);
            GccManager.LogInstall("reboot", "required; RunOnce registered");
            _progress.Style = ProgressBarStyle.Continuous;
            _progress.Value = 100;
            _status.ForeColor = SetupTheme.Green;
            _status.Text = "GCC установлен. Требуется перезагрузка.";

            DialogResult answer = MessageBox.Show(this,
                "Официальный GCC установлен. После перезагрузки настройка продолжится автоматически: " +
                "службы и автозапуск GCC будут отключены, драйверы сохранены.\r\n\r\n" +
                "Перезагрузить сейчас?",
                Program.Product, MessageBoxButtons.YesNo, MessageBoxIcon.Question);
            if (answer == DialogResult.Yes)
            {
                try
                {
                    Process.Start(new ProcessStartInfo("shutdown.exe",
                        "/r /t 15 /c \"Gigabyte Lite: завершение установки драйверов GCC\"")
                    {
                        UseShellExecute = false,
                        CreateNoWindow = true
                    });
                }
                catch (Exception ex)
                {
                    MessageBox.Show(this, "Не удалось запустить перезагрузку: " + ex.Message +
                        "\r\n\r\nПерезагрузите ноутбук вручную. Настройка продолжится автоматически.",
                        Program.Product, MessageBoxButtons.OK, MessageBoxIcon.Warning);
                }
            }
            else
            {
                MessageBox.Show(this,
                    "Перезагрузите ноутбук позже. Настройка продолжится автоматически при следующем входе " +
                    "в Windows.",
                    Program.Product, MessageBoxButtons.OK, MessageBoxIcon.Information);
            }
            Close();
        }

        private void FinishInstallation(string text, bool offerLaunch)
        {
            _progress.Style = ProgressBarStyle.Continuous;
            _progress.Value = 100;
            _status.ForeColor = SetupTheme.Green;
            _status.Text = "Готово.";
            bool launch = CompletionDialog.Show(this, text, offerLaunch && _launch.Checked);
            if (launch) Installer.Launch();
            Close();
        }

        private bool RelaunchFromTempForUninstall()
        {
            try
            {
                string exe = Path.GetFullPath(Application.ExecutablePath);
                string dir = Path.GetFullPath(Installer.InstallDir)
                    .TrimEnd(Path.DirectorySeparatorChar, Path.AltDirectorySeparatorChar) +
                    Path.DirectorySeparatorChar;
                if (!exe.StartsWith(dir, StringComparison.OrdinalIgnoreCase)) return false;

                string temp = Path.Combine(Path.GetTempPath(),
                    "GigabyteLiteUninstall_" + Guid.NewGuid().ToString("N") + ".exe");
                File.Copy(exe, temp, true);
                Process.Start(new ProcessStartInfo(temp, "/uninstall-run")
                {
                    UseShellExecute = true
                });
                GccManager.LogUninstall("relaunch", temp);
                Close();
                return true;
            }
            catch (Exception ex)
            {
                GccManager.LogUninstall("relaunch-failed", ex.Message);
                return false;
            }
        }

        private void StartUninstall()
        {
            if (_busy) return;
            // Если установщик запущен из папки программы, удалить её вместе
            // с ним невозможно: Windows блокирует работающий exe. Поэтому
            // перезапускаем удаление из временной папки.
            if (RelaunchFromTempForUninstall()) return;
            _busy = true;
            _install.Enabled = false;
            _uninstall.Enabled = false;
            _close.Enabled = false;
            _progress.Style = ProgressBarStyle.Marquee;

            try
            {
                GccState state = GccManager.LoadState();
                bool gccWasDisabled = state.GccCleanupPerformed ||
                    string.Equals(state.GccUserPreference, "disabled", StringComparison.OrdinalIgnoreCase);
                UninstallGccChoice choice = UninstallGccChoice.Keep;

                if (gccWasDisabled)
                {
                    choice = UninstallGccChoiceDialog.Show(this);
                    GccManager.LogUninstall("choice", choice.ToString());
                    if (choice == UninstallGccChoice.Cancel)
                    {
                        _busy = false;
                        _uninstall.Enabled = true;
                        _close.Enabled = true;
                        _progress.Style = ProgressBarStyle.Continuous;
                        return;
                    }
                }

                if (gccWasDisabled && choice == UninstallGccChoice.Restore)
                {
                    Exception restoreError;
                    bool cancelled;
                    string restoreText = null;
                    ProgressDialog.Run(this, "Восстановление GCC", delegate(SetupProgress progress)
                    {
                        if (!GccManager.Restore(progress.Report, out restoreText))
                            throw new InvalidOperationException(restoreText ?? "Не удалось восстановить GCC.");
                    }, out restoreError, out cancelled);
                    if (restoreError != null)
                    {
                        GccManager.LogUninstall("restore", restoreError.Message);
                        MessageBox.Show(this,
                            "Не удалось полностью восстановить GCC:\r\n" + restoreError.Message +
                            "\r\n\r\nПродолжить удаление Gigabyte Lite?",
                            Program.Product, MessageBoxButtons.OK, MessageBoxIcon.Warning);
                    }
                }
                else if (gccWasDisabled && choice == UninstallGccChoice.Remove)
                {
                    DialogResult confirm = MessageBox.Show(this,
                        "Внимание! Это запустит официальный деинсталлятор GCC. Драйверы " +
                        "(acpimof.dll, YccDrvv3.dll) могут быть удалены, что нарушит работу других утилит. " +
                        "Продолжить?",
                        Program.Product, MessageBoxButtons.YesNo, MessageBoxIcon.Warning);
                    if (confirm != DialogResult.Yes)
                    {
                        _busy = false;
                        _uninstall.Enabled = true;
                        _close.Enabled = true;
                        _progress.Style = ProgressBarStyle.Continuous;
                        return;
                    }
                    Exception removeError;
                    bool cancelled;
                    string removeText = null;
                    ProgressDialog.Run(this, "Удаление GCC", delegate(SetupProgress progress)
                    {
                        if (!GccManager.UninstallGcc(progress.Report, out removeText))
                            throw new InvalidOperationException(removeText ?? "Не удалось удалить GCC.");
                    }, out removeError, out cancelled);
                    if (removeError != null)
                    {
                        GccManager.LogUninstall("remove-gcc", removeError.Message);
                        MessageBox.Show(this,
                            "Официальный деинсталлятор GCC не завершил работу:\r\n" + removeError.Message,
                            Program.Product, MessageBoxButtons.OK, MessageBoxIcon.Warning);
                    }
                }
                else if (gccWasDisabled)
                {
                    GccManager.SetUserPreference("disabled", false);
                }

                Exception uninstallError;
                bool uninstallCancelled;
                ProgressDialog.Run(this, "Удаление Gigabyte Lite", delegate(SetupProgress progress)
                {
                    Installer.Uninstall(progress.Report);
                }, out uninstallError, out uninstallCancelled);

                if (uninstallError != null)
                {
                    ShowError("Удаление не завершено", uninstallError);
                    _busy = false;
                    _uninstall.Enabled = true;
                    _close.Enabled = true;
                    _progress.Style = ProgressBarStyle.Continuous;
                    return;
                }
                if (uninstallCancelled)
                {
                    _busy = false;
                    _uninstall.Enabled = true;
                    _close.Enabled = true;
                    _progress.Style = ProgressBarStyle.Continuous;
                    return;
                }

                MessageBox.Show(this,
                    "Gigabyte Lite удалён.\r\n\r\nЖурнал удаления сохранён в %TEMP%\\GigabyteLite-uninstall.log.",
                    Program.Product, MessageBoxButtons.OK, MessageBoxIcon.Information);
                if (_autoUninstall) Installer.DeleteOnReboot(Application.ExecutablePath);
                Close();
            }
            catch (Exception ex)
            {
                ShowError("Удаление не завершено", ex);
                _busy = false;
                _uninstall.Enabled = true;
                _close.Enabled = true;
                _progress.Style = ProgressBarStyle.Continuous;
            }
        }

        private void SetBusy(bool busy)
        {
            _busy = busy;
            _install.Enabled = !busy;
            _uninstall.Enabled = !busy;
            _close.Enabled = !busy;
            _launch.Enabled = !busy;
        }

        private void ShowError(string title, Exception ex)
        {
            _progress.Style = ProgressBarStyle.Continuous;
            _status.ForeColor = SetupTheme.Red;
            _status.Text = title + ": " + ex.Message;
            MessageBox.Show(this, title + ":\r\n" + ex.Message +
                "\r\n\r\nЖурнал: " + GccManager.InstallLogPath,
                Program.Product, MessageBoxButtons.OK, MessageBoxIcon.Error);
        }
    }

    internal enum CleanupErrorAction
    {
        Retry,
        OpenLog,
        Exit
    }

    internal sealed class CleanupErrorDialog : Form
    {
        private CleanupErrorAction _action = CleanupErrorAction.Exit;

        public CleanupErrorDialog(string text)
        {
            SetupTheme.Style(this);
            Text = "Настройка не завершена";
            ClientSize = new Size(620, 280);

            var title = SetupTheme.Label("Не удалось завершить настройку", 15f, FontStyle.Bold, SetupTheme.Red);
            title.Location = new Point(24, 20);
            title.Size = new Size(572, 30);
            Controls.Add(title);

            var body = SetupTheme.Label(text, 9.5f, FontStyle.Regular, SetupTheme.Text);
            body.Location = new Point(26, 64);
            body.Size = new Size(568, 120);
            Controls.Add(body);

            var retry = SetupTheme.Button("Повторить", true);
            retry.Location = new Point(26, 212);
            retry.Size = new Size(140, 40);
            retry.Click += delegate { _action = CleanupErrorAction.Retry; Close(); };
            Controls.Add(retry);

            var log = SetupTheme.Button("Открыть лог", false);
            log.Location = new Point(182, 212);
            log.Size = new Size(150, 40);
            log.Click += delegate { _action = CleanupErrorAction.OpenLog; Close(); };
            Controls.Add(log);

            var exit = SetupTheme.Button("Выход", false);
            exit.Location = new Point(500, 212);
            exit.Size = new Size(94, 40);
            exit.Click += delegate { _action = CleanupErrorAction.Exit; Close(); };
            Controls.Add(exit);
        }

        public static CleanupErrorAction Show(IWin32Window owner, string text)
        {
            using (var form = new CleanupErrorDialog(text))
            {
                form.ShowDialog(owner);
                return form._action;
            }
        }
    }

    internal sealed class PostCleanupForm : Form
    {
        private readonly Label _status;
        private readonly ProgressBar _progress;
        private readonly Button _retry;
        private readonly Button _log;
        private readonly Button _exit;

        public PostCleanupForm()
        {
            Text = "Gigabyte Lite " + Program.Version + " — настройка драйверов";
            ClientSize = new Size(640, 330);
            FormBorderStyle = FormBorderStyle.FixedDialog;
            MaximizeBox = false;
            StartPosition = FormStartPosition.CenterScreen;
            BackColor = SetupTheme.Bg;
            ForeColor = SetupTheme.Text;
            Font = new Font("Segoe UI", 9.5f, FontStyle.Regular);

            var title = SetupTheme.Label("Настройка драйверов и автозапуска",
                16f, FontStyle.Bold, SetupTheme.Accent);
            title.Location = new Point(24, 20);
            title.Size = new Size(592, 32);
            Controls.Add(title);

            var subtitle = SetupTheme.Label(
                "После перезагрузки Gigabyte Lite отключит службы и автозапуск официального GCC. " +
                "Драйверы и запись в «Программы и компоненты» сохраняются.",
                9.5f, FontStyle.Regular, SetupTheme.Muted);
            subtitle.Location = new Point(26, 60);
            subtitle.Size = new Size(588, 54);
            Controls.Add(subtitle);

            _status = SetupTheme.Label("Ожидание загрузки WMI…", 9.5f, FontStyle.Regular, SetupTheme.Text);
            _status.Location = new Point(26, 126);
            _status.Size = new Size(588, 44);
            Controls.Add(_status);

            _progress = new ProgressBar();
            _progress.Location = new Point(26, 180);
            _progress.Size = new Size(588, 14);
            _progress.Style = ProgressBarStyle.Marquee;
            Controls.Add(_progress);

            _retry = SetupTheme.Button("Повторить", true);
            _retry.Location = new Point(26, 238);
            _retry.Size = new Size(140, 40);
            _retry.Visible = false;
            _retry.Click += delegate { RunCleanup(); };
            Controls.Add(_retry);

            _log = SetupTheme.Button("Открыть лог", false);
            _log.Location = new Point(182, 238);
            _log.Size = new Size(150, 40);
            _log.Click += delegate { SetupTheme.OpenLog(); };
            Controls.Add(_log);

            _exit = SetupTheme.Button("Выход", false);
            _exit.Location = new Point(520, 238);
            _exit.Size = new Size(94, 40);
            _exit.Click += delegate { Close(); };
            Controls.Add(_exit);
        }

        protected override void OnShown(EventArgs e)
        {
            base.OnShown(e);
            GccState state = GccManager.LoadState();
            GccSetupWorkflow.RemovePostGccCleanup();
            GccManager.LogInstall("post-cleanup", "started; status=" + (state.Status ?? "(none)"));
            if (!string.Equals(state.Status, "gcc_installed_waiting_reboot",
                StringComparison.OrdinalIgnoreCase) && !state.GccInstallWaitingReboot)
            {
                MessageBox.Show(this,
                    "Состояние установки не найдено. Очистка GCC не выполняется. " +
                    "Запустите GigabyteLiteSetup.exe заново.",
                    Program.Product, MessageBoxButtons.OK, MessageBoxIcon.Warning);
                Close();
                return;
            }
            RunCleanup();
        }

        private void RunCleanup()
        {
            _retry.Visible = false;
            _progress.Style = ProgressBarStyle.Marquee;
            while (true)
            {
                Exception error;
                bool cancelled;
                string disableError = null;
                ProgressDialog.Run(this, "Настройка драйверов и автозапуска",
                    delegate(SetupProgress progress)
                    {
                        progress.Report("Ожидание загрузки WMI…");
                        if (!GccEnvironmentProbe.WaitForWmi(60, progress.Report, progress.Token))
                            throw new InvalidOperationException(
                                "Не удалось связаться с WMI после перезагрузки. Возможно, GCC не завершил " +
                                "установку драйверов или требуется ещё одна перезагрузка.");

                        progress.Report("Отключение служб GCC…");
                        if (!GccManager.Disable(progress.Report, out disableError))
                            throw new InvalidOperationException(disableError ?? "Не удалось отключить GCC.");

                        progress.Report("Очистка автозагрузки и задач…");
                        progress.Report("Проверка Gigabyte Lite…");
                        if (!File.Exists(Installer.TargetExe))
                            Installer.Install(progress.Report);

                        string detail;
                        if (!GccEnvironmentProbe.CheckWmi(out detail, progress.Token))
                            throw new InvalidOperationException("WMI не отвечает после очистки: " + detail);

                        GccState state = GccManager.LoadState();
                        state.Status = "completed";
                        state.GccInstallWaitingReboot = false;
                        state.LastSetupStep = "completed";
                        GccManager.SaveState(state);
                    }, "Прервать очистку? Драйверы останутся, но GCC может снова запуститься в фоне.",
                        out error, out cancelled);

                if (error == null && !cancelled)
                {
                    _progress.Style = ProgressBarStyle.Continuous;
                    _progress.Value = 100;
                    _status.ForeColor = SetupTheme.Green;
                    _status.Text = "Настройка завершена.";
                    GccManager.LogInstall("post-cleanup", "completed");
                    bool launch = CompletionDialog.Show(this,
                        "Настройка завершена. Службы и автозапуск GCC отключены. " +
                        "Драйверы сохранены. Gigabyte Lite готов к работе.", true);
                    if (launch) Installer.Launch();
                    Close();
                    return;
                }

                string text = cancelled
                    ? "Очистка отменена. GCC может снова запуститься в фоне."
                    : (error == null ? "Неизвестная ошибка." : error.Message);
                if (!string.IsNullOrEmpty(disableError)) text += "\r\n" + disableError;
                _status.Text = text;
                _status.ForeColor = SetupTheme.Red;
                CleanupErrorAction action = CleanupErrorDialog.Show(this, text);
                if (action == CleanupErrorAction.Retry) continue;
                if (action == CleanupErrorAction.OpenLog)
                {
                    SetupTheme.OpenLog();
                    continue;
                }
                Close();
                return;
            }
        }
    }
}
