using System;
using System.Collections.Generic;
using System.Drawing;
using System.Runtime.InteropServices;
using Microsoft.Win32.SafeHandles;

namespace GigabyteLite
{
    internal sealed class KeyboardRgb : IDisposable
    {
        public const byte EffectStatic = 1;
        public const byte EffectBreathing = 2;
        public const byte EffectWave = 3;
        public const byte EffectNeon = 4;
        public const byte EffectSunset = 5;
        public const byte EffectSunsetBreathing = 6;
        public const byte EffectSunsetNeon = 7;
        public const byte EffectCustom = 9;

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
                    if (path.IndexOf("pid_7a44", StringComparison.OrdinalIgnoreCase) < 0) continue;

                    SafeFileHandle h = CreateFile(path, GENERIC_READ | GENERIC_WRITE, FILE_SHARE_READ | FILE_SHARE_WRITE, IntPtr.Zero, OPEN_EXISTING, 0, IntPtr.Zero);
                    if (h.IsInvalid) { h.Dispose(); continue; }

                    var attr = new HIDD_ATTRIBUTES();
                    attr.Size = Marshal.SizeOf(attr);
                    if (!HidD_GetAttributes(h, ref attr) || attr.VendorID != 0x0414 || attr.ProductID != 0x7A44)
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
                LastError = Loc.T("Keyboard RGB not found (VID_0414 PID_7A44).", "Клавиатура RGB не найдена (VID_0414 PID_7A44).");
                return;
            }

            SafeFileHandle handle = CreateFile(best, GENERIC_READ | GENERIC_WRITE, FILE_SHARE_READ | FILE_SHARE_WRITE, IntPtr.Zero, OPEN_EXISTING, 0, IntPtr.Zero);
            if (handle.IsInvalid)
            {
                LastError = Loc.T("Failed to open the keyboard HID device.", "Не удалось открыть HID-устройство клавиатуры.");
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
                    LastError = Loc.T("HID SetFeature failed.", "HID SetFeature завершился ошибкой.");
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
            buf[3] = (byte)Settings.Clamp(effect, 1, 9);
            buf[4] = (byte)SpeedToByte(speedPercent);
            buf[5] = (byte)(Settings.Clamp(brightnessPercent, 0, 100) / 2);
            buf[6] = (byte)Settings.Clamp(color, 1, 8);
            buf[7] = (byte)Settings.Clamp(direction, 1, 4);
            return Send(buf);
        }

        public bool SetZones(Color left, Color center, Color right, int brightnessPercent)
        {
            byte brightness = (byte)(Settings.Clamp(brightnessPercent, 0, 100) / 2);
            bool ok = SetZone(3, left.R, left.G, left.B, brightness);
            ok &= SetZone(4, center.R, center.G, center.B, brightness);
            ok &= SetZone(5, right.R, right.G, right.B, brightness);
            return ok;
        }

        private bool SetZone(int zone, int r, int g, int b, int brightness)
        {
            var buf = new byte[9];
            buf[1] = 8;
            buf[2] = (byte)zone;
            buf[3] = (byte)Settings.Clamp(r, 0, 255);
            buf[4] = (byte)Settings.Clamp(g, 0, 255);
            buf[5] = (byte)Settings.Clamp(b, 0, 255);
            buf[6] = (byte)Settings.Clamp(brightness, 0, 50);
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
            request[2] = 2;
            byte[] resp;
            if (!Query(request, out resp)) return false;
            if (resp[1] != 0x88) return false;
            int e = resp[3];
            if (e < 1 || e > 9) return false;
            effect = e;
            brightnessPercent = Settings.Clamp(resp[5] * 2, 0, 100);
            speedPercent = Settings.Clamp((11 - resp[4]) * 10, 0, 100);
            color = resp[6] >= 1 && resp[6] <= 8 ? resp[6] : 7;
            int d = resp[7];
            direction = d >= 1 && d <= 4 ? d : 1;
            return true;
        }

        public bool ReadZone(int zone, out Color color)
        {
            color = Color.Black;
            var request = new byte[9];
            request[1] = 136;
            request[2] = (byte)zone;
            byte[] resp;
            if (!Query(request, out resp)) return false;
            if (resp[1] != 0x88) return false;
            color = Color.FromArgb(resp[3], resp[4], resp[5]);
            return true;
        }

        public bool SetOff()
        {
            return SetEffect(EffectStatic, 50, 0, 0, 1);
        }

        public bool ApplyFromSettings(Settings s)
        {
            if (!s.KeyboardRgbEnabled) return true;
            if (s.RgbEffect == EffectCustom)
            {
                if (!SetZones(
                    Color.FromArgb(s.ZoneLeftR, s.ZoneLeftG, s.ZoneLeftB),
                    Color.FromArgb(s.ZoneCenterR, s.ZoneCenterG, s.ZoneCenterB),
                    Color.FromArgb(s.ZoneRightR, s.ZoneRightG, s.ZoneRightB),
                    s.ZoneBrightness)) return false;
                return SetEffect(EffectCustom, s.RgbSpeed, s.RgbBrightness, 7, s.RgbDirection);
            }
            return SetEffect(s.RgbEffect, s.RgbSpeed, s.RgbBrightness, s.RgbColor, s.RgbDirection);
        }

        public static int SpeedToByte(int percent)
        {
            int v = 11 - Settings.Clamp(percent, 0, 100) / 10;
            return Settings.Clamp(v, 1, 11);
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
                case EffectNeon: return Loc.T("Neon", "Неон");
                case EffectSunset: return Loc.T("Sunset", "Закат");
                case EffectSunsetBreathing: return Loc.T("Sunset · breathing", "Закат · дыхание");
                case EffectSunsetNeon: return Loc.T("Sunset · neon", "Закат · неон");
                case EffectCustom: return Loc.T("Custom colors (3 zones)", "Свои цвета (3 зоны)");
            }
            return Loc.T("Unknown", "Неизвестно");
        }

        public static string ColorName(int color)
        {
            switch (color)
            {
                case 1: return Loc.T("Red", "Красный");
                case 2: return Loc.T("Green", "Зелёный");
                case 3: return Loc.T("Yellow", "Жёлтый");
                case 4: return Loc.T("Blue", "Синий");
                case 5: return Loc.T("Orange", "Оранжевый");
                case 6: return Loc.T("Purple", "Фиолетовый");
                case 7: return Loc.T("White", "Белый");
                case 8: return Loc.T("Random", "Случайный");
            }
            return "—";
        }

        public static Color ColorValue(int color)
        {
            switch (color)
            {
                case 1: return Color.FromArgb(255, 60, 60);
                case 2: return Color.FromArgb(60, 220, 100);
                case 3: return Color.FromArgb(255, 210, 60);
                case 4: return Color.FromArgb(70, 140, 255);
                case 5: return Color.FromArgb(255, 140, 40);
                case 6: return Color.FromArgb(180, 90, 255);
                case 7: return Color.FromArgb(240, 240, 240);
                case 8: return Color.FromArgb(120, 200, 220);
            }
            return Color.Gray;
        }

        public static string DirectionName(int direction)
        {
            switch (direction)
            {
                case 1: return Loc.T("Left to right", "Слева направо");
                case 2: return Loc.T("Right to left", "Справа налево");
                case 3: return Loc.T("Top to bottom", "Сверху вниз");
                case 4: return Loc.T("Bottom to top", "Снизу вверх");
            }
            return "—";
        }
    }
}
