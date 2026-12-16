using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Net;
using System.Reflection;
using System.Security.Cryptography;
using System.Text;
using System.Text.RegularExpressions;
using System.Web.Script.Serialization;

namespace GigabyteLite
{
    internal sealed class UpdateInfo
    {
        public string Version;
        public string Tag;
        public string Notes;
        public string DownloadUrl;
        public string AssetName;
        public string PageUrl;
        public string Sha256;
        public long Size;
        internal Version Numeric;
    }

    internal sealed class UpdateCheckResult
    {
        public bool Success;
        public bool HasUpdate;
        public string Error;
        public UpdateInfo Info;

        public static UpdateCheckResult Fail(string error)
        {
            return new UpdateCheckResult { Success = false, Error = error };
        }

        public static UpdateCheckResult Current()
        {
            return new UpdateCheckResult { Success = true, HasUpdate = false };
        }
    }

    /// <summary>
    /// Обновления берутся только из GitHub-репозитория проекта. Основной
    /// источник — GitHub Releases (включая prerelease), запасной — update.json
    /// в ветке main. Скачивается только HTTPS-ссылка с домена GitHub.
    /// </summary>
    internal static class UpdateService
    {
        public const string Owner = "bydbi-opt";
        public const string Repository = "Gigabyte-Lite-Control-Center";
        public const string ProjectUrl = "https://github.com/" + Owner + "/" + Repository;
        public const string ReleasesUrl = ProjectUrl + "/releases";

        private const string ReleasesApi = "https://api.github.com/repos/" + Owner + "/" + Repository +
            "/releases?per_page=10";
        private const string RawUpdateUrl = "https://raw.githubusercontent.com/" + Owner + "/" +
            Repository + "/main/update.json";
        private const string UserAgent = "GigabyteLite";

        public static UpdateCheckResult Check()
        {
            try
            {
                ServicePointManager.SecurityProtocol |= SecurityProtocolType.Tls12;
            }
            catch { }

            string releasesError = null;
            try
            {
                UpdateInfo info = CheckReleases();
                if (info != null) return Compare(info);
            }
            catch (Exception ex)
            {
                releasesError = ex.Message;
                Log.Error("Update check: releases", ex);
            }

            try
            {
                UpdateInfo info = CheckRawManifest();
                if (info != null) return Compare(info);
                return UpdateCheckResult.Current();
            }
            catch (Exception ex)
            {
                // Отсутствие update.json или опубликованных релизов — не ошибка.
                bool notFound = IsNotFoundMessage(ex.Message);
                if (!notFound) Log.Error("Update check: update.json", ex);
                if (releasesError == null || IsNotFoundMessage(releasesError) || notFound)
                    return UpdateCheckResult.Current();
                return UpdateCheckResult.Fail(releasesError + " / " + ex.Message);
            }
        }

        public static string Download(UpdateInfo info, Action<int> progress)
        {
            if (info == null || string.IsNullOrEmpty(info.DownloadUrl))
                throw new InvalidOperationException(Loc.T(
                    "The release does not contain GigabyteLiteSetup.exe.",
                    "В релизе нет файла GigabyteLiteSetup.exe."));
            if (!IsTrustedUrl(info.DownloadUrl))
                throw new InvalidOperationException(Loc.T(
                    "The update link does not point to GitHub. Download cancelled.",
                    "Ссылка на обновление ведёт не на GitHub. Загрузка отменена."));

            string dir = Path.Combine(Path.GetTempPath(), "GigabyteLiteUpdate");
            Directory.CreateDirectory(dir);
            string path = Path.Combine(dir, "GigabyteLiteSetup.exe");
            string temp = path + ".part";
            try { if (File.Exists(temp)) File.Delete(temp); } catch { }

            try
            {
                var request = (HttpWebRequest)WebRequest.Create(info.DownloadUrl);
                request.UserAgent = UserAgent + "/" + AppInfo.Version;
                request.Timeout = 30000;
                request.ReadWriteTimeout = 30000;
                request.AllowAutoRedirect = true;
                request.AutomaticDecompression = DecompressionMethods.GZip | DecompressionMethods.Deflate;

                using (var response = (HttpWebResponse)request.GetResponse())
                using (Stream input = response.GetResponseStream())
                using (var output = new FileStream(temp, FileMode.Create, FileAccess.Write, FileShare.None))
                {
                    long total = response.ContentLength;
                    var buffer = new byte[81920];
                    long done = 0;
                    int read;
                    while ((read = input.Read(buffer, 0, buffer.Length)) > 0)
                    {
                        output.Write(buffer, 0, read);
                        done += read;
                        if (progress != null)
                        {
                            int percent = total > 0 ? (int)Math.Min(100, done * 100 / total) : 0;
                            progress(percent);
                        }
                    }
                    output.Flush(true);
                }

                long length = new FileInfo(temp).Length;
                if (length < 100000)
                    throw new InvalidDataException(Loc.T(
                        "The downloaded installer is too small and was rejected.",
                        "Скачанный установщик слишком мал и был отклонён."));
                if (info.Size > 0 && length != info.Size)
                    throw new InvalidDataException(Loc.T(
                        "The installer size does not match the release description.",
                        "Размер установщика не совпадает с описанием релиза."));
                if (!string.IsNullOrEmpty(info.Sha256))
                {
                    string actual = ComputeSha256(temp);
                    if (!string.Equals(actual, info.Sha256, StringComparison.OrdinalIgnoreCase))
                        throw new InvalidDataException(Loc.T(
                            "The installer checksum does not match. Download cancelled.",
                            "Контрольная сумма установщика не совпадает. Загрузка отменена."));
                }

                if (File.Exists(path))
                {
                    try { File.SetAttributes(path, FileAttributes.Normal); } catch { }
                    try { File.Delete(path); } catch { }
                }
                File.Move(temp, path);
                return path;
            }
            finally
            {
                try { if (File.Exists(temp)) File.Delete(temp); } catch { }
            }
        }

        public static void RunInstaller(string path)
        {
            var start = new ProcessStartInfo(path)
            {
                UseShellExecute = true,
                WorkingDirectory = Path.GetDirectoryName(path),
                Verb = "runas"
            };
            Process.Start(start);
        }

        public static void OpenReleasesPage()
        {
            try
            {
                Process.Start(new ProcessStartInfo(ReleasesUrl) { UseShellExecute = true });
            }
            catch (Exception ex)
            {
                Log.Error("Open releases page", ex);
            }
        }

        private static UpdateInfo CheckReleases()
        {
            string json = HttpGet(ReleasesApi);
            var serializer = new JavaScriptSerializer();
            object parsed = serializer.DeserializeObject(json);
            var list = parsed as object[];
            if (list == null) return null;

            foreach (object item in list)
            {
                var release = item as Dictionary<string, object>;
                if (release == null) continue;
                if (GetBool(release, "draft")) continue;

                UpdateInfo info = ParseRelease(release);
                if (info != null) return info;
            }
            return null;
        }

        private static UpdateInfo ParseRelease(Dictionary<string, object> release)
        {
            string tag = GetString(release, "tag_name");
            if (string.IsNullOrWhiteSpace(tag)) return null;

            var info = new UpdateInfo
            {
                Tag = tag,
                Version = NormalizeVersionText(tag),
                Notes = GetString(release, "body"),
                PageUrl = GetString(release, "html_url")
            };
            info.Numeric = ParseVersion(tag);
            if (info.Numeric == null) return null;

            var assets = release["assets"] as object[];
            if (assets != null)
            {
                Dictionary<string, object> best = null;
                int bestRank = 0;
                foreach (object item in assets)
                {
                    var asset = item as Dictionary<string, object>;
                    if (asset == null) continue;
                    string name = GetString(asset, "name") ?? "";
                    int rank = 0;
                    if (string.Equals(name, "GigabyteLiteSetup.exe", StringComparison.OrdinalIgnoreCase))
                        rank = 3;
                    else if (name.IndexOf("setup", StringComparison.OrdinalIgnoreCase) >= 0 &&
                             name.EndsWith(".exe", StringComparison.OrdinalIgnoreCase))
                        rank = 2;
                    else if (name.EndsWith(".exe", StringComparison.OrdinalIgnoreCase))
                        rank = 1;
                    if (rank > bestRank)
                    {
                        bestRank = rank;
                        best = asset;
                    }
                }

                if (best != null)
                {
                    info.AssetName = GetString(best, "name");
                    info.DownloadUrl = GetString(best, "browser_download_url");
                    info.Size = GetLong(best, "size");
                    string digest = GetString(best, "digest");
                    if (!string.IsNullOrEmpty(digest) &&
                        digest.StartsWith("sha256:", StringComparison.OrdinalIgnoreCase))
                        info.Sha256 = digest.Substring(7).Trim();
                }
            }

            // Если есть только исходники, обновление всё равно показываем —
            // пользователь сможет открыть страницу релиза.
            return info;
        }

        private static UpdateInfo CheckRawManifest()
        {
            string json = HttpGet(RawUpdateUrl);
            var serializer = new JavaScriptSerializer();
            var root = serializer.DeserializeObject(json) as Dictionary<string, object>;
            if (root == null) return null;

            string version = GetString(root, "version");
            if (string.IsNullOrWhiteSpace(version)) return null;

            var info = new UpdateInfo
            {
                Version = NormalizeVersionText(version),
                Tag = version,
                Notes = GetString(root, "notes"),
                PageUrl = GetString(root, "page") ?? ReleasesUrl,
                DownloadUrl = GetString(root, "url") ?? GetString(root, "setup"),
                AssetName = "GigabyteLiteSetup.exe",
                Sha256 = GetString(root, "sha256")
            };
            info.Numeric = ParseVersion(version);
            if (info.Numeric == null) return null;
            if (!string.IsNullOrEmpty(info.DownloadUrl) && !IsTrustedUrl(info.DownloadUrl))
                info.DownloadUrl = null;
            return info;
        }

        private static UpdateCheckResult Compare(UpdateInfo info)
        {
            Version current = CurrentVersion();
            bool newer = info.Numeric > current;
            if (!newer && info.Numeric == current)
            {
                // V0.1 BETA → стабильная V0.1 без суффикса считается обновлением.
                bool currentBeta = AppInfo.Version.IndexOf("beta", StringComparison.OrdinalIgnoreCase) >= 0;
                bool remoteBeta = (info.Tag ?? "").IndexOf("beta", StringComparison.OrdinalIgnoreCase) >= 0 ||
                    (info.Tag ?? "").IndexOf("pre", StringComparison.OrdinalIgnoreCase) >= 0;
                if (currentBeta && !remoteBeta) newer = true;
            }

            if (!newer) return UpdateCheckResult.Current();
            return new UpdateCheckResult { Success = true, HasUpdate = true, Info = info };
        }

        private static Version CurrentVersion()
        {
            // Версия приложения хранится в AppInfo.Version (V0.1 BETA).
            // AssemblyVersion обновлять не нужно — при смене версии правится
            // только одна константа.
            Version parsed = ParseVersion(AppInfo.Version);
            if (parsed != null) return parsed;
            try
            {
                Version v = Assembly.GetExecutingAssembly().GetName().Version;
                if (v != null) return v;
            }
            catch { }
            return new Version(0, 1, 0, 0);
        }

        private static Version ParseVersion(string text)
        {
            Match match = Regex.Match(text ?? "", @"(\d+)\.(\d+)(?:\.(\d+))?(?:\.(\d+))?");
            if (!match.Success) return null;
            int major = int.Parse(match.Groups[1].Value);
            int minor = int.Parse(match.Groups[2].Value);
            int build = match.Groups[3].Success ? int.Parse(match.Groups[3].Value) : 0;
            int revision = match.Groups[4].Success ? int.Parse(match.Groups[4].Value) : 0;
            return new Version(major, minor, build, revision);
        }

        private static string NormalizeVersionText(string value)
        {
            string text = (value ?? "").Trim();
            if (text.StartsWith("v", StringComparison.OrdinalIgnoreCase)) text = text.Substring(1);
            return text;
        }

        private static string HttpGet(string url)
        {
            var request = (HttpWebRequest)WebRequest.Create(url);
            request.UserAgent = UserAgent + "/" + AppInfo.Version;
            request.Accept = "application/vnd.github+json";
            request.Timeout = 15000;
            request.ReadWriteTimeout = 15000;
            request.AutomaticDecompression = DecompressionMethods.GZip | DecompressionMethods.Deflate;
            using (var response = (HttpWebResponse)request.GetResponse())
            using (Stream stream = response.GetResponseStream())
            using (var reader = new StreamReader(stream, Encoding.UTF8))
                return reader.ReadToEnd();
        }

        private static bool IsTrustedUrl(string url)
        {
            Uri uri;
            if (!Uri.TryCreate(url, UriKind.Absolute, out uri)) return false;
            if (uri.Scheme != Uri.UriSchemeHttps) return false;
            string host = uri.Host.ToLowerInvariant();
            return host == "github.com" ||
                host.EndsWith(".github.com", StringComparison.Ordinal) ||
                host.EndsWith(".githubusercontent.com", StringComparison.Ordinal);
        }

        private static string ComputeSha256(string path)
        {
            using (var sha = SHA256.Create())
            using (var stream = File.OpenRead(path))
            {
                byte[] hash = sha.ComputeHash(stream);
                var sb = new StringBuilder(hash.Length * 2);
                foreach (byte b in hash) sb.Append(b.ToString("X2"));
                return sb.ToString();
            }
        }

        private static bool IsNotFoundMessage(string message)
        {
            return message != null &&
                (message.IndexOf("404", StringComparison.Ordinal) >= 0 ||
                 message.IndexOf("Not Found", StringComparison.OrdinalIgnoreCase) >= 0);
        }

        private static string GetString(Dictionary<string, object> dict, string key)
        {
            object value;
            if (dict == null || !dict.TryGetValue(key, out value) || value == null) return null;
            return Convert.ToString(value);
        }

        private static bool GetBool(Dictionary<string, object> dict, string key)
        {
            object value;
            if (dict == null || !dict.TryGetValue(key, out value) || value == null) return false;
            try { return Convert.ToBoolean(value); }
            catch { return false; }
        }

        private static long GetLong(Dictionary<string, object> dict, string key)
        {
            object value;
            if (dict == null || !dict.TryGetValue(key, out value) || value == null) return 0;
            try { return Convert.ToInt64(value); }
            catch { return 0; }
        }
    }
}
