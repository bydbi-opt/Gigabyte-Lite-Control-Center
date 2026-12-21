using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Management;
using System.Runtime.InteropServices;
using System.Text;

namespace GigabyteLite
{
    internal enum DiskHealthLevel
    {
        Unknown = 0,
        Good = 1,
        Warning = 2,
        Critical = 3
    }

    /// <summary>128-битный счётчик NVMe SMART (младшие 64 бита — основное значение).</summary>
    internal struct WideCounter
    {
        public ulong Low;
        public ulong High;

        public bool IsZero { get { return Low == 0 && High == 0; } }

        public double ToDouble()
        {
            if (High == 0) return Low;
            return Low + High * 18446744073709551616.0;
        }
    }

    internal sealed class DiskSmartInfo
    {
        public bool Available;
        public byte CriticalWarning;
        public int TemperatureC = -1;
        public int Sensor1C = -1;
        public int Sensor2C = -1;
        public int AvailableSpare = -1;
        public int AvailableSpareThreshold = -1;
        public int PercentageUsed = -1;
        public WideCounter DataUnitsRead;
        public WideCounter DataUnitsWritten;
        public WideCounter HostReadCommands;
        public WideCounter HostWriteCommands;
        public WideCounter ControllerBusyMinutes;
        public WideCounter PowerCycles;
        public WideCounter PowerOnHours;
        public WideCounter UnsafeShutdowns;
        public WideCounter MediaErrors;
        public WideCounter ErrorLogEntries;
        public uint WarningTempMinutes;
        public uint CriticalTempMinutes;

        /// <summary>Каждый Data Unit по спецификации NVMe — 1000 × 512 байт.</summary>
        public double DataReadBytes { get { return DataUnitsRead.ToDouble() * 512000.0; } }
        public double DataWrittenBytes { get { return DataUnitsWritten.ToDouble() * 512000.0; } }
    }

    internal sealed class DiskPerfInfo
    {
        public bool Available;
        public double ReadBytesPerSec;
        public double WriteBytesPerSec;
        public double BusyPercent;
        public double QueueLength;
        public double TransfersPerSec;
    }

    internal sealed class VolumeInfo
    {
        public string Root = "";
        public string Letter = "";
        public string Label = "";
        public string FileSystem = "";
        public long TotalBytes;
        public long FreeBytes;
        public int DiskIndex = -1;

        public long UsedBytes { get { return Math.Max(0, TotalBytes - FreeBytes); } }

        public double UsedPercent
        {
            get { return TotalBytes > 0 ? UsedBytes * 100.0 / TotalBytes : 0; }
        }
    }

    internal sealed class DiskInfo
    {
        public int Index;
        public string Model = "";
        public string Serial = "";
        public string Firmware = "";
        public string BusType = "";
        public string WindowsStatus = "";
        public string PnpDeviceId = "";
        public long SizeBytes;
        public bool NativeDescriptorOk;
        public bool IsNvme;
        public bool PredictChecked;
        public bool PredictFailure;
        public DiskSmartInfo Smart = new DiskSmartInfo();
        public DiskPerfInfo Perf = new DiskPerfInfo();
        public readonly List<VolumeInfo> Volumes = new List<VolumeInfo>();

        public string DisplayName
        {
            get { return string.IsNullOrEmpty(Model) ? "Disk " + Index : Model; }
        }

        public DiskHealthLevel HealthLevel
        {
            get
            {
                if (Smart != null && Smart.Available)
                {
                    if (Smart.CriticalWarning != 0) return DiskHealthLevel.Critical;
                    if (Smart.AvailableSpare >= 0 && Smart.AvailableSpareThreshold > 0 &&
                        Smart.AvailableSpare <= Smart.AvailableSpareThreshold)
                        return DiskHealthLevel.Warning;
                    if (!Smart.MediaErrors.IsZero) return DiskHealthLevel.Warning;
                    if (Smart.PercentageUsed >= 95) return DiskHealthLevel.Warning;
                    return DiskHealthLevel.Good;
                }
                if (PredictFailure) return DiskHealthLevel.Critical;
                string status = (WindowsStatus ?? "").Trim();
                if (status.Length > 0)
                {
                    return string.Equals(status, "OK", StringComparison.OrdinalIgnoreCase)
                        ? DiskHealthLevel.Good
                        : DiskHealthLevel.Warning;
                }
                return DiskHealthLevel.Unknown;
            }
        }
    }

    internal sealed class DiskSnapshot
    {
        public DateTime Time;
        public readonly List<DiskInfo> Disks = new List<DiskInfo>();
        public readonly List<VolumeInfo> UnassignedVolumes = new List<VolumeInfo>();
        public readonly List<string> Errors = new List<string>();
    }

    /// <summary>
    /// Read-only сбор данных о накопителях: дескриптор устройства и журнал
    /// NVMe SMART / Health через IOCTL_STORAGE_QUERY_PROPERTY, тома через
    /// DriveInfo + IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS, нагрузка через WMI
    /// Win32_PerfFormattedData_PerfDisk_PhysicalDisk. Никаких команд записи
    /// в накопитель не выполняется.
    /// </summary>
    internal static class DiskReader
    {
        private const uint IoctlStorageQueryProperty = 0x002D1400;
        private const uint IoctlStoragePredictFailure = 0x002D0440;
        private const uint IoctlVolumeGetDiskExtents = 0x00560000;
        private const uint FileShareRead = 1;
        private const uint FileShareWrite = 2;
        private const uint OpenExisting = 3;
        private static readonly IntPtr InvalidHandle = new IntPtr(-1);

        [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
        private static extern IntPtr CreateFileW(string lpFileName, uint dwDesiredAccess, uint dwShareMode,
            IntPtr lpSecurityAttributes, uint dwCreationDisposition, uint dwFlagsAndAttributes, IntPtr hTemplateFile);

        [DllImport("kernel32.dll", SetLastError = true, EntryPoint = "DeviceIoControl")]
        private static extern bool DeviceIoControlBuffers(IntPtr hDevice, uint dwIoControlCode,
            byte[] lpInBuffer, int nInBufferSize, byte[] lpOutBuffer, int nOutBufferSize,
            out int lpBytesReturned, IntPtr lpOverlapped);

        [DllImport("kernel32.dll", SetLastError = true, EntryPoint = "DeviceIoControl")]
        private static extern bool DeviceIoControlNone(IntPtr hDevice, uint dwIoControlCode,
            IntPtr lpInBuffer, int nInBufferSize, byte[] lpOutBuffer, int nOutBufferSize,
            out int lpBytesReturned, IntPtr lpOverlapped);

        [DllImport("kernel32.dll", SetLastError = true)]
        private static extern bool CloseHandle(IntPtr hObject);

        private sealed class StorageDescriptor
        {
            public int BusType;
            public string BusTypeName = "";
            public bool Removable;
            public string Model = "";
            public string Serial = "";
            public string Revision = "";
        }

        private sealed class WmiDisk
        {
            public string Model = "";
            public string Serial = "";
            public string Firmware = "";
            public string InterfaceType = "";
            public long Size;
            public string Status = "";
            public string PnpDeviceId = "";
        }

        public static DiskSnapshot Read()
        {
            var snapshot = new DiskSnapshot();
            snapshot.Time = DateTime.Now;

            Dictionary<int, WmiDisk> wmiDisks = null;
            try { wmiDisks = ReadWmiDisks(); }
            catch (Exception ex) { snapshot.Errors.Add("Win32_DiskDrive: " + ex.Message); }

            var disks = new Dictionary<int, DiskInfo>();
            for (int index = 0; index < 16; index++)
            {
                string path = @"\\.\PhysicalDrive" + index;
                IntPtr handle = CreateFileW(path, 0, FileShareRead | FileShareWrite, IntPtr.Zero, OpenExisting, 0, IntPtr.Zero);
                if (handle == InvalidHandle) continue;
                try
                {
                    var disk = new DiskInfo();
                    disk.Index = index;
                    StorageDescriptor descriptor;
                    if (TryReadDescriptor(handle, out descriptor))
                    {
                        disk.NativeDescriptorOk = true;
                        disk.Model = descriptor.Model;
                        disk.Serial = descriptor.Serial;
                        disk.Firmware = descriptor.Revision;
                        disk.BusType = descriptor.BusTypeName;
                        disk.IsNvme = descriptor.BusType == 17;
                    }
                    DiskSmartInfo smart = TryReadNvmeSmart(handle);
                    if (smart != null)
                    {
                        disk.Smart = smart;
                        disk.IsNvme = true;
                        if (string.IsNullOrEmpty(disk.BusType)) disk.BusType = "NVMe";
                    }
                    else if (!disk.IsNvme)
                    {
                        bool? predict = TryReadPredictFailure(handle);
                        if (predict.HasValue)
                        {
                            disk.PredictChecked = true;
                            disk.PredictFailure = predict.Value;
                        }
                    }
                    disks[index] = disk;
                }
                catch (Exception ex)
                {
                    snapshot.Errors.Add("PhysicalDrive" + index + ": " + ex.Message);
                }
                finally
                {
                    CloseHandle(handle);
                }
            }

            if (wmiDisks != null)
            {
                foreach (KeyValuePair<int, WmiDisk> pair in wmiDisks)
                {
                    DiskInfo disk;
                    if (!disks.TryGetValue(pair.Key, out disk))
                    {
                        disk = new DiskInfo();
                        disk.Index = pair.Key;
                        disks[pair.Key] = disk;
                    }
                    WmiDisk w = pair.Value;
                    if (string.IsNullOrEmpty(disk.Model)) disk.Model = w.Model;
                    if (string.IsNullOrEmpty(disk.Serial)) disk.Serial = w.Serial;
                    if (string.IsNullOrEmpty(disk.Firmware)) disk.Firmware = w.Firmware;
                    if (string.IsNullOrEmpty(disk.BusType)) disk.BusType = w.InterfaceType;
                    if (disk.SizeBytes <= 0) disk.SizeBytes = w.Size;
                    disk.WindowsStatus = w.Status;
                    disk.PnpDeviceId = w.PnpDeviceId;
                }
            }

            snapshot.Disks.AddRange(disks.Values);
            snapshot.Disks.Sort(delegate(DiskInfo a, DiskInfo b) { return a.Index.CompareTo(b.Index); });

            try { ReadVolumes(snapshot); }
            catch (Exception ex) { snapshot.Errors.Add("Volumes: " + ex.Message); }

            try
            {
                Dictionary<int, DiskPerfInfo> perf = ReadPerformance();
                foreach (DiskInfo disk in snapshot.Disks)
                {
                    DiskPerfInfo p;
                    if (perf.TryGetValue(disk.Index, out p)) disk.Perf = p;
                }
            }
            catch (Exception ex)
            {
                snapshot.Errors.Add("Performance: " + ex.Message);
            }

            return snapshot;
        }

        /// <summary>Только текущая нагрузка на физические диски (WMI).</summary>
        public static Dictionary<int, DiskPerfInfo> ReadPerformance()
        {
            var result = new Dictionary<int, DiskPerfInfo>();
            try
            {
                using (var searcher = new ManagementObjectSearcher("root\\CIMV2",
                    "SELECT Name, DiskReadBytesPersec, DiskWriteBytesPersec, PercentDiskTime, CurrentDiskQueueLength, DiskTransfersPersec " +
                    "FROM Win32_PerfFormattedData_PerfDisk_PhysicalDisk"))
                using (ManagementObjectCollection items = searcher.Get())
                {
                    foreach (ManagementObject mo in items)
                    {
                        try
                        {
                            string name = Convert.ToString(mo["Name"], CultureInfo.InvariantCulture);
                            if (string.IsNullOrEmpty(name)) continue;
                            string trimmed = name.Trim();
                            int space = trimmed.IndexOf(' ');
                            string first = space < 0 ? trimmed : trimmed.Substring(0, space);
                            int index;
                            if (!int.TryParse(first, NumberStyles.Integer, CultureInfo.InvariantCulture, out index)) continue;
                            var info = new DiskPerfInfo();
                            info.Available = true;
                            info.ReadBytesPerSec = ToDouble(mo["DiskReadBytesPersec"]);
                            info.WriteBytesPerSec = ToDouble(mo["DiskWriteBytesPersec"]);
                            info.BusyPercent = ToDouble(mo["PercentDiskTime"]);
                            info.QueueLength = ToDouble(mo["CurrentDiskQueueLength"]);
                            info.TransfersPerSec = ToDouble(mo["DiskTransfersPersec"]);
                            result[index] = info;
                        }
                        catch { }
                        finally { try { mo.Dispose(); } catch { } }
                    }
                }
            }
            catch { }
            return result;
        }

        private static Dictionary<int, WmiDisk> ReadWmiDisks()
        {
            var result = new Dictionary<int, WmiDisk>();
            using (var searcher = new ManagementObjectSearcher("root\\CIMV2",
                "SELECT Index, Model, SerialNumber, FirmwareRevision, Size, InterfaceType, Status, PNPDeviceID FROM Win32_DiskDrive"))
            using (ManagementObjectCollection items = searcher.Get())
            {
                foreach (ManagementObject mo in items)
                {
                    try
                    {
                        object idx = mo["Index"];
                        if (idx == null) continue;
                        int index = Convert.ToInt32(idx, CultureInfo.InvariantCulture);
                        var d = new WmiDisk();
                        d.Model = Clean(Convert.ToString(mo["Model"], CultureInfo.InvariantCulture));
                        d.Serial = CleanSerial(Convert.ToString(mo["SerialNumber"], CultureInfo.InvariantCulture));
                        d.Firmware = Clean(Convert.ToString(mo["FirmwareRevision"], CultureInfo.InvariantCulture));
                        d.InterfaceType = Clean(Convert.ToString(mo["InterfaceType"], CultureInfo.InvariantCulture));
                        d.Size = ToInt64(mo["Size"]);
                        d.Status = Clean(Convert.ToString(mo["Status"], CultureInfo.InvariantCulture));
                        d.PnpDeviceId = Clean(Convert.ToString(mo["PNPDeviceID"], CultureInfo.InvariantCulture));
                        result[index] = d;
                    }
                    catch { }
                    finally { try { mo.Dispose(); } catch { } }
                }
            }
            return result;
        }

        private static bool TryReadDescriptor(IntPtr handle, out StorageDescriptor descriptor)
        {
            descriptor = null;
            byte[] input = new byte[12];
            WriteU32(input, 0, 0); // StorageDeviceProperty
            WriteU32(input, 4, 0); // PropertyStandardQuery
            byte[] output = new byte[1024];
            int ret;
            if (!DeviceIoControlBuffers(handle, IoctlStorageQueryProperty, input, input.Length,
                    output, output.Length, out ret, IntPtr.Zero))
                return false;
            if (ret < 36) return false;

            int vendorOff = BitConverter.ToInt32(output, 12);
            int productOff = BitConverter.ToInt32(output, 16);
            int revOff = BitConverter.ToInt32(output, 20);
            int serialOff = BitConverter.ToInt32(output, 24);
            int busType = BitConverter.ToInt32(output, 28);

            string vendor = ReadAnsi(output, ret, vendorOff);
            string product = ReadAnsi(output, ret, productOff);
            string revision = ReadAnsi(output, ret, revOff);
            string serial = CleanSerial(ReadAnsi(output, ret, serialOff));

            string model = product;
            if (model.Length == 0) model = vendor;
            else if (vendor.Length > 0 && !string.Equals(vendor, "ATA", StringComparison.OrdinalIgnoreCase) &&
                     !model.StartsWith(vendor, StringComparison.OrdinalIgnoreCase))
                model = vendor + " " + model;

            descriptor = new StorageDescriptor();
            descriptor.BusType = busType;
            descriptor.BusTypeName = BusTypeName(busType);
            descriptor.Removable = output[10] != 0;
            descriptor.Model = Clean(model);
            descriptor.Serial = serial;
            descriptor.Revision = Clean(revision);
            return true;
        }

        private static DiskSmartInfo TryReadNvmeSmart(IntPtr handle)
        {
            // STORAGE_PROPERTY_QUERY (8 байт) + STORAGE_PROTOCOL_SPECIFIC_DATA (40 байт).
            byte[] input = new byte[48];
            WriteU32(input, 0, 50); // StorageDeviceProtocolSpecificProperty
            WriteU32(input, 4, 0);  // PropertyStandardQuery
            const int p = 8;
            WriteU32(input, p + 0, 3);   // ProtocolTypeNvme
            WriteU32(input, p + 4, 2);   // NVMeDataTypeLogPage
            WriteU32(input, p + 8, 2);   // Log Page 0x02: SMART / Health Information
            WriteU32(input, p + 12, 0);  // subvalue
            WriteU32(input, p + 16, 40); // ProtocolDataOffset (от начала дескриптора на смещении 8)
            WriteU32(input, p + 20, 512);
            byte[] output = new byte[4096];
            int ret;
            if (!DeviceIoControlBuffers(handle, IoctlStorageQueryProperty, input, input.Length,
                    output, output.Length, out ret, IntPtr.Zero))
                return null;
            if (ret < 48 + 512) return null;

            int protocolOffset = BitConverter.ToInt32(output, 24);
            int dataStart = 8 + protocolOffset;
            if (dataStart < 8 || dataStart + 512 > ret || dataStart + 512 > output.Length)
                dataStart = 48;
            if (dataStart + 512 > ret) return null;

            var smart = new DiskSmartInfo();
            smart.Available = true;
            smart.CriticalWarning = output[dataStart + 0];
            smart.TemperatureC = KelvinToCelsius(output[dataStart + 1] | (output[dataStart + 2] << 8));
            smart.AvailableSpare = output[dataStart + 3];
            smart.AvailableSpareThreshold = output[dataStart + 4];
            smart.PercentageUsed = output[dataStart + 5];
            smart.DataUnitsRead = ReadWide(output, dataStart + 32);
            smart.DataUnitsWritten = ReadWide(output, dataStart + 48);
            smart.HostReadCommands = ReadWide(output, dataStart + 64);
            smart.HostWriteCommands = ReadWide(output, dataStart + 80);
            smart.ControllerBusyMinutes = ReadWide(output, dataStart + 96);
            smart.PowerCycles = ReadWide(output, dataStart + 112);
            smart.PowerOnHours = ReadWide(output, dataStart + 128);
            smart.UnsafeShutdowns = ReadWide(output, dataStart + 144);
            smart.MediaErrors = ReadWide(output, dataStart + 160);
            smart.ErrorLogEntries = ReadWide(output, dataStart + 176);
            smart.WarningTempMinutes = ReadU32(output, dataStart + 192);
            smart.CriticalTempMinutes = ReadU32(output, dataStart + 196);
            smart.Sensor1C = KelvinToCelsius(output[dataStart + 200] | (output[dataStart + 201] << 8));
            smart.Sensor2C = KelvinToCelsius(output[dataStart + 202] | (output[dataStart + 203] << 8));

            // Защита от случая, когда вместо журнала SMART вернулись не те данные.
            if (smart.CriticalWarning > 0x3F && smart.PercentageUsed > 100) return null;
            return smart;
        }

        private static bool? TryReadPredictFailure(IntPtr handle)
        {
            byte[] output = new byte[528];
            int ret;
            if (!DeviceIoControlNone(handle, IoctlStoragePredictFailure, IntPtr.Zero, 0,
                    output, output.Length, out ret, IntPtr.Zero))
                return null;
            if (ret < 4) return null;
            return BitConverter.ToUInt32(output, 0) != 0;
        }

        private static void ReadVolumes(DiskSnapshot snapshot)
        {
            var volumes = new List<VolumeInfo>();
            DriveInfo[] drives;
            try { drives = DriveInfo.GetDrives(); }
            catch { drives = new DriveInfo[0]; }

            foreach (DriveInfo drive in drives)
            {
                try
                {
                    if (drive.DriveType != DriveType.Fixed && drive.DriveType != DriveType.Removable) continue;
                    if (!drive.IsReady) continue;
                    long total;
                    long free;
                    try
                    {
                        total = drive.TotalSize;
                        free = drive.TotalFreeSpace;
                    }
                    catch { continue; }
                    if (total <= 0) continue;

                    var volume = new VolumeInfo();
                    volume.Root = drive.RootDirectory.FullName;
                    volume.Letter = drive.Name.TrimEnd('\\');
                    try { volume.Label = Clean(drive.VolumeLabel); } catch { }
                    try { volume.FileSystem = Clean(drive.DriveFormat); } catch { }
                    volume.TotalBytes = total;
                    volume.FreeBytes = Math.Max(0, free);
                    volume.DiskIndex = TryGetVolumeDiskIndex(volume.Letter);
                    volumes.Add(volume);
                }
                catch { }
            }

            foreach (VolumeInfo volume in volumes)
            {
                DiskInfo target = null;
                if (volume.DiskIndex >= 0)
                {
                    foreach (DiskInfo disk in snapshot.Disks)
                    {
                        if (disk.Index == volume.DiskIndex)
                        {
                            target = disk;
                            break;
                        }
                    }
                }
                if (target == null && snapshot.Disks.Count == 1) target = snapshot.Disks[0];
                if (target != null) target.Volumes.Add(volume);
                else snapshot.UnassignedVolumes.Add(volume);
            }

            Comparison<VolumeInfo> byLetter = delegate(VolumeInfo a, VolumeInfo b)
            {
                return string.CompareOrdinal(a.Letter, b.Letter);
            };
            foreach (DiskInfo disk in snapshot.Disks) disk.Volumes.Sort(byLetter);
            snapshot.UnassignedVolumes.Sort(byLetter);
        }

        private static int TryGetVolumeDiskIndex(string letter)
        {
            if (string.IsNullOrEmpty(letter)) return -1;
            IntPtr handle = CreateFileW(@"\\.\" + letter, 0, FileShareRead | FileShareWrite,
                IntPtr.Zero, OpenExisting, 0, IntPtr.Zero);
            if (handle == InvalidHandle) return -1;
            try
            {
                byte[] output = new byte[1024];
                int ret;
                if (!DeviceIoControlNone(handle, IoctlVolumeGetDiskExtents, IntPtr.Zero, 0,
                        output, output.Length, out ret, IntPtr.Zero))
                    return -1;
                if (ret < 8 + 24) return -1;
                int count = BitConverter.ToInt32(output, 0);
                if (count <= 0) return -1;
                return BitConverter.ToInt32(output, 8);
            }
            catch { return -1; }
            finally { CloseHandle(handle); }
        }

        private static string ReadAnsi(byte[] buffer, int length, int offset)
        {
            int limit = Math.Min(length, buffer.Length);
            if (offset <= 0 || offset >= limit) return "";
            int end = offset;
            while (end < limit && buffer[end] != 0) end++;
            if (end <= offset) return "";
            return Encoding.ASCII.GetString(buffer, offset, end - offset).Trim();
        }

        private static string BusTypeName(int busType)
        {
            switch (busType)
            {
                case 1: return "SCSI";
                case 2: return "ATAPI";
                case 3: return "ATA";
                case 4: return "IEEE 1394";
                case 6: return "Fibre Channel";
                case 7: return "USB";
                case 8: return "RAID";
                case 9: return "iSCSI";
                case 10: return "SAS";
                case 11: return "SATA";
                case 12: return "SD";
                case 13: return "MMC";
                case 14: return "Virtual";
                case 15: return "File-backed Virtual";
                case 16: return "Storage Spaces";
                case 17: return "NVMe";
                case 18: return "SCM";
                case 19: return "UFS";
                default: return busType > 0 ? "Bus " + busType : "";
            }
        }

        private static int KelvinToCelsius(int kelvin)
        {
            if (kelvin < 200 || kelvin > 450) return -1;
            return kelvin - 273;
        }

        private static WideCounter ReadWide(byte[] buffer, int offset)
        {
            var value = new WideCounter();
            value.Low = BitConverter.ToUInt64(buffer, offset);
            value.High = BitConverter.ToUInt64(buffer, offset + 8);
            return value;
        }

        private static uint ReadU32(byte[] buffer, int offset)
        {
            return BitConverter.ToUInt32(buffer, offset);
        }

        private static void WriteU32(byte[] buffer, int offset, uint value)
        {
            buffer[offset] = (byte)value;
            buffer[offset + 1] = (byte)(value >> 8);
            buffer[offset + 2] = (byte)(value >> 16);
            buffer[offset + 3] = (byte)(value >> 24);
        }

        private static string Clean(string value)
        {
            if (string.IsNullOrEmpty(value)) return "";
            return value.Replace("\0", "").Trim();
        }

        private static string CleanSerial(string value)
        {
            string cleaned = Clean(value);
            return cleaned.TrimEnd('.', ' ');
        }

        private static double ToDouble(object value)
        {
            if (value == null) return 0;
            try { return Convert.ToDouble(value, CultureInfo.InvariantCulture); }
            catch { return 0; }
        }

        private static long ToInt64(object value)
        {
            if (value == null) return 0;
            try { return Convert.ToInt64(value, CultureInfo.InvariantCulture); }
            catch { return 0; }
        }
    }
}
