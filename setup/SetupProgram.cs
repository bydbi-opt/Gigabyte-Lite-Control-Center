using System;
using System.Diagnostics;
using System.Drawing;
using System.IO;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Security;
using System.Security.Principal;
using System.Text;
using System.Threading;
using System.Threading.Tasks;
using System.Windows.Forms;
using GigabyteLite;
using Microsoft.Win32;

namespace GigabyteLiteSetup
{
    internal static class Program
    {
        internal const string Product = "Gigabyte Lite";
        internal const string Version = "V0.3 BETA";
        internal const string TaskName = "GigabyteLite";
        internal const string LegacyTaskName = "AorusLite";

        [STAThread]
        private static void Main(string[] args)
        {
            bool uninstall = false;
            bool uninstallRun = false;
            bool silentInstall = false;
            bool silentUninstall = false;
            bool postGccCleanup = false;
            foreach (string arg in args)
            {
                if (string.Equals(arg, "/uninstall", StringComparison.OrdinalIgnoreCase) ||
                    string.Equals(arg, "-uninstall", StringComparison.OrdinalIgnoreCase))
                    uninstall = true;
                if (string.Equals(arg, "/uninstall-run", StringComparison.OrdinalIgnoreCase))
                    uninstallRun = true;
                if (string.Equals(arg, "/silent", StringComparison.OrdinalIgnoreCase) ||
                    string.Equals(arg, "/s", StringComparison.OrdinalIgnoreCase) ||
                    string.Equals(arg, "/install-silent", StringComparison.OrdinalIgnoreCase))
                    silentInstall = true;
                if (string.Equals(arg, "/uninstall-silent", StringComparison.OrdinalIgnoreCase))
                    silentUninstall = true;
                if (string.Equals(arg, "/post-gcc-cleanup", StringComparison.OrdinalIgnoreCase))
                    postGccCleanup = true;
            }

            if (postGccCleanup)
            {
                if (!Installer.IsElevated())
                {
                    MessageBox.Show("Для завершения настройки нужны права администратора.",
                        Product, MessageBoxButtons.OK, MessageBoxIcon.Warning);
                    return;
                }
                Application.EnableVisualStyles();
                Application.SetCompatibleTextRenderingDefault(false);
                using (var form = new PostCleanupForm())
                    Application.Run(form);
                return;
            }

            if (silentInstall || silentUninstall)
            {
                if (!Installer.IsElevated())
                {
                    MessageBox.Show("Для установки нужны права администратора.",
                        Product, MessageBoxButtons.OK, MessageBoxIcon.Warning);
                    return;
                }

                try
                {
                    if (silentUninstall)
                    {
                        Installer.Uninstall(null);
                    }
                    else
                    {
                        string modelError;
                        if (!ModelCatalog.Detect(out modelError))
                        {
                            GccManager.LogInstall("model-check",
                                "ABORT silent install: " + (ModelCatalog.DetectedName ?? "unknown") +
                                " / " + (modelError ?? ""));
                            return;
                        }
                        GccManager.LogInstall("model-check", "OK " + ModelCatalog.DisplayName);
                        Installer.Install(null);
                        Installer.Launch();
                    }
                }
                catch (Exception ex)
                {
                    MessageBox.Show((silentUninstall ? "Удаление не завершено: " : "Установка не завершена: ") +
                        "\r\n" + ex.Message, Product, MessageBoxButtons.OK, MessageBoxIcon.Error);
                }
                return;
            }

            if (uninstall && !uninstallRun)
            {
                // Запускаем удаление из временной папки, чтобы можно было
                // полностью удалить папку программы вместе с этим файлом.
                try
                {
                    string temp = Path.Combine(Path.GetTempPath(),
                        "GigabyteLiteUninstall_" + Guid.NewGuid().ToString("N") + ".exe");
                    File.Copy(Application.ExecutablePath, temp, true);
                    Process.Start(new ProcessStartInfo(temp, "/uninstall-run")
                    {
                        UseShellExecute = true
                    });
                }
                catch (Exception ex)
                {
                    MessageBox.Show("Не удалось запустить удаление:\r\n" + ex.Message,
                        Product, MessageBoxButtons.OK, MessageBoxIcon.Error);
                }
                return;
            }

            Application.EnableVisualStyles();
            Application.SetCompatibleTextRenderingDefault(false);

            if (!Installer.IsElevated())
            {
                MessageBox.Show("Для установки нужны права администратора.",
                    Product, MessageBoxButtons.OK, MessageBoxIcon.Warning);
                return;
            }

            // Самая первая проверка при установке: модель ноутбука.
            // При удалении она не нужна — пользователь должен иметь возможность
            // удалить программу даже с неподдерживаемой модели.
            if (!uninstallRun)
            {
                string modelError;
                if (!ModelCatalog.Detect(out modelError))
                {
                    GccManager.LogInstall("model-check",
                        "ABORT: " + (ModelCatalog.DetectedName ?? "unknown") + " / " + (modelError ?? ""));
                    using (var dialog = new UnsupportedModelDialog(ModelCatalog.DetectedName))
                        dialog.ShowDialog();
                    return;
                }
                GccManager.LogInstall("model-check",
                    "OK " + ModelCatalog.DisplayName + " (" + ModelCatalog.Current.Code + ")");
            }

            using (var form = new SetupForm(uninstallRun))
                Application.Run(form);
        }
    }

    internal static class Installer
    {
        internal const string PayloadResource = "GigabyteLiteSetup.Payload.exe";
        private const string UninstallKey = @"Software\Microsoft\Windows\CurrentVersion\Uninstall\GigabyteLite";

        internal static string InstallDir
        {
            get
            {
                return Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles),
                    "GigabyteLite");
            }
        }

        internal static string TargetExe
        {
            get { return Path.Combine(InstallDir, "GigabyteLite.exe"); }
        }

        internal static string SetupExe
        {
            get { return Path.Combine(InstallDir, "GigabyteLiteSetup.exe"); }
        }

        internal static bool IsInstalled
        {
            get { return File.Exists(TargetExe); }
        }

        internal static bool IsElevated()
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

        internal static void Install(Action<string> progress)
        {
            if (progress == null) progress = delegate { };
            progress("Остановка запущенных копий…");
            KillApp();

            progress("Удаление прежних версий AORUS Lite…");
            RemoveLegacy();

            progress("Создание папки программы…");
            Directory.CreateDirectory(InstallDir);

            progress("Запись GigabyteLite.exe…");
            string tempPayload = Path.Combine(Path.GetTempPath(), "GigabyteLite_payload_" + Guid.NewGuid().ToString("N") + ".exe");
            try
            {
                using (Stream stream = Assembly.GetExecutingAssembly().GetManifestResourceStream(PayloadResource))
                {
                    if (stream == null)
                        throw new InvalidOperationException("В установщик не встроен GigabyteLite.exe.");
                    using (var output = new FileStream(tempPayload, FileMode.Create, FileAccess.Write, FileShare.None))
                        stream.CopyTo(output);
                }

                if (File.Exists(TargetExe))
                {
                    try { File.SetAttributes(TargetExe, FileAttributes.Normal); } catch { }
                    try
                    {
                        File.Delete(TargetExe);
                    }
                    catch
                    {
                        string old = TargetExe + ".old";
                        try { if (File.Exists(old)) File.Delete(old); } catch { }
                        try { File.Move(TargetExe, old); } catch { }
                    }
                }
                File.Copy(tempPayload, TargetExe, true);
                try { File.SetAttributes(TargetExe, FileAttributes.Normal); } catch { }
            }
            finally
            {
                try { if (File.Exists(tempPayload)) File.Delete(tempPayload); } catch { }
            }

            progress("Запись средства удаления…");
            if (!string.Equals(Path.GetFullPath(Application.ExecutablePath),
                Path.GetFullPath(SetupExe), StringComparison.OrdinalIgnoreCase))
            {
                try { File.Copy(Application.ExecutablePath, SetupExe, true); } catch { }
            }

            progress("Создание точки восстановления задачи автозапуска…");
            CreateScheduledTask();

            progress("Создание ярлыков…");
            string startMenu = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.CommonStartMenu),
                "Programs");
            Directory.CreateDirectory(startMenu);
            CreateShortcut(Path.Combine(startMenu, "Gigabyte Lite.lnk"), TargetExe, InstallDir,
                "Gigabyte Lite — лёгкий центр управления ноутбуком");

            string desktop = Environment.GetFolderPath(Environment.SpecialFolder.CommonDesktopDirectory);
            if (!string.IsNullOrEmpty(desktop))
            {
                try
                {
                    CreateShortcut(Path.Combine(desktop, "Gigabyte Lite.lnk"), TargetExe, InstallDir,
                        "Gigabyte Lite — лёгкий центр управления ноутбуком");
                }
                catch { }
            }

            progress("Регистрация в списке программ…");
            RegisterUninstall();

            try { Directory.CreateDirectory(Path.Combine(
                Environment.GetFolderPath(Environment.SpecialFolder.CommonApplicationData), "GigabyteLite")); }
            catch { }

            RefreshShell();
            progress("Установка завершена.");
        }

        internal static void Uninstall(Action<string> progress)
        {
            if (progress == null) progress = delegate { };
            GccManager.LogUninstall("uninstall", "started");
            progress("Остановка Gigabyte Lite…");
            KillApp();

            progress("Удаление задачи автозапуска…");
            RunTool("schtasks.exe", "/End /TN \"" + Program.TaskName + "\"");
            RunTool("schtasks.exe", "/Delete /TN \"" + Program.TaskName + "\" /F");
            RunTool("schtasks.exe", "/End /TN \"" + Program.LegacyTaskName + "\"");
            RunTool("schtasks.exe", "/Delete /TN \"" + Program.LegacyTaskName + "\" /F");
            GccManager.LogUninstall("uninstall", "scheduled task removed");

            progress("Удаление ярлыков…");
            RemoveShortcuts();

            progress("Удаление записи из списка программ…");
            try
            {
                using (RegistryKey key = Registry.LocalMachine.OpenSubKey(UninstallKey, true))
                    if (key != null) Registry.LocalMachine.DeleteSubKeyTree(UninstallKey, false);
            }
            catch { }
            GccManager.LogUninstall("uninstall", "shortcuts and registry entry removed");

            progress("Удаление файлов программы…");
            TryMoveSelfOutOfInstallDir();
            try
            {
                if (Directory.Exists(InstallDir))
                    Directory.Delete(InstallDir, true);
            }
            catch (Exception ex)
            {
                GccManager.LogUninstall("uninstall", "files delete failed: " + ex.Message);
                throw new IOException(
                    "Не удалось удалить папку программы. Закройте Gigabyte Lite и повторите удаление.\r\n" + ex.Message, ex);
            }
            GccManager.LogUninstall("uninstall", "program files removed");

            // Журнал удаления сохраняем в TEMP для возможного баг-репорта,
            // остальные данные приложения очищаем.
            progress("Очистка данных Gigabyte Lite…");
            GccManager.LogUninstall("uninstall", "completed");
            try
            {
                string dataDir = GccManager.DataDir;
                if (Directory.Exists(dataDir))
                {
                    string uninstallLog = Path.Combine(dataDir, "uninstall.log");
                    if (File.Exists(uninstallLog))
                    {
                        try
                        {
                            File.Copy(uninstallLog,
                                Path.Combine(Path.GetTempPath(), "GigabyteLite-uninstall.log"), true);
                        }
                        catch { }
                    }
                    foreach (string file in Directory.GetFiles(dataDir))
                    {
                        try { File.Delete(file); } catch { }
                    }
                    foreach (string dir in Directory.GetDirectories(dataDir))
                    {
                        try { Directory.Delete(dir, true); } catch { }
                    }
                    try { Directory.Delete(dataDir, true); } catch { }
                }
            }
            catch (Exception ex)
            {
                GccManager.LogUninstall("data cleanup error", ex.Message);
            }

            RefreshShell();
            progress("Удаление завершено. Журнал удаления сохранён в %TEMP%.");
        }

        private static void TryMoveSelfOutOfInstallDir()
        {
            try
            {
                string exe = Path.GetFullPath(Application.ExecutablePath);
                string dir = Path.GetFullPath(InstallDir)
                    .TrimEnd(Path.DirectorySeparatorChar, Path.AltDirectorySeparatorChar) +
                    Path.DirectorySeparatorChar;
                if (!exe.StartsWith(dir, StringComparison.OrdinalIgnoreCase)) return;
                string moved = Path.Combine(Path.GetTempPath(),
                    "GigabyteLiteSetup_removed_" + Guid.NewGuid().ToString("N") + ".exe");
                File.Move(exe, moved);
                DeleteOnReboot(moved);
                GccManager.LogUninstall("self-move", moved);
            }
            catch (Exception ex)
            {
                GccManager.LogUninstall("self-move-failed", ex.Message);
            }
        }

        private static void KillApp()
        {
            foreach (string name in new[] { "GigabyteLite", "AorusLite" })
            {
                foreach (Process process in Process.GetProcessesByName(name))
                {
                    try
                    {
                        process.Kill();
                        process.WaitForExit(3000);
                    }
                    catch { }
                    finally { try { process.Dispose(); } catch { } }
                }
            }
            System.Threading.Thread.Sleep(500);
        }

        private static void RemoveLegacy()
        {
            RunTool("schtasks.exe", "/End /TN \"" + Program.LegacyTaskName + "\"");
            RunTool("schtasks.exe", "/Delete /TN \"" + Program.LegacyTaskName + "\" /F");

            string legacyDir = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles), "AorusLite");
            if (Directory.Exists(legacyDir))
            {
                try { Directory.Delete(legacyDir, true); } catch { }
            }

            string legacyStart = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.CommonStartMenu),
                "Programs", "AORUS Lite.lnk");
            try { if (File.Exists(legacyStart)) File.Delete(legacyStart); } catch { }
            string legacyDesktop = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.CommonDesktopDirectory),
                "AORUS Lite.lnk");
            try { if (File.Exists(legacyDesktop)) File.Delete(legacyDesktop); } catch { }
        }

        private static void RemoveShortcuts()
        {
            string[] paths =
            {
                Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.CommonStartMenu), "Programs", "Gigabyte Lite.lnk"),
                Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.CommonDesktopDirectory), "Gigabyte Lite.lnk"),
                Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.CommonStartMenu), "Programs", "AORUS Lite.lnk"),
                Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.CommonDesktopDirectory), "AORUS Lite.lnk")
            };
            foreach (string path in paths)
            {
                try { if (File.Exists(path)) File.Delete(path); } catch { }
            }
        }

        private static void CreateScheduledTask()
        {
            RunTool("schtasks.exe", "/End /TN \"" + Program.TaskName + "\"");
            RunTool("schtasks.exe", "/Delete /TN \"" + Program.TaskName + "\" /F");

            string user = WindowsIdentity.GetCurrent().Name;
            string xml =
                "<?xml version=\"1.0\" encoding=\"UTF-16\"?>\r\n" +
                "<Task version=\"1.4\" xmlns=\"http://schemas.microsoft.com/windows/2004/02/mit/task\">\r\n" +
                "  <RegistrationInfo><Description>Gigabyte Lite — лёгкий центр управления ноутбуком</Description></RegistrationInfo>\r\n" +
                "  <Triggers><LogonTrigger><Enabled>true</Enabled><UserId>" + SecurityElement.Escape(user) + "</UserId></LogonTrigger></Triggers>\r\n" +
                "  <Principals><Principal id=\"Author\"><UserId>" + SecurityElement.Escape(user) + "</UserId>" +
                "<LogonType>InteractiveToken</LogonType><RunLevel>HighestAvailable</RunLevel></Principal></Principals>\r\n" +
                "  <Settings>\r\n" +
                "    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>\r\n" +
                "    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>\r\n" +
                "    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>\r\n" +
                "    <AllowHardTerminate>true</AllowHardTerminate>\r\n" +
                "    <StartWhenAvailable>true</StartWhenAvailable>\r\n" +
                "    <RunOnlyIfNetworkAvailable>false</RunOnlyIfNetworkAvailable>\r\n" +
                "    <IdleSettings><StopOnIdleEnd>false</StopOnIdleEnd><RestartOnIdle>false</RestartOnIdle></IdleSettings>\r\n" +
                "    <AllowStartOnDemand>true</AllowStartOnDemand>\r\n" +
                "    <Enabled>true</Enabled><Hidden>false</Hidden><RunOnlyIfIdle>false</RunOnlyIfIdle>\r\n" +
                "    <WakeToRun>false</WakeToRun><ExecutionTimeLimit>PT0S</ExecutionTimeLimit><Priority>7</Priority>\r\n" +
                "  </Settings>\r\n" +
                "  <Actions Context=\"Author\"><Exec><Command>" + SecurityElement.Escape(TargetExe) + "</Command>" +
                "<Arguments>--tray</Arguments><WorkingDirectory>" + SecurityElement.Escape(InstallDir) + "</WorkingDirectory></Exec></Actions>\r\n" +
                "</Task>";

            string xmlPath = Path.Combine(Path.GetTempPath(), "GigabyteLiteTask_" + Guid.NewGuid().ToString("N") + ".xml");
            try
            {
                File.WriteAllText(xmlPath, xml, Encoding.Unicode);
                string output;
                int code = RunTool("schtasks.exe", "/Create /TN \"" + Program.TaskName + "\" /XML \"" + xmlPath + "\" /F", out output);
                if (code != 0)
                {
                    // Резервный путь для систем, где XML-импорт ограничен.
                    string tr = "\"" + TargetExe + "\" --tray";
                    code = RunTool("schtasks.exe",
                        "/Create /TN \"" + Program.TaskName + "\" /SC ONLOGON /RL HIGHEST /IT /TR \"" + tr + "\" /F",
                        out output);
                }
                if (code != 0)
                    throw new InvalidOperationException("Не удалось создать задачу автозапуска: " + output);
            }
            finally
            {
                try { if (File.Exists(xmlPath)) File.Delete(xmlPath); } catch { }
            }
        }

        private static void RegisterUninstall()
        {
            using (RegistryKey key = Registry.LocalMachine.CreateSubKey(UninstallKey))
            {
                if (key == null) return;
                key.SetValue("DisplayName", "Gigabyte Lite");
                key.SetValue("DisplayVersion", Program.Version);
                key.SetValue("Publisher", "Gigabyte Lite");
                key.SetValue("InstallLocation", InstallDir);
                key.SetValue("DisplayIcon", TargetExe + ",0");
                key.SetValue("UninstallString", "\"" + SetupExe + "\" /uninstall");
                key.SetValue("NoModify", 1, RegistryValueKind.DWord);
                key.SetValue("NoRepair", 1, RegistryValueKind.DWord);
                key.SetValue("InstallDate", DateTime.Now.ToString("yyyyMMdd"));
            }
        }

        private static void CreateShortcut(string path, string target, string workingDirectory, string description)
        {
            object shell = null;
            object shortcut = null;
            try
            {
                Type shellType = Type.GetTypeFromProgID("WScript.Shell");
                if (shellType == null) return;
                shell = Activator.CreateInstance(shellType);
                shortcut = shellType.InvokeMember("CreateShortcut", BindingFlags.InvokeMethod, null, shell,
                    new object[] { path });
                Type shortcutType = shortcut.GetType();
                shortcutType.InvokeMember("TargetPath", BindingFlags.SetProperty, null, shortcut, new object[] { target });
                shortcutType.InvokeMember("WorkingDirectory", BindingFlags.SetProperty, null, shortcut,
                    new object[] { workingDirectory });
                shortcutType.InvokeMember("IconLocation", BindingFlags.SetProperty, null, shortcut,
                    new object[] { target + ",0" });
                shortcutType.InvokeMember("Description", BindingFlags.SetProperty, null, shortcut,
                    new object[] { description });
                shortcutType.InvokeMember("WindowStyle", BindingFlags.SetProperty, null, shortcut, new object[] { 1 });
                shortcutType.InvokeMember("Save", BindingFlags.InvokeMethod, null, shortcut, null);
            }
            finally
            {
                if (shortcut != null) { try { Marshal.FinalReleaseComObject(shortcut); } catch { } }
                if (shell != null) { try { Marshal.FinalReleaseComObject(shell); } catch { } }
            }
        }

        private static int RunTool(string file, string arguments)
        {
            string output;
            return RunTool(file, arguments, out output);
        }

        private static int RunTool(string file, string arguments, out string output)
        {
            output = "";
            try
            {
                var info = new ProcessStartInfo(file, arguments)
                {
                    UseShellExecute = false,
                    CreateNoWindow = true,
                    RedirectStandardOutput = true,
                    RedirectStandardError = true,
                    WindowStyle = ProcessWindowStyle.Hidden
                };
                using (Process process = Process.Start(info))
                {
                    if (process == null) return -1;
                    string stdout = process.StandardOutput.ReadToEnd();
                    string stderr = process.StandardError.ReadToEnd();
                    if (!process.WaitForExit(60000))
                    {
                        try { process.Kill(); } catch { }
                        output = "timeout";
                        return -1;
                    }
                    output = (stdout + " " + stderr).Trim();
                    return process.ExitCode;
                }
            }
            catch (Exception ex)
            {
                output = ex.Message;
                return -1;
            }
        }

        internal static void Launch()
        {
            try
            {
                Process.Start(new ProcessStartInfo(TargetExe)
                {
                    WorkingDirectory = InstallDir,
                    UseShellExecute = true
                });
            }
            catch (Exception ex)
            {
                MessageBox.Show("Не удалось запустить Gigabyte Lite:\r\n" + ex.Message,
                    Program.Product, MessageBoxButtons.OK, MessageBoxIcon.Warning);
            }
        }

        internal static void DeleteOnReboot(string path)
        {
            try { MoveFileEx(path, null, 4); } catch { }
        }

        private static void RefreshShell()
        {
            try { SHChangeNotify(0x08000000, 0x0000, IntPtr.Zero, IntPtr.Zero); } catch { }
        }

        [DllImport("shell32.dll")]
        private static extern void SHChangeNotify(int eventId, int flags, IntPtr item1, IntPtr item2);

        [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
        private static extern bool MoveFileEx(string existingFileName, string newFileName, int flags);
    }
}