using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Management;
using System.Text;
using System.Threading;
using System.Web.Script.Serialization;
using Microsoft.Win32;

namespace GigabyteLite
{
    internal sealed class GccServiceBackup
    {
        public string Name { get; set; }
        public string DisplayName { get; set; }
        public string StartMode { get; set; }
        public bool WasRunning { get; set; }
        public string PathName { get; set; }
    }

    internal sealed class GccTaskBackup
    {
        public string Name { get; set; }
        public string XmlFile { get; set; }
    }

    internal sealed class GccRunBackup
    {
        public string Hive { get; set; }
        public string Key { get; set; }
        public string Name { get; set; }
        public string Value { get; set; }
    }

    internal sealed class GccShortcutBackup
    {
        public string OriginalPath { get; set; }
        public string BackupFile { get; set; }
    }

    internal sealed class GccState
    {
        public bool GccCleanupPerformed { get; set; }
        public string GccUserPreference { get; set; }
        public bool GccBlocked { get; set; }
        public string Status { get; set; }
        public bool GccInstallWaitingReboot { get; set; }
        public string GccInstallDir { get; set; }
        public string LastSetupStep { get; set; }
        public string LastSetupError { get; set; }
        public string AcpimofPath { get; set; }
        public string YccDrvPath { get; set; }
        public bool WmiOk { get; set; }

        public List<GccServiceBackup> Services { get; set; }
        public List<GccTaskBackup> Tasks { get; set; }
        public List<GccRunBackup> RunEntries { get; set; }
        public List<GccShortcutBackup> Shortcuts { get; set; }

        public GccState()
        {
            Services = new List<GccServiceBackup>();
            Tasks = new List<GccTaskBackup>();
            RunEntries = new List<GccRunBackup>();
            Shortcuts = new List<GccShortcutBackup>();
        }
    }

    internal sealed class GccEvidence
    {
        public string Kind;
        public string Name;
        public string Detail;

        public override string ToString()
        {
            return Kind + ": " + Name + (string.IsNullOrEmpty(Detail) ? "" : " — " + Detail);
        }
    }

    /// <summary>
    /// Общая логика установщика и приложения для официального GIGABYTE
    /// Control Center: поиск активных служб/автозапуска, их безопасное
    /// отключение с резервной копией и восстановление. Файлы драйверов и
    /// запись в «Программах и компонентах» никогда не изменяются здесь.
    /// </summary>
    internal static class GccManager
    {
        private static readonly JavaScriptSerializer Json = new JavaScriptSerializer();
        private static readonly object StateLock = new object();

        public static readonly string[] KnownProcessNames =
        {
            "GCC", "ControlCenter", "GigabyteControlCenter", "GBTService", "GNS",
            "GprocSrvc", "AiPowerGearService", "ApCent", "gcupd", "DrvUpd", "OSDwindow",
            // GCC 26.12.14.01: VGA/LCD service and Sidekick/Notebook companions.
            "LaunchGCC", "Ai Power Gear", "ConsoleAppNvapi25", "NvWalkThrough",
            "AorusLcdService", "Gv.PresentMon", "GvFPS", "GvFvSDKCSharp", "AorusLcdAmdGpuHelper",
            "MSIV", "Monitor_SIV", "uthardwaremonitorcmd", "cpudump"
        };

        private static readonly string[] KnownServices =
        {
            "GprocSrvc", "GBTService", "GNS", "ApCent", "AiPowerGearService",
            "GCUpd", "DrvUpd", "GigabyteControlCenter", "GigabyteControlCenterService",
            "AorusLcdService", "MSIV", "AORUS LCD Panel Service", "AORUS AIO 2 Panel Service"
        };

        public static string DataDir
        {
            get
            {
                return Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.CommonApplicationData),
                    "GigabyteLite");
            }
        }

        public static string StatePath { get { return Path.Combine(DataDir, "state.json"); } }
        public static string BackupDir { get { return Path.Combine(DataDir, "gcc_backup"); } }
        public static string InstallLogPath { get { return Path.Combine(DataDir, "install.log"); } }
        public static string UninstallLogPath { get { return Path.Combine(DataDir, "uninstall.log"); } }
        public static string RuntimeLogPath { get { return Path.Combine(DataDir, "runtime.log"); } }

        public static void EnsureDataDir()
        {
            try { Directory.CreateDirectory(DataDir); } catch { }
        }

        #region Логирование

        public static void LogInstall(string step, string message)
        {
            AppendLog(InstallLogPath, step, message);
        }

        public static void LogUninstall(string step, string message)
        {
            AppendLog(UninstallLogPath, step, message);
        }

        public static void LogRuntime(string message)
        {
            AppendLog(RuntimeLogPath, "runtime", message);
        }

        private static void AppendLog(string path, string step, string message)
        {
            try
            {
                EnsureDataDir();
                string line = DateTime.Now.ToString("yyyy-MM-dd HH:mm:ss.fff") + "  [" + step + "]  " +
                    (message ?? "") + Environment.NewLine;
                File.AppendAllText(path, line, new UTF8Encoding(false));
            }
            catch { }
        }

        #endregion

        #region Состояние

        public static GccState LoadState()
        {
            lock (StateLock)
            {
                try
                {
                    if (!File.Exists(StatePath)) return new GccState();
                    string json = File.ReadAllText(StatePath, Encoding.UTF8);
                    if (string.IsNullOrWhiteSpace(json)) return new GccState();
                    var root = Json.DeserializeObject(json) as Dictionary<string, object>;
                    if (root == null) return new GccState();
                    return FromDictionary(root);
                }
                catch (Exception ex)
                {
                    LogRuntime("state.json read failed: " + ex.Message);
                    try
                    {
                        if (File.Exists(StatePath + ".bak"))
                        {
                            string json = File.ReadAllText(StatePath + ".bak", Encoding.UTF8);
                            var root = Json.DeserializeObject(json) as Dictionary<string, object>;
                            if (root != null) return FromDictionary(root);
                        }
                    }
                    catch { }
                    return new GccState();
                }
            }
        }

        public static void SaveState(GccState state)
        {
            if (state == null) state = new GccState();
            lock (StateLock)
            {
                try
                {
                    EnsureDataDir();
                    string json = Json.Serialize(ToDictionary(state));
                    string tmp = StatePath + ".tmp";
                    string bak = StatePath + ".bak";
                    File.WriteAllText(tmp, json, new UTF8Encoding(false));
                    if (File.Exists(StatePath))
                    {
                        try { if (File.Exists(bak)) File.Delete(bak); } catch { }
                        try { File.Move(StatePath, bak); } catch { }
                    }
                    File.Move(tmp, StatePath);
                }
                catch (Exception ex)
                {
                    LogRuntime("state.json write failed: " + ex.Message);
                }
            }
        }

        public static void SetUserPreference(string preference, bool blocked)
        {
            GccState state = LoadState();
            state.GccUserPreference = preference;
            state.GccBlocked = blocked;
            if (string.Equals(preference, "disabled", StringComparison.OrdinalIgnoreCase))
            {
                state.GccCleanupPerformed = true;
                state.GccBlocked = false;
            }
            SaveState(state);
        }

        private static Dictionary<string, object> ToDictionary(GccState state)
        {
            var root = new Dictionary<string, object>();
            root["gcc_cleanup_performed"] = state.GccCleanupPerformed;
            root["gcc_user_preference"] = state.GccUserPreference;
            root["gcc_blocked"] = state.GccBlocked;
            root["status"] = state.Status;
            root["gcc_installed_waiting_reboot"] = state.GccInstallWaitingReboot;
            root["gcc_install_dir"] = state.GccInstallDir;
            root["last_setup_step"] = state.LastSetupStep;
            root["last_setup_error"] = state.LastSetupError;
            root["acpimof_path"] = state.AcpimofPath;
            root["yccdrv_path"] = state.YccDrvPath;
            root["wmi_ok"] = state.WmiOk;

            var services = new List<object>();
            foreach (GccServiceBackup item in state.Services)
            {
                var d = new Dictionary<string, object>();
                d["name"] = item.Name;
                d["display_name"] = item.DisplayName;
                d["start_mode"] = item.StartMode;
                d["was_running"] = item.WasRunning;
                d["path"] = item.PathName;
                services.Add(d);
            }
            root["services"] = services;

            var tasks = new List<object>();
            foreach (GccTaskBackup item in state.Tasks)
            {
                var d = new Dictionary<string, object>();
                d["name"] = item.Name;
                d["xml_file"] = item.XmlFile;
                tasks.Add(d);
            }
            root["tasks"] = tasks;

            var runs = new List<object>();
            foreach (GccRunBackup item in state.RunEntries)
            {
                var d = new Dictionary<string, object>();
                d["hive"] = item.Hive;
                d["key"] = item.Key;
                d["name"] = item.Name;
                d["value"] = item.Value;
                runs.Add(d);
            }
            root["run_entries"] = runs;

            var shortcuts = new List<object>();
            foreach (GccShortcutBackup item in state.Shortcuts)
            {
                var d = new Dictionary<string, object>();
                d["original_path"] = item.OriginalPath;
                d["backup_file"] = item.BackupFile;
                shortcuts.Add(d);
            }
            root["shortcuts"] = shortcuts;
            return root;
        }

        private static GccState FromDictionary(Dictionary<string, object> root)
        {
            var state = new GccState();
            state.GccCleanupPerformed = GetBool(root, "gcc_cleanup_performed");
            state.GccUserPreference = GetString(root, "gcc_user_preference");
            state.GccBlocked = GetBool(root, "gcc_blocked");
            state.Status = GetString(root, "status");
            state.GccInstallWaitingReboot = GetBool(root, "gcc_installed_waiting_reboot");
            state.GccInstallDir = GetString(root, "gcc_install_dir");
            state.LastSetupStep = GetString(root, "last_setup_step");
            state.LastSetupError = GetString(root, "last_setup_error");
            state.AcpimofPath = GetString(root, "acpimof_path");
            state.YccDrvPath = GetString(root, "yccdrv_path");
            state.WmiOk = GetBool(root, "wmi_ok");

            foreach (object item in GetArray(root, "services"))
            {
                var d = item as Dictionary<string, object>;
                if (d == null) continue;
                state.Services.Add(new GccServiceBackup
                {
                    Name = GetString(d, "name"),
                    DisplayName = GetString(d, "display_name"),
                    StartMode = GetString(d, "start_mode"),
                    WasRunning = GetBool(d, "was_running"),
                    PathName = GetString(d, "path")
                });
            }

            foreach (object item in GetArray(root, "tasks"))
            {
                var d = item as Dictionary<string, object>;
                if (d == null) continue;
                state.Tasks.Add(new GccTaskBackup
                {
                    Name = GetString(d, "name"),
                    XmlFile = GetString(d, "xml_file")
                });
            }

            foreach (object item in GetArray(root, "run_entries"))
            {
                var d = item as Dictionary<string, object>;
                if (d == null) continue;
                state.RunEntries.Add(new GccRunBackup
                {
                    Hive = GetString(d, "hive"),
                    Key = GetString(d, "key"),
                    Name = GetString(d, "name"),
                    Value = GetString(d, "value")
                });
            }

            foreach (object item in GetArray(root, "shortcuts"))
            {
                var d = item as Dictionary<string, object>;
                if (d == null) continue;
                state.Shortcuts.Add(new GccShortcutBackup
                {
                    OriginalPath = GetString(d, "original_path"),
                    BackupFile = GetString(d, "backup_file")
                });
            }
            return state;
        }

        private static IEnumerable<object> GetArray(Dictionary<string, object> root, string key)
        {
            object value;
            if (!root.TryGetValue(key, out value) || value == null) return new object[0];
            var array = value as object[];
            if (array != null) return array;
            var list = value as System.Collections.ArrayList;
            if (list != null) return list.ToArray();
            return new object[0];
        }

        private static string GetString(Dictionary<string, object> d, string key)
        {
            object value;
            if (!d.TryGetValue(key, out value) || value == null) return null;
            return Convert.ToString(value);
        }

        private static bool GetBool(Dictionary<string, object> d, string key)
        {
            object value;
            if (!d.TryGetValue(key, out value) || value == null) return false;
            try { return Convert.ToBoolean(value); } catch { return false; }
        }

        #endregion

        #region Обнаружение

        public static bool IsInstalled()
        {
            if (!string.IsNullOrEmpty(FindUninstallString())) return true;
            return FindInstallDir() != null;
        }

        public static string InstalledVersion()
        {
            try
            {
                foreach (RegistryKey root in new[] { Registry.LocalMachine, Registry.CurrentUser })
                {
                    foreach (string path in new[]
                    {
                        @"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
                        @"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall"
                    })
                    {
                        using (RegistryKey key = root.OpenSubKey(path))
                        {
                            if (key == null) continue;
                            foreach (string sub in key.GetSubKeyNames())
                            {
                                using (RegistryKey item = key.OpenSubKey(sub))
                                {
                                    if (item == null) continue;
                                    string display = Convert.ToString(item.GetValue("DisplayName"));
                                    if (!IsGccProductName(display)) continue;
                                    return Convert.ToString(item.GetValue("DisplayVersion"));
                                }
                            }
                        }
                    }
                }
            }
            catch { }
            return null;
        }

        public static List<GccEvidence> DetectActive()
        {
            var list = new List<GccEvidence>();
            try
            {
                using (var searcher = new ManagementObjectSearcher(
                    "SELECT Name,DisplayName,State,StartMode,PathName FROM Win32_Service"))
                {
                    foreach (ManagementObject service in searcher.Get())
                    {
                        try
                        {
                            string name = Convert.ToString(service["Name"]);
                            string display = Convert.ToString(service["DisplayName"]);
                            string state = Convert.ToString(service["State"]);
                            string startMode = Convert.ToString(service["StartMode"]);
                            string path = Convert.ToString(service["PathName"]);
                            if (!IsGccService(name, display, path)) continue;
                            bool active = string.Equals(state, "Running", StringComparison.OrdinalIgnoreCase) ||
                                          !string.Equals(startMode, "Disabled", StringComparison.OrdinalIgnoreCase);
                            if (active)
                            {
                                list.Add(new GccEvidence
                                {
                                    Kind = "service",
                                    Name = name,
                                    Detail = display + " · " + state + " · " + startMode
                                });
                            }
                        }
                        finally { try { service.Dispose(); } catch { } }
                    }
                }
            }
            catch (Exception ex) { LogRuntime("GCC service detect: " + ex.Message); }

            foreach (string task in FindTasks())
                list.Add(new GccEvidence { Kind = "task", Name = task });

            foreach (GccRunBackup run in FindRunEntries())
                list.Add(new GccEvidence { Kind = "run", Name = run.Name, Detail = run.Value });

            foreach (string shortcut in FindShortcuts())
                list.Add(new GccEvidence { Kind = "shortcut", Name = shortcut });

            foreach (Process process in Process.GetProcesses())
            {
                try
                {
                    if (process.Id == Process.GetCurrentProcess().Id) continue;
                    string name = process.ProcessName;
                    if (!IsGccProcessName(name)) continue;
                    string path = null;
                    try { path = process.MainModule == null ? null : process.MainModule.FileName; }
                    catch { }
                    if (!IsGccProcess(name, path)) continue;
                    list.Add(new GccEvidence { Kind = "process", Name = name, Detail = "PID " + process.Id });
                }
                catch { }
                finally { try { process.Dispose(); } catch { } }
            }
            return list;
        }

        public static bool IsActive()
        {
            return DetectActive().Count > 0;
        }

        /// <summary>
        /// Быстрая проверка для фонового регулятора вентиляторов (без запуска
        /// schtasks и без полного перебора служб): активные процессы GCC и
        /// включённые службы GCC в реестре, а также записи автозапуска.
        /// </summary>
        public static bool DetectActiveLight()
        {
            // Точечный поиск по известным именам процессов намного дешевле
            // полного перебора Process.GetProcesses(); проверка вызывается
            // независимым регулятором дважды в секунду.
            foreach (string known in KnownProcessNames)
            {
                Process[] matches = null;
                try { matches = Process.GetProcessesByName(known); }
                catch { }
                if (matches == null || matches.Length == 0) continue;
                try
                {
                    foreach (Process process in matches)
                    {
                        try
                        {
                            string name = process.ProcessName;
                            string path = null;
                            string lower = (name ?? "").ToUpperInvariant();
                            if (lower == "GCC" || lower == "CONTROLCENTER")
                            {
                                try { path = process.MainModule == null ? null : process.MainModule.FileName; }
                                catch { }
                            }
                            if (IsGccProcess(name, path)) return true;
                        }
                        catch { }
                    }
                }
                finally
                {
                    foreach (Process process in matches)
                    {
                        try { process.Dispose(); } catch { }
                    }
                }
            }

            foreach (string name in KnownServices)
            {
                try
                {
                    using (RegistryKey key = Registry.LocalMachine.OpenSubKey(
                        @"SYSTEM\CurrentControlSet\Services\" + name))
                    {
                        if (key == null) continue;
                        object start = key.GetValue("Start");
                        if (start == null) continue;
                        if (Convert.ToInt32(start) != 4) return true;
                    }
                }
                catch { }
            }

            try
            {
                if (FindRunEntries().Count > 0) return true;
            }
            catch { }
            return false;
        }

        public static bool IsGccProductName(string name)
        {
            if (string.IsNullOrWhiteSpace(name)) return false;
            string n = name.ToUpperInvariant();
            return n.Contains("GIGABYTE CONTROL CENTER") ||
                   n.Contains("GIGABYTE CONTROL CENTRE") ||
                   n == "GCC" || n.StartsWith("GCC ");
        }

        private static bool IsGccService(string name, string display, string path)
        {
            string n = (name ?? "").ToUpperInvariant();
            string d = (display ?? "").ToUpperInvariant();
            string p = (path ?? "").ToUpperInvariant();
            if (n == "GIGABYTELITE" || n == "GDRV3") return false;
            if (p.Contains("\\GIGABYTE\\CONTROL CENTER") || p.Contains("\\GCC\\")) return true;
            if (d.Contains("GIGABYTE CONTROL CENTER") || d.Contains("GIGABYTE CONTROL CENTRE")) return true;
            if (n.StartsWith("GIGABYTECONTROLCENTER") || n.StartsWith("GBUPDATE") ||
                n.StartsWith("GCC")) return true;
            if (n.Contains("AORUSLCD") || n.Contains("AORUS LCD") || n.Contains("AORUS AIO")) return true;
            if (n == "MSIV" && (p.Contains("GIGABYTE") || p.Contains("\\GCC") || p.Contains("SIDEKICK"))) return true;
            if (n == "GBTSERVICE" || n == "GNS" || n == "GPROCSRVC" ||
                n == "AIPOWERGEARSERVICE" || n == "APCENT" || n == "GCUPD" ||
                n == "DRVUPD" || n == "AORUSLCDSERVICE" || n == "MSIV") return true;
            return false;
        }

        private static bool IsGccProcessName(string name)
        {
            if (string.IsNullOrWhiteSpace(name)) return false;
            string n = name.ToUpperInvariant();
            if (n == "GIGABYTELITE") return false;
            foreach (string known in KnownProcessNames)
                if (string.Equals(n, known.ToUpperInvariant(), StringComparison.Ordinal)) return true;
            return false;
        }

        /// <summary>
        /// Имя GCC.exe/ControlCenter.exe само по себе неоднозначно: так может
        /// называться и Intel Graphics Command Center. Поэтому для общих имён
        /// требуем, чтобы путь указывал на GIGABYTE.
        /// </summary>
        private static bool IsGccProcess(string name, string path)
        {
            string n = (name ?? "").ToUpperInvariant();
            string p = (path ?? "").ToUpperInvariant();
            if (p.Contains("\\GIGABYTELITE\\")) return false;
            bool generic = n == "GCC" || n == "CONTROLCENTER";
            if (generic)
            {
                return p.Contains("GIGABYTE") ||
                       p.Contains("\\CONTROL CENTER\\") ||
                       p.Contains("\\GCC\\");
            }
            if (n == "MSIV" && !string.IsNullOrEmpty(p))
            {
                return p.Contains("GIGABYTE") || p.Contains("\\GCC\\") || p.Contains("SIDEKICK");
            }
            return true;
        }

        public static List<string> FindTasks()
        {
            var result = new List<string>();
            string output;
            if (RunTool("schtasks.exe", "/query /fo csv /nh", out output) != 0) return result;
            foreach (string raw in output.Split(new[] { '\r', '\n' }, StringSplitOptions.RemoveEmptyEntries))
            {
                string[] fields = SplitCsv(raw);
                if (fields.Length == 0) continue;
                string name = fields[0].Trim();
                if (name.Length == 0) continue;
                if (!IsGccTaskName(name)) continue;
                result.Add(name);
            }
            return result;
        }

        private static bool IsGccTaskName(string name)
        {
            string n = (name ?? "").ToUpperInvariant();
            if (n.Contains("GIGABYTELITE")) return false;
            return n.Contains("GIGABYTE CONTROL CENTER") ||
                   n.Contains("GIGABYTE CONTROL CENTRE") ||
                   n.Contains("GBUPDATE") ||
                   n.Contains("\\GCC\\") || n.StartsWith("GCC ") ||
                   n.EndsWith("\\GCC") || n == "GCC";
        }

        public static List<GccRunBackup> FindRunEntries()
        {
            var result = new List<GccRunBackup>();
            string[] hives = { "HKLM", "HKCU" };
            string[] keys =
            {
                @"Software\Microsoft\Windows\CurrentVersion\Run",
                @"Software\Microsoft\Windows\CurrentVersion\RunOnce"
            };
            foreach (string hive in hives)
            {
                foreach (string keyPath in keys)
                {
                    try
                    {
                        using (RegistryKey key = (hive == "HKLM" ? Registry.LocalMachine : Registry.CurrentUser)
                            .OpenSubKey(keyPath))
                        {
                            if (key == null) continue;
                            foreach (string valueName in key.GetValueNames())
                            {
                                string value = Convert.ToString(key.GetValue(valueName));
                                if (string.IsNullOrEmpty(value)) continue;
                                if (IsGccRunValue(valueName, value))
                                {
                                    result.Add(new GccRunBackup
                                    {
                                        Hive = hive,
                                        Key = keyPath,
                                        Name = valueName,
                                        Value = value
                                    });
                                }
                            }
                        }
                    }
                    catch (Exception ex) { LogRuntime("GCC Run detect: " + ex.Message); }
                }
            }
            return result;
        }

        private static bool IsGccRunValue(string name, string value)
        {
            string all = ((name ?? "") + " " + (value ?? "")).ToUpperInvariant();
            if (all.Contains("GIGABYTELITE")) return false;
            return all.Contains("GIGABYTE CONTROL CENTER") ||
                   all.Contains("GIGABYTE CONTROL CENTRE") ||
                   all.Contains("GBUPDATE") || all.Contains("\\GCC\\") ||
                   all.Contains("\\CONTROL CENTER\\");
        }

        public static List<string> FindShortcuts()
        {
            var result = new List<string>();
            var dirs = new List<string>
            {
                Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.CommonStartMenu), "Programs"),
                Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.StartMenu), "Programs"),
                Environment.GetFolderPath(Environment.SpecialFolder.CommonDesktopDirectory),
                Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory),
                Environment.GetFolderPath(Environment.SpecialFolder.CommonStartup),
                Environment.GetFolderPath(Environment.SpecialFolder.Startup)
            };
            foreach (string dir in dirs)
            {
                if (string.IsNullOrEmpty(dir) || !Directory.Exists(dir)) continue;
                try
                {
                    foreach (string file in Directory.GetFiles(dir, "*.lnk", SearchOption.AllDirectories))
                    {
                        string name = Path.GetFileNameWithoutExtension(file);
                        if (IsGccShortcutName(name)) result.Add(file);
                    }
                }
                catch (Exception ex) { LogRuntime("GCC shortcut detect: " + ex.Message); }
            }
            return result;
        }

        private static bool IsGccShortcutName(string name)
        {
            string n = (name ?? "").ToUpperInvariant();
            if (n.Contains("GIGABYTE LITE") || n.Contains("AORUS LITE")) return false;
            return n.Contains("GIGABYTE CONTROL CENTER") ||
                   n.Contains("GIGABYTE CONTROL CENTRE") ||
                   n == "GCC" || n.StartsWith("GCC ");
        }

        public static string FindUninstallString()
        {
            foreach (RegistryKey rootKey in new[] { Registry.LocalMachine, Registry.CurrentUser })
            {
                foreach (string root in new[]
                {
                    @"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
                    @"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall"
                })
                {
                    try
                    {
                        using (RegistryKey key = rootKey.OpenSubKey(root))
                        {
                            if (key == null) continue;
                            foreach (string sub in key.GetSubKeyNames())
                            {
                                using (RegistryKey item = key.OpenSubKey(sub))
                                {
                                    if (item == null) continue;
                                    string display = Convert.ToString(item.GetValue("DisplayName"));
                                    if (!IsGccProductName(display)) continue;
                                    string uninstall = Convert.ToString(item.GetValue("UninstallString"));
                                    if (!string.IsNullOrWhiteSpace(uninstall)) return uninstall.Trim();
                                }
                            }
                        }
                    }
                    catch { }
                }
            }
            return null;
        }

        public static string FindInstallDir()
        {
            string[] dirs =
            {
                Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles),
                    "GIGABYTE", "Control Center"),
                Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ProgramFilesX86),
                    "GIGABYTE", "Control Center")
            };
            foreach (string dir in dirs)
                if (Directory.Exists(dir)) return dir;
            return null;
        }

        public static string FindAcpimof()
        {
            string windows = Environment.GetFolderPath(Environment.SpecialFolder.Windows);
            string[] paths =
            {
                Path.Combine(windows, "System32", "wbem", "acpimof.dll"),
                Path.Combine(windows, "SysWOW64", "wbem", "acpimof.dll"),
                Path.Combine(windows, "System32", "acpimof.dll"),
                Path.Combine(windows, "SysWOW64", "acpimof.dll")
            };
            foreach (string path in paths)
                if (File.Exists(path)) return path;
            return null;
        }

        public static string FindYccDrvv3()
        {
            var candidates = new List<string>();
            string installDir = FindInstallDir();
            if (!string.IsNullOrEmpty(installDir))
                candidates.Add(Path.Combine(installDir, "YccDrvv3.dll"));
            string windows = Environment.GetFolderPath(Environment.SpecialFolder.Windows);
            candidates.Add(Path.Combine(windows, "System32", "YccDrvv3.dll"));
            candidates.Add(Path.Combine(windows, "SysWOW64", "YccDrvv3.dll"));

            foreach (string path in candidates)
                if (File.Exists(path)) return path;

            foreach (string root in new[]
            {
                Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles), "GIGABYTE"),
                Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ProgramFilesX86), "GIGABYTE")
            })
            {
                string found = FindFile(root, "YccDrvv3.dll", 0);
                if (!string.IsNullOrEmpty(found)) return found;
            }

            try
            {
                string pathEnv = Environment.GetEnvironmentVariable("PATH") ?? "";
                foreach (string dir in pathEnv.Split(';'))
                {
                    if (string.IsNullOrWhiteSpace(dir)) continue;
                    string path = Path.Combine(dir.Trim(), "YccDrvv3.dll");
                    if (File.Exists(path)) return path;
                }
            }
            catch { }
            return null;
        }

        private static string FindFile(string dir, string name, int depth)
        {
            if (depth > 4 || string.IsNullOrEmpty(dir) || !Directory.Exists(dir)) return null;
            try
            {
                string direct = Path.Combine(dir, name);
                if (File.Exists(direct)) return direct;
                foreach (string child in Directory.GetDirectories(dir))
                {
                    string found = FindFile(child, name, depth + 1);
                    if (!string.IsNullOrEmpty(found)) return found;
                }
            }
            catch { }
            return null;
        }

        #endregion

        private static bool IsGccProcessInstance(Process process)
        {
            try
            {
                string name = process.ProcessName;
                if (!IsGccProcessName(name)) return false;
                string path = null;
                try { path = process.MainModule == null ? null : process.MainModule.FileName; }
                catch { }
                return IsGccProcess(name, path);
            }
            catch { return false; }
        }

        private static List<string> TerminateGccProcesses()
        {
            var errors = new List<string>();
            int current = Process.GetCurrentProcess().Id;
            var targets = new List<Process>();
            foreach (Process process in Process.GetProcesses())
            {
                try
                {
                    if (process.Id == current || !IsGccProcessInstance(process))
                    {
                        process.Dispose();
                        continue;
                    }
                    targets.Add(process);
                }
                catch { try { process.Dispose(); } catch { } }
            }

            foreach (Process process in targets)
            {
                string label = "unknown";
                try
                {
                    label = process.ProcessName + " (PID " + process.Id + ")";
                    LogRuntime("GCC process stop: " + label);
                    try { process.CloseMainWindow(); } catch { }
                    bool exited = process.WaitForExit(1000);
                    if (!exited)
                    {
                        process.Kill();
                        exited = process.WaitForExit(5000);
                    }
                    if (exited) LogRuntime("GCC process stopped: " + label);
                    else errors.Add("Process " + label + " did not exit after termination");
                }
                catch (Exception ex)
                {
                    errors.Add("Process " + label + ": " + ex.Message);
                    LogRuntime("GCC process stop failed: " + label + ": " + ex.Message);
                }
                finally { try { process.Dispose(); } catch { } }
            }

            // A process may have been restarted while the others were stopping.
            var remaining = new List<string>();
            foreach (Process process in Process.GetProcesses())
            {
                try
                {
                    if (process.Id == current || !IsGccProcessInstance(process))
                    {
                        process.Dispose();
                        continue;
                    }
                    remaining.Add(process.ProcessName + " (PID " + process.Id + ")");
                    process.Dispose();
                }
                catch { try { process.Dispose(); } catch { } }
            }
            if (remaining.Count > 0)
                errors.Add("Running GCC processes remain: " + string.Join(", ", remaining.ToArray()));
            return errors;
        }

        #region Отключение и восстановление

        public static bool Disable(Action<string> progress, out string error)
        {
            if (progress == null) progress = delegate { };
            error = null;
            var warnings = new List<string>();
            var critical = new List<string>();
            GccState state = LoadState();
            try { Directory.CreateDirectory(BackupDir); } catch { }

            progress("Сохранение состояния служб GCC…");
            foreach (ManagementObject service in QueryGccServices())
            {
                try
                {
                    string name = Convert.ToString(service["Name"]);
                    if (!IsGccService(name, Convert.ToString(service["DisplayName"]),
                        Convert.ToString(service["PathName"]))) continue;
                    if (ContainsService(state, name)) continue;
                    var backup = new GccServiceBackup
                    {
                        Name = name,
                        DisplayName = Convert.ToString(service["DisplayName"]),
                        StartMode = Convert.ToString(service["StartMode"]),
                        WasRunning = string.Equals(Convert.ToString(service["State"]), "Running",
                            StringComparison.OrdinalIgnoreCase),
                        PathName = Convert.ToString(service["PathName"])
                    };
                    state.Services.Add(backup);
                    LogInstall("GCC backup service", backup.Name + " (" + backup.StartMode + ")");
                }
                catch (Exception ex)
                {
                    warnings.Add("Service backup: " + ex.Message);
                    LogInstall("GCC service backup error", ex.Message);
                }
                finally { try { service.Dispose(); } catch { } }
            }
            SaveState(state);

            progress("Остановка служб GCC…");
            foreach (GccServiceBackup service in state.Services)
            {
                try
                {
                    StopService(service.Name);
                    SetServiceStartMode(service.Name, "Disabled");
                    LogInstall("GCC service disabled", service.Name);
                }
                catch (Exception ex)
                {
                    critical.Add(service.Name + ": " + ex.Message);
                    LogInstall("GCC service disable error", service.Name + ": " + ex.Message);
                }
            }

            progress("Удаление задач планировщика GCC…");
            foreach (string task in FindTasks())
            {
                try
                {
                    if (!ContainsTask(state, task))
                    {
                        string xml = QueryTaskXml(task);
                        string file = null;
                        if (!string.IsNullOrWhiteSpace(xml))
                        {
                            Directory.CreateDirectory(Path.Combine(BackupDir, "tasks"));
                            file = Path.Combine(BackupDir, "tasks", SafeName(task) + ".xml");
                            File.WriteAllText(file, xml, Encoding.Unicode);
                        }
                        state.Tasks.Add(new GccTaskBackup { Name = task, XmlFile = file });
                        SaveState(state);
                    }
                    RunTool("schtasks.exe", "/Delete /TN \"" + task + "\" /F", out _);
                    LogInstall("GCC task removed", task);
                }
                catch (Exception ex)
                {
                    critical.Add("Task " + task + ": " + ex.Message);
                    LogInstall("GCC task error", task + ": " + ex.Message);
                }
            }

            progress("Очистка автозагрузки GCC…");
            foreach (GccRunBackup run in FindRunEntries())
            {
                try
                {
                    if (!ContainsRun(state, run))
                    {
                        state.RunEntries.Add(run);
                        SaveState(state);
                    }
                    using (RegistryKey key = (run.Hive == "HKLM" ? Registry.LocalMachine : Registry.CurrentUser)
                        .OpenSubKey(run.Key, true))
                    {
                        if (key != null) key.DeleteValue(run.Name, false);
                    }
                    LogInstall("GCC autostart removed", run.Name);
                }
                catch (Exception ex)
                {
                    warnings.Add("Autostart " + run.Name + ": " + ex.Message);
                    LogInstall("GCC autostart error", run.Name + ": " + ex.Message);
                }
            }

            progress("Удаление ярлыков GCC…");
            foreach (string shortcut in FindShortcuts())
            {
                try
                {
                    if (!ContainsShortcut(state, shortcut))
                    {
                        Directory.CreateDirectory(Path.Combine(BackupDir, "shortcuts"));
                        string file = Path.Combine(BackupDir, "shortcuts",
                            state.Shortcuts.Count + "_" + SafeName(Path.GetFileName(shortcut)));
                        File.Copy(shortcut, file, true);
                        state.Shortcuts.Add(new GccShortcutBackup { OriginalPath = shortcut, BackupFile = file });
                        SaveState(state);
                    }
                    File.Delete(shortcut);
                    LogInstall("GCC shortcut removed", shortcut);
                }
                catch (Exception ex)
                {
                    warnings.Add("Shortcut " + shortcut + ": " + ex.Message);
                    LogInstall("GCC shortcut error", shortcut + ": " + ex.Message);
                }
            }

            progress("Остановка процессов GCC…");
            foreach (string processError in TerminateGccProcesses())
            {
                critical.Add(processError);
                LogInstall("GCC process error", processError);
            }
            LogInstall("GCC processes terminated", "");

            state.GccCleanupPerformed = true;
            state.GccUserPreference = "disabled";
            state.GccBlocked = false;
            state.Status = "completed";
            SaveState(state);

            if (critical.Count > 0)
            {
                error = string.Join("\r\n", critical.ToArray());
                return false;
            }
            if (warnings.Count > 0)
                error = string.Join("\r\n", warnings.ToArray());
            progress("Службы и автозапуск GCC отключены.");
            return true;
        }

        public static bool Restore(Action<string> progress, out string error)
        {
            error = null;
            if (progress == null) progress = delegate { };
            var errors = new List<string>();
            GccState state = LoadState();
            if (!state.GccCleanupPerformed)
            {
                error = "GCC не отключался этим установщиком.";
                return false;
            }

            progress("Восстановление служб GCC…");
            foreach (GccServiceBackup service in state.Services)
            {
                try
                {
                    SetServiceStartMode(service.Name, NormalizeStartMode(service.StartMode));
                    if (service.WasRunning) StartService(service.Name);
                    LogUninstall("GCC service restored", service.Name);
                }
                catch (Exception ex)
                {
                    errors.Add(service.Name + ": " + ex.Message);
                    LogUninstall("GCC service restore error", service.Name + ": " + ex.Message);
                }
            }

            progress("Восстановление задач планировщика GCC…");
            foreach (GccTaskBackup task in state.Tasks)
            {
                try
                {
                    if (!string.IsNullOrEmpty(task.XmlFile) && File.Exists(task.XmlFile))
                    {
                        RunTool("schtasks.exe", "/Create /TN \"" + task.Name + "\" /XML \"" +
                            task.XmlFile + "\" /F", out _);
                        LogUninstall("GCC task restored", task.Name);
                    }
                }
                catch (Exception ex)
                {
                    errors.Add(task.Name + ": " + ex.Message);
                    LogUninstall("GCC task restore error", task.Name + ": " + ex.Message);
                }
            }

            progress("Восстановление автозагрузки GCC…");
            foreach (GccRunBackup run in state.RunEntries)
            {
                try
                {
                    using (RegistryKey key = (run.Hive == "HKLM" ? Registry.LocalMachine : Registry.CurrentUser)
                        .CreateSubKey(run.Key))
                    {
                        if (key != null) key.SetValue(run.Name, run.Value);
                    }
                    LogUninstall("GCC autostart restored", run.Name);
                }
                catch (Exception ex)
                {
                    errors.Add(run.Name + ": " + ex.Message);
                    LogUninstall("GCC autostart restore error", run.Name + ": " + ex.Message);
                }
            }

            progress("Восстановление ярлыков GCC…");
            foreach (GccShortcutBackup shortcut in state.Shortcuts)
            {
                try
                {
                    if (File.Exists(shortcut.BackupFile))
                    {
                        Directory.CreateDirectory(Path.GetDirectoryName(shortcut.OriginalPath));
                        File.Copy(shortcut.BackupFile, shortcut.OriginalPath, true);
                    }
                }
                catch (Exception ex)
                {
                    errors.Add(shortcut.OriginalPath + ": " + ex.Message);
                    LogUninstall("GCC shortcut restore error", shortcut.OriginalPath + ": " + ex.Message);
                }
            }

            state.GccCleanupPerformed = false;
            state.GccUserPreference = "left_as_is";
            state.GccBlocked = false;
            SaveState(state);

            if (errors.Count > 0)
            {
                error = string.Join("\r\n", errors.ToArray());
                return false;
            }
            progress("Службы и автозапуск GCC восстановлены.");
            return true;
        }

        public static bool UninstallGcc(Action<string> progress, out string error)
        {
            error = null;
            if (progress == null) progress = delegate { };
            string uninstall = FindUninstallString();
            if (string.IsNullOrWhiteSpace(uninstall))
            {
                error = "Официальный деинсталлятор GCC не найден.";
                return false;
            }

            progress("Запуск официального деинсталлятора GCC…");
            string exe;
            string args;
            SplitCommand(uninstall, out exe, out args);
            try
            {
                var info = new ProcessStartInfo(exe, args)
                {
                    UseShellExecute = true,
                    WorkingDirectory = Path.GetDirectoryName(exe)
                };
                using (Process process = Process.Start(info))
                {
                    if (process == null)
                    {
                        error = "Не удалось запустить деинсталлятор GCC.";
                        return false;
                    }
                    if (!process.WaitForExit(30 * 60 * 1000))
                    {
                        error = "Деинсталлятор GCC не завершился за 30 минут.";
                        return false;
                    }
                    LogUninstall("GCC uninstaller exit", Convert.ToString(process.ExitCode));
                }
            }
            catch (Exception ex)
            {
                error = ex.Message;
                LogUninstall("GCC uninstall error", ex.Message);
                return false;
            }

            GccState state = LoadState();
            state.GccCleanupPerformed = false;
            state.GccUserPreference = null;
            state.GccBlocked = false;
            state.Status = "completed";
            state.Services.Clear();
            state.Tasks.Clear();
            state.RunEntries.Clear();
            state.Shortcuts.Clear();
            SaveState(state);
            progress("Официальный деинсталлятор GCC завершён.");
            return true;
        }

        private static ManagementObjectCollection QueryGccServices()
        {
            var searcher = new ManagementObjectSearcher(
                "SELECT Name,DisplayName,State,StartMode,PathName FROM Win32_Service");
            return searcher.Get();
        }

        private static void StopService(string name)
        {
            using (var searcher = new ManagementObjectSearcher(
                "SELECT * FROM Win32_Service WHERE Name='" + name.Replace("'", "''") + "'"))
            {
                foreach (ManagementObject service in searcher.Get())
                {
                    using (service)
                    {
                        if (!string.Equals(Convert.ToString(service["State"]), "Running",
                            StringComparison.OrdinalIgnoreCase)) continue;
                        using (ManagementBaseObject result = service.InvokeMethod("StopService", null, null))
                        {
                            uint code = result == null ? 0 : Convert.ToUInt32(result["ReturnValue"]);
                            if (code != 0 && code != 5)
                                LogRuntime("GCC stop service " + name + " code " + code);
                        }
                    }
                }
            }
            for (int i = 0; i < 20; i++)
            {
                bool running = false;
                using (var searcher = new ManagementObjectSearcher(
                    "SELECT State FROM Win32_Service WHERE Name='" + name.Replace("'", "''") + "'"))
                {
                    foreach (ManagementObject service in searcher.Get())
                    {
                        using (service)
                            running = string.Equals(Convert.ToString(service["State"]), "Running",
                                StringComparison.OrdinalIgnoreCase);
                    }
                }
                if (!running) return;
                Thread.Sleep(500);
            }
            throw new InvalidOperationException("Служба не остановилась за 10 секунд.");
        }

        private static void StartService(string name)
        {
            using (var searcher = new ManagementObjectSearcher(
                "SELECT * FROM Win32_Service WHERE Name='" + name.Replace("'", "''") + "'"))
            {
                foreach (ManagementObject service in searcher.Get())
                {
                    using (service)
                        service.InvokeMethod("StartService", null, null);
                }
            }
        }

        private static void SetServiceStartMode(string name, string mode)
        {
            using (var searcher = new ManagementObjectSearcher(
                "SELECT * FROM Win32_Service WHERE Name='" + name.Replace("'", "''") + "'"))
            {
                foreach (ManagementObject service in searcher.Get())
                {
                    using (service)
                    {
                        object[] args = { mode };
                        service.InvokeMethod("ChangeStartMode", args);
                    }
                }
            }
        }

        private static string NormalizeStartMode(string mode)
        {
            if (string.Equals(mode, "Auto", StringComparison.OrdinalIgnoreCase) ||
                string.Equals(mode, "Automatic", StringComparison.OrdinalIgnoreCase)) return "Automatic";
            if (string.Equals(mode, "Disabled", StringComparison.OrdinalIgnoreCase)) return "Disabled";
            return "Manual";
        }

        private static string QueryTaskXml(string name)
        {
            string output;
            int code = RunTool("schtasks.exe", "/Query /TN \"" + name + "\" /XML", out output);
            return code == 0 ? output : null;
        }

        private static bool ContainsService(GccState state, string name)
        {
            foreach (GccServiceBackup item in state.Services)
                if (string.Equals(item.Name, name, StringComparison.OrdinalIgnoreCase)) return true;
            return false;
        }

        private static bool ContainsTask(GccState state, string name)
        {
            foreach (GccTaskBackup item in state.Tasks)
                if (string.Equals(item.Name, name, StringComparison.OrdinalIgnoreCase)) return true;
            return false;
        }

        private static bool ContainsRun(GccState state, GccRunBackup run)
        {
            foreach (GccRunBackup item in state.RunEntries)
                if (string.Equals(item.Hive, run.Hive, StringComparison.OrdinalIgnoreCase) &&
                    string.Equals(item.Key, run.Key, StringComparison.OrdinalIgnoreCase) &&
                    string.Equals(item.Name, run.Name, StringComparison.OrdinalIgnoreCase)) return true;
            return false;
        }

        private static bool ContainsShortcut(GccState state, string path)
        {
            foreach (GccShortcutBackup item in state.Shortcuts)
                if (string.Equals(item.OriginalPath, path, StringComparison.OrdinalIgnoreCase)) return true;
            return false;
        }

        private static string SafeName(string value)
        {
            var sb = new StringBuilder();
            foreach (char ch in value ?? "")
            {
                if (char.IsLetterOrDigit(ch) || ch == '-' || ch == '_' || ch == '.') sb.Append(ch);
                else sb.Append('_');
            }
            if (sb.Length == 0) sb.Append("item");
            if (sb.Length > 80) sb.Length = 80;
            return sb.ToString();
        }

        #endregion

        #region Утилиты

        internal static int RunTool(string file, string arguments, out string output)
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

        internal static int RunTool(string file, string arguments)
        {
            string output;
            return RunTool(file, arguments, out output);
        }

        private static string[] SplitCsv(string line)
        {
            var fields = new List<string>();
            var sb = new StringBuilder();
            bool quoted = false;
            for (int i = 0; i < line.Length; i++)
            {
                char ch = line[i];
                if (ch == '"')
                {
                    if (quoted && i + 1 < line.Length && line[i + 1] == '"')
                    {
                        sb.Append('"');
                        i++;
                    }
                    else quoted = !quoted;
                }
                else if (ch == ',' && !quoted)
                {
                    fields.Add(sb.ToString());
                    sb.Length = 0;
                }
                else sb.Append(ch);
            }
            fields.Add(sb.ToString());
            return fields.ToArray();
        }

        internal static void SplitCommand(string command, out string exe, out string args)
        {
            command = (command ?? "").Trim();
            if (command.StartsWith("\"", StringComparison.Ordinal))
            {
                int end = command.IndexOf('"', 1);
                if (end > 0)
                {
                    exe = command.Substring(1, end - 1);
                    args = command.Substring(end + 1).Trim();
                    return;
                }
            }
            int space = command.IndexOf(' ');
            if (space > 0)
            {
                exe = command.Substring(0, space);
                args = command.Substring(space + 1).Trim();
            }
            else
            {
                exe = command;
                args = "";
            }
        }

        #endregion
    }
}
