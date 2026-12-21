using System;
using System.IO;

namespace GigabyteLite
{
    internal static class Log
    {
        private static readonly object Sync = new object();
        private static string _path;

        public static string RootDir
        {
            get
            {
                string dir = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.CommonApplicationData), "GigabyteLite");
                try { Directory.CreateDirectory(dir); } catch { }
                return dir;
            }
        }

        public static string SettingsPath
        {
            get { return Path.Combine(RootDir, "settings.json"); }
        }

        public static string FilePath
        {
            get { return Path.Combine(RootDir, "GigabyteLite.log"); }
        }

        public static void Init()
        {
            try
            {
                _path = FilePath;
                if (File.Exists(_path) && new FileInfo(_path).Length > 2 * 1024 * 1024)
                {
                    try { File.Delete(_path + ".old"); } catch { }
                    try { File.Move(_path, _path + ".old"); } catch { }
                }
                Write(Loc.T("=== Gigabyte Lite started ", "=== Запуск Gigabyte Lite ") + AppInfo.Version + " ===");
            }
            catch { }
        }

        public static void Write(string message)
        {
            try
            {
                lock (Sync)
                {
                    if (_path == null) _path = FilePath;
                    File.AppendAllText(_path, DateTime.Now.ToString("yyyy-MM-dd HH:mm:ss.fff") + "  " + message + Environment.NewLine);
                }
            }
            catch { }
        }

        public static void Error(string message, Exception ex)
        {
            Write("ERROR: " + message + (ex == null ? "" : " | " + ex.GetType().Name + ": " + ex.Message));
        }
    }

    internal static class AppInfo
    {
        public const string Name = "Gigabyte Lite";
        public const string Version = "V0.3 BETA";
        public const string TaskName = "GigabyteLite";
    }
}
