using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.IO.Compression;
using System.Management;
using System.Net;
using System.Runtime.InteropServices;
using System.Security.Cryptography.X509Certificates;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;
using GigabyteLite;
using Microsoft.Win32;

namespace GigabyteLiteSetup
{
    internal sealed class GccEnvironmentReport
    {
        public bool ModelSupported;
        public string Model;
        public string ModelCode;
        public bool WmiOk;
        public string WmiDetail;
        public bool AcpimofFound;
        public string AcpimofPath;
        public bool YccDrvFound;
        public string YccDrvPath;
        public bool GccInstalled;
        public string GccVersion;
        public List<GccEvidence> GccEvidence = new List<GccEvidence>();

        /// <summary>
        /// Базовое управление железом: WMI отвечает и acpimof.dll на месте.
        /// Без этого Gigabyte Lite не сможет управлять ноутбуком.
        /// </summary>
        public bool CoreReady
        {
            get { return WmiOk && AcpimofFound; }
        }

        /// <summary>
        /// Полная готовность: для записи PL1/PL2 дополнительно нужен
        /// YccDrvv3.dll из состава официального GCC.
        /// </summary>
        public bool DriversReady
        {
            get { return CoreReady && YccDrvFound; }
        }
    }

    internal static class GccEnvironmentProbe
    {
        public static GccEnvironmentReport Check(Action<string> progress, CancellationToken token)
        {
            var report = new GccEnvironmentReport();
            if (progress == null) progress = delegate { };

            progress("Проверка модели ноутбука…");
            string modelError;
            report.ModelSupported = ModelCatalog.Detect(out modelError);
            report.Model = ModelCatalog.DetectedName;
            report.ModelCode = ModelCatalog.Current == null ? null : ModelCatalog.Current.Code;
            GccManager.LogInstall("model", (report.Model ?? "(unknown)") + " supported=" + report.ModelSupported);
            if (token.IsCancellationRequested) return report;

            progress("Проверка WMI-интерфейса…");
            string wmiDetail;
            report.WmiOk = CheckWmi(out wmiDetail, token);
            report.WmiDetail = wmiDetail;
            GccManager.LogInstall("wmi", "ok=" + report.WmiOk + " " + (wmiDetail ?? ""));
            if (token.IsCancellationRequested) return report;

            progress("Проверка драйверов…");
            report.AcpimofPath = GccManager.FindAcpimof();
            report.AcpimofFound = !string.IsNullOrEmpty(report.AcpimofPath);
            report.YccDrvPath = GccManager.FindYccDrvv3();
            report.YccDrvFound = !string.IsNullOrEmpty(report.YccDrvPath);
            GccManager.LogInstall("acpimof", report.AcpimofPath ?? "not found");
            GccManager.LogInstall("YccDrvv3.dll", report.YccDrvPath ?? "not found");
            try
            {
                GccState state = GccManager.LoadState();
                state.AcpimofPath = report.AcpimofPath;
                state.YccDrvPath = report.YccDrvPath;
                state.WmiOk = report.WmiOk;
                if (string.IsNullOrEmpty(state.Status)) state.Status = "preflight";
                GccManager.SaveState(state);
            }
            catch (Exception ex) { GccManager.LogInstall("state-error", ex.Message); }

            report.GccInstalled = GccManager.IsInstalled();
            report.GccVersion = GccManager.InstalledVersion();
            if (report.GccInstalled)
            {
                progress("Проверка автозапуска GCC…");
                report.GccEvidence = GccManager.DetectActive();
                foreach (GccEvidence item in report.GccEvidence)
                    GccManager.LogInstall("gcc-active", item.ToString());
            }
            return report;
        }

        public static bool CheckWmi(out string detail, CancellationToken token)
        {
            detail = null;
            try
            {
                ServicePointManager.SecurityProtocol |= SecurityProtocolType.Tls12;
            }
            catch { }
            try
            {
                var options = new ConnectionOptions
                {
                    EnablePrivileges = true,
                    Impersonation = ImpersonationLevel.Impersonate,
                    Timeout = TimeSpan.FromSeconds(2)
                };
                var scope = new ManagementScope(@"\\.\root\WMI", options);
                scope.Connect();

                using (var getSearcher = new ManagementObjectSearcher(scope,
                    new ObjectQuery("SELECT * FROM GB_WMIACPI_Get")))
                {
                    ManagementObject get = null;
                    foreach (ManagementObject item in getSearcher.Get())
                    {
                        if (get == null) get = item;
                        else item.Dispose();
                    }
                    if (get == null)
                    {
                        detail = "ClassMissing: GB_WMIACPI_Get has no instance";
                        return false;
                    }
                    using (get)
                    {
                        if (token.IsCancellationRequested) return false;
                        try
                        {
                            using (ManagementBaseObject result = get.InvokeMethod("getCpuTemp", null,
                                new InvokeMethodOptions { Timeout = TimeSpan.FromSeconds(2) }))
                            {
                                if (result == null)
                                {
                                    detail = "TimeoutOrError: getCpuTemp returned no result";
                                    return false;
                                }
                                object data = result.Properties["Data"] == null
                                    ? null
                                    : result.Properties["Data"].Value;
                                if (data == null)
                                {
                                    detail = "TimeoutOrError: getCpuTemp returned no data";
                                    return false;
                                }
                                detail = "Ok: getCpuTemp=" + Convert.ToString(data);
                            }
                        }
                        catch (ManagementException ex)
                        {
                            detail = "TimeoutOrError: " + ex.Message;
                            GccManager.LogInstall("wmi-invoke-error", ex.Message);
                            return false;
                        }
                    }
                }

                using (var setSearcher = new ManagementObjectSearcher(scope,
                    new ObjectQuery("SELECT * FROM GB_WMIACPI_Set")))
                {
                    bool found = false;
                    foreach (ManagementObject item in setSearcher.Get())
                    {
                        found = true;
                        item.Dispose();
                    }
                    if (!found)
                    {
                        detail = "ClassMissing: GB_WMIACPI_Set has no instance";
                        return false;
                    }
                }
                if (string.IsNullOrEmpty(detail)) detail = "Ok";
                return true;
            }
            catch (ManagementException ex)
            {
                detail = "ClassMissing: " + ex.Message;
                return false;
            }
            catch (Exception ex)
            {
                detail = "TimeoutOrError: " + ex.Message;
                GccManager.LogInstall("wmi-check-error", ex.Message);
                return false;
            }
        }

        public static bool WaitForWmi(int seconds, Action<string> progress, CancellationToken token)
        {
            DateTime end = DateTime.UtcNow.AddSeconds(seconds);
            while (DateTime.UtcNow < end)
            {
                if (token.IsCancellationRequested) return false;
                string detail;
                if (CheckWmi(out detail, token)) return true;
                if (progress != null)
                    progress("Ожидание загрузки WMI… " + detail);
                for (int i = 0; i < 20; i++)
                {
                    if (token.IsCancellationRequested) return false;
                    Thread.Sleep(100);
                }
            }
            return false;
        }
    }

    internal sealed class SetupProgress
    {
        public Action<string> Status;
        public Action<int> Percent;
        public Action<bool> SetCancelEnabled;
        public CancellationToken Token;
        public bool AllowCancel = true;

        public void Report(string text)
        {
            if (Status != null) Status(text);
        }

        public void ReportPercent(int percent)
        {
            if (Percent != null) Percent(percent);
        }

        public bool Cancelled
        {
            get { return Token.IsCancellationRequested; }
        }

        public void ThrowIfCancelled()
        {
            if (Token.IsCancellationRequested) throw new OperationCanceledException();
        }

        public void DisableCancel()
        {
            AllowCancel = false;
            if (SetCancelEnabled != null) SetCancelEnabled(false);
        }
    }

    internal sealed class GccInstallResult
    {
        public bool RebootRequired;
        public bool Cancelled;
        public bool Success;
        public int ExitCode = -1;
        public string InstallerPath;
        public string Error;
        public string ZipPath;
    }

    internal static class GccSetupWorkflow
    {
        private const string UserAgent =
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 " +
            "(KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36";

        public static GccInstallResult DownloadAndInstall(SetupProgress progress, out string error)
        {
            error = null;
            var result = new GccInstallResult();
            string tempRoot = Path.Combine(Path.GetTempPath(), "GigabyteLite");
            string zipPath = Path.Combine(tempRoot, "GCC.zip");
            string extractDir = Path.Combine(tempRoot, "gcc_extracted");
            try
            {
                Directory.CreateDirectory(tempRoot);
                try { if (Directory.Exists(extractDir)) Directory.Delete(extractDir, true); } catch { }

                progress.Report("Поиск актуальной ссылки GCC на сайте GIGABYTE…");
                string pageUrl;
                string downloadUrl;
                string findError;
                if (!FindGccZipUrl(out pageUrl, out downloadUrl, out findError, progress.Token))
                {
                    error = findError ?? "Не удалось найти ссылку на GCC.";
                    result.Error = error;
                    GccManager.LogInstall("gcc-download", error);
                    return result;
                }
                GccManager.LogInstall("gcc-download", "page=" + pageUrl + " url=" + downloadUrl);

                progress.Report("Скачивание GCC…");
                DownloadFile(downloadUrl, zipPath, progress);
                result.ZipPath = zipPath;

                progress.Report("Распаковка GCC…");
                Directory.CreateDirectory(extractDir);
                ZipFile.ExtractToDirectory(zipPath, extractDir);
                progress.ThrowIfCancelled();

                string installer;
                string findInstallerError;
                if (!FindInstaller(extractDir, out installer, out findInstallerError))
                {
                    error = findInstallerError;
                    result.Error = error;
                    return result;
                }
                result.InstallerPath = installer;
                GccManager.LogInstall("gcc-installer", installer);

                progress.Report("Проверка цифровой подписи GCC…");
                string subject;
                string signatureError;
                if (!Authenticode.Verify(installer, out subject, out signatureError))
                {
                    error = "Установщик GCC не прошёл проверку подписи. Установка прервана ради безопасности.\r\n" +
                        signatureError;
                    result.Error = error;
                    GccManager.LogInstall("gcc-signature", "FAIL " + signatureError);
                    return result;
                }
                GccManager.LogInstall("gcc-signature", "OK subject=" + subject);

                progress.DisableCancel();
                progress.Report("Установка официального GCC… Не выключайте ноутбук.");
                var startInfo = new ProcessStartInfo(installer)
                {
                    UseShellExecute = true,
                    WorkingDirectory = Path.GetDirectoryName(installer)
                };
                using (Process process = Process.Start(startInfo))
                {
                    if (process == null)
                    {
                        error = "Не удалось запустить установщик GCC.";
                        result.Error = error;
                        return result;
                    }
                    while (!process.WaitForExit(1000))
                    {
                        if (progress.Cancelled)
                        {
                            result.Cancelled = true;
                            error = "Установка GCC отменена пользователем.";
                            return result;
                        }
                        progress.Report("Установка официального GCC… Не выключайте ноутбук.");
                    }
                    result.ExitCode = process.ExitCode;
                }
                GccManager.LogInstall("gcc-installer-exit", Convert.ToString(result.ExitCode));
                if (result.ExitCode == 3010 || result.ExitCode == 1641)
                    result.RebootRequired = true;

                progress.Report("Проверка WMI после установки GCC…");
                if (GccEnvironmentProbe.WaitForWmi(60, progress.Report, progress.Token))
                {
                    GccManager.LogInstall("gcc-wmi-after-install", "OK");
                }
                else
                {
                    GccManager.LogInstall("gcc-wmi-after-install", "not responding");
                    if (!result.RebootRequired)
                        result.RebootRequired = true;
                }

                result.Success = true;
                return result;
            }
            catch (OperationCanceledException)
            {
                result.Cancelled = true;
                error = "Установка GCC отменена.";
                return result;
            }
            catch (Exception ex)
            {
                error = ex.Message;
                result.Error = error;
                GccManager.LogInstall("gcc-install-error", ex.ToString());
                return result;
            }
            finally
            {
                try
                {
                    if (File.Exists(zipPath)) File.Delete(zipPath);
                    if (Directory.Exists(extractDir)) Directory.Delete(extractDir, true);
                }
                catch { }
            }
        }

        public static GccInstallResult InstallFromZip(string zipPath, SetupProgress progress, out string error)
        {
            error = null;
            var result = new GccInstallResult { ZipPath = zipPath };
            string tempRoot = Path.Combine(Path.GetTempPath(), "GigabyteLite");
            string extractDir = Path.Combine(tempRoot, "gcc_extracted");
            try
            {
                if (string.IsNullOrWhiteSpace(zipPath) || !File.Exists(zipPath))
                    throw new FileNotFoundException("Архив GCC не найден.", zipPath);
                Directory.CreateDirectory(tempRoot);
                try { if (Directory.Exists(extractDir)) Directory.Delete(extractDir, true); } catch { }
                Directory.CreateDirectory(extractDir);

                progress.Report("Распаковка GCC…");
                ZipFile.ExtractToDirectory(zipPath, extractDir);

                string installer;
                string findInstallerError;
                if (!FindInstaller(extractDir, out installer, out findInstallerError))
                {
                    error = findInstallerError;
                    result.Error = error;
                    return result;
                }
                result.InstallerPath = installer;
                GccManager.LogInstall("gcc-installer", installer);

                progress.Report("Проверка цифровой подписи GCC…");
                string subject;
                string signatureError;
                if (!Authenticode.Verify(installer, out subject, out signatureError))
                {
                    error = "Установщик GCC не прошёл проверку подписи. Установка прервана ради безопасности.\r\n" +
                        signatureError;
                    result.Error = error;
                    GccManager.LogInstall("gcc-signature", "FAIL " + signatureError);
                    return result;
                }
                GccManager.LogInstall("gcc-signature", "OK subject=" + subject);

                progress.DisableCancel();
                progress.Report("Установка официального GCC… Не выключайте ноутбук.");
                using (Process process = Process.Start(new ProcessStartInfo(installer)
                {
                    UseShellExecute = true,
                    WorkingDirectory = Path.GetDirectoryName(installer)
                }))
                {
                    if (process == null)
                    {
                        error = "Не удалось запустить установщик GCC.";
                        result.Error = error;
                        return result;
                    }
                    while (!process.WaitForExit(1000))
                    {
                        if (progress.Cancelled)
                        {
                            result.Cancelled = true;
                            error = "Установка GCC отменена пользователем.";
                            return result;
                        }
                        progress.Report("Установка официального GCC… Не выключайте ноутбук.");
                    }
                    result.ExitCode = process.ExitCode;
                }
                GccManager.LogInstall("gcc-installer-exit", Convert.ToString(result.ExitCode));
                if (result.ExitCode == 3010 || result.ExitCode == 1641)
                    result.RebootRequired = true;

                progress.Report("Проверка WMI после установки GCC…");
                if (!GccEnvironmentProbe.WaitForWmi(60, progress.Report, progress.Token))
                {
                    GccManager.LogInstall("gcc-wmi-after-install", "not responding");
                    if (!result.RebootRequired) result.RebootRequired = true;
                }
                result.Success = true;
                return result;
            }
            catch (OperationCanceledException)
            {
                result.Cancelled = true;
                error = "Установка GCC отменена.";
                return result;
            }
            catch (Exception ex)
            {
                error = ex.Message;
                result.Error = error;
                GccManager.LogInstall("gcc-install-error", ex.ToString());
                return result;
            }
            finally
            {
                try { if (Directory.Exists(extractDir)) Directory.Delete(extractDir, true); } catch { }
            }
        }

        public static bool FindGccZipUrl(out string pageUrl, out string downloadUrl,
            out string error, CancellationToken token)
        {
            pageUrl = null;
            downloadUrl = null;
            error = null;
            var errors = new List<string>();
            var pages = new List<string>
            {
                "https://www.gigabyte.com/Support/Utility",
                "https://www.gigabyte.com/Consumer/Software/GIGABYTE-Control-Center/"
            };
            if (ModelCatalog.Current != null)
            {
                string slug = ModelCatalog.Current.Name.Replace(" ", "-").Replace("(", "").Replace(")", "");
                pages.Insert(0, "https://www.gigabyte.com/Laptop/" + slug + "/support");
            }

            foreach (string page in pages)
            {
                if (token.IsCancellationRequested) return false;
                try
                {
                    string html = HttpGetString(page);
                    string match = FindZipLinkInHtml(html);
                    if (!string.IsNullOrEmpty(match))
                    {
                        pageUrl = page;
                        downloadUrl = match;
                        GccManager.LogInstall("gcc-url", "found on " + page + ": " + match);
                        return true;
                    }
                    errors.Add(page + ": ссылка GCC не найдена");
                }
                catch (Exception ex)
                {
                    errors.Add(page + ": " + ex.Message);
                    GccManager.LogInstall("gcc-url-error", page + ": " + ex.Message);
                }
            }
            error = "Не удалось автоматически найти ссылку на GCC.\r\n" +
                string.Join("\r\n", errors.ToArray()) +
                "\r\n\r\nВы можете выбрать ZIP-архив GCC вручную или открыть сайт GIGABYTE.";
            return false;
        }

        private static string FindZipLinkInHtml(string html)
        {
            if (string.IsNullOrEmpty(html)) return null;
            html = html.Replace("&amp;", "&").Replace("\\/", "/");
            Match match = Regex.Match(html,
                @"https?://download\.gigabyte\.com/[^""'<>\s]*?GCC[^""'<>\s]*?\.zip",
                RegexOptions.IgnoreCase);
            if (match.Success) return match.Value;
            match = Regex.Match(html, @"(?:https?://[^""'<>\s]+)?" +
                @"/?FileList/Utility/GCC_[0-9\.]+\.zip", RegexOptions.IgnoreCase);
            if (match.Success)
            {
                string value = match.Value;
                if (value.StartsWith("/", StringComparison.Ordinal))
                    return "https://download.gigabyte.com" + value;
                if (value.StartsWith("http", StringComparison.OrdinalIgnoreCase)) return value;
            }
            return null;
        }

        private static string HttpGetString(string url)
        {
            var request = (HttpWebRequest)WebRequest.Create(url);
            request.UserAgent = UserAgent;
            request.Accept = "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8";
            request.Headers["Accept-Language"] = "en-US,en;q=0.9,ru;q=0.8";
            request.Timeout = 20000;
            request.ReadWriteTimeout = 20000;
            request.AllowAutoRedirect = true;
            request.AutomaticDecompression = DecompressionMethods.GZip | DecompressionMethods.Deflate;
            try
            {
                ServicePointManager.SecurityProtocol |= SecurityProtocolType.Tls12;
            }
            catch { }
            using (var response = (HttpWebResponse)request.GetResponse())
            using (var reader = new StreamReader(response.GetResponseStream(), Encoding.UTF8))
            {
                return reader.ReadToEnd();
            }
        }

        private static void DownloadFile(string url, string path, SetupProgress progress)
        {
            string temp = path + ".part";
            try { if (File.Exists(temp)) File.Delete(temp); } catch { }
            var request = (HttpWebRequest)WebRequest.Create(url);
            request.UserAgent = UserAgent;
            request.Timeout = 30000;
            request.ReadWriteTimeout = 60000;
            request.AllowAutoRedirect = true;
            request.AutomaticDecompression = DecompressionMethods.GZip | DecompressionMethods.Deflate;
            try
            {
                using (var response = (HttpWebResponse)request.GetResponse())
                using (Stream input = response.GetResponseStream())
                using (var output = new FileStream(temp, FileMode.Create, FileAccess.Write, FileShare.None))
                {
                    long total = response.ContentLength;
                    var buffer = new byte[81920];
                    long done = 0;
                    int read;
                    var clock = Stopwatch.StartNew();
                    while ((read = input.Read(buffer, 0, buffer.Length)) > 0)
                    {
                        if (progress.Cancelled)
                        {
                            output.Close();
                            try { File.Delete(temp); } catch { }
                            throw new OperationCanceledException();
                        }
                        output.Write(buffer, 0, read);
                        done += read;
                        int percent = total > 0 ? (int)Math.Min(99, done * 100 / total) : 0;
                        progress.ReportPercent(percent);
                        double seconds = clock.Elapsed.TotalSeconds;
                        double speed = seconds > 0.2 ? done / 1048576.0 / seconds : 0;
                        string speedText = speed > 0
                            ? " · " + Math.Round(speed, 1) + " МБ/с"
                            : "";
                        if (total > 0)
                            progress.Report("Скачивание GCC… " +
                                Math.Round(done / 1048576.0, 1) + " / " +
                                Math.Round(total / 1048576.0, 1) + " МБ" + speedText);
                        else
                            progress.Report("Скачивание GCC… " +
                                Math.Round(done / 1048576.0, 1) + " МБ" + speedText);
                    }
                    output.Flush(true);
                }
                long length = new FileInfo(temp).Length;
                if (length < 10 * 1024 * 1024)
                    throw new InvalidDataException(
                        "Скачанный архив GCC слишком мал (" + length + " байт) и был отклонён.");
                if (File.Exists(path)) File.Delete(path);
                File.Move(temp, path);
                progress.ReportPercent(100);
            }
            finally
            {
                try { if (File.Exists(temp)) File.Delete(temp); } catch { }
            }
        }

        private static bool FindInstaller(string root, out string installer, out string error)
        {
            installer = null;
            error = null;
            var candidates = new List<string>();
            try
            {
                foreach (string file in Directory.GetFiles(root, "*.exe", SearchOption.AllDirectories))
                {
                    string name = Path.GetFileName(file).ToLowerInvariant();
                    if (name.StartsWith("unins") || name.Contains("vcredist") ||
                        name.Contains("dotnet") || name == "instupd.exe") continue;
                    candidates.Add(file);
                }
            }
            catch (Exception ex)
            {
                error = "Не удалось прочитать архив GCC: " + ex.Message;
                return false;
            }

            string best = null;
            int bestRank = 0;
            foreach (string file in candidates)
            {
                string name = Path.GetFileName(file).ToLowerInvariant();
                int rank = 1;
                if (name.Contains("gigabyte control center") || name.Contains("control center")) rank = 6;
                else if (name.Contains("gcc")) rank = 5;
                else if (name.Contains("setup") || name.Contains("install")) rank = 4;
                if (rank > bestRank)
                {
                    bestRank = rank;
                    best = file;
                }
            }
            if (best == null)
            {
                error = "В архиве GCC не найден установочный EXE.";
                return false;
            }
            installer = best;
            return true;
        }

        public static void RegisterPostGccCleanup(string setupExe)
        {
            try
            {
                using (RegistryKey key = Registry.LocalMachine.OpenSubKey(
                    @"Software\Microsoft\Windows\CurrentVersion\RunOnce", true))
                {
                    if (key != null)
                        key.SetValue("GigabyteLitePostGcc", "\"" + setupExe + "\" /post-gcc-cleanup",
                            RegistryValueKind.String);
                }
                GccManager.LogInstall("runonce", setupExe + " /post-gcc-cleanup");
            }
            catch (Exception ex)
            {
                GccManager.LogInstall("runonce-error", ex.Message);
            }
        }

        public static void RemovePostGccCleanup()
        {
            try
            {
                using (RegistryKey key = Registry.LocalMachine.OpenSubKey(
                    @"Software\Microsoft\Windows\CurrentVersion\RunOnce", true))
                {
                    if (key != null) key.DeleteValue("GigabyteLitePostGcc", false);
                }
            }
            catch { }
        }
    }

    internal static class Authenticode
    {
        private static readonly Guid GenericVerifyV2 =
            new Guid("00AAC56B-CD44-11d0-8CC2-00C04FC295EE");

        [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
        private struct WINTRUST_FILE_INFO
        {
            public uint cbStruct;
            [MarshalAs(UnmanagedType.LPWStr)] public string pcwszFilePath;
            public IntPtr hFile;
            public IntPtr pgKnownSubject;
        }

        [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
        private struct WINTRUST_DATA
        {
            public uint cbStruct;
            public IntPtr pPolicyCallbackData;
            public IntPtr pSIPClientData;
            public uint dwUIChoice;
            public uint fdwRevocationChecks;
            public uint dwUnionChoice;
            public IntPtr pFile;
            public uint dwStateAction;
            public IntPtr hWVTStateData;
            public IntPtr pwszURLReference;
            public uint dwProvFlags;
            public uint dwUIContext;
        }

        [DllImport("wintrust.dll", PreserveSig = true, SetLastError = true)]
        private static extern uint WinVerifyTrust(IntPtr hwnd, [MarshalAs(UnmanagedType.LPStruct)] Guid actionId,
            IntPtr data);

        public static bool Verify(string path, out string subject, out string error)
        {
            subject = null;
            error = null;
            try
            {
                subject = ReadSubject(path);
                if (string.IsNullOrWhiteSpace(subject))
                {
                    error = "Файл не имеет цифровой подписи.";
                    return false;
                }
                if (!IsExpectedPublisher(subject))
                {
                    error = "Подпись принадлежит другому издателю: " + subject +
                        "\r\nОжидается GIGABYTE Technology Co., Ltd.";
                    return false;
                }

                var fileInfo = new WINTRUST_FILE_INFO
                {
                    cbStruct = (uint)Marshal.SizeOf(typeof(WINTRUST_FILE_INFO)),
                    pcwszFilePath = path,
                    hFile = IntPtr.Zero,
                    pgKnownSubject = IntPtr.Zero
                };
                IntPtr fileInfoPtr = Marshal.AllocHGlobal(Marshal.SizeOf(typeof(WINTRUST_FILE_INFO)));
                Marshal.StructureToPtr(fileInfo, fileInfoPtr, false);

                var data = new WINTRUST_DATA
                {
                    cbStruct = (uint)Marshal.SizeOf(typeof(WINTRUST_DATA)),
                    dwUIChoice = 2,             // WTD_UI_NONE
                    fdwRevocationChecks = 0,    // WTD_REVOKE_NONE
                    dwUnionChoice = 1,          // WTD_CHOICE_FILE
                    pFile = fileInfoPtr,
                    dwStateAction = 1,          // WTD_STATEACTION_VERIFY
                    dwProvFlags = 0x10          // WTD_REVOCATION_CHECK_NONE
                };
                IntPtr dataPtr = Marshal.AllocHGlobal(Marshal.SizeOf(typeof(WINTRUST_DATA)));
                Marshal.StructureToPtr(data, dataPtr, false);

                uint result = WinVerifyTrust(IntPtr.Zero, GenericVerifyV2, dataPtr);

                data.dwStateAction = 2; // WTD_STATEACTION_CLOSE
                Marshal.StructureToPtr(data, dataPtr, false);
                WinVerifyTrust(IntPtr.Zero, GenericVerifyV2, dataPtr);

                Marshal.FreeHGlobal(dataPtr);
                Marshal.FreeHGlobal(fileInfoPtr);

                if (result != 0)
                {
                    error = "WinVerifyTrust: 0x" + result.ToString("X8");
                    if (result == 0x800B0100) error += " (нет подписи)";
                    else if (result == 0x800B0109) error += " (недоверенный корневой сертификат)";
                    else if (result == 0x80096010) error += " (повреждённая подпись)";
                    return false;
                }
                return true;
            }
            catch (Exception ex)
            {
                error = ex.Message;
                return false;
            }
        }

        private static string ReadSubject(string path)
        {
            try
            {
                var certificate = X509Certificate.CreateFromSignedFile(path);
                if (certificate == null) return null;
                return certificate.Subject;
            }
            catch
            {
                return null;
            }
        }

        /// <summary>
        /// Разрешаем только издателя GIGABYTE Technology Co., Ltd.
        /// Проверяем CN и O сертификата, а не просто наличие слов в строке.
        /// </summary>
        private static bool IsExpectedPublisher(string subject)
        {
            const string expected = "GIGABYTETECHNOLOGYCOLTD";
            return NormalizePublisher(ExtractNamePart(subject, "CN")) == expected ||
                   NormalizePublisher(ExtractNamePart(subject, "O")) == expected;
        }

        private static string ExtractNamePart(string subject, string key)
        {
            if (string.IsNullOrEmpty(subject)) return null;
            Match match = Regex.Match(subject,
                "(?:^|,)\\s*" + key + "\\s*=\\s*(\"[^\"]*\"|[^,]*)",
                RegexOptions.IgnoreCase);
            if (!match.Success) return null;
            string value = match.Groups[1].Value.Trim();
            if (value.Length >= 2 && value[0] == '"' && value[value.Length - 1] == '"')
                value = value.Substring(1, value.Length - 2);
            return value;
        }

        private static string NormalizePublisher(string value)
        {
            if (string.IsNullOrEmpty(value)) return "";
            var text = new StringBuilder(value.Length);
            foreach (char c in value)
            {
                if (char.IsLetterOrDigit(c))
                    text.Append(char.ToUpperInvariant(c));
            }
            return text.ToString();
        }
    }
}
