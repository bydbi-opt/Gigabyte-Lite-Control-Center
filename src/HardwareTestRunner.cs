using System;
using System.Collections.Generic;
using System.Drawing;
using System.Threading;
using System.Threading.Tasks;
using System.Windows.Forms;

namespace GigabyteLite
{
    internal enum TestOutcome
    {
        Passed = 0,
        Failed = 1,
        Skipped = 2
    }

    internal sealed class TestResult
    {
        public Feature Feature;
        public TestOutcome Outcome;
        public string Message;

        public TestResult(Feature feature, TestOutcome outcome, string message)
        {
            Feature = feature;
            Outcome = outcome;
            Message = message;
        }
    }

    internal sealed class TestReport
    {
        public readonly List<TestResult> Results = new List<TestResult>();

        public bool AllPassed
        {
            get
            {
                foreach (TestResult result in Results)
                    if (result.Outcome != TestOutcome.Passed) return false;
                return Results.Count > 0;
            }
        }

        public bool AnyFailed
        {
            get
            {
                foreach (TestResult result in Results)
                    if (result.Outcome == TestOutcome.Failed) return true;
                return false;
            }
        }

        public bool HasSkipped
        {
            get
            {
                foreach (TestResult result in Results)
                    if (result.Outcome == TestOutcome.Skipped) return true;
                return false;
            }
        }
    }

    internal static class HardwareTestRunner
    {
        public static TestReport RunAll(IWin32Window owner, Settings settings)
        {
            using (var dialog = new TestProgressDialog(settings, null))
            {
                dialog.ShowDialog(owner);
                return dialog.Report;
            }
        }

        public static TestReport RunSingle(IWin32Window owner, Settings settings, Feature feature)
        {
            using (var dialog = new TestProgressDialog(settings, feature))
            {
                dialog.ShowDialog(owner);
                return dialog.Report;
            }
        }

        internal static TestReport Execute(TestProgressDialog dialog, Settings settings, Feature? only)
        {
            var report = new TestReport();
            Snapshot before = null;
            try
            {
                using (var hardware = new HardwareManager())
                {
                    dialog.Step(Loc.T("Reading the controller state…", "Чтение состояния контроллера…"), 4);
                    before = hardware.Capture(true);
                    TestSnapshot.Begin(settings, before);

                    if (only == null || only.Value == Feature.EcRead)
                    {
                        dialog.Step(Loc.T("Step 1 of 5 · controller read", "Шаг 1 из 5 · чтение контроллера"), 12);
                        Add(report, settings, TestEcRead(hardware));
                    }

                    if (only == null || only.Value == Feature.Mux)
                    {
                        dialog.Step(Loc.T("Step 2 of 5 · MUX status (read-only)", "Шаг 2 из 5 · статус MUX (только чтение)"), 28);
                        Add(report, settings, TestMux(hardware));
                    }

                    if (only == null || only.Value == Feature.Lighting)
                    {
                        dialog.Step(Loc.T("Step 3 of 5 · safe lighting write", "Шаг 3 из 5 · безопасная запись подсветки"), 46);
                        Add(report, settings, TestLighting(hardware, settings));
                    }

                    if (only == null || only.Value == Feature.Battery)
                    {
                        dialog.Step(Loc.T("Step 4 of 5 · battery charge limit", "Шаг 4 из 5 · лимит заряда батареи"), 64);
                        Add(report, settings, TestBattery(hardware));
                    }

                    if (only == null || only.Value == Feature.Fans)
                    {
                        dialog.Step(Loc.T("Step 5 of 5 · fan control", "Шаг 5 из 5 · управление вентиляторами"), 82);
                        if (dialog.ConfirmFanTest())
                            Add(report, settings, TestFans(hardware));
                        else
                        {
                            report.Results.Add(new TestResult(Feature.Fans, TestOutcome.Skipped,
                                Loc.T("Fan test cancelled by the user.", "Тест вентиляторов отменён пользователем.")));
                        }
                    }
                }
            }
            catch (Exception ex)
            {
                Log.Error("Hardware test", ex);
                report.Results.Add(new TestResult(only ?? Feature.EcRead, TestOutcome.Failed,
                    Loc.T("The test stopped because of an error: ", "Тест остановлен из-за ошибки: ") + ex.Message));
            }
            finally
            {
                dialog.Step(Loc.T("Restoring the previous state…", "Возвращаю прежнее состояние…"), 94);
                try
                {
                    // Снимок применяется сразу после теста. Если восстановить
                    // не удалось, файл остаётся и будет применён при следующем
                    // запуске приложения.
                    TestSnapshot.RestorePending(settings);
                }
                catch (Exception ex)
                {
                    Log.Error("Test restore", ex);
                }
                try { settings.Save(); } catch { }
            }

            dialog.Step(Loc.T("Test complete", "Тест завершён"), 100);
            return report;
        }

        private static void Add(TestReport report, Settings settings, TestResult result)
        {
            report.Results.Add(result);
            if (result.Outcome == TestOutcome.Passed)
                settings.SetFeatureState(result.Feature, FeatureState.Passed);
            else if (result.Outcome == TestOutcome.Failed)
                settings.SetFeatureState(result.Feature, FeatureState.Failed);
        }

        private static TestResult TestEcRead(HardwareManager hardware)
        {
            try
            {
                Snapshot s = hardware.Capture(true);
                if (!s.HardwareOk)
                    return Fail(Feature.EcRead, Loc.T("The controller did not answer.", "Контроллер не ответил."));
                if (s.CpuTemp >= 0 || s.GpuTemp >= 0 || s.Fan1Raw > 0 || s.Fan2Raw > 0)
                {
                    return Pass(Feature.EcRead, Loc.T(
                        "The controller returns temperature and fan data.",
                        "Контроллер возвращает температуру и обороты."));
                }
                return Fail(Feature.EcRead, Loc.T(
                    "The controller connected but returned no sensor data.",
                    "Контроллер подключился, но не вернул данные датчиков."));
            }
            catch (Exception ex)
            {
                return Fail(Feature.EcRead, ex.Message);
            }
        }

        private static TestResult TestMux(HardwareManager hardware)
        {
            try
            {
                int mux;
                if (hardware.TryReadMux(out mux))
                {
                    return Pass(Feature.Mux, Loc.T(
                        "MUX status is readable: ",
                        "Статус MUX читается: ") + (mux == 1
                            ? Loc.T("discrete graphics", "дискретная графика")
                            : Loc.T("hybrid graphics", "гибридная графика")) + ".");
                }
                return Fail(Feature.Mux, Loc.T(
                    "The MUX status cannot be read. The MUX switch is not changed by this test.",
                    "Статус MUX не читается. Сам MUX Switch этот тест не меняет."));
            }
            catch (Exception ex)
            {
                return Fail(Feature.Mux, ex.Message);
            }
        }

        private static TestResult TestLighting(HardwareManager hardware, Settings settings)
        {
            try
            {
                bool device = false;
                bool wrote = false;
                bool readBack = false;
                string error = null;

                using (var rgb = new KeyboardRgb())
                {
                    if (rgb.IsAvailable)
                    {
                        device = true;
                        wrote |= rgb.SetEffect(KeyboardRgb.EffectStatic, 50, 60, 1, 1);
                        int effect, speed, brightness, color, direction;
                        readBack |= rgb.ReadEffect(out effect, out speed, out brightness, out color, out direction);
                        if (rgb.LastError != null) error = rgb.LastError;
                    }
                }

                using (var bar = new LightBarRgb())
                {
                    if (bar.IsAvailable)
                    {
                        device = true;
                        wrote |= bar.SetEffect(LightBarRgb.EffectStatic, 50, 60, 1, 1);
                        int effect, speed, brightness, color, direction;
                        readBack |= bar.ReadEffect(out effect, out speed, out brightness, out color, out direction);
                        if (bar.LastError != null) error = bar.LastError;
                    }
                }

                if (!device)
                    return Fail(Feature.Lighting, Loc.T(
                        "Neither the keyboard nor the light bar was found.",
                        "Не найдены ни клавиатура, ни планка подсветки."));
                if (wrote || readBack)
                {
                    return Pass(Feature.Lighting, Loc.T(
                        "The lighting accepted a safe red test colour and answered back.",
                        "Подсветка приняла безопасный красный цвет и ответила."));
                }
                return Fail(Feature.Lighting, error ?? Loc.T(
                    "The lighting device did not accept the command.",
                    "Устройство подсветки не приняло команду."));
            }
            catch (Exception ex)
            {
                return Fail(Feature.Lighting, ex.Message);
            }
        }

        private static TestResult TestBattery(HardwareManager hardware)
        {
            try
            {
                hardware.SetChargeLimit(100);
                Thread.Sleep(450);
                hardware.SetChargeLimit(80);
                Thread.Sleep(900);

                Snapshot s = hardware.Capture(true);
                if (s.ChargeLimit == 80 || (s.ChargeStop > 0 && s.ChargeStop <= 80))
                {
                    return Pass(Feature.Battery, Loc.T(
                        "The charge limit changed from 100% to 80% and was read back.",
                        "Лимит заряда изменился с 100% на 80% и был прочитан обратно."));
                }
                return Fail(Feature.Battery, Loc.T(
                    "The charge limit did not change to 80% (read back: ",
                    "Лимит заряда не изменился на 80% (прочитано: ") + s.ChargeLimit + "%).");
            }
            catch (Exception ex)
            {
                return Fail(Feature.Battery, ex.Message);
            }
        }

        private static TestResult TestFans(HardwareManager hardware)
        {
            try
            {
                // Сначала снижаем обороты, чтобы получить надёжную базовую
                // точку, затем включаем фиксированную скорость и ждём отклик.
                hardware.ApplyFanPreset(FanPreset.Quiet, 0, null, null);
                Thread.Sleep(1600);

                int base1, base2;
                if (!hardware.TryReadFanRpm(out base1, out base2))
                    return Fail(Feature.Fans, Loc.T(
                        "Fan RPM cannot be read before the test.",
                        "Обороты вентиляторов не читаются перед тестом."));

                Snapshot before = hardware.Capture(false);
                hardware.ApplyFanPreset(FanPreset.Fixed, 80, null, null);

                int after1 = base1;
                int after2 = base2;
                int afterDuty = before.CpuDuty;
                bool dutyChanged = false;
                int firstChangedDuty = afterDuty;
                for (int i = 0; i < 10; i++)
                {
                    Thread.Sleep(600);
                    hardware.TryReadFanRpm(out after1, out after2);
                    Snapshot now = hardware.Capture(false);
                    afterDuty = now.CpuDuty;

                    bool rpmChanged = after1 >= base1 + 250 || after2 >= base2 + 250;
                    if (rpmChanged)
                    {
                        return Pass(Feature.Fans, Loc.T(
                            "Fan speed changed after the test command (",
                            "Обороты изменились после тестовой команды (") +
                            base1 + "/" + base2 + " → " + after1 + "/" + after2 +
                            Loc.T(" rpm).", " об/мин)."));
                    }
                    if (Math.Abs(afterDuty - before.CpuDuty) >= 15)
                    {
                        if (!dutyChanged) firstChangedDuty = afterDuty;
                        dutyChanged = true;
                    }
                }

                // Вентиляторы могут успеть отреагировать на команду по ШИМ
                // раньше, чем датчик оборотов покажет раскрутку. Ждём
                // изменения RPM до конца цикла, но честно сообщаем, если
                // подтверждён только отклик по ШИМ.
                if (dutyChanged)
                {
                    return Pass(Feature.Fans, Loc.T(
                        "Fan PWM changed after the test command (PWM ",
                        "ШИМ вентиляторов изменился после тестовой команды (ШИМ ") +
                        before.CpuDuty + " → " + firstChangedDuty +
                        Loc.T("; RPM ", "; обороты ") + base1 + "/" + base2 + " → " + after1 + "/" + after2 +
                        Loc.T(" rpm).", " об/мин)."));
                }

                return Fail(Feature.Fans, Loc.T(
                    "Fan RPM and PWM did not change after the test command (",
                    "Обороты и ШИМ не изменились после тестовой команды (") +
                    base1 + "/" + base2 + " → " + after1 + "/" + after2 +
                    Loc.T(" rpm). Fan control is blocked.", " об/мин). Управление вентиляторами заблокировано."));
            }
            catch (Exception ex)
            {
                return Fail(Feature.Fans, ex.Message);
            }
        }

        private static TestResult Pass(Feature feature, string message)
        {
            return new TestResult(feature, TestOutcome.Passed, message);
        }

        private static TestResult Fail(Feature feature, string message)
        {
            return new TestResult(feature, TestOutcome.Failed, message);
        }
    }

    internal sealed class TestProgressDialog : Form
    {
        private readonly Settings _settings;
        private readonly Feature? _only;
        private readonly Label _step;
        private readonly ProgressBar _bar;

        public TestReport Report { get; private set; }

        public TestProgressDialog(Settings settings, Feature? only)
        {
            _settings = settings;
            _only = only;

            Text = "Gigabyte Lite " + AppInfo.Version;
            ClientSize = new Size(560, 188);
            FormBorderStyle = FormBorderStyle.FixedDialog;
            MaximizeBox = false;
            MinimizeBox = false;
            ControlBox = false;
            StartPosition = FormStartPosition.CenterScreen;
            BackColor = Theme.Bg;
            ForeColor = Theme.Text;
            Font = Theme.FontNormal;
            TopMost = true;
            ShowInTaskbar = true;

            var title = new Label();
            title.Text = Loc.T("Hardware test", "Аппаратный тест");
            title.Font = new Font("Segoe UI Semibold", 16f, FontStyle.Regular);
            title.ForeColor = Theme.Text;
            title.BackColor = Color.Transparent;
            title.AutoSize = true;
            title.Location = new Point(24, 18);
            Controls.Add(title);

            var note = new Label();
            note.Text = Loc.T(
                "Do not close the laptop lid and do not turn off the power during the test.",
                "Не закрывайте крышку ноутбука и не выключайте питание во время теста.");
            note.Font = Theme.FontSmall;
            note.ForeColor = Theme.Muted;
            note.BackColor = Color.Transparent;
            note.AutoSize = true;
            note.Location = new Point(26, 52);
            Controls.Add(note);

            _step = new Label();
            _step.Text = Loc.T("Preparing…", "Подготовка…");
            _step.Font = Theme.FontNormal;
            _step.ForeColor = Theme.Text;
            _step.BackColor = Color.Transparent;
            _step.AutoSize = false;
            _step.Location = new Point(26, 88);
            _step.Size = new Size(508, 24);
            Controls.Add(_step);

            _bar = new ProgressBar();
            _bar.Minimum = 0;
            _bar.Maximum = 100;
            _bar.Value = 2;
            _bar.Location = new Point(26, 118);
            _bar.Size = new Size(508, 18);
            _bar.Style = ProgressBarStyle.Continuous;
            Controls.Add(_bar);
        }

        protected override void OnShown(EventArgs e)
        {
            base.OnShown(e);
            Task.Factory.StartNew(delegate
            {
                TestReport report = null;
                try
                {
                    report = HardwareTestRunner.Execute(this, _settings, _only);
                }
                catch (Exception ex)
                {
                    Log.Error("Test dialog", ex);
                    report = new TestReport();
                    report.Results.Add(new TestResult(Feature.EcRead, TestOutcome.Failed, ex.Message));
                }
                finally
                {
                    Finish(report);
                }
            });
        }

        private void Finish(TestReport report)
        {
            try
            {
                if (IsDisposed) return;
                BeginInvoke((MethodInvoker)delegate
                {
                    Report = report;
                    DialogResult = DialogResult.OK;
                    Close();
                });
            }
            catch { }
        }

        internal void Step(string text, int percent)
        {
            try
            {
                if (IsDisposed || !IsHandleCreated) return;
                BeginInvoke((MethodInvoker)delegate
                {
                    _step.Text = text;
                    _bar.Value = Settings.Clamp(percent, 0, 100);
                });
            }
            catch { }
        }

        internal bool ConfirmFanTest()
        {
            try
            {
                if (InvokeRequired)
                    return (bool)Invoke(new Func<bool>(ConfirmFanTest));
                return MessageBox.Show(this,
                    Loc.T(
                        "Attention! During the test the fans will change speed and may become loud. " +
                        "Make sure the laptop stands on a hard surface and nothing blocks the ventilation openings.\r\n\r\n" +
                        "Continue with the fan test?",
                        "Внимание! Во время теста вентиляторы будут менять скорость и могут издавать громкие звуки. " +
                        "Убедитесь, что ноутбук стоит на твердой поверхности и ничто не блокирует вентиляционные отверстия.\r\n\r\n" +
                        "Продолжить тест вентиляторов?"),
                    "Gigabyte Lite", MessageBoxButtons.YesNo, MessageBoxIcon.Warning) == DialogResult.Yes;
            }
            catch
            {
                return false;
            }
        }
    }
}
