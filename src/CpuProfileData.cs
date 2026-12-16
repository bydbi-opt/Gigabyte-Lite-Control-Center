using System;
using System.Globalization;
using System.IO;
using System.Reflection;
using System.Xml;

namespace GigabyteLite
{
    internal sealed class CpuLimit
    {
        public int Pl1;
        public int Pl2;
        public int Tau;

        // AMD-поля из таблиц GCC (sPPT / fPPT / SPL). Для Intel не используются.
        public int AmdSppt;
        public int AmdFppt;
        public int AmdSpl;

        public CpuLimit(int pl1, int pl2, int tau)
        {
            Pl1 = pl1;
            Pl2 = pl2;
            Tau = tau;
        }

        public bool HasAmdValues
        {
            get { return AmdFppt > 0 || AmdSppt > 0 || AmdSpl > 0; }
        }
    }

    internal sealed class CpuProfileSet
    {
        public string Code;
        public string CpuClass;
        public bool Gen2;

        public CpuLimit Quiet;
        public CpuLimit Balanced;
        public CpuLimit Gaming;
        public CpuLimit Turbo;

        public int GateQuiet;
        public int GateBalanced;
        public int GateGaming;
        public int GateTurbo;
    }

    /// <summary>
    /// Reads the per-model CPU power tables that GCC ships in CPUOC.dll.
    /// The XML files are embedded into GigabyteLite, so the application does
    /// not depend on GCC at runtime.
    /// </summary>
    internal static class CpuProfileData
    {
        private const string ResourcePrefix = "GigabyteLite.Profiles.";

        public static CpuProfileSet Load(string code, string cpuName)
        {
            if (string.IsNullOrEmpty(code)) return null;
            try
            {
                Assembly asm = Assembly.GetExecutingAssembly();
                using (Stream stream = asm.GetManifestResourceStream(ResourcePrefix + code + ".xml"))
                {
                    if (stream == null) return null;
                    var doc = new XmlDocument();
                    doc.Load(stream);
                    return Parse(doc, code, DetectCpuClass(cpuName));
                }
            }
            catch (Exception ex)
            {
                Log.Error("CPU profile " + code, ex);
                return null;
            }
        }

        public static string DetectCpuClass(string cpuName)
        {
            string name = cpuName ?? "";
            if (name.IndexOf("i9", StringComparison.OrdinalIgnoreCase) >= 0 ||
                name.IndexOf("Ultra 9", StringComparison.OrdinalIgnoreCase) >= 0)
                return "i9";
            if (name.IndexOf("i7", StringComparison.OrdinalIgnoreCase) >= 0 ||
                name.IndexOf("Ultra 7", StringComparison.OrdinalIgnoreCase) >= 0)
                return "i7";
            if (name.IndexOf("i5", StringComparison.OrdinalIgnoreCase) >= 0 ||
                name.IndexOf("Ultra 5", StringComparison.OrdinalIgnoreCase) >= 0)
                return "i5";
            return "i7";
        }

        private static CpuProfileSet Parse(XmlDocument doc, string code, string cpuClass)
        {
            var result = new CpuProfileSet { Code = code, CpuClass = cpuClass };
            XmlNode cpu = doc.SelectSingleNode("/ocsetting/" + cpuClass);
            if (cpu == null) cpu = doc.SelectSingleNode("/ocsetting/i7");
            if (cpu == null)
            {
                foreach (XmlNode node in doc.SelectNodes("/ocsetting/*"))
                {
                    if (node.SelectSingleNode("one") != null)
                    {
                        cpu = node;
                        break;
                    }
                }
            }

            XmlNode gen2 = doc.SelectSingleNode("/ocsetting/Gen2");
            if (gen2 != null)
            {
                result.Gen2 = true;
                result.Quiet = ReadGen2(gen2, "eco1") ?? ReadGen2(gen2, "eco0");
                result.Balanced = ReadGen2(gen2, "normal0") ?? ReadGen2(gen2, "normal1");
                result.Gaming = ReadGen2(gen2, "power");
                result.Turbo = ReadGen2(gen2, "turbo");
                result.GateQuiet = ReadGate(gen2, "eco");
                result.GateBalanced = ReadGate(gen2, "normal");
                result.GateGaming = ReadGate(gen2, "power");
                result.GateTurbo = ReadGate(gen2, "turbo");
            }

            if (result.Quiet == null || result.Balanced == null || result.Gaming == null || result.Turbo == null)
            {
                if (cpu != null)
                {
                    if (result.Quiet == null) result.Quiet = ReadStage(cpu, "one");
                    if (result.Balanced == null) result.Balanced = ReadStage(cpu, "three");
                    if (result.Gaming == null) result.Gaming = ReadStage(cpu, "five");
                    if (result.Turbo == null) result.Turbo = ReadStage(cpu, "six");
                }
            }

            // Older tables sometimes have fewer stages. Fall back to a
            // neighbouring stage instead of leaving a profile without limits.
            if (result.Balanced == null) result.Balanced = result.Quiet;
            if (result.Gaming == null) result.Gaming = result.Balanced;
            if (result.Turbo == null) result.Turbo = result.Gaming;

            if (result.Quiet == null) result.Quiet = new CpuLimit(35, 65, 56);
            if (result.Balanced == null) result.Balanced = new CpuLimit(55, 100, 56);
            if (result.Gaming == null) result.Gaming = new CpuLimit(70, 125, 56);
            if (result.Turbo == null) result.Turbo = new CpuLimit(75, 135, 56);

            // The user-facing rule is that Turbo must be the highest profile
            // and Gaming should stay slightly below it. GCC tables often give
            // Gaming and Turbo identical PL2 values, so cap Gaming at 90% of
            // Turbo PL2 while never increasing it above the table value.
            if (result.Gaming.Pl1 > result.Turbo.Pl1) result.Gaming.Pl1 = result.Turbo.Pl1;
            int gamingCap = (int)Math.Round(result.Turbo.Pl2 * 0.9);
            if (result.Gaming.Pl2 >= result.Turbo.Pl2 && gamingCap < result.Turbo.Pl2)
                result.Gaming.Pl2 = gamingCap;
            if (result.Gaming.Pl2 < result.Gaming.Pl1) result.Gaming.Pl2 = result.Gaming.Pl1;

            Normalize(result.Quiet);
            Normalize(result.Balanced);
            Normalize(result.Gaming);
            Normalize(result.Turbo);

            if (result.GateQuiet <= 0) result.GateQuiet = 85;
            if (result.GateBalanced <= 0) result.GateBalanced = 90;
            if (result.GateGaming <= 0) result.GateGaming = 92;
            if (result.GateTurbo <= 0) result.GateTurbo = 95;
            return result;
        }

        private static void Normalize(CpuLimit limit)
        {
            limit.Pl1 = Settings.Clamp(limit.Pl1, 5, 250);
            limit.Pl2 = Settings.Clamp(limit.Pl2, limit.Pl1, 300);
            limit.Tau = Settings.Clamp(limit.Tau, 1, 300);
        }

        private static CpuLimit ReadGen2(XmlNode gen2, string name)
        {
            XmlNode node = gen2.SelectSingleNode(name);
            if (node == null) return null;
            XmlNode single = node.SelectSingleNode("single");
            XmlNode dbl = node.SelectSingleNode("double");
            CpuLimit a = ReadLimit(single);
            CpuLimit b = ReadLimit(dbl);
            if (a == null) return b;
            if (b == null) return a;
            // Use the higher of the two tables: this is the CPU-only budget,
            // and the EC still enforces the shared CPU+GPU budget.
            var merged = new CpuLimit(
                Math.Max(a.Pl1, b.Pl1),
                Math.Max(a.Pl2, b.Pl2),
                Math.Max(a.Tau, b.Tau));
            merged.AmdFppt = Math.Max(a.AmdFppt, b.AmdFppt);
            merged.AmdSppt = Math.Max(a.AmdSppt, b.AmdSppt);
            merged.AmdSpl = Math.Max(a.AmdSpl, b.AmdSpl);
            return merged;
        }

        private static CpuLimit ReadLimit(XmlNode node)
        {
            if (node == null) return null;
            int pl1 = ReadAttribute(node, "PL1");
            int pl2 = ReadAttribute(node, "PL2");
            int tau = ReadAttribute(node, "TAU");
            int sppt = ReadAttribute(node, "sPPT");
            int fppt = ReadAttribute(node, "fPPT");
            int spl = ReadAttribute(node, "SPL");

            // AMD-таблицы GCC используют sPPT/fPPT/SPL вместо PL1/PL2.
            if (pl1 <= 0 && sppt > 0) pl1 = sppt;
            if (pl2 <= 0 && fppt > 0) pl2 = fppt;
            if (tau <= 0) tau = 56;
            if (pl1 <= 0 && pl2 <= 0 && sppt <= 0 && fppt <= 0) return null;
            return new CpuLimit(pl1, pl2, tau)
            {
                AmdSppt = sppt,
                AmdFppt = fppt,
                AmdSpl = spl
            };
        }

        private static int ReadGate(XmlNode gen2, string name)
        {
            XmlNode node = gen2.SelectSingleNode("gate/" + name);
            return node == null ? 0 : ReadAttribute(node, "tj");
        }

        private static CpuLimit ReadStage(XmlNode cpu, string stage)
        {
            XmlNode node = cpu.SelectSingleNode(stage);
            if (node == null) return null;
            int pl1 = 0, pl2 = 0, tau = 0;
            foreach (XmlNode id in node.SelectNodes("id"))
            {
                XmlAttribute name = id.Attributes["name"];
                if (name == null) continue;
                int value = ParseInt(id.InnerText);
                switch (name.Value)
                {
                    case "pl1": pl1 = value; break;
                    case "pl2": pl2 = value; break;
                    case "time": tau = value; break;
                }
            }
            if (pl1 <= 0 && pl2 <= 0) return null;
            return new CpuLimit(pl1, pl2, tau <= 0 ? 56 : tau);
        }

        private static int ReadAttribute(XmlNode node, string name)
        {
            XmlAttribute attr = node.Attributes[name];
            return attr == null ? 0 : ParseInt(attr.Value);
        }

        private static int ParseInt(string text)
        {
            double value;
            if (double.TryParse((text ?? "").Trim(), NumberStyles.AllowDecimalPoint, CultureInfo.InvariantCulture, out value))
                return (int)Math.Round(value);
            return 0;
        }
    }
}
