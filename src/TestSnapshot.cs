using System;
using System.IO;
using System.Text;
using System.Web.Script.Serialization;

namespace GigabyteLite
{
    /// <summary>
    /// Снимок состояния оборудования перед аппаратным тестом.
    ///
    /// Файл остаётся на диске, пока тест не завершён. Если приложение
    /// закрылось или ноутбук выключился посреди теста, при следующем запуске
    /// снимок применяется к контроллеру до показа интерфейса.
    /// </summary>
    internal sealed class TestSnapshotData
    {
        public bool Pending { get; set; }
        public DateTime Created { get; set; }

        public int FanMode { get; set; }
        public int FanFixedPercent { get; set; }
        public int[] CurveTemps { get; set; }
        public int[] CurveDuties { get; set; }

        public int FanControlType { get; set; }
        public bool RestoreIndependent { get; set; }
        public int[] IndependentCpuTemps { get; set; }
        public int[] IndependentCpuDuties { get; set; }
        public int[] IndependentGpuTemps { get; set; }
        public int[] IndependentGpuDuties { get; set; }

        public int ChargeLimit { get; set; }

        public bool KeyboardRgbEnabled { get; set; }
        public int RgbEffect { get; set; }
        public int RgbColor { get; set; }
        public int RgbBrightness { get; set; }
        public int RgbSpeed { get; set; }
        public int RgbDirection { get; set; }
        public int ZoneLeftR { get; set; }
        public int ZoneLeftG { get; set; }
        public int ZoneLeftB { get; set; }
        public int ZoneCenterR { get; set; }
        public int ZoneCenterG { get; set; }
        public int ZoneCenterB { get; set; }
        public int ZoneRightR { get; set; }
        public int ZoneRightG { get; set; }
        public int ZoneRightB { get; set; }
        public int ZoneBrightness { get; set; }

        public bool LightBarEnabled { get; set; }
        public int LightBarEffect { get; set; }
        public int LightBarColor { get; set; }
        public int LightBarBrightness { get; set; }
        public int LightBarSpeed { get; set; }
        public int LightBarDirection { get; set; }
        public int LightBarCustomR { get; set; }
        public int LightBarCustomG { get; set; }
        public int LightBarCustomB { get; set; }

        public int Pl1 { get; set; }
        public int Pl2 { get; set; }
    }

    internal static class TestSnapshot
    {
        private static readonly object Sync = new object();

        public static string FilePath
        {
            get { return Path.Combine(Log.RootDir, "test-snapshot.json"); }
        }

        public static void Begin(Settings settings, Snapshot hardware)
        {
            if (settings == null) return;
            lock (Sync)
            {
                try
                {
                    var data = new TestSnapshotData
                    {
                        Pending = true,
                        Created = DateTime.Now,

                        FanMode = settings.FanMode,
                        FanFixedPercent = settings.FanFixedPercent,
                        CurveTemps = (int[])settings.CurveTemps.Clone(),
                        CurveDuties = (int[])settings.CurveDuties.Clone(),
                        FanControlType = settings.FanControlType,
                        IndependentCpuTemps = (int[])settings.IndependentCpuTemps.Clone(),
                        IndependentCpuDuties = (int[])settings.IndependentCpuDuties.Clone(),
                        IndependentGpuTemps = (int[])settings.IndependentGpuTemps.Clone(),
                        IndependentGpuDuties = (int[])settings.IndependentGpuDuties.Clone(),
                        ChargeLimit = settings.ChargeLimit,

                        KeyboardRgbEnabled = settings.KeyboardRgbEnabled,
                        RgbEffect = settings.RgbEffect,
                        RgbColor = settings.RgbColor,
                        RgbBrightness = settings.RgbBrightness,
                        RgbSpeed = settings.RgbSpeed,
                        RgbDirection = settings.RgbDirection,
                        ZoneLeftR = settings.ZoneLeftR, ZoneLeftG = settings.ZoneLeftG, ZoneLeftB = settings.ZoneLeftB,
                        ZoneCenterR = settings.ZoneCenterR, ZoneCenterG = settings.ZoneCenterG, ZoneCenterB = settings.ZoneCenterB,
                        ZoneRightR = settings.ZoneRightR, ZoneRightG = settings.ZoneRightG, ZoneRightB = settings.ZoneRightB,
                        ZoneBrightness = settings.ZoneBrightness,

                        LightBarEnabled = settings.LightBarEnabled,
                        LightBarEffect = settings.LightBarEffect,
                        LightBarColor = settings.LightBarColor,
                        LightBarBrightness = settings.LightBarBrightness,
                        LightBarSpeed = settings.LightBarSpeed,
                        LightBarDirection = settings.LightBarDirection,
                        LightBarCustomR = settings.LightBarCustomR,
                        LightBarCustomG = settings.LightBarCustomG,
                        LightBarCustomB = settings.LightBarCustomB,

                        Pl1 = settings.Pl1Target,
                        Pl2 = settings.Pl2Target
                    };

                    // Реальное состояние EC важнее сохранённого профиля:
                    // после сбоя возвращаем именно его. Независимый режим
                    // хранится в настройках и восстанавливается своими кривыми.
                    if (hardware != null && hardware.HardwareOk)
                    {
                        if (settings.FanControlType == (int)FanControlKind.Independent &&
                            hardware.FixedFan && hardware.StepFan)
                        {
                            data.FanControlType = (int)FanControlKind.Independent;
                            data.RestoreIndependent = true;
                        }
                        else
                        {
                            data.RestoreIndependent = false;
                            FanPreset preset = hardware.DetectPreset();
                            data.FanMode = (int)preset;
                            if (preset == FanPreset.Fixed && hardware.FixedSpeed > 0)
                                data.FanFixedPercent = HardwareManager.DutyToPercent(hardware.FixedSpeed);
                        }
                        if (hardware.ChargeStop > 0)
                            data.ChargeLimit = hardware.ChargeLimit;
                    }
                    else
                    {
                        data.RestoreIndependent = settings.FanControlType == (int)FanControlKind.Independent;
                    }

                    var ser = new JavaScriptSerializer();
                    string json = ser.Serialize(data);
                    string path = FilePath;
                    string tmp = path + ".tmp";
                    File.WriteAllText(tmp, json, new UTF8Encoding(false));
                    if (File.Exists(path)) File.Delete(path);
                    File.Move(tmp, path);
                    Log.Write(Loc.T("Test snapshot saved", "Снимок для теста сохранён"));
                }
                catch (Exception ex)
                {
                    Log.Error("Test snapshot save", ex);
                }
            }
        }

        public static void Complete()
        {
            lock (Sync)
            {
                try
                {
                    if (File.Exists(FilePath)) File.Delete(FilePath);
                }
                catch (Exception ex)
                {
                    Log.Error("Test snapshot delete", ex);
                }
            }
        }

        /// <summary>
        /// Применяет незавершённый снимок. Вызывается до создания MainForm,
        /// чтобы тестовые значения не остались в контроллере после сбоя.
        /// </summary>
        public static bool RestorePending(Settings settings)
        {
            if (settings == null) return false;
            lock (Sync)
            {
                string path = FilePath;
                if (!File.Exists(path)) return false;

                TestSnapshotData data;
                try
                {
                    var ser = new JavaScriptSerializer();
                    data = ser.Deserialize<TestSnapshotData>(File.ReadAllText(path));
                }
                catch (Exception ex)
                {
                    Log.Error("Test snapshot read", ex);
                    return false;
                }

                if (data == null || !data.Pending) return false;
                Log.Write(Loc.T("Unfinished hardware test found: restoring the previous state",
                    "Найден незавершённый аппаратный тест: возвращаю прежнее состояние"));

                bool allOk = true;

                try
                {
                    using (var hardware = new HardwareManager())
                    {
                        try
                        {
                            if (data.RestoreIndependent)
                            {
                                // Независимое управление — это фоновый замкнутый
                                // контур, а не статичное состояние EC. Временный
                                // HardwareManager остановится сразу после
                                // восстановления, поэтому возвращаем EC в безопасный
                                // классический режим; MainForm сразу запустит контур
                                // по сохранённым кривым, если восстановление профиля
                                // при запуске включено.
                                FanPreset safe = (FanPreset)Settings.Clamp(data.FanMode, 0, 5);
                                if (safe == FanPreset.Curve)
                                {
                                    try
                                    {
                                        HardwareManager.ValidateCurve(data.CurveTemps, data.CurveDuties);
                                    }
                                    catch
                                    {
                                        safe = FanPreset.Gaming;
                                    }
                                }
                                hardware.ApplyFanPreset(safe, data.FanFixedPercent, data.CurveTemps, data.CurveDuties);
                                Log.Write(Loc.T("Test snapshot: EC returned to a safe GCC-like fan mode; independent control will be restarted by the main window",
                                    "Снимок теста: EC возвращён в безопасный классический режим вентиляторов; независимое управление перезапустит главное окно"));
                            }
                            else
                            {
                                hardware.ApplyFanPreset((FanPreset)Settings.Clamp(data.FanMode, 0, 5),
                                    data.FanFixedPercent, data.CurveTemps, data.CurveDuties);
                                Log.Write(Loc.T("Test snapshot: fan state restored", "Снимок теста: состояние вентиляторов восстановлено"));
                            }
                        }
                        catch (Exception ex)
                        {
                            allOk = false;
                            Log.Error("Test snapshot fan restore", ex);
                        }

                        try
                        {
                            hardware.SetChargeLimit(data.ChargeLimit);
                            Log.Write(Loc.T("Test snapshot: charge limit restored", "Снимок теста: лимит заряда восстановлен"));
                        }
                        catch (Exception ex)
                        {
                            allOk = false;
                            Log.Error("Test snapshot charge restore", ex);
                        }
                    }
                }
                catch (Exception ex)
                {
                    allOk = false;
                    Log.Error("Test snapshot hardware restore", ex);
                }

                try
                {
                    if (data.Pl1 > 0 && data.Pl2 > 0)
                    {
                        string error;
                        if (!CpuPowerLimit.TryApply(new CpuLimit(data.Pl1, data.Pl2, 56), out error))
                        {
                            // Для Intel без драйвера это ожидаемо и не считается
                            // сбоем восстановления остальных настроек.
                            Log.Write(Loc.T("Test snapshot: PL1/PL2 not restored: ", "Снимок теста: PL1/PL2 не восстановлены: ") + (error ?? ""));
                        }
                    }
                }
                catch (Exception ex)
                {
                    Log.Error("Test snapshot PL restore", ex);
                }

                try
                {
                    if (data.KeyboardRgbEnabled)
                    {
                        using (var rgb = new KeyboardRgb())
                        {
                            if (!rgb.ApplyFromSettings(ToSettings(data)))
                                Log.Write(Loc.T("Test snapshot: keyboard lighting not restored", "Снимок теста: подсветка клавиатуры не восстановлена"));
                        }
                    }
                    else
                    {
                        using (var rgb = new KeyboardRgb())
                        {
                            if (!rgb.SetOff())
                                Log.Write(Loc.T("Test snapshot: keyboard lighting not turned off", "Снимок теста: подсветка клавиатуры не выключена"));
                        }
                    }
                }
                catch (Exception ex)
                {
                    Log.Error("Test snapshot keyboard restore", ex);
                }

                bool hasLightBar = ModelCatalog.Current != null &&
                    (ModelCatalog.Current.HasLightBar || ModelCatalog.Current.HasProjectionLight);
                if (hasLightBar)
                {
                    try
                    {
                        using (var bar = new LightBarRgb())
                        {
                            bool ok = data.LightBarEnabled
                                ? bar.ApplyFromSettings(ToSettings(data))
                                : bar.SetOff();
                            if (!ok)
                                Log.Write(data.LightBarEnabled
                                    ? Loc.T("Test snapshot: light bar not restored", "Снимок теста: планка подсветки не восстановлена")
                                    : Loc.T("Test snapshot: light bar not turned off", "Снимок теста: планка подсветки не выключена"));
                        }
                    }
                    catch (Exception ex)
                    {
                        Log.Error("Test snapshot light bar restore", ex);
                    }
                }

                // Настройки приложения тоже возвращаем к снимку.
                ApplyToSettings(data, settings);
                try { settings.Save(); } catch { }

                if (allOk)
                {
                    try { File.Delete(path); } catch { }
                    Log.Write(Loc.T("Test snapshot restored", "Снимок теста восстановлен"));
                }
                else
                {
                    Log.Write(Loc.T("Test snapshot partially restored; will retry on next launch",
                        "Снимок теста восстановлен частично; повторю при следующем запуске"));
                }
                return allOk;
            }
        }

        private static Settings ToSettings(TestSnapshotData data)
        {
            var s = new Settings();
            ApplyToSettings(data, s);
            return s;
        }

        private static void ApplyToSettings(TestSnapshotData data, Settings s)
        {
            s.FanMode = data.FanMode;
            s.FanFixedPercent = data.FanFixedPercent;
            if (data.CurveTemps != null && data.CurveTemps.Length == 15) s.CurveTemps = (int[])data.CurveTemps.Clone();
            if (data.CurveDuties != null && data.CurveDuties.Length == 15) s.CurveDuties = (int[])data.CurveDuties.Clone();
            s.FanControlType = Settings.Clamp(data.FanControlType, 0, 1);
            if (data.IndependentCpuTemps != null && data.IndependentCpuTemps.Length == 15) s.IndependentCpuTemps = (int[])data.IndependentCpuTemps.Clone();
            if (data.IndependentCpuDuties != null && data.IndependentCpuDuties.Length == 15) s.IndependentCpuDuties = (int[])data.IndependentCpuDuties.Clone();
            if (data.IndependentGpuTemps != null && data.IndependentGpuTemps.Length == 15) s.IndependentGpuTemps = (int[])data.IndependentGpuTemps.Clone();
            if (data.IndependentGpuDuties != null && data.IndependentGpuDuties.Length == 15) s.IndependentGpuDuties = (int[])data.IndependentGpuDuties.Clone();
            s.ChargeLimit = data.ChargeLimit;

            s.KeyboardRgbEnabled = data.KeyboardRgbEnabled;
            s.RgbEffect = data.RgbEffect;
            s.RgbColor = data.RgbColor;
            s.RgbBrightness = data.RgbBrightness;
            s.RgbSpeed = data.RgbSpeed;
            s.RgbDirection = data.RgbDirection;
            s.ZoneLeftR = data.ZoneLeftR; s.ZoneLeftG = data.ZoneLeftG; s.ZoneLeftB = data.ZoneLeftB;
            s.ZoneCenterR = data.ZoneCenterR; s.ZoneCenterG = data.ZoneCenterG; s.ZoneCenterB = data.ZoneCenterB;
            s.ZoneRightR = data.ZoneRightR; s.ZoneRightG = data.ZoneRightG; s.ZoneRightB = data.ZoneRightB;
            s.ZoneBrightness = data.ZoneBrightness;

            s.LightBarEnabled = data.LightBarEnabled;
            s.LightBarEffect = data.LightBarEffect;
            s.LightBarColor = data.LightBarColor;
            s.LightBarBrightness = data.LightBarBrightness;
            s.LightBarSpeed = data.LightBarSpeed;
            s.LightBarDirection = data.LightBarDirection;
            s.LightBarCustomR = data.LightBarCustomR;
            s.LightBarCustomG = data.LightBarCustomG;
            s.LightBarCustomB = data.LightBarCustomB;

            s.Pl1Target = data.Pl1;
            s.Pl2Target = data.Pl2;
            s.Normalize();
        }
    }
}
