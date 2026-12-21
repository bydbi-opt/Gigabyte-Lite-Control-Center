using System;
using System.Runtime.InteropServices;

namespace GigabyteLite
{
    /// <summary>
    /// Прямое чтение температуры дискретной видеокарты через NVIDIA Management
    /// Library (nvml.dll из установленного драйвера NVIDIA). Используется только
    /// как резерв, когда датчик EC/WMI getGpuTemp1 недоступен (например, вернул 0
    /// после выхода из игры), потому что NVML не зависит от кэша датчика EC.
    /// </summary>
    internal static class NvidiaTemperature
    {
        private const int NvmlSuccess = 0;
        private const int NvmlTemperatureGpu = 0;
        private const int RetrySeconds = 30;

        private static readonly object Sync = new object();
        private static bool _initialized;
        private static IntPtr _device = IntPtr.Zero;
        private static DateTime _nextInitUtc = DateTime.MinValue;

        [DllImport("nvml.dll", CallingConvention = CallingConvention.Cdecl)]
        private static extern int nvmlInit_v2();

        [DllImport("nvml.dll", CallingConvention = CallingConvention.Cdecl)]
        private static extern int nvmlShutdown();

        [DllImport("nvml.dll", CallingConvention = CallingConvention.Cdecl)]
        private static extern int nvmlDeviceGetCount_v2(out uint count);

        [DllImport("nvml.dll", CallingConvention = CallingConvention.Cdecl)]
        private static extern int nvmlDeviceGetHandleByIndex_v2(uint index, out IntPtr device);

        [DllImport("nvml.dll", CallingConvention = CallingConvention.Cdecl)]
        private static extern int nvmlDeviceGetTemperature(IntPtr device, int sensorType, out uint temperature);

        public static bool TryGetTemperature(out int celsius)
        {
            celsius = -1;
            lock (Sync)
            {
                for (int attempt = 0; attempt < 2; attempt++)
                {
                    if (!EnsureInitialized()) return false;
                    if (TryReadOnce(out celsius)) return true;
                    ResetAll();
                    if (attempt == 0)
                    {
                        // Драйвер мог быть перезапущен (например, после выхода из игры) —
                        // пробуем инициализировать NVML заново прямо сейчас.
                        _nextInitUtc = DateTime.MinValue;
                    }
                }
                _nextInitUtc = DateTime.UtcNow.AddSeconds(RetrySeconds);
                return false;
            }
        }

        private static bool EnsureInitialized()
        {
            if (_initialized) return true;
            if (DateTime.UtcNow < _nextInitUtc) return false;
            try
            {
                if (nvmlInit_v2() != NvmlSuccess)
                {
                    _nextInitUtc = DateTime.UtcNow.AddSeconds(RetrySeconds);
                    return false;
                }
                _initialized = true;
                return true;
            }
            catch (DllNotFoundException) { PostponeInit(); return false; }
            catch (BadImageFormatException) { PostponeInit(); return false; }
            catch (EntryPointNotFoundException) { PostponeInit(); return false; }
            catch (Exception ex)
            {
                Log.Error("NVML init", ex);
                PostponeInit();
                return false;
            }
        }

        private static void PostponeInit()
        {
            _nextInitUtc = DateTime.UtcNow.AddSeconds(RetrySeconds);
        }

        private static bool TryReadOnce(out int celsius)
        {
            celsius = -1;
            try
            {
                if (_device != IntPtr.Zero)
                    return TryReadDevice(_device, out celsius);

                uint count;
                if (nvmlDeviceGetCount_v2(out count) != NvmlSuccess || count == 0) return false;
                for (uint i = 0; i < count; i++)
                {
                    IntPtr handle;
                    if (nvmlDeviceGetHandleByIndex_v2(i, out handle) != NvmlSuccess || handle == IntPtr.Zero)
                        continue;
                    int value;
                    if (TryReadDevice(handle, out value))
                    {
                        _device = handle;
                        celsius = value;
                        return true;
                    }
                }
                return false;
            }
            catch (Exception ex)
            {
                Log.Error("NVML read", ex);
                return false;
            }
        }

        private static bool TryReadDevice(IntPtr device, out int celsius)
        {
            celsius = -1;
            uint raw;
            if (nvmlDeviceGetTemperature(device, NvmlTemperatureGpu, out raw) != NvmlSuccess)
                return false;
            if (!HardwareManager.IsValidTemperature((int)raw)) return false;
            celsius = (int)raw;
            return true;
        }

        private static void ResetAll()
        {
            if (_initialized)
            {
                try { nvmlShutdown(); } catch { }
            }
            _initialized = false;
            _device = IntPtr.Zero;
        }

        public static void Shutdown()
        {
            lock (Sync)
            {
                ResetAll();
                _nextInitUtc = DateTime.MinValue;
            }
        }
    }

    /// <summary>
    /// Читает температуру GPU для телеметрии и независимого регулятора
    /// вентиляторов. Основной источник — датчик EC/WMI getGpuTemp1; значения 0 и
    /// вне диапазона считаются недоступными. Если датчик EC «залип» на нуле
    /// (наблюдалось после выхода из игры до перезагрузки), читатель переходит на
    /// резерв NVIDIA NVML и периодически переподключает WMI, чтобы основной
    /// датчик восстановился без перезагрузки Windows.
    /// </summary>
    internal sealed class GpuTemperatureReader
    {
        private const int ReconnectAfterFailures = 2;
        private static readonly TimeSpan ReconnectCooldown = TimeSpan.FromSeconds(15);

        private enum Source
        {
            Unknown,
            Ec,
            Nvml,
            None
        }

        private readonly GbWmi _wmi;
        private readonly object _sync = new object();
        private int _primaryFailures;
        private DateTime _lastReconnectUtc = DateTime.MinValue;
        private Source _lastSource = Source.Unknown;

        public GpuTemperatureReader(GbWmi wmi)
        {
            _wmi = wmi;
        }

        public bool TryRead(out int temperature, bool allowReconnect)
        {
            temperature = -1;
            lock (_sync)
            {
                int raw;
                bool primaryRead = _wmi.TryGetIntQuiet("getGpuTemp1", out raw);
                bool primaryOk = primaryRead && HardwareManager.IsValidTemperature(raw);

                if (!primaryOk)
                {
                    _primaryFailures++;
                    if (allowReconnect && _primaryFailures >= ReconnectAfterFailures &&
                        DateTime.UtcNow - _lastReconnectUtc >= ReconnectCooldown)
                    {
                        _lastReconnectUtc = DateTime.UtcNow;
                        string error;
                        if (_wmi.TryConnect(out error))
                        {
                            int retry;
                            if (_wmi.TryGetIntQuiet("getGpuTemp1", out retry) &&
                                HardwareManager.IsValidTemperature(retry))
                            {
                                raw = retry;
                                primaryRead = true;
                                primaryOk = true;
                            }
                        }
                    }
                }

                if (primaryOk)
                {
                    _primaryFailures = 0;
                    NoteSource(Source.Ec, primaryRead, raw, -1);
                    temperature = raw;
                    return true;
                }

                int fallback;
                if (NvidiaTemperature.TryGetTemperature(out fallback) &&
                    HardwareManager.IsValidTemperature(fallback))
                {
                    NoteSource(Source.Nvml, primaryRead, raw, fallback);
                    temperature = fallback;
                    return true;
                }

                NoteSource(Source.None, primaryRead, raw, -1);
                return false;
            }
        }

        private void NoteSource(Source source, bool primaryRead, int raw, int fallbackTemp)
        {
            if (source == _lastSource) return;
            Source previous = _lastSource;
            _lastSource = source;

            string primaryText = primaryRead
                ? raw.ToString()
                : Loc.T("read error", "ошибка чтения");

            if (source == Source.Nvml)
            {
                string fallbackText = " (" + fallbackTemp + " °C)";
                if (previous == Source.Ec || previous == Source.Unknown)
                {
                    Log.Write(Loc.T(
                        "GPU temperature: getGpuTemp1 " + (primaryRead ? "returned " + primaryText : primaryText) + "; using NVIDIA NVML fallback" + fallbackText + ".",
                        "Температура GPU: getGpuTemp1 " + (primaryRead ? "вернул " + primaryText : primaryText) + "; используется резерв NVIDIA NVML" + fallbackText + "."));
                }
                else
                {
                    Log.Write(Loc.T(
                        "GPU temperature: using NVIDIA NVML fallback" + fallbackText + ".",
                        "Температура GPU: используется резерв NVIDIA NVML" + fallbackText + "."));
                }
            }
            else if (source == Source.Ec)
            {
                if (previous != Source.Unknown)
                {
                    Log.Write(Loc.T(
                        "GPU temperature: EC sensor recovered (" + raw + " °C).",
                        "Температура GPU: датчик EC снова доступен (" + raw + " °C)."));
                }
            }
            else if (source == Source.None)
            {
                Log.Write(Loc.T(
                    "GPU temperature: getGpuTemp1 " + (primaryRead ? "returned " + primaryText : primaryText) +
                        " and NVIDIA fallback is unavailable; GPU fan runs at 100% for safety.",
                    "Температура GPU: getGpuTemp1 " + (primaryRead ? "вернул " + primaryText : primaryText) +
                        ", резерв NVIDIA недоступен; вентилятор GPU работает на 100% для безопасности."));
            }
        }
    }
}
