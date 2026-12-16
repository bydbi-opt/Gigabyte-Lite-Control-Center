using System;
using System.Collections.Generic;
using System.Management;
using System.Text;

namespace GigabyteLite
{
    [Flags]
    internal enum LightingKind
    {
        None = 0,
        Keyboard = 1,
        LightBar = 2,
        Projection = 4
    }

    internal sealed class ModelInfo
    {
        public string Name { get; private set; }
        public string Code { get; private set; }
        public int FanCount { get; internal set; }
        public LightingKind Lighting { get; internal set; }

        public bool HasLightBar
        {
            get { return (Lighting & LightingKind.LightBar) != 0; }
        }

        public bool HasProjectionLight
        {
            get { return (Lighting & LightingKind.Projection) != 0; }
        }

        public ModelInfo(string name, string code)
        {
            Name = name;
            Code = code;
            FanCount = 2;
            Lighting = LightingKind.Keyboard;
        }
    }

    /// <summary>
    /// Models supported by GIGABYTE Control Center. The list is taken from the
    /// GCC support page (see README) and uses the same platform codes as GCC
    /// for CPU power-limit profiles.
    /// </summary>
    internal static class ModelCatalog
    {
        private static readonly ModelInfo[] Models =
        {
            new ModelInfo("AERO 14 OLED 9MF", "P4EBVF"),
            new ModelInfo("AERO 14 OLED BMF", "P4EBVF"),
            new ModelInfo("AERO 16 KE4", "P86VE"),
            new ModelInfo("AERO 16 KE5", "P86VE"),
            new ModelInfo("AERO 16 OLED (2023)", "P6PBVF"),
            new ModelInfo("AERO 16 OLED BKF", "P6PBVF"),
            new ModelInfo("AERO 16 OLED BSF", "P6PBVF"),
            new ModelInfo("AERO 16 XE4", "P86VE"),
            new ModelInfo("AERO 16 XE5", "P86VE"),
            new ModelInfo("AERO 16 YE4", "P86VE"),
            new ModelInfo("AERO 16 YE5", "P86VE"),
            new ModelInfo("AERO 17 KE5", "P87VE"),
            new ModelInfo("AERO 17 XE5", "P87VE"),
            new ModelInfo("AERO 17 YE5", "P87VE"),
            new ModelInfo("AERO 5 KE4", "P5MVE"),
            new ModelInfo("AERO 5 XE4", "P5MVE"),
            new ModelInfo("AORUS 15 9KF", "X5LBVF"),
            new ModelInfo("AORUS 15 9MF", "X5LBVF"),
            new ModelInfo("AORUS 15 9SF", "X5LBVF"),
            new ModelInfo("AORUS 15 BKF", "X5LBVF"),
            new ModelInfo("AORUS 15 BKG 2024", "X5LBVG"),
            new ModelInfo("AORUS 15 BMF", "X5LBVF"),
            new ModelInfo("AORUS 15 BSF", "X5LBVF"),
            new ModelInfo("AORUS 15 KE4", "X5PVE"),
            new ModelInfo("AORUS 15 KE5", "X5PVE"),
            new ModelInfo("AORUS 15 XE4", "X5PVE"),
            new ModelInfo("AORUS 15 XE5", "X5PVE"),
            new ModelInfo("AORUS 15 YE4", "X5PVE"),
            new ModelInfo("AORUS 15 YE5", "X5PVE"),
            new ModelInfo("AORUS 15X AKF", "X5PAVF"),
            new ModelInfo("AORUS 15X ASF", "X5PAVF"),
            new ModelInfo("AORUS 16 BKF", "X6LBVF"),
            new ModelInfo("AORUS 16 BSF", "X6LBVF"),
            new ModelInfo("AORUS 16X 9KG 2024", "X6LA9VG"),
            new ModelInfo("AORUS 16X 9SG 2024", "X6LA9VG"),
            new ModelInfo("AORUS 16X AKG 2024", "X6LA9VG"),
            new ModelInfo("AORUS 16X ASG 2024", "X6LA9VG"),
            new ModelInfo("AORUS 17 9KF", "X7LBVF"),
            new ModelInfo("AORUS 17 9MF", "X7LBVF"),
            new ModelInfo("AORUS 17 9SF", "X7LBVF"),
            new ModelInfo("AORUS 17 BKF", "X7LBVF"),
            new ModelInfo("AORUS 17 BKG 2024", "X7LBVG"),
            new ModelInfo("AORUS 17 BSF", "X7LBVF"),
            new ModelInfo("AORUS 17 BSG 2024", "X7LBVG"),
            new ModelInfo("AORUS 17 KE4", "X7PVE"),
            new ModelInfo("AORUS 17 KE5", "X7PVE"),
            new ModelInfo("AORUS 17 XE4", "X7PVE"),
            new ModelInfo("AORUS 17 XE5", "X7PVE"),
            new ModelInfo("AORUS 17 YE4", "X7PVE"),
            new ModelInfo("AORUS 17 YE5", "X7PVE"),
            new ModelInfo("AORUS 17H BXF", "X7PBVF"),
            new ModelInfo("AORUS 17X AXF", "X7XPAVF"),
            new ModelInfo("AORUS 17X AXG 2024", "X7XAVG"),
            new ModelInfo("AORUS 17X AZF", "X7XPAVF"),
            new ModelInfo("AORUS 17X AZG 2024", "X7XAVG"),
            new ModelInfo("AORUS 17X XES", "X7PHX"),
            new ModelInfo("AORUS 17X YES", "X7PHX"),
            new ModelInfo("AORUS 5 KE4", "X5MVE"),
            new ModelInfo("AORUS 5 SE4", "X5MVE"),
            new ModelInfo("AORUS 5 XE4", "X5MVE"),
            new ModelInfo("AORUS 7 9KF", "X7E9BF"),
            new ModelInfo("AORUS 7 9MF", "X7E9BF"),

            // GCC reports some 2024 models without the year suffix, and some
            // 17X models as "AORUS 17". Keep those aliases so detection is
            // tolerant of the BIOS string.
            new ModelInfo("AORUS 17 XES", "X7PHX"),
            new ModelInfo("AORUS 17 YES", "X7PHX"),
            new ModelInfo("AORUS 17 BSG", "X7LBVG"),
            new ModelInfo("AORUS 17 BKG", "X7LBVG"),
            new ModelInfo("AORUS 15 BKG", "X5LBVG"),
            new ModelInfo("AORUS 17X AZG", "X7XAVG"),
            new ModelInfo("AORUS 17X AXG", "X7XAVG"),
            new ModelInfo("AORUS 16X ASG", "X6LA9VG"),
            new ModelInfo("AORUS 16X AKG", "X6LA9VG"),
            new ModelInfo("AORUS 16X 9SG", "X6LA9VG"),
            new ModelInfo("AORUS 16X 9KG", "X6LA9VG"),
            new ModelInfo("AERO 5 XE", "P5MVE"),
            new ModelInfo("AERO 5 KE", "P5MVE"),
            new ModelInfo("AORUS 5 SE", "X5MVE"),
            new ModelInfo("AORUS 5 KE", "X5MVE"),
            new ModelInfo("AORUS 5 XE", "X5MVE")
        };

        public static ModelInfo Current { get; private set; }
        public static string DetectedName { get; private set; }

        static ModelCatalog()
        {
            foreach (ModelInfo info in Models)
                ApplyCapabilities(info);
        }

        /// <summary>
        /// Аппаратные особенности, которые нельзя определить по WMI: число
        /// вентиляторов и наличие планки/проекционной подсветки. Список взят
        /// из примечаний GIGABYTE Control Center для поддерживаемых моделей.
        /// </summary>
        private static void ApplyCapabilities(ModelInfo info)
        {
            string n = Normalize(info.Name);

            // Три и более вентиляторов.
            if (n.StartsWith("AORUS 17X AZ", StringComparison.Ordinal) ||
                n.StartsWith("AORUS 17X AX", StringComparison.Ordinal) ||
                n.StartsWith("AORUS 16 BSF", StringComparison.Ordinal) ||
                n.StartsWith("AORUS 16 BKF", StringComparison.Ordinal) ||
                n.StartsWith("AORUS 17 B", StringComparison.Ordinal) ||
                n.StartsWith("AORUS 17 9", StringComparison.Ordinal))
            {
                info.FanCount = 3;
            }

            // RGB Fusion Light Bar / RGB Light Bar под экраном.
            if (n.StartsWith("AORUS 17X AZ", StringComparison.Ordinal) ||
                n.StartsWith("AORUS 17X AX", StringComparison.Ordinal) ||
                n.StartsWith("AORUS 15X A", StringComparison.Ordinal) ||
                n.StartsWith("AORUS 17 B", StringComparison.Ordinal) ||
                n.StartsWith("AORUS 17 9", StringComparison.Ordinal) ||
                n.StartsWith("AORUS 15 B", StringComparison.Ordinal) ||
                n.StartsWith("AORUS 15 9", StringComparison.Ordinal) ||
                n.StartsWith("AORUS 16 B", StringComparison.Ordinal))
            {
                info.Lighting |= LightingKind.LightBar;
            }

            // AORUS 16X 2024: клавиатура + дополнительная AORUS-подсветка
            // (проекционный логотип), без планки под экраном.
            if (n.StartsWith("AORUS 16X ", StringComparison.Ordinal))
            {
                info.Lighting = LightingKind.Keyboard | LightingKind.Projection;
            }
        }

        public static bool Detect(out string error)
        {
            error = null;
            string model = ReadModel();
            DetectedName = model;
            if (string.IsNullOrWhiteSpace(model))
            {
                error = Loc.T("The laptop model could not be detected.",
                    "Не удалось определить модель ноутбука.");
                Current = null;
                return false;
            }

            ModelInfo info = Find(model);
            if (info == null)
            {
                error = Loc.T("Unsupported model: ", "Неподдерживаемая модель: ") + model;
                Current = null;
                return false;
            }

            Current = info;
            DetectedName = model;
            return true;
        }

        public static ModelInfo Find(string model)
        {
            if (string.IsNullOrWhiteSpace(model)) return null;
            string normalized = Normalize(model);
            foreach (ModelInfo info in Models)
            {
                if (Normalize(info.Name) == normalized) return info;
            }

            // Some BIOS versions append a marketing suffix. Prefer the longest
            // matching supported name, but never match a bare family name.
            ModelInfo best = null;
            int bestLength = 0;
            foreach (ModelInfo info in Models)
            {
                string candidate = Normalize(info.Name);
                if (normalized.StartsWith(candidate + " ", StringComparison.Ordinal) ||
                    normalized.StartsWith(candidate + "-", StringComparison.Ordinal))
                {
                    if (candidate.Length > bestLength)
                    {
                        best = info;
                        bestLength = candidate.Length;
                    }
                }
            }
            return best;
        }

        public static string DisplayName
        {
            get
            {
                if (Current != null) return Current.Name;
                return string.IsNullOrWhiteSpace(DetectedName)
                    ? Loc.T("Unsupported model", "Неподдерживаемая модель")
                    : DetectedName;
            }
        }

        private static string ReadModel()
        {
            string model = ReadWmi("SELECT Model FROM Win32_ComputerSystem", "Model");
            if (!string.IsNullOrWhiteSpace(model)) return model.Trim();

            model = ReadWmi("SELECT Name FROM Win32_ComputerSystemProduct", "Name");
            if (!string.IsNullOrWhiteSpace(model)) return model.Trim();

            model = ReadWmi("SELECT Product FROM Win32_BaseBoard", "Product");
            return model == null ? null : model.Trim();
        }

        private static string ReadWmi(string query, string property)
        {
            try
            {
                using (var searcher = new ManagementObjectSearcher(@"root\CIMV2", query))
                {
                    foreach (ManagementObject obj in searcher.Get())
                    {
                        object value = obj[property];
                        if (value != null) return Convert.ToString(value);
                    }
                }
            }
            catch (Exception ex)
            {
                Log.Error("Model detection", ex);
            }
            return null;
        }

        private static string Normalize(string value)
        {
            if (value == null) return "";
            var sb = new StringBuilder(value.Length);
            bool space = false;
            foreach (char ch in value.Trim().ToUpperInvariant())
            {
                if (char.IsWhiteSpace(ch))
                {
                    if (!space) sb.Append(' ');
                    space = true;
                }
                else
                {
                    sb.Append(ch);
                    space = false;
                }
            }
            return sb.ToString();
        }
    }
}
