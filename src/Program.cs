using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Security.Principal;
using System.Threading;
using System.Windows.Forms;

namespace GigabyteLite
{
    internal static class Program
    {
        internal static readonly int ShowWindowMessage = NativeMethods.RegisterWindowMessage("GigabyteLite.ShowWindow");
        private const int HwndBroadcast = 0xFFFF;

        [STAThread]
        private static void Main(string[] args)
        {
            bool createdNew;
            using (var mutex = new Mutex(true, "Global\\GigabyteLite.SingleInstance", out createdNew))
            {
                if (!createdNew)
                {
                    try
                    {
                        NativeMethods.PostMessage(new IntPtr(HwndBroadcast), ShowWindowMessage, IntPtr.Zero, IntPtr.Zero);
                    }
                    catch { }
                    return;
                }

                Settings settings = null;
                try
                {
                    settings = Settings.Load();
                }
                catch (Exception ex)
                {
                    Log.Error("Settings", ex);
                }
                if (settings == null) settings = new Settings();
                Loc.Set(settings.Language);

                if (!IsElevated())
                {
                    MessageBox.Show(
                        Loc.T(
                            "Gigabyte Lite must run as administrator: this is the only way to access the laptop's ACPI-WMI interface.\r\n\r\n" +
                            "Run the application as administrator or use GigabyteLiteSetup.exe.",
                            "Gigabyte Lite должен работать с правами администратора: только так доступен ACPI-WMI интерфейс ноутбука.\r\n\r\n" +
                            "Запустите программу от имени администратора или используйте GigabyteLiteSetup.exe."),
                        "Gigabyte Lite", MessageBoxButtons.OK, MessageBoxIcon.Warning);
                    return;
                }

                EnableDpiAwareness();
                Application.EnableVisualStyles();
                Application.SetCompatibleTextRenderingDefault(false);
                Application.SetUnhandledExceptionMode(UnhandledExceptionMode.CatchException);
                Application.ThreadException += OnThreadException;
                AppDomain.CurrentDomain.UnhandledException += OnUnhandledException;

                Log.Init();
                Log.Write(Loc.T("Arguments: ", "Параметры: ") + string.Join(" ", args));

                try
                {
                    NativeMethods.SetCurrentProcessExplicitAppUserModelID("GigabyteLite.V0.2BETA");
                }
                catch { }

                // Первый запуск: выбор языка до любых проверок оборудования.
                if (!settings.LanguageSelected)
                {
                    FirstRunDialogs.ChooseLanguage(settings);
                    Loc.Set(settings.Language);
                }

                // Неподдерживаемая модель блокирует приложение полностью.
                string modelError;
                if (!ModelCatalog.Detect(out modelError))
                {
                    Log.Write("Model check failed: " + (modelError ?? "unknown"));
                    MessageBox.Show(
                        Loc.T("Unsupported model", "Неподдерживаемая модель") +
                        "\r\n\r\n" + ModelCatalog.DisplayName +
                        "\r\n\r\n" + Loc.T(
                            "This laptop model is not in the list of models supported by GIGABYTE Control Center. " +
                            "Gigabyte Lite cannot safely control its controller, so the application will close.",
                            "Эта модель ноутбука отсутствует в списке моделей, поддерживаемых GIGABYTE Control Center. " +
                            "Gigabyte Lite не может безопасно управлять её контроллером, поэтому приложение будет закрыто."),
                        "Gigabyte Lite", MessageBoxButtons.OK, MessageBoxIcon.Stop);
                    return;
                }
                Log.Write(Loc.T("Detected model: ", "Определена модель: ") + ModelCatalog.Current.Name +
                          " (" + ModelCatalog.Current.Code + ")");

                // Проверка EC до показа интерфейса и применения профилей.
                HardwareProbe.Run();
                bool gccBlocked = false;
                if (!HardwareProbe.Result)
                {
                    MessageBox.Show(
                        Loc.T("Could not communicate with the controller. Control functions are blocked. Restart the laptop.",
                            "Не удалось связаться с контроллером. Функции управления заблокированы. Перезагрузите ноутбук.") +
                        (string.IsNullOrEmpty(HardwareProbe.Error) ? "" : "\r\n\r\n" + HardwareProbe.Error),
                        "Gigabyte Lite", MessageBoxButtons.OK, MessageBoxIcon.Error);
                    Log.Write("EC control locked for this session");
                }
                else
                {
                    // Runtime Guard: активный GCC блокирует все команды записи
                    // до явного выбора пользователя. Проверка выполняется при
                    // каждом запуске, но только если модель и WMI доступны.
                    bool exitRequested;
                    gccBlocked = ResolveGccGuard(out exitRequested);
                    if (exitRequested)
                    {
                        Log.Write("Application closed from the GCC guard");
                        return;
                    }

                    if (!gccBlocked)
                    {
                        // Если прошлый тест был прерван, вернуть прежние значения
                        // до применения сохранённого профиля.
                        try { TestSnapshot.RestorePending(settings); }
                        catch (Exception ex) { Log.Error("Test snapshot restore", ex); }

                        // После выбора языка один раз предлагаем проверить
                        // оборудование. Если пользователь отказался, в разделах
                        // появятся кнопки «Быстрый тест».
                        if (!settings.TestOfferAnswered)
                        {
                            settings.TestOfferAnswered = true;
                            settings.Save();
                            try
                            {
                                if (FirstRunDialogs.OfferHardwareTest())
                                {
                                    TestReport report = HardwareTestRunner.RunAll(null, settings);
                                    FirstRunDialogs.ShowTestReport(null, report);
                                }
                            }
                            catch (Exception ex)
                            {
                                Log.Error("First-run hardware test", ex);
                            }
                        }
                    }
                    else
                    {
                        Log.Write("Hardware restore and tests deferred: GCC is active");
                    }
                }

                bool trayOnly = false;
                foreach (string arg in args)
                {
                    if (string.Equals(arg, "--tray", StringComparison.OrdinalIgnoreCase)) trayOnly = true;
                }

                try
                {
                    Application.Run(new MainForm(settings, trayOnly, gccBlocked));
                }
                catch (Exception ex)
                {
                    Log.Error("Fatal error", ex);
                    MessageBox.Show(
                        Loc.T("Gigabyte Lite stopped because of an error:\r\n", "Gigabyte Lite остановлен из-за ошибки:\r\n") +
                        ex.Message +
                        Loc.T("\r\n\r\nDetails in the log:\r\n", "\r\n\r\nПодробности в журнале:\r\n") + Log.FilePath,
                        "Gigabyte Lite", MessageBoxButtons.OK, MessageBoxIcon.Error);
                }
            }
        }

        /// <summary>
        /// Проверка активного GCC при запуске. Возвращает true, если
        /// управление должно остаться заблокированным (пользователь выбрал
        /// «Оставить GCC»). exitRequested=true означает, что приложение
        /// нужно закрыть.
        /// </summary>
        private static bool ResolveGccGuard(out bool exitRequested)
        {
            exitRequested = false;
            try
            {
                List<GccEvidence> evidence = GccManager.DetectActive();
                if (evidence.Count == 0)
                {
                    GccState state = GccManager.LoadState();
                    if (state.GccBlocked)
                    {
                        state.GccBlocked = false;
                        GccManager.SaveState(state);
                    }
                    return false;
                }

                var details = new List<string>();
                foreach (GccEvidence item in evidence) details.Add(item.ToString());
                GccManager.LogRuntime("active GCC at startup: " + string.Join(" | ", details.ToArray()));
                Log.Write("GCC runtime guard: " + evidence.Count + " active item(s)");

                while (true)
                {
                    GccBlockDecision decision = GccBlockDialog.Show(null, evidence);
                    if (decision == GccBlockDecision.Exit)
                    {
                        exitRequested = true;
                        GccManager.LogRuntime("user exited at GCC block dialog");
                        return false;
                    }
                    if (decision == GccBlockDecision.Leave)
                    {
                        GccManager.SetUserPreference("left_as_is", true);
                        GccManager.LogRuntime("user left GCC active; control blocked");
                        return true;
                    }

                    Exception error = GccProgressDialog.Run(null,
                        Loc.T("Disabling GCC…", "Отключение GCC…"),
                        delegate(Action<string> report)
                        {
                            string disableError;
                            if (!GccManager.Disable(report, out disableError))
                                throw new InvalidOperationException(disableError ??
                                    Loc.T("Could not disable GCC.", "Не удалось отключить GCC."));
                        });

                    if (error == null)
                    {
                        GccManager.SetUserPreference("disabled", false);
                        GccManager.LogRuntime("GCC disabled by user; control unblocked");
                        Log.Write("GCC disabled at startup; control unlocked");
                        return false;
                    }

                    GccManager.LogRuntime("GCC disable failed: " + error.Message);
                    GccErrorDecision action = GccErrorDialog.Show(null, error.Message);
                    if (action == GccErrorDecision.Retry)
                    {
                        evidence = GccManager.DetectActive();
                        if (evidence.Count == 0) return false;
                        continue;
                    }
                    if (action == GccErrorDecision.OpenLog)
                    {
                        try { Process.Start("notepad.exe", "\"" + Log.FilePath + "\""); } catch { }
                        continue;
                    }
                    exitRequested = true;
                    return false;
                }
            }
            catch (Exception ex)
            {
                // Ошибка самой проверки не должна мешать запуску: приложение
                // продолжит работу, но все команды записи всё равно пройдут
                // через обычные проверки функций.
                Log.Error("GCC runtime guard", ex);
                GccManager.LogRuntime("guard error: " + ex.Message);
                return false;
            }
        }

        private static bool IsElevated()
        {
            try
            {
                using (WindowsIdentity identity = WindowsIdentity.GetCurrent())
                {
                    var principal = new WindowsPrincipal(identity);
                    return principal.IsInRole(WindowsBuiltInRole.Administrator);
                }
            }
            catch
            {
                return false;
            }
        }

        private static void EnableDpiAwareness()
        {
            try
            {
                // DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2
                if (NativeMethods.SetProcessDpiAwarenessContext(new IntPtr(-4))) return;
            }
            catch { }
            try { NativeMethods.SetProcessDPIAware(); } catch { }
        }

        private static void OnThreadException(object sender, ThreadExceptionEventArgs e)
        {
            Log.Error("UI error", e.Exception);
            try
            {
                MessageBox.Show(
                    Loc.T("A user interface error occurred:\r\n", "Произошла ошибка интерфейса:\r\n") +
                    e.Exception.Message +
                    Loc.T("\r\n\r\nThe application will continue. Log: ", "\r\n\r\nПриложение продолжит работу. Журнал: ") + Log.FilePath,
                    "Gigabyte Lite", MessageBoxButtons.OK, MessageBoxIcon.Warning);
            }
            catch { }
        }

        private static void OnUnhandledException(object sender, UnhandledExceptionEventArgs e)
        {
            var ex = e.ExceptionObject as Exception;
            Log.Error("Unhandled error", ex);
        }
    }
}
