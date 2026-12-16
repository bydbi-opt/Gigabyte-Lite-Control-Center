using System;
using System.Runtime.InteropServices;
using Microsoft.Win32.SafeHandles;

namespace GigabyteLite
{
    /// <summary>
    /// Планка подсветки под экраном (ITE, VID_0414 PID_7A43).
    /// Использует отдельный HID-интерфейс и команду 0x08 (lightbar effect).
    /// </summary>
    internal sealed class LightBarRgb : IDisposable
    {
        public const byte EffectStatic = 1;
        public const byte EffectBreathing = 2;
        public const byte EffectWave = 3;
        public const byte EffectMarquee = 5;
        public const byte EffectRipple = 6;
        public const byte EffectNeon = 8;
        public const byte EffectRainbowMarquee = 9;
        public const byte EffectRotate = 13;
        public const byte EffectCustom = 51;

        private const ushort TargetVid = 0x0414;
        private const ushort TargetPid = 0x7A43;

        private const uint GENERIC_READ = 0x80000000;
        private const uint GENERIC_WRITE = 0x40000000;
        private const uint FILE_SHARE_READ = 1;
        private const uint FILE_SHARE_WRITE = 2;
        private const uint OPEN_EXISTING = 3;

        private readonly object _sync = new object();
        private SafeFileHandle _handle;

        public string DevicePath { get; private set; }
        public string LastError { get; private set; }

        public bool IsAvailable
        {
            get
            {
                lock (_sync)
                {
                    if (_handle != null && !_handle.IsInvalid) return true;
                    OpenInternal();
                    return _handle != null && !_handle.IsInvalid;
                }
            }
        }

        #region P/Invoke

        [StructLayout(LayoutKind.Sequential)]
        private struct SP_DEVICE_INTERFACE_DATA
        {
            public uint cbSize;
            public Guid InterfaceClassGuid;
            public uint Flags;
            public IntPtr Reserved;
        }

        [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
        private struct SP_DEVICE_INTERFACE_DETAIL_DATA
        {
            public uint cbSize;
            [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 1024)]
            public string DevicePath;
        }

        [StructLayout(LayoutKind.Sequential)]
        private struct SP_DEVINFO_DATA
        {
            public uint cbSize;
            public Guid ClassGuid;
            public uint DevInst;
            public IntPtr Reserved;
        }

        [StructLayout(LayoutKind.Sequential)]
        private struct HIDD_ATTRIBUTES
        {
            public int Size;
            public ushort VendorID;
            public ushort ProductID;
            public ushort VersionNumber;
        }

        [StructLayout(LayoutKind.Sequential)]
        private struct HIDP_CAPS
        {
            public ushort Usage;
            public ushort UsagePage;
            public ushort InputReportByteLength;
            public ushort OutputReportByteLength;
            public ushort FeatureReportByteLength;
            [MarshalAs(UnmanagedType.ByValArray, SizeConst = 17)]
            public ushort[] Reserved;
            public ushort NumberLinkCollectionNodes;
            public ushort NumberInputButtonCaps;
            public ushort NumberInputValueCaps;
            public ushort NumberInputDataIndices;
            public ushort NumberOutputButtonCaps;
            public ushort NumberOutputValueCaps;
            public ushort NumberOutputDataIndices;
            public ushort NumberFeatureButtonCaps;
            public ushort NumberFeatureValueCaps;
            public ushort NumberFeatureDataIndices;
        }

        [DllImport("hid.dll")]
        private static extern void HidD_GetHidGuid(out Guid guid);
        [DllImport("hid.dll")]
        private static extern bool HidD_GetAttributes(SafeFileHandle h, ref HIDD_ATTRIBUTES attr);
        [DllImport("hid.dll")]
        private static extern bool HidD_GetPreparsedData(SafeFileHandle h, ref IntPtr data);
        [DllImport("hid.dll")]
        private static extern bool HidD_FreePreparsedData(IntPtr data);
        [DllImport("hid.dll")]
        private static extern int HidP_GetCaps(IntPtr data, ref HIDP_CAPS caps);
        [DllImport("hid.dll")]
        private static extern bool HidD_SetFeature(SafeFileHandle h, byte[] buffer, int length);
        [DllImport("hid.dll")]
        private static extern bool HidD_GetFeature(SafeFileHandle h, byte[] buffer, int length);

        [DllImport("setupapi.dll", CharSet = CharSet.Unicode, SetLastError = true)]
        private static extern IntPtr SetupDiGetClassDevs(ref Guid guid, IntPtr enumerator, IntPtr parent, uint flags);
        [DllImport("setupapi.dll", CharSet = CharSet.Unicode, SetLastError = true)]
        private static extern bool SetupDiEnumDeviceInterfaces(IntPtr devInfo, IntPtr devInfoData, ref Guid guid, uint index, ref SP_DEVICE_INTERFACE_DATA ifData);
        [DllImport("setupapi.dll", CharSet = CharSet.Unicode, SetLastError = true)]
        private static extern bool SetupDiGetDeviceInterfaceDetail(IntPtr devInfo, ref SP_DEVICE_INTERFACE_DATA ifData, ref SP_DEVICE_INTERFACE_DETAIL_DATA detail, uint detailSize, out uint requiredSize, ref SP_DEVINFO_DATA infoData);
        [DllImport("setupapi.dll", SetLastError = true)]
        private static extern bool SetupDiDestroyDeviceInfoList(IntPtr devInfo);

        [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
        private static extern SafeFileHandle CreateFile(string path, uint access, uint share, IntPtr security, uint disposition, uint flags, IntPtr template);

        #endregion

        private void OpenInternal()
        {
            CloseInternal();
            LastError = null;
            Guid hidGuid;
            HidD_GetHidGuid(out hidGuid);

            IntPtr devInfo = SetupDiGetClassDevs(ref hidGuid, IntPtr.Zero, IntPtr.Zero, 0x12);
            if (devInfo == (IntPtr)(-1)) return;

            string best = null;
            try
            {
                for (uint i = 0; ; i++)
                {
                    var ifd = new SP_DEVICE_INTERFACE_DATA();
                    ifd.cbSize = (uint)Marshal.SizeOf(ifd);
                    if (!SetupDiEnumDeviceInterfaces(devInfo, IntPtr.Zero, ref hidGuid, i, ref ifd)) break;

                    var detail = new SP_DEVICE_INTERFACE_DETAIL_DATA();
                    detail.cbSize = (uint)(IntPtr.Size == 8 ? 8 : 4 + Marshal.SystemDefaultCharSize);
                    var did = new SP_DEVINFO_DATA();
                    did.cbSize = (uint)Marshal.SizeOf(did);
                    uint required;
                    if (!SetupDiGetDeviceInterfaceDetail(devInfo, ref ifd, ref detail, 1024, out required, ref did)) continue;
                    if (detail.DevicePath == null) continue;
                    string path = detail.DevicePath;
                    if (path.IndexOf("vid_0414", StringComparison.OrdinalIgnoreCase) < 0) continue;
                    if (path.IndexOf("pid_7a43", StringComparison.OrdinalIgnoreCase) < 0) continue;

                    SafeFileHandle h = CreateFile(path, GENERIC_READ | GENERIC_WRITE, FILE_SHARE_READ | FILE_SHARE_WRITE, IntPtr.Zero, OPEN_EXISTING, 0, IntPtr.Zero);
                    if (h.IsInvalid) { h.Dispose(); continue; }

                    var attr = new HIDD_ATTRIBUTES();
                    attr.Size = Marshal.SizeOf(attr);
                    if (!HidD_GetAttributes(h, ref attr) || attr.VendorID != TargetVid || attr.ProductID != TargetPid)
                    {
                        h.Dispose();
                        continue;
                    }

                    int featureLength = 0;
                    IntPtr pp = IntPtr.Zero;
                    if (HidD_GetPreparsedData(h, ref pp))
                    {
                        var caps = new HIDP_CAPS();
                        if (HidP_GetCaps(pp, ref caps) == 0x110000) featureLength = caps.FeatureReportByteLength;
                        HidD_FreePreparsedData(pp);
                    }
                    h.Dispose();
                    if (featureLength != 9) continue;

                    if (path.IndexOf("mi_03", StringComparison.OrdinalIgnoreCase) >= 0)
                    {
                        best = path;
                        break;
                    }
                    if (best == null) best = path;
                }
            }
            finally
            {
                SetupDiDestroyDeviceInfoList(devInfo);
            }

            if (best == null)
            {
                LastError = Loc.T("Light bar not found (VID_0414 PID_7A43).", "Планка подсветки не найдена (VID_0414 PID_7A43).");
                return;
            }

            SafeFileHandle handle = CreateFile(best, GENERIC_READ | GENERIC_WRITE, FILE_SHARE_READ | FILE_SHARE_WRITE, IntPtr.Zero, OPEN_EXISTING, 0, IntPtr.Zero);
            if (handle.IsInvalid)
            {
                LastError = Loc.T("Failed to open the light bar HID device.", "Не удалось открыть HID-устройство планки подсветки.");
                handle.Dispose();
                return;
            }
            _handle = handle;
            DevicePath = best;
        }

        private static void Checksum(byte[] buf)
        {
            int sum = 0;
            for (int i = 1; i <= 7; i++) sum += buf[i];
            buf[8] = (byte)(255 - (sum & 0xFF));
        }

        private bool Send(byte[] buf)
        {
            lock (_sync)
            {
                if (_handle == null || _handle.IsInvalid) OpenInternal();
                if (_handle == null || _handle.IsInvalid) return false;
                Checksum(buf);
                if (!HidD_SetFeature(_handle, buf, 9))
                {
                    LastError = Loc.T("HID SetFeature failed (light bar).", "HID SetFeature завершился ошибкой (планка).");
                    CloseInternal();
                    return false;
                }
                return true;
            }
        }

        private bool Query(byte[] request, out byte[] response)
        {
            response = new byte[9];
            lock (_sync)
            {
                if (_handle == null || _handle.IsInvalid) OpenInternal();
                if (_handle == null || _handle.IsInvalid) return false;
                Checksum(request);
                if (!HidD_SetFeature(_handle, request, 9)) return false;
                if (!HidD_GetFeature(_handle, response, 9)) return false;
                return true;
            }
        }

        public bool SetEffect(int effect, int speedPercent, int brightnessPercent, int color, int direction)
        {
            var buf = new byte[9];
            buf[1] = 8;
            buf[2] = 0;
            buf[3] = (byte)Settings.Clamp(effect, 1, 67);
            buf[4] = (byte)SpeedToByte(speedPercent);
            buf[5] = (byte)(Settings.Clamp(brightnessPercent, 0, 100) / 2);
            buf[6] = (byte)Settings.Clamp(color, 1, 8);
            buf[7] = (byte)Settings.Clamp(direction, 1, 4);
            return Send(buf);
        }

        public static int SpeedToByte(int percent)
        {
            int v = 10 - Settings.Clamp(percent, 0, 100) / 10;
            return Settings.Clamp(v, 1, 10);
        }

        /// <summary>Команда 0x0B — отдельная полоса (модели M16/M18). Оставлена для диагностики.</summary>
        public bool SetStripEffect(int effect, int speedPercent, int brightnessPercent, int color, int direction)
        {
            var buf = new byte[9];
            buf[1] = 11;
            buf[2] = 0;
            buf[3] = (byte)Settings.Clamp(effect, 1, 67);
            buf[4] = (byte)SpeedToByte(speedPercent);
            buf[5] = (byte)(Settings.Clamp(brightnessPercent, 0, 100) / 2);
            buf[6] = (byte)Settings.Clamp(color, 1, 8);
            buf[7] = (byte)Settings.Clamp(direction, 1, 4);
            return Send(buf);
        }

        public bool SetCustomColor(int r, int g, int b)
        {
            var buf = new byte[9];
            buf[1] = 20;
            buf[2] = 0;
            buf[3] = (byte)Settings.Clamp(r, 0, 255);
            buf[4] = (byte)Settings.Clamp(g, 0, 255);
            buf[5] = (byte)Settings.Clamp(b, 0, 255);
            return Send(buf);
        }

        public bool ReadEffect(out int effect, out int speedPercent, out int brightnessPercent, out int color, out int direction)
        {
            effect = 1;
            speedPercent = 50;
            brightnessPercent = 50;
            color = 7;
            direction = 1;
            var request = new byte[9];
            request[1] = 136;
            request[2] = 0;
            byte[] resp;
            if (!Query(request, out resp)) return false;
            if (resp[1] != 0x88) return false;
            int e = resp[3];
            if (e < 1 || e > 67) return false;
            effect = e;
            brightnessPercent = Settings.Clamp(resp[5] * 2, 0, 100);
            speedPercent = Settings.Clamp((10 - resp[4]) * 10, 0, 100);
            color = resp[6] >= 1 && resp[6] <= 8 ? resp[6] : 7;
            int d = resp[7];
            direction = d >= 1 && d <= 4 ? d : 1;
            return true;
        }

        public bool SetOff()
        {
            bool a = SetEffect(EffectStatic, 50, 0, 7, 1);
            bool b = SetCustomColor(0, 0, 0);
            return a || b;
        }

        public bool ApplyFromSettings(Settings s)
        {
            if (!s.LightBarEnabled) return true;
            if (s.LightBarEffect == EffectCustom)
            {
                if (!SetCustomColor(s.LightBarCustomR, s.LightBarCustomG, s.LightBarCustomB)) return false;
                return SetEffect(EffectCustom, s.LightBarSpeed, s.LightBarBrightness, 7, 1);
            }
            return SetEffect(s.LightBarEffect, s.LightBarSpeed, s.LightBarBrightness, s.LightBarColor, 1);
        }

        public void Dispose()
        {
            lock (_sync) { CloseInternal(); }
        }

        private void CloseInternal()
        {
            try { if (_handle != null) _handle.Dispose(); } catch { }
            _handle = null;
        }

        public static string EffectName(int effect)
        {
            switch (effect)
            {
                case EffectStatic: return Loc.T("Static", "Статичная");
                case EffectBreathing: return Loc.T("Breathing", "Дыхание");
                case EffectWave: return Loc.T("Wave", "Волна");
                case 4: return Loc.T("Fade on key press", "Затухание при нажатии");
                case EffectMarquee: return Loc.T("Marquee", "Бегущая строка");
                case EffectRipple: return Loc.T("Ripple", "Пульсация");
                case 7: return Loc.T("Flash on key press", "Вспышка при нажатии");
                case EffectNeon: return Loc.T("Neon", "Неон");
                case EffectRainbowMarquee: return Loc.T("Rainbow", "Радуга");
                case 10: return Loc.T("Rain", "Дождь");
                case 11: return Loc.T("Circular marquee", "Круговая строка");
                case 12: return Loc.T("Fence", "Изгородь");
                case EffectRotate: return Loc.T("Rotate", "Вращение");
                case EffectCustom: return Loc.T("Custom color", "Свой цвет");
            }
            return Loc.T("Unknown", "Неизвестно");
        }
    }
}
