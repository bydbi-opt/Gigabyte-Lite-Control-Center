using System;
using System.Management;

namespace GigabyteLite
{
    internal static class SystemInfo
    {
        private static string _cpuName;

        public static string CpuName
        {
            get
            {
                if (_cpuName != null) return _cpuName;
                _cpuName = ReadCpuName();
                return _cpuName;
            }
        }

        public static bool IsIntel
        {
            get { return (CpuName ?? "").IndexOf("Intel", StringComparison.OrdinalIgnoreCase) >= 0; }
        }

        public static bool IsAmd
        {
            get
            {
                string name = CpuName ?? "";
                return name.IndexOf("AMD", StringComparison.OrdinalIgnoreCase) >= 0 ||
                       name.IndexOf("Ryzen", StringComparison.OrdinalIgnoreCase) >= 0;
            }
        }

        private static string ReadCpuName()
        {
            try
            {
                using (var searcher = new ManagementObjectSearcher(
                    @"root\CIMV2", "SELECT Name FROM Win32_Processor"))
                {
                    foreach (ManagementObject obj in searcher.Get())
                    {
                        object value = obj["Name"];
                        if (value != null) return Convert.ToString(value).Trim();
                    }
                }
            }
            catch (Exception ex)
            {
                Log.Error("CPU name", ex);
            }
            return "";
        }
    }

    internal static class HardwareProbe
    {
        public static bool Result { get; private set; }
        public static string Error { get; private set; }
        public static bool Completed { get; private set; }

        public static void Run()
        {
            if (Completed) return;
            Completed = true;
            using (var wmi = new GbWmi())
            {
                string error;
                Result = wmi.Probe(out error);
                Error = error;
            }
            Log.Write(Result
                ? Loc.T("EC probe: controller responds", "Проверка EC: контроллер отвечает")
                : Loc.T("EC probe failed: ", "Проверка EC не удалась: ") + (Error ?? "timeout"));
        }
    }
}
