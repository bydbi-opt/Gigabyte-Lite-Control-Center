using System;
using System.IO;
using System.Text;
using System.Threading;
using System.Web.Script.Serialization;

namespace GigabyteLite
{
    internal enum FanControlKind
    {
        Classic = 0,
        Independent = 1
    }

    internal sealed class Settings
    {
        private static readonly object SaveLock = new object();

        public int SettingsVersion { get; set; }       // 5 = текущий формат (V0.3: страница «Диск»)

        public string Language { get; set; }           // "en" (по умолчанию) или "ru"
        public bool LanguageSelected { get; set; }      // Пользователь уже выбрал язык
        public bool TestOfferAnswered { get; set; }     // Пользователь уже ответил на предложение теста

        public int TestEcRead { get; set; }             // 0 неизвестно, 1 успешно, 2 ошибка
        public int TestFans { get; set; }
        public int TestMux { get; set; }
        public int TestLighting { get; set; }
        public int TestBattery { get; set; }

        public int FanMode { get; set; }              // 0 Normal, 1 Quiet, 2 Gaming, 3 Turbo, 4 Fixed, 5 Curve
        public int FanFixedPercent { get; set; }      // 25..100
        public int[] CurveTemps { get; set; }
        public int[] CurveDuties { get; set; }        // 25..100 %

        // V0.2: два типа управления вентиляторами.
        public int FanControlType { get; set; }       // 0 = как в GCC, 1 = независимые вентиляторы CPU/GPU
        public int[] IndependentCpuTemps { get; set; }
        public int[] IndependentCpuDuties { get; set; }
        public int[] IndependentGpuTemps { get; set; }
        public int[] IndependentGpuDuties { get; set; }

        public int PowerMode { get; set; }            // 0 balanced, 1 performance, 2 saver
        public int ChargeLimit { get; set; }          // 60, 80, 100

        public int RgbEffect { get; set; }            // FusionLightEffectZoneRgb
        public int RgbColor { get; set; }             // FusionLightColor
        public int RgbBrightness { get; set; }        // 0..100
        public int RgbSpeed { get; set; }             // 0..100
        public int RgbDirection { get; set; }         // 1..4
        public int ZoneLeftR { get; set; }
        public int ZoneLeftG { get; set; }
        public int ZoneLeftB { get; set; }
        public int ZoneCenterR { get; set; }
        public int ZoneCenterG { get; set; }
        public int ZoneCenterB { get; set; }
        public int ZoneRightR { get; set; }
        public int ZoneRightG { get; set; }
        public int ZoneRightB { get; set; }
        public int ZoneBrightness { get; set; }       // 0..100

        public bool LightBarEnabled { get; set; }
        public int LightBarEffect { get; set; }       // FusionLightbarPeripheralsEffect
        public int LightBarColor { get; set; }        // FusionLightColor
        public int LightBarBrightness { get; set; }   // 0..100
        public int LightBarSpeed { get; set; }        // 0..100
        public int LightBarDirection { get; set; }    // 1..4
        public int LightBarCustomR { get; set; }
        public int LightBarCustomG { get; set; }
        public int LightBarCustomB { get; set; }

        public bool KeyboardRgbEnabled { get; set; }

        public int ActiveProfile { get; set; }        // 0 нет, 1 Quiet, 2 Balanced, 3 Gaming, 4 Turbo
        public int Pl1Target { get; set; }
        public int Pl2Target { get; set; }

        public bool MinimizeToTray { get; set; }
        public bool ApplyRgbOnStart { get; set; }
        public bool RestoreFanOnStart { get; set; }
        public bool ShowTempsInTray { get; set; }
        public bool HotkeysEnabled { get; set; }
        public bool AutoCheckUpdates { get; set; }
        public DateTime LastUpdateCheckUtc { get; set; }
        public string SkippedUpdateVersion { get; set; }
        public int LastPage { get; set; }

        public Settings()
        {
            SettingsVersion = 0;

            Language = Loc.English;

            FanMode = 0;
            FanFixedPercent = 60;
            CurveTemps = DefaultCurveTemps();
            CurveDuties = DefaultCurveDuties();
            FanControlType = (int)FanControlKind.Classic;
            IndependentCpuTemps = DefaultIndependentCpuTemps();
            IndependentCpuDuties = DefaultIndependentCpuDuties();
            IndependentGpuTemps = DefaultIndependentGpuTemps();
            IndependentGpuDuties = DefaultIndependentGpuDuties();

            PowerMode = 0;
            ChargeLimit = 100;

            RgbEffect = 1;
            RgbColor = 7;
            RgbBrightness = 60;
            RgbSpeed = 50;
            RgbDirection = 1;
            ZoneLeftR = 255; ZoneLeftG = 0; ZoneLeftB = 0;
            ZoneCenterR = 0; ZoneCenterG = 255; ZoneCenterB = 0;
            ZoneRightR = 0; ZoneRightG = 0; ZoneRightB = 255;
            ZoneBrightness = 60;

            LightBarEnabled = true;
            LightBarEffect = 1;
            LightBarColor = 7;
            LightBarBrightness = 60;
            LightBarSpeed = 50;
            LightBarDirection = 1;
            LightBarCustomR = 255; LightBarCustomG = 255; LightBarCustomB = 255;

            KeyboardRgbEnabled = true;
            ActiveProfile = 0;
            Pl1Target = 0;
            Pl2Target = 0;

            MinimizeToTray = true;
            ApplyRgbOnStart = true;
            RestoreFanOnStart = true;
            ShowTempsInTray = true;
            HotkeysEnabled = true;
            AutoCheckUpdates = true;
            LastUpdateCheckUtc = DateTime.MinValue;
            SkippedUpdateVersion = "";
            LastPage = 0;

            Normalize();
        }

        public static int[] DefaultCurveTemps()
        {
            return new int[] { 45, 48, 51, 54, 57, 60, 63, 66, 69, 72, 76, 80, 84, 88, 92 };
        }

        public static int[] DefaultCurveDuties()
        {
            return new int[] { 30, 32, 34, 36, 38, 40, 44, 48, 52, 56, 60, 68, 76, 84, 92 };
        }

        public static int[] DefaultIndependentCpuTemps()
        {
            return new int[] { 40, 44, 48, 52, 56, 60, 64, 68, 72, 76, 80, 84, 88, 92, 96 };
        }

        public static int[] DefaultIndependentCpuDuties()
        {
            return new int[] { 25, 27, 30, 34, 39, 45, 52, 60, 68, 76, 84, 90, 95, 98, 100 };
        }

        public static int[] DefaultIndependentGpuTemps()
        {
            return new int[] { 35, 40, 45, 50, 55, 60, 65, 70, 75, 78, 81, 84, 87, 90, 95 };
        }

        public static int[] DefaultIndependentGpuDuties()
        {
            return new int[] { 25, 25, 27, 30, 34, 40, 48, 56, 66, 72, 79, 86, 92, 97, 100 };
        }

        private static void NormalizeCurvePair(ref int[] temps, ref int[] duties,
            int[] defaultTemps, int[] defaultDuties)
        {
            if (temps == null || duties == null || temps.Length != 15 || duties.Length != 15)
            {
                temps = (int[])defaultTemps.Clone();
                duties = (int[])defaultDuties.Clone();
                return;
            }
            for (int i = 0; i < 15; i++)
            {
                temps[i] = Clamp(temps[i], 30, 100);
                duties[i] = Clamp(duties[i], 25, 100);
                if (i > 0)
                {
                    if (temps[i] < temps[i - 1]) temps[i] = temps[i - 1];
                    if (duties[i] < duties[i - 1]) duties[i] = duties[i - 1];
                }
            }
        }

        public void Normalize()
        {
            Language = string.Equals(Language, Loc.Russian, StringComparison.OrdinalIgnoreCase)
                ? Loc.Russian
                : Loc.English;

            TestEcRead = NormalizeState(TestEcRead);
            TestFans = NormalizeState(TestFans);
            TestMux = NormalizeState(TestMux);
            TestLighting = NormalizeState(TestLighting);
            TestBattery = NormalizeState(TestBattery);
            ActiveProfile = Clamp(ActiveProfile, 0, 4);
            Pl1Target = Clamp(Pl1Target, 0, 250);
            Pl2Target = Clamp(Pl2Target, 0, 300);
            if (Pl2Target > 0 && Pl2Target < Pl1Target) Pl2Target = Pl1Target;

            int[] temps = CurveTemps;
            int[] duties = CurveDuties;
            NormalizeCurvePair(ref temps, ref duties, DefaultCurveTemps(), DefaultCurveDuties());
            CurveTemps = temps;
            CurveDuties = duties;
            temps = IndependentCpuTemps;
            duties = IndependentCpuDuties;
            NormalizeCurvePair(ref temps, ref duties, DefaultIndependentCpuTemps(), DefaultIndependentCpuDuties());
            IndependentCpuTemps = temps;
            IndependentCpuDuties = duties;
            temps = IndependentGpuTemps;
            duties = IndependentGpuDuties;
            NormalizeCurvePair(ref temps, ref duties, DefaultIndependentGpuTemps(), DefaultIndependentGpuDuties());
            IndependentGpuTemps = temps;
            IndependentGpuDuties = duties;
            FanControlType = Clamp(FanControlType, 0, 1);
            ChargeLimit = ChargeLimit == 60 || ChargeLimit == 80 ? ChargeLimit : 100;
            PowerMode = Clamp(PowerMode, 0, 2);
            FanMode = Clamp(FanMode, 0, 5);
            RgbEffect = NormalizeEffect(RgbEffect);
            RgbColor = NormalizeColor(RgbColor);
            RgbBrightness = Clamp(RgbBrightness, 0, 100);
            RgbSpeed = Clamp(RgbSpeed, 0, 100);
            RgbDirection = Clamp(RgbDirection, 1, 4);
            ZoneLeftR = Clamp(ZoneLeftR, 0, 255); ZoneLeftG = Clamp(ZoneLeftG, 0, 255); ZoneLeftB = Clamp(ZoneLeftB, 0, 255);
            ZoneCenterR = Clamp(ZoneCenterR, 0, 255); ZoneCenterG = Clamp(ZoneCenterG, 0, 255); ZoneCenterB = Clamp(ZoneCenterB, 0, 255);
            ZoneRightR = Clamp(ZoneRightR, 0, 255); ZoneRightG = Clamp(ZoneRightG, 0, 255); ZoneRightB = Clamp(ZoneRightB, 0, 255);
            ZoneBrightness = Clamp(ZoneBrightness, 0, 100);
            LightBarEffect = NormalizeLightBarEffect(LightBarEffect);
            LightBarColor = NormalizeColor(LightBarColor);
            LightBarBrightness = Clamp(LightBarBrightness, 0, 100);
            LightBarSpeed = Clamp(LightBarSpeed, 0, 100);
            LightBarDirection = Clamp(LightBarDirection, 1, 4);
            LightBarCustomR = Clamp(LightBarCustomR, 0, 255);
            LightBarCustomG = Clamp(LightBarCustomG, 0, 255);
            LightBarCustomB = Clamp(LightBarCustomB, 0, 255);
            LastPage = Clamp(LastPage, 0, 6);
        }

        private static int NormalizeColor(int color)
        {
            // В палитре железа нет чёрного (0). Старые настройки с 0 переводим на белый.
            return color >= 1 && color <= 8 ? color : 7;
        }

        private static int NormalizeState(int state)
        {
            return state == (int)FeatureState.Passed || state == (int)FeatureState.Failed
                ? state
                : (int)FeatureState.Unknown;
        }

        private static int NormalizeLightBarEffect(int e)
        {
            if ((e >= 1 && e <= 16) || (e >= 51 && e <= 55)) return e;
            return 1;
        }

        private static int NormalizeEffect(int e)
        {
            if (e == 1 || e == 2 || e == 3 || e == 4 || e == 5 || e == 6 || e == 7 || e == 9) return e;
            return 1;
        }

        public static int Clamp(int v, int min, int max)
        {
            if (v < min) return min;
            if (v > max) return max;
            return v;
        }

        public FeatureState GetFeatureState(Feature feature)
        {
            switch (feature)
            {
                case Feature.EcRead: return (FeatureState)TestEcRead;
                case Feature.Fans: return (FeatureState)TestFans;
                case Feature.Mux: return (FeatureState)TestMux;
                case Feature.Lighting: return (FeatureState)TestLighting;
                case Feature.Battery: return (FeatureState)TestBattery;
            }
            return FeatureState.Unknown;
        }

        public void SetFeatureState(Feature feature, FeatureState state)
        {
            int value = (int)state;
            switch (feature)
            {
                case Feature.EcRead: TestEcRead = value; break;
                case Feature.Fans: TestFans = value; break;
                case Feature.Mux: TestMux = value; break;
                case Feature.Lighting: TestLighting = value; break;
                case Feature.Battery: TestBattery = value; break;
            }
        }

        public bool IsFeaturePassed(Feature feature)
        {
            return GetFeatureState(feature) == FeatureState.Passed;
        }

        public bool IsFeatureFailed(Feature feature)
        {
            return GetFeatureState(feature) == FeatureState.Failed;
        }

        public static Settings Load()
        {
            string path = Log.SettingsPath;
            string[] candidates =
            {
                path,
                path + ".bak",
                path + ".tmp",
                LegacySettingsPath,
                LegacySettingsPath + ".bak"
            };

            foreach (string candidate in candidates)
            {
                try
                {
                    if (string.IsNullOrEmpty(candidate) || !File.Exists(candidate)) continue;
                    var ser = new JavaScriptSerializer();
                    var s = ser.Deserialize<Settings>(File.ReadAllText(candidate));
                    if (s == null) continue;

                    bool migrated = candidate != path || s.SettingsVersion < 5;
                    if (s.SettingsVersion < 2)
                    {
                        // Старые версии не восстанавливали профиль вентиляторов и подсветку
                        // после перезагрузки. Включаем это поведение один раз при миграции.
                        s.RestoreFanOnStart = true;
                        s.ApplyRgbOnStart = true;
                        s.SettingsVersion = 2;
                    }
                    if (s.SettingsVersion < 3)
                    {
                        // У существующей установки язык уже выбран. Тест оборудования
                        // предлагаем один раз после обновления.
                        s.LanguageSelected = true;
                        s.TestOfferAnswered = false;
                        s.KeyboardRgbEnabled = true;
                        s.SettingsVersion = 3;
                    }
                    if (s.SettingsVersion < 4)
                    {
                        // V0.2: по умолчанию сохраняем привычное управление как в GCC.
                        s.FanControlType = (int)FanControlKind.Classic;
                        s.SettingsVersion = 4;
                    }
                    if (s.SettingsVersion < 5)
                    {
                        // V0.3: добавлена страница «Диск» (индекс 4), поэтому
                        // «Подсветка» и «Настройки» сдвинулись на 5 и 6.
                        if (s.LastPage == 4) s.LastPage = 5;
                        else if (s.LastPage == 5) s.LastPage = 6;
                        s.SettingsVersion = 5;
                    }
                    s.Normalize();
                    if (migrated)
                    {
                        Log.Write(Loc.T("Settings loaded from ", "Настройки загружены из ") + candidate);
                        try { s.Save(); } catch { }
                    }
                    return s;
                }
                catch (Exception ex)
                {
                    Log.Error(Loc.T("Failed to read settings: ", "Не удалось прочитать настройки: ") + candidate, ex);
                }
            }

            return new Settings();
        }

        private static string LegacySettingsPath
        {
            get
            {
                return Path.Combine(
                    Environment.GetFolderPath(Environment.SpecialFolder.CommonApplicationData),
                    "AorusLite", "settings.json");
            }
        }

        public void Save()
        {
            lock (SaveLock)
            {
                try
                {
                    Normalize();
                    SettingsVersion = 5;
                    var ser = new JavaScriptSerializer();
                    string json = ser.Serialize(this);
                    string path = Log.SettingsPath;
                    string dir = Path.GetDirectoryName(path);
                    if (!string.IsNullOrEmpty(dir)) Directory.CreateDirectory(dir);

                    string tmp = path + ".tmp";
                    string bak = path + ".bak";

                    Exception last = null;
                    for (int attempt = 0; attempt < 4; attempt++)
                    {
                        try
                        {
                            using (var stream = new FileStream(tmp, FileMode.Create, FileAccess.Write, FileShare.None))
                            using (var writer = new StreamWriter(stream, new UTF8Encoding(false)))
                            {
                                writer.Write(json);
                                writer.Flush();
                                stream.Flush(true);
                            }

                            if (File.Exists(path))
                            {
                                try
                                {
                                    File.Replace(tmp, path, bak, true);
                                }
                                catch
                                {
                                    // На некоторых томах/антивирусах File.Replace недоступен.
                                    try { File.Copy(path, bak, true); } catch { }
                                    File.Copy(tmp, path, true);
                                    try { File.Delete(tmp); } catch { }
                                }
                            }
                            else
                            {
                                File.Move(tmp, path);
                            }

                            try { if (File.Exists(tmp)) File.Delete(tmp); } catch { }
                            return;
                        }
                        catch (Exception ex)
                        {
                            last = ex;
                            Thread.Sleep(60 + attempt * 60);
                        }
                    }
                    throw last ?? new IOException(Loc.T("Failed to save settings.", "Не удалось сохранить настройки."));
                }
                catch (Exception ex)
                {
                    Log.Error(Loc.T("Failed to save settings", "Не удалось сохранить настройки"), ex);
                }
            }
        }
    }
}
