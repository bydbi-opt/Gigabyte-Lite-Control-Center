using System;
using System.IO;
using System.Runtime.InteropServices;

namespace GigabyteLite
{
    /// <summary>
    /// Управление лимитами PL1/PL2.
    ///
    /// Intel: MSR 0x610 через необязательный драйвер GIGABYTE (YccDrvv3.dll).
    /// AMD: WMI-методы SetApuParameter1/2/3 (тот же путь, что использует GCC).
    /// Если драйвер GIGABYTE не установлен, приложение не пытается обходить
    /// защиту Windows: профиль применяет вентиляторы и режим питания, а
    /// значения PL1/PL2 показывает как целевые.
    /// </summary>
    internal static class CpuPowerLimit
    {
        private const uint MsrPowerUnit = 0x606;
        private const uint MsrPackagePowerLimit = 0x610;

        private static bool _driverChecked;
        private static string _driverPath;
        private static string _lastError;

        public static string LastError { get { return _lastError; } }

        public static bool DriverAvailable
        {
            get
            {
                EnsureDriver();
                return _driverPath != null;
            }
        }

        public static bool TryRead(out int pl1, out int pl2, out int tau)
        {
            pl1 = 0;
            pl2 = 0;
            tau = 0;

            if (SystemInfo.IsAmd) return false;
            EnsureDriver();
            if (_driverPath == null) return false;

            try
            {
                ulong unitMsr;
                if (ReadMSR(MsrPowerUnit, out unitMsr) != 0) return false;
                double powerUnit = Math.Pow(0.5, (int)(unitMsr & 0xF));
                double timeUnit = Math.Pow(0.5, (int)((unitMsr >> 16) & 0xF));
                if (powerUnit <= 0) return false;

                ulong data;
                if (ReadMSR(MsrPackagePowerLimit, out data) != 0) return false;
                pl1 = (int)Math.Round((data & 0x7FFF) * powerUnit);
                pl2 = (int)Math.Round(((data >> 32) & 0x7FFF) * powerUnit);
                tau = DecodeTau(data, timeUnit);
                _lastError = null;
                return pl1 > 0 && pl2 > 0;
            }
            catch (Exception ex)
            {
                _lastError = ex.Message;
                Log.Error("PL read", ex);
                return false;
            }
        }

        public static bool TryApply(CpuLimit limit, out string error)
        {
            error = null;
            if (limit == null)
            {
                error = Loc.T("No power limit profile for this model.", "Для этой модели нет профиля лимитов мощности.");
                return false;
            }

            if (SystemInfo.IsAmd) return ApplyAmd(limit, out error);

            EnsureDriver();
            if (_driverPath == null)
            {
                error = Loc.T(
                    "PL1/PL2 are not applied: the GIGABYTE power driver (YccDrvv3) is not installed. " +
                    "Fan and Windows power mode were applied.",
                    "PL1/PL2 не применены: драйвер питания GIGABYTE (YccDrvv3) не установлен. " +
                    "Вентиляторы и режим питания Windows применены.");
                _lastError = error;
                return false;
            }

            try
            {
                ulong unitMsr;
                if (ReadMSR(MsrPowerUnit, out unitMsr) != 0)
                {
                    error = Loc.T("Failed to read the CPU power unit.", "Не удалось прочитать единицу мощности процессора.");
                    _lastError = error;
                    return false;
                }
                double powerUnit = Math.Pow(0.5, (int)(unitMsr & 0xF));
                double timeUnit = Math.Pow(0.5, (int)((unitMsr >> 16) & 0xF));
                if (powerUnit <= 0) powerUnit = 0.125;

                ulong current;
                if (ReadMSR(MsrPackagePowerLimit, out current) != 0)
                {
                    error = Loc.T("Failed to read MSR 0x610.", "Не удалось прочитать MSR 0x610.");
                    _lastError = error;
                    return false;
                }

                ulong pl1Bits = ((ulong)Math.Round(Settings.Clamp(limit.Pl1, 1, 4095) / powerUnit)) & 0x7FFF;
                ulong pl2Bits = ((ulong)Math.Round(Settings.Clamp(limit.Pl2, limit.Pl1, 4095) / powerUnit)) & 0x7FFF;
                ulong tauBits = GetTau(limit.Tau <= 0 ? 56 : limit.Tau, timeUnit);
                ulong value = (current & 0xFFFF8000FF018000UL) | pl1Bits | (pl2Bits << 32) | tauBits;

                if (WriteMSR(MsrPackagePowerLimit, ref value) != 0)
                {
                    error = Loc.T("The GIGABYTE driver rejected the PL1/PL2 command.",
                        "Драйвер GIGABYTE отклонил команду PL1/PL2.");
                    _lastError = error;
                    return false;
                }

                int read1, read2, readTau;
                if (TryRead(out read1, out read2, out readTau) &&
                    Math.Abs(read1 - limit.Pl1) <= 3 && Math.Abs(read2 - limit.Pl2) <= 3)
                {
                    _lastError = null;
                    return true;
                }

                error = Loc.T("PL1/PL2 did not change after the write.", "PL1/PL2 не изменились после записи.");
                _lastError = error;
                return false;
            }
            catch (Exception ex)
            {
                error = ex.Message;
                _lastError = error;
                Log.Error("PL apply", ex);
                return false;
            }
        }

        private static bool ApplyAmd(CpuLimit limit, out string error)
        {
            error = null;
            int fppt = limit.AmdFppt > 0 ? limit.AmdFppt : limit.Pl2;
            int sppt = limit.AmdSppt > 0 ? limit.AmdSppt : limit.Pl1;
            int spl = limit.AmdSpl > 0 ? limit.AmdSpl : limit.Pl1;
            try
            {
                using (var wmi = new GbWmi())
                {
                    string connectError;
                    if (!wmi.TryConnect(out connectError))
                    {
                        error = connectError;
                        return false;
                    }
                    wmi.Set("SetApuParameter1", fppt);
                    wmi.Set("SetApuParameter2", sppt);
                    wmi.Set("SetApuParameter3", spl);
                }
                _lastError = null;
                return true;
            }
            catch (Exception ex)
            {
                error = ex.Message;
                _lastError = error;
                Log.Error("AMD PL apply", ex);
                return false;
            }
        }

        private static ulong GetTau(double tau, double unit)
        {
            if (tau <= 0) tau = 56;
            ulong multiplier = 0;
            double factor = 0;
            int value = (int)tau;
            if ((value & (value - 1)) == 0)
            {
                multiplier = 0;
                factor = 0;
            }
            else if (value % 5 == 0)
            {
                multiplier = 32;
                factor = 1;
            }
            else if (value % 3 == 0)
            {
                multiplier = 64;
                factor = 2;
            }
            else if (value % 7 == 0)
            {
                multiplier = 96;
                factor = 3;
            }
            ulong exponent = (ulong)Math.Log(tau / unit / (1.0 + 0.25 * factor), 2.0) & 0x7F;
            return (multiplier | exponent) << 17;
        }

        private static int DecodeTau(ulong data, double unit)
        {
            int multiplier = (int)((data >> 17) & 0x60) >> 5;
            int exponent = (int)((data >> 17) & 0x7F);
            double value = unit * (1.0 + 0.25 * multiplier) * Math.Pow(2, exponent);
            if (value < 1 || value > 300) return 56;
            return (int)Math.Round(value);
        }

        private static void EnsureDriver()
        {
            if (_driverChecked) return;
            _driverChecked = true;

            string[] candidates =
            {
                Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "YccDrvv3.dll"),
                Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "powerdrv", "YccDrvv3.dll"),
                Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles),
                    "GIGABYTE", "Control Center", "YccDrvv3.dll"),
                Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ProgramFilesX86),
                    "GIGABYTE", "Control Center", "YccDrvv3.dll")
            };

            foreach (string candidate in candidates)
            {
                if (File.Exists(candidate))
                {
                    try
                    {
                        // Загружаем по полному пути; дальше DllImport находит
                        // уже загруженный модуль по имени.
                        LoadLibrary(candidate);
                        _driverPath = candidate;
                        return;
                    }
                    catch (Exception ex)
                    {
                        Log.Error("Power driver load", ex);
                    }
                }
            }
        }

        [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
        private static extern IntPtr LoadLibrary(string fileName);

        [DllImport("YccDrvv3.dll", CharSet = CharSet.Ansi)]
        private static extern uint ReadMSR(uint index, out ulong data);

        [DllImport("YccDrvv3.dll", CharSet = CharSet.Ansi)]
        private static extern uint WriteMSR(uint index, ref ulong data);
    }
}
