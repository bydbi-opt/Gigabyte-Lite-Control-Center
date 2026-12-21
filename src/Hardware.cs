using System;
using System.Collections.Generic;
using System.Threading;
using System.Windows.Forms;

namespace GigabyteLite
{
    internal enum FanPreset
    {
        Normal = 0,
        Quiet = 1,
        Gaming = 2,
        Turbo = 3,
        Fixed = 4,
        Curve = 5
    }

    internal sealed class Snapshot
    {
        public bool HardwareOk;
        public DateTime Time;

        public int CpuTemp = -1;
        public int GpuTemp = -1;
        public int Fan1Raw;
        public int Fan2Raw;
        public int Fan3Raw;
        public int Fan4Raw;
        public int CpuDuty;
        public int GpuDuty;
        public int Fan3Duty;
        public int Fan4Duty;

        public bool AutoFan;
        public bool FixedFan;
        public bool StepFan;
        public bool QuietMode;
        public int FixedSpeed;

        public int ChargePolicy;
        public int ChargeStop;
        public int Mux;
        public int BatteryHealth;
        public int BatteryCycles;
        public int BatteryPercent;
        public bool AcOnline;

        public int Fan1Rpm { get { return DecodeRpm(Fan1Raw); } }
        public int Fan2Rpm { get { return DecodeRpm(Fan2Raw); } }
        public int Fan3Rpm { get { return DecodeRpm(Fan3Raw); } }
        public int Fan4Rpm { get { return DecodeRpm(Fan4Raw); } }

        /// <summary>
        /// Обороты вентилятора, управляемого каналом CPU (SetFixedFanSpeed /
        /// GetCPUFanDuty). На платформе AORUS 15 9KF тахометрические каналы
        /// getRpm1/getRpm2 перепутаны относительно ШИМ-каналов.
        /// </summary>
        public int CpuFanRpm
        {
            get { return HardwareManager.TachChannelsSwapped ? Fan2Rpm : Fan1Rpm; }
        }

        /// <summary>Обороты вентилятора, управляемого каналом GPU (SetGPUFanDuty).</summary>
        public int GpuFanRpm
        {
            get { return HardwareManager.TachChannelsSwapped ? Fan1Rpm : Fan2Rpm; }
        }

        public static int DecodeRpm(int raw)
        {
            if (raw <= 0) return 0;
            ushort v = (ushort)(raw & 0xFFFF);
            return (v & 0xFF) * 256 + ((v >> 8) & 0xFF);
        }

        public FanPreset DetectPreset()
        {
            if (FixedFan && StepFan)
                return FixedSpeed >= 225 ? FanPreset.Turbo : FanPreset.Fixed;
            if (StepFan)
                return FanPreset.Curve;
            if (AutoFan)
                return FanPreset.Gaming;
            if (QuietMode)
                return FanPreset.Quiet;
            return FanPreset.Normal;
        }

        public int ChargeLimit
        {
            get
            {
                if (ChargePolicy == 0 && ChargeStop >= 100) return 100;
                if (ChargeStop <= 60) return 60;
                if (ChargeStop <= 80) return 80;
                return 100;
            }
        }
    }

    internal sealed class IndependentFanStatus
    {
        public bool Active;
        public DateTime Updated;
        public int CpuTemp = -1;
        public int GpuTemp = -1;
        public int CpuPercent;
        public int GpuPercent;
        public int CpuDuty;
        public int GpuDuty;
        public int CpuActualDuty;
        public int GpuActualDuty;
        public int ExtraDuty;
        public int CpuRpm;
        public int GpuRpm;
        public bool ExtraFans;
        public bool Blocked;
        public string Error;

        public IndependentFanStatus Clone()
        {
            return (IndependentFanStatus)MemberwiseClone();
        }
    }

    internal sealed class HardwareManager : IDisposable
    {
        public static readonly int[] DutyPercents = { 25, 30, 35, 40, 45, 50, 55, 60, 65, 70, 75, 80, 85, 90, 95, 100 };
        public static readonly int[] DutyValues = { 57, 68, 80, 91, 103, 114, 125, 137, 148, 160, 171, 183, 194, 206, 217, 229 };
        private const int IndependentPeriodMs = 500;

        /// <summary>
        /// На AORUS 15 9KF (платформа X5LBVF) getRpm2 соответствует каналу
        /// CPU (SetFixedFanSpeed), а getRpm1 — каналу GPU (SetGPUFanDuty).
        /// Для остальных моделей используется прямое соответствие каналов.
        /// </summary>
        public static bool TachChannelsSwapped
        {
            get
            {
                ModelInfo info = ModelCatalog.Current;
                return info != null && string.Equals(info.Code, "X5LBVF", StringComparison.OrdinalIgnoreCase);
            }
        }

        private readonly object _opLock = new object();
        private readonly object _independentStatusLock = new object();
        private readonly GbWmi _wmi = new GbWmi();
        private readonly GpuTemperatureReader _gpuTemperature;
        private System.Threading.Timer _timer;
        private int _busy;
        private int _tick;
        private int _forceFull;
        private volatile bool _running;
        private volatile bool _paused;
        private string _lastError;

        private volatile bool _independentActive;
        private int _independentBusy;
        private System.Threading.Timer _independentTimer;
        private int[] _independentCpuTemps;
        private int[] _independentCpuDuties;
        private int[] _independentGpuTemps;
        private int[] _independentGpuDuties;
        private int _independentCpuDuty;
        private int _independentGpuDuty;
        private int _independentExtraDuty;
        private volatile bool _independentBlockedRaised;
        private volatile bool _independentReassert;
        private int _independentGeneration;
        private string _independentLastError;
        private IndependentFanStatus _independentStatus = new IndependentFanStatus();

        public event EventHandler<Snapshot> Updated;
        public event EventHandler<string> ConnectionError;
        public event EventHandler<IndependentFanStatus> IndependentUpdated;
        public event EventHandler IndependentBlocked;
        public event EventHandler<string> IndependentError;

        public Snapshot Last { get; private set; }
        public bool HasHardware { get { return _wmi.IsConnected; } }
        public string InstanceName { get { return _wmi.InstanceName; } }
        public Func<bool> IndependentWriteGuard { get; set; }
        public bool IndependentRunning { get { return _independentActive; } }
        public IndependentFanStatus IndependentState
        {
            get
            {
                lock (_independentStatusLock)
                    return (_independentStatus ?? new IndependentFanStatus()).Clone();
            }
        }
        public int FanCount
        {
            get
            {
                if (ModelCatalog.Current != null) return ModelCatalog.Current.FanCount;
                return 2;
            }
        }

        public HardwareManager()
        {
            _gpuTemperature = new GpuTemperatureReader(_wmi);
            Last = new Snapshot();
        }

        public void Start()
        {
            if (_running) return;
            _running = true;
            _timer = new System.Threading.Timer(OnTimer, null, 150, 2000);
        }

        public void Stop()
        {
            _running = false;
            if (_timer != null)
            {
                _timer.Dispose();
                _timer = null;
            }
        }

        public void RefreshNow()
        {
            Interlocked.Exchange(ref _forceFull, 3);
            ThreadPool.QueueUserWorkItem(delegate { Poll(); });
        }

        /// <summary>
        /// Приостановить фоновый опрос и независимый регулятор на время
        /// аппаратного теста. Ждёт завершения уже начатого такта, чтобы тест
        /// не пересекался с записью в EC.
        /// </summary>
        public void Pause()
        {
            _paused = true;
            lock (_opLock) { }
        }

        public void Resume()
        {
            // Сначала помечаем необходимость заново выставить fixed-флаги: после
            // теста или сна EC мог перейти в другой режим.
            _independentReassert = true;
            _paused = false;
            RefreshNow();
        }

        public Snapshot Capture(bool full)
        {
            lock (_opLock)
            {
                return ReadSnapshotInternal(full);
            }
        }

        public bool Probe(out string error)
        {
            return _wmi.Probe(out error);
        }

        public bool TryReadMux(out int mux)
        {
            lock (_opLock)
            {
                if (_wmi.TryGetInt("GetPEG2orSG2", out mux)) return true;
                if (_wmi.TryGetInt("GetPEGorSG", out mux)) return true;
                mux = 0;
                return false;
            }
        }

        public bool TryReadFanRpm(out int fan1, out int fan2)
        {
            int fan3, fan4;
            return TryReadFanRpm(out fan1, out fan2, out fan3, out fan4);
        }

        public bool TryReadFanRpm(out int fan1, out int fan2, out int fan3, out int fan4)
        {
            fan1 = 0;
            fan2 = 0;
            fan3 = 0;
            fan4 = 0;
            int raw;
            bool a = _wmi.TryGetInt("getRpm1", out raw);
            if (a) fan1 = Snapshot.DecodeRpm(raw);
            bool b = _wmi.TryGetInt("getRpm2", out raw);
            if (b) fan2 = Snapshot.DecodeRpm(raw);
            bool c = _wmi.TryGetIntOptional("getRpm3", out raw);
            if (c) fan3 = Snapshot.DecodeRpm(raw);
            bool d = _wmi.TryGetIntOptional("getRpm4", out raw);
            if (d) fan4 = Snapshot.DecodeRpm(raw);
            return a || b || c || d;
        }

        private void OnTimer(object state)
        {
            Poll();
        }

        private void Poll()
        {
            if (_paused) return;
            if (Interlocked.Exchange(ref _busy, 1) == 1) return;
            try
            {
                Snapshot s;
                lock (_opLock)
                {
                    int tick = _tick++;
                    bool full = (tick % 5) == 0;
                    if (Interlocked.CompareExchange(ref _forceFull, 0, 0) > 0)
                    {
                        full = true;
                        Interlocked.Decrement(ref _forceFull);
                    }
                    s = ReadSnapshotInternal(full);
                }
                Last = s;
                var handler = Updated;
                if (handler != null)
                {
                    try { handler(this, s); } catch (Exception ex) { Log.Error("UI update", ex); }
                }
                if (_lastError != null)
                {
                    _lastError = null;
                    var eh = ConnectionError;
                    if (eh != null) eh(this, null);
                }
            }
            catch (Exception ex)
            {
                string text = ex.Message;
                if (text != _lastError || _lastError == null)
                {
                    _lastError = text;
                    Log.Error("Equipment polling", ex);
                    try { _wmi.Dispose(); } catch { }
                    var handler = ConnectionError;
                    if (handler != null)
                    {
                        try { handler(this, text); } catch { }
                    }
                    Last = new Snapshot { HardwareOk = false, Time = DateTime.Now };
                }
            }
            finally
            {
                Interlocked.Exchange(ref _busy, 0);
            }
        }

        private Snapshot ReadSnapshotInternal(bool full)
        {
            if (!_wmi.IsConnected)
            {
                string err;
                if (!_wmi.TryConnect(out err))
                    throw new InvalidOperationException(err);
            }

            var s = new Snapshot { HardwareOk = true, Time = DateTime.Now };
            int v;

            if (_wmi.TryGetInt("getCpuTemp", out v) && IsValidTemperature(v)) s.CpuTemp = v;
            if (_gpuTemperature.TryRead(out v, true)) s.GpuTemp = v;
            if (_wmi.TryGetInt("getRpm1", out v)) s.Fan1Raw = v;
            if (_wmi.TryGetInt("getRpm2", out v)) s.Fan2Raw = v;
            if (_wmi.TryGetIntOptional("getRpm3", out v)) s.Fan3Raw = v;
            if (_wmi.TryGetIntOptional("getRpm4", out v)) s.Fan4Raw = v;
            if (_wmi.TryGetInt("GetCPUFanDuty", out v)) s.CpuDuty = v;
            if (_wmi.TryGetInt("GetGPUFanDuty", out v)) s.GpuDuty = v;
            if (_wmi.TryGetIntOptional("GetFan3Duty", out v)) s.Fan3Duty = v;
            if (_wmi.TryGetIntOptional("GetFan4Duty", out v)) s.Fan4Duty = v;

            if (_wmi.TryGetInt("GetAutoFanStatus", out v)) s.AutoFan = v != 0;
            if (_wmi.TryGetInt("GetFixedFanStatus", out v)) s.FixedFan = v != 0;
            if (_wmi.TryGetInt("GetStepFanStatus", out v)) s.StepFan = v != 0;
            if (_wmi.TryGetInt("GetNvThermalTarget", out v)) s.QuietMode = v != 0;
            if (_wmi.TryGetInt("GetFixedFanSpeed", out v)) s.FixedSpeed = v;

            if (full)
            {
                if (_wmi.TryGetInt("GetChargePolicy", out v)) s.ChargePolicy = v;
                if (_wmi.TryGetInt("GetChargeStop", out v)) s.ChargeStop = v;
                if (_wmi.TryGetInt("GetPEG2orSG2", out v)) s.Mux = v;
                if (_wmi.TryGetInt("GetBatteryHealth", out v)) s.BatteryHealth = v;
                if (_wmi.TryGetInt("getBattCyc1", out v)) s.BatteryCycles = v;
            }
            else if (Last != null && Last.HardwareOk)
            {
                s.ChargePolicy = Last.ChargePolicy;
                s.ChargeStop = Last.ChargeStop;
                s.Mux = Last.Mux;
                s.BatteryHealth = Last.BatteryHealth;
                s.BatteryCycles = Last.BatteryCycles;
            }

            try
            {
                PowerStatus ps = SystemInformation.PowerStatus;
                s.BatteryPercent = (int)Math.Round(ps.BatteryLifePercent * 100f);
                s.AcOnline = ps.PowerLineStatus == PowerLineStatus.Online;
            }
            catch { }

            return s;
        }

        public void ReadCurve(out int[] temps, out int[] dutyPercents)
        {
            lock (_opLock)
            {
                if (!_wmi.IsConnected)
                {
                    string err;
                    if (!_wmi.TryConnect(out err)) throw new InvalidOperationException(err);
                }
                temps = new int[15];
                dutyPercents = new int[15];
                for (int i = 0; i < 15; i++)
                {
                    int t, v;
                    _wmi.GetFanPoint(i, out t, out v);
                    temps[i] = t;
                    dutyPercents[i] = DutyToPercent(v);
                }
            }
        }

        public static void ValidateIndependentCurve(int[] temps, int[] duties)
        {
            if (temps == null || duties == null || temps.Length != 15 || duties.Length != 15)
                throw new ArgumentException(Loc.T("The curve must contain 15 points.", "Кривая должна содержать 15 точек."));
            ValidateCurve(temps, duties);
            for (int i = 0; i < 15; i++)
            {
                if (temps[i] < 30 || temps[i] > 100)
                    throw new ArgumentException(Loc.T("Curve temperatures must be between 30 and 100 °C.",
                        "Температуры в кривой должны быть в диапазоне 30–100 °C."));
            }
        }

        /// <summary>
        /// Линейная интерполяция кривой «температура → ШИМ». В отличие от
        /// ступенчатой кривой EC, целевой ШИМ пересчитывается непрерывно.
        /// </summary>
        public static int CurveDutyAt(int temp, int[] temps, int[] duties)
        {
            if (temps == null || duties == null || temps.Length != 15 || duties.Length != 15)
                return DutyValues[DutyValues.Length - 1];
            if (temp <= temps[0]) return PercentToDuty(duties[0]);
            for (int i = 0; i < 14; i++)
            {
                if (temp <= temps[i + 1])
                {
                    int t0 = temps[i];
                    int t1 = temps[i + 1];
                    if (t1 <= t0) return PercentToDuty(duties[i + 1]);
                    double k = (double)(temp - t0) / (t1 - t0);
                    double percent = duties[i] + (duties[i + 1] - duties[i]) * k;
                    return PercentToDuty(percent);
                }
            }
            return PercentToDuty(duties[14]);
        }

        /// <summary>
        /// 0 °C и отрицательные значения означают, что датчик недоступен:
        /// EC может вернуть 0 после выхода из игры, и такое значение нельзя
        /// использовать для кривой вентилятора или показывать как температуру.
        /// </summary>
        internal static bool IsValidTemperature(int temp)
        {
            return temp > 0 && temp <= 125;
        }

        private void ReadIndependentRpm(out int cpuRpm, out int gpuRpm)
        {
            int raw;
            int rpm1 = 0;
            int rpm2 = 0;
            if (_wmi.TryGetIntQuiet("getRpm1", out raw)) rpm1 = Snapshot.DecodeRpm(raw);
            if (_wmi.TryGetIntQuiet("getRpm2", out raw)) rpm2 = Snapshot.DecodeRpm(raw);
            if (TachChannelsSwapped)
            {
                cpuRpm = rpm2;
                gpuRpm = rpm1;
            }
            else
            {
                cpuRpm = rpm1;
                gpuRpm = rpm2;
            }
        }

        private void ReadIndependentActualDuty(out int cpuDuty, out int gpuDuty)
        {
            int raw;
            cpuDuty = 0;
            gpuDuty = 0;
            if (_wmi.TryGetIntQuiet("GetCPUFanDuty", out raw)) cpuDuty = raw;
            if (_wmi.TryGetIntQuiet("GetGPUFanDuty", out raw)) gpuDuty = raw;
        }

        private IndependentFanStatus BuildIndependentStatus(bool cpuOk, int cpuTemp, bool gpuOk, int gpuTemp,
            int cpuDuty, int gpuDuty, int extraDuty, string error)
        {
            int cpuRpm, gpuRpm, actualCpu, actualGpu;
            ReadIndependentRpm(out cpuRpm, out gpuRpm);
            ReadIndependentActualDuty(out actualCpu, out actualGpu);
            return new IndependentFanStatus
            {
                Active = true,
                Blocked = false,
                Updated = DateTime.Now,
                CpuTemp = cpuOk ? cpuTemp : -1,
                GpuTemp = gpuOk ? gpuTemp : -1,
                CpuPercent = DutyToPercent(cpuDuty),
                GpuPercent = DutyToPercent(gpuDuty),
                CpuDuty = cpuDuty,
                GpuDuty = gpuDuty,
                CpuActualDuty = actualCpu > 0 ? actualCpu : cpuDuty,
                GpuActualDuty = actualGpu > 0 ? actualGpu : gpuDuty,
                ExtraDuty = extraDuty,
                ExtraFans = FanCount > 2,
                CpuRpm = cpuRpm,
                GpuRpm = gpuRpm,
                Error = error
            };
        }

        private void StoreIndependentStatus(IndependentFanStatus status)
        {
            if (status == null) return;
            lock (_independentStatusLock)
                _independentStatus = status.Clone();
        }

        private void RaiseIndependentUpdated(IndependentFanStatus status)
        {
            if (status == null) return;
            var handler = IndependentUpdated;
            if (handler == null) return;
            try { handler(this, status.Clone()); }
            catch (Exception ex) { Log.Error("Independent fan status event", ex); }
        }

        private bool IndependentGuardAllows()
        {
            Func<bool> guard = IndependentWriteGuard;
            if (guard == null) return true;
            try { return guard(); }
            catch (Exception ex)
            {
                Log.Error("Independent fan guard", ex);
                return false;
            }
        }

        private void PublishIndependentBlocked()
        {
            IndependentFanStatus blocked = null;
            bool raise = false;
            lock (_opLock)
            {
                if (!_independentActive || _paused) return;
                if (!_independentBlockedRaised)
                {
                    _independentBlockedRaised = true;
                    raise = true;
                    lock (_independentStatusLock)
                    {
                        IndependentFanStatus s = _independentStatus ?? new IndependentFanStatus();
                        s.Active = true;
                        s.Blocked = true;
                        s.Updated = DateTime.Now;
                        s.Error = Loc.T("GCC is active. Independent fan control is paused.",
                            "GCC активен. Независимое управление вентиляторами приостановлено.");
                        _independentStatus = s.Clone();
                        blocked = s.Clone();
                    }
                }
            }
            if (!raise) return;
            Log.Write(Loc.T("Independent fan control paused: GCC is active or control is locked",
                "Независимое управление вентиляторами приостановлено: GCC активен или управление заблокировано"));
            RaiseIndependentUpdated(blocked);
            var blockedHandler = IndependentBlocked;
            if (blockedHandler != null)
            {
                try { blockedHandler(this, EventArgs.Empty); }
                catch (Exception ex) { Log.Error("Independent blocked event", ex); }
            }
        }

        /// <summary>Останавливает фоновый независимый регулятор без записи в EC.</summary>
        public void StopIndependentFans()
        {
            lock (_opLock)
            {
                StopIndependentInternal();
            }
        }

        /// <summary>
        /// Безопасно завершает независимое управление при выходе из приложения.
        /// Если контур работал и GCC не блокирует запись, возвращает EC в
        /// классический автоматический режим, чтобы вентиляторы не остались
        /// на фиксированном ШИМ без регулятора.
        /// </summary>
        public bool RestoreClassicAutoOnExit(bool gccBlocked)
        {
            lock (_opLock)
            {
                bool wasActive = _independentActive;
                StopIndependentInternal();
                if (!wasActive) return false;
                if (gccBlocked)
                {
                    Log.Write(Loc.T("Exit: automatic fan restore skipped because GCC is active",
                        "Выход: возврат автоматических вентиляторов пропущен, потому что GCC активен"));
                    return false;
                }
                try
                {
                    if (!_wmi.IsConnected)
                    {
                        string err;
                        if (!_wmi.TryConnect(out err))
                        {
                            Log.Write(Loc.T("Exit: could not restore automatic fans: ",
                                "Выход: не удалось вернуть автоматические вентиляторы: ") + (err ?? ""));
                            return false;
                        }
                    }
                    _wmi.Set("SetFixedFanStatus", 0);
                    _wmi.Set("SetStepFanStatus", 0);
                    _wmi.Set("SetAutoFanStatus", 1);
                    _wmi.Set("SetNvThermalTarget", 0);
                    Log.Write(Loc.T("Fans returned to automatic EC control before exit",
                        "Вентиляторы возвращены в автоматический режим EC перед выходом"));
                    return true;
                }
                catch (Exception ex)
                {
                    Log.Error("Exit fan restore", ex);
                    return false;
                }
            }
        }

        /// <summary>Вызывается только под lock(_opLock).</summary>
        private void StopIndependentInternal()
        {
            bool wasActive = _independentActive;
            _independentActive = false;
            _independentReassert = false;
            _independentBlockedRaised = false;
            _independentGeneration++;
            if (_independentTimer != null)
            {
                try { _independentTimer.Dispose(); } catch { }
                _independentTimer = null;
            }
            if (wasActive)
            {
                lock (_independentStatusLock)
                {
                    if (_independentStatus != null)
                    {
                        _independentStatus.Active = false;
                        _independentStatus.Blocked = false;
                    }
                }
                Log.Write(Loc.T("Independent fan control stopped", "Независимое управление вентиляторами остановлено"));
            }
        }

        private void EnterIndependentFlagsLocked()
        {
            _wmi.Set("SetFixedFanStatus", 1);
            _wmi.Set("SetStepFanStatus", 1);
            _wmi.Set("SetAutoFanStatus", 0);
            _wmi.Set("SetNvThermalTarget", 0);
        }

        /// <summary>
        /// Включает независимое управление: вентилятор CPU ведёт только кривая
        /// от температуры CPU, вентилятор GPU — только кривая от температуры GPU.
        /// Дополнительные вентиляторы (если есть в модели) получают максимум из
        /// двух целей. Первые целевые значения записываются сразу, затем фоновая
        /// петля обновляет ШИМ каждые 0,5 с с линейной интерполяцией.
        /// </summary>
        public void StartIndependentFans(int[] cpuTemps, int[] cpuDuties, int[] gpuTemps, int[] gpuDuties)
        {
            ValidateIndependentCurve(cpuTemps, cpuDuties);
            ValidateIndependentCurve(gpuTemps, gpuDuties);
            int[] cpuT = (int[])cpuTemps.Clone();
            int[] cpuD = (int[])cpuDuties.Clone();
            int[] gpuT = (int[])gpuTemps.Clone();
            int[] gpuD = (int[])gpuDuties.Clone();

            if (!IndependentGuardAllows())
            {
                var blockedHandler = IndependentBlocked;
                if (blockedHandler != null)
                {
                    try { blockedHandler(this, EventArgs.Empty); } catch { }
                }
                throw new InvalidOperationException(Loc.T(
                    "GCC is active or control is locked. Independent fan control is blocked.",
                    "GCC активен или управление заблокировано. Независимое управление вентиляторами заблокировано."));
            }

            IndependentFanStatus publish = null;
            lock (_opLock)
            {
                if (!_wmi.IsConnected)
                {
                    string err;
                    if (!_wmi.TryConnect(out err)) throw new InvalidOperationException(err);
                }

                StopIndependentInternal();
                try
                {
                    int cpuTemp, gpuTemp;
                    bool cpuOk = _wmi.TryGetIntQuiet("getCpuTemp", out cpuTemp) && IsValidTemperature(cpuTemp);
                    bool gpuOk = _gpuTemperature.TryRead(out gpuTemp, false);
                    string error = null;
                    if (!cpuOk)
                        error = Loc.T("CPU temperature is unavailable; the CPU fan runs at 100% for safety.",
                            "Температура CPU недоступна; вентилятор CPU работает на 100% для безопасности.");
                    if (!gpuOk)
                        error = (error == null ? "" : error + " ") + Loc.T(
                            "GPU temperature is unavailable; the GPU fan runs at 100% for safety.",
                            "Температура GPU недоступна; вентилятор GPU работает на 100% для безопасности.");

                    int cpuDuty = cpuOk ? CurveDutyAt(cpuTemp, cpuT, cpuD) : PercentToDuty(100);
                    int gpuDuty = gpuOk ? CurveDutyAt(gpuTemp, gpuT, gpuD) : PercentToDuty(100);
                    int extraDuty = Math.Max(cpuDuty, gpuDuty);

                    EnterIndependentFlagsLocked();
                    _wmi.Set("SetFixedFanSpeed", cpuDuty);
                    _wmi.Set("SetGPUFanDuty", gpuDuty);
                    _wmi.TrySetOptional("SetFixedFan3Duty", extraDuty);
                    _wmi.TrySetOptional("SetFixedFan4Duty", extraDuty);

                    _independentCpuTemps = cpuT;
                    _independentCpuDuties = cpuD;
                    _independentGpuTemps = gpuT;
                    _independentGpuDuties = gpuD;
                    _independentCpuDuty = cpuDuty;
                    _independentGpuDuty = gpuDuty;
                    _independentExtraDuty = extraDuty;
                    _independentLastError = error;
                    _independentBlockedRaised = false;
                    _independentReassert = false;

                    var status = BuildIndependentStatus(cpuOk, cpuTemp, gpuOk, gpuTemp, cpuDuty, gpuDuty, extraDuty, error);
                    publish = status;
                    StoreIndependentStatus(status);
                    _independentActive = true;
                    _independentTimer = new System.Threading.Timer(IndependentTick, null, IndependentPeriodMs, IndependentPeriodMs);
                    Log.Write(Loc.T("Independent fan control enabled. CPU duty ",
                        "Независимое управление вентиляторами включено. ШИМ CPU ") + cpuDuty +
                        (cpuOk ? " (" + cpuTemp + " °C)" : "") +
                        Loc.T(", GPU duty ", ", ШИМ GPU ") + gpuDuty +
                        (gpuOk ? " (" + gpuTemp + " °C)" : ""));
                }
                catch
                {
                    _independentActive = false;
                    _independentReassert = false;
                    if (_independentTimer != null)
                    {
                        try { _independentTimer.Dispose(); } catch { }
                        _independentTimer = null;
                    }
                    try
                    {
                        _wmi.Set("SetFixedFanStatus", 0);
                        _wmi.Set("SetStepFanStatus", 0);
                        _wmi.Set("SetAutoFanStatus", 1);
                        _wmi.Set("SetNvThermalTarget", 0);
                    }
                    catch { }
                    throw;
                }
            }

            if (publish != null) RaiseIndependentUpdated(publish);
            RefreshNow();
        }

        private void IndependentTick(object state)
        {
            if (_paused || !_independentActive) return;
            if (Interlocked.Exchange(ref _independentBusy, 1) == 1) return;
            try
            {
                if (!IndependentGuardAllows())
                {
                    PublishIndependentBlocked();
                    return;
                }

                IndependentFanStatus publish = null;
                string fatalError = null;
                bool resumed = false;
                string reassertLog = null;
                int generation = 0;

                lock (_opLock)
                {
                    if (!_independentActive || _paused) return;
                    generation = _independentGeneration;

                    if (_independentBlockedRaised || _independentReassert)
                    {
                        // Пока приложение было заблокировано или на паузе (тест,
                        // сон), EC мог изменить режим. Возвращаем fixed-флаги и
                        // принудительно переписываем целевые ШИМ.
                        resumed = _independentBlockedRaised;
                        _independentBlockedRaised = false;
                        _independentReassert = false;
                        _independentCpuDuty = -1;
                        _independentGpuDuty = -1;
                        _independentExtraDuty = -1;
                        try
                        {
                            EnterIndependentFlagsLocked();
                            reassertLog = resumed
                                ? Loc.T("Independent fan control resumed", "Независимое управление вентиляторами возобновлено")
                                : Loc.T("Independent fan control re-applied after pause", "Независимое управление вентиляторами применено заново после паузы");
                        }
                        catch (Exception ex)
                        {
                            fatalError = Loc.T("EC write failed: ", "Ошибка записи в EC: ") + ex.Message;
                            // Повторим попытку на следующем такте.
                            _independentReassert = true;
                        }
                    }

                    if (fatalError == null)
                    {
                        int cpuTemp, gpuTemp;
                        bool cpuOk = _wmi.TryGetIntQuiet("getCpuTemp", out cpuTemp) && IsValidTemperature(cpuTemp);
                        bool gpuOk = _gpuTemperature.TryRead(out gpuTemp, false);
                        string warning = null;
                        if (!cpuOk)
                            warning = Loc.T("CPU temperature is unavailable; the CPU fan runs at 100% for safety.",
                                "Температура CPU недоступна; вентилятор CPU работает на 100% для безопасности.");
                        if (!gpuOk)
                            warning = (warning == null ? "" : warning + " ") + Loc.T(
                                "GPU temperature is unavailable; the GPU fan runs at 100% for safety.",
                                "Температура GPU недоступна; вентилятор GPU работает на 100% для безопасности.");

                        int cpuDuty = cpuOk ? CurveDutyAt(cpuTemp, _independentCpuTemps, _independentCpuDuties) : PercentToDuty(100);
                        int gpuDuty = gpuOk ? CurveDutyAt(gpuTemp, _independentGpuTemps, _independentGpuDuties) : PercentToDuty(100);
                        int extraDuty = Math.Max(cpuDuty, gpuDuty);
                        string error = warning;

                        try
                        {
                            if (cpuDuty != _independentCpuDuty)
                            {
                                _wmi.Set("SetFixedFanSpeed", cpuDuty);
                                _independentCpuDuty = cpuDuty;
                            }
                            if (gpuDuty != _independentGpuDuty)
                            {
                                _wmi.Set("SetGPUFanDuty", gpuDuty);
                                _independentGpuDuty = gpuDuty;
                            }
                            if (extraDuty != _independentExtraDuty)
                            {
                                _wmi.TrySetOptional("SetFixedFan3Duty", extraDuty);
                                _wmi.TrySetOptional("SetFixedFan4Duty", extraDuty);
                                _independentExtraDuty = extraDuty;
                            }
                        }
                        catch (Exception ex)
                        {
                            fatalError = Loc.T("EC write failed: ", "Ошибка записи в EC: ") + ex.Message;
                            error = warning == null ? fatalError : warning + " " + fatalError;
                        }

                        // Читаем фактические ШИМ и обороты под тем же lock, но
                        // события поднимаем только после его освобождения.
                        publish = BuildIndependentStatus(cpuOk, cpuTemp, gpuOk, gpuTemp, cpuDuty, gpuDuty, extraDuty, error);
                        StoreIndependentStatus(publish);
                    }
                    else
                    {
                        lock (_independentStatusLock)
                        {
                            IndependentFanStatus s = _independentStatus ?? new IndependentFanStatus();
                            s.Active = true;
                            s.Blocked = false;
                            s.Updated = DateTime.Now;
                            s.Error = fatalError;
                            _independentStatus = s.Clone();
                            publish = s.Clone();
                        }
                    }
                }

                // Пока такт выполнялся, регулятор могли остановить или
                // перезапустить с новыми кривыми. В этом случае старый статус
                // и ошибки уже неактуальны.
                if (generation != Volatile.Read(ref _independentGeneration)) return;

                if (!string.IsNullOrEmpty(reassertLog)) Log.Write(reassertLog);
                if (publish != null)
                {
                    RaiseIndependentUpdated(publish);
                    string errorToReport = fatalError ?? publish.Error;
                    if (!string.IsNullOrEmpty(errorToReport))
                    {
                        if (errorToReport != _independentLastError)
                        {
                            _independentLastError = errorToReport;
                            Log.Write("Independent fan loop: " + errorToReport);
                            var errHandler = IndependentError;
                            if (errHandler != null)
                            {
                                try { errHandler(this, errorToReport); } catch { }
                            }
                        }
                    }
                    else
                    {
                        _independentLastError = null;
                    }
                }
            }
            catch (Exception ex)
            {
                string message = ex.Message;
                if (message != _independentLastError)
                {
                    _independentLastError = message;
                    Log.Error("Independent fan loop", ex);
                    var handler = IndependentError;
                    if (handler != null)
                    {
                        try { handler(this, message); } catch { }
                    }
                }
            }
            finally
            {
                Interlocked.Exchange(ref _independentBusy, 0);
            }
        }

        public void ApplyFanPreset(FanPreset preset, int fixedPercent, int[] temps, int[] duties)
        {
            if (preset == FanPreset.Curve)
            {
                if (temps == null || duties == null || temps.Length != 15 || duties.Length != 15)
                    throw new ArgumentException(Loc.T("The curve must contain 15 points.", "Кривая должна содержать 15 точек."));
                ValidateCurve(temps, duties);
            }
            lock (_opLock)
            {
                if (!_wmi.IsConnected)
                {
                    string err;
                    if (!_wmi.TryConnect(out err)) throw new InvalidOperationException(err);
                }

                // Любой классический режим сначала останавливает независимую петлю,
                // чтобы она не перезаписала только что применённые флаги EC.
                StopIndependentInternal();
                try
                {
                    switch (preset)
                    {
                        case FanPreset.Normal:
                            _wmi.Set("SetFixedFanStatus", 0);
                            _wmi.Set("SetStepFanStatus", 0);
                            _wmi.Set("SetAutoFanStatus", 0);
                            _wmi.Set("SetNvThermalTarget", 0);
                            break;
                        case FanPreset.Quiet:
                            _wmi.Set("SetFixedFanStatus", 0);
                            _wmi.Set("SetStepFanStatus", 0);
                            _wmi.Set("SetAutoFanStatus", 0);
                            _wmi.Set("SetNvThermalTarget", 1);
                            break;
                        case FanPreset.Gaming:
                            _wmi.Set("SetFixedFanStatus", 0);
                            _wmi.Set("SetStepFanStatus", 0);
                            _wmi.Set("SetAutoFanStatus", 1);
                            _wmi.Set("SetNvThermalTarget", 0);
                            break;
                        case FanPreset.Turbo:
                            _wmi.Set("SetAutoFanStatus", 0);
                            _wmi.Set("SetNvThermalTarget", 0);
                            _wmi.Set("SetFixedFanSpeed", 229);
                            _wmi.Set("SetGPUFanDuty", 229);
                            _wmi.TrySetOptional("SetFixedFan3Duty", 229);
                            _wmi.TrySetOptional("SetFixedFan4Duty", 229);
                            _wmi.Set("SetStepFanStatus", 1);
                            _wmi.Set("SetFixedFanStatus", 1);
                            break;
                        case FanPreset.Fixed:
                        {
                            int duty = PercentToDuty(fixedPercent);
                            _wmi.Set("SetFixedFanStatus", 1);
                            _wmi.Set("SetStepFanStatus", 1);
                            _wmi.Set("SetAutoFanStatus", 0);
                            _wmi.Set("SetNvThermalTarget", 0);
                            _wmi.Set("SetFixedFanSpeed", duty);
                            _wmi.Set("SetGPUFanDuty", duty);
                            _wmi.TrySetOptional("SetFixedFan3Duty", duty);
                            _wmi.TrySetOptional("SetFixedFan4Duty", duty);
                            break;
                        }
                        case FanPreset.Curve:
                        {
                            if (temps == null || duties == null || temps.Length != 15 || duties.Length != 15)
                                throw new ArgumentException(Loc.T("The curve must contain 15 points.", "Кривая должна содержать 15 точек."));
                            ValidateCurve(temps, duties);
                            _wmi.Set("SetNvThermalTarget", 0);
                            _wmi.Set("SetAutoFanStatus", 0);
                            _wmi.Set("SetFixedFanStatus", 0);
                            _wmi.Set("SetStepFanStatus", 1);
                            for (int i = 0; i < 15; i++)
                            {
                                int t = Settings.Clamp(temps[i], 0, 100);
                                int d = PercentToDuty(duties[i]);
                                _wmi.SetFanPoint(i, t, d);
                                _wmi.TrySetFanPoint("SetFan2IndexValue", i, t, d);
                                _wmi.TrySetFanPoint("SetFan3IndexValue", i, t, d);
                                _wmi.TrySetFanPoint("SetFan4IndexValue", i, t, d);
                            }
                            break;
                        }
                    }
                }
                catch
                {
                    // Если запись классического режима сорвалась на середине,
                    // нельзя оставлять EC в фиксированном или промежуточном
                    // режиме без работающего регулятора: best-effort возвращаем
                    // автоматический режим EC (как в GCC Gaming).
                    try
                    {
                        _wmi.Set("SetFixedFanStatus", 0);
                        _wmi.Set("SetStepFanStatus", 0);
                        _wmi.Set("SetAutoFanStatus", 1);
                        _wmi.Set("SetNvThermalTarget", 0);
                        Log.Write(Loc.T(
                            "Classic fan preset failed; EC returned to automatic fan mode",
                            "Ошибка применения классического режима; EC возвращён в автоматический режим вентиляторов"));
                    }
                    catch (Exception fallbackEx)
                    {
                        Log.Error("Classic fan preset fallback", fallbackEx);
                    }
                    throw;
                }
            }
            RefreshNow();
        }

        public static void ValidateCurve(int[] temps, int[] duties)
        {
            for (int i = 0; i < 15; i++)
            {
                if (i > 0 && temps[i] < temps[i - 1])
                    throw new ArgumentException(Loc.T("Curve temperatures must increase.", "Температуры в кривой должны возрастать."));
                if (i > 0 && duties[i] < duties[i - 1])
                    throw new ArgumentException(Loc.T("Fan speed must not decrease as temperature rises.", "Обороты в кривой не должны снижаться с ростом температуры."));
                if (duties[i] < 25 || duties[i] > 100)
                    throw new ArgumentException(Loc.T("Fan speed must be between 25% and 100%.", "Обороты должны быть в диапазоне 25–100%."));
            }
        }

        public void SetChargeLimit(int limit)
        {
            lock (_opLock)
            {
                if (!_wmi.IsConnected)
                {
                    string err;
                    if (!_wmi.TryConnect(out err)) throw new InvalidOperationException(err);
                }
                if (limit == 100)
                {
                    _wmi.Set("SetChargePolicy", 0);
                    _wmi.Set("SetChargeStop", 100);
                }
                else if (limit == 80)
                {
                    _wmi.Set("SetChargePolicy", 4);
                    _wmi.Set("SetChargeStop", 80);
                }
                else if (limit == 60)
                {
                    _wmi.Set("SetChargePolicy", 4);
                    _wmi.Set("SetChargeStop", 60);
                }
                else
                {
                    throw new ArgumentException(Loc.T("Invalid charge limit: ", "Недопустимый лимит заряда: ") + limit);
                }
            }
            RefreshNow();
        }

        public void SetMux(bool discrete)
        {
            lock (_opLock)
            {
                if (!_wmi.IsConnected)
                {
                    string err;
                    if (!_wmi.TryConnect(out err)) throw new InvalidOperationException(err);
                }
                string first = null;
                if (!_wmi.TrySet("SetPEG2orSG2", discrete ? 1 : 0, out first))
                {
                    string second = null;
                    if (!_wmi.TrySet("SetPEGorSG", discrete ? 1 : 0, out second))
                    {
                        throw new InvalidOperationException(first ?? second ??
                            Loc.T("The MUX method is not available.", "Метод MUX недоступен."));
                    }
                }
            }
            RefreshNow();
        }

        public static int PercentToDuty(int percent)
        {
            return PercentToDuty((double)percent);
        }

        public static int PercentToDuty(double percent)
        {
            if (percent <= DutyPercents[0]) return DutyValues[0];
            if (percent >= DutyPercents[DutyPercents.Length - 1]) return DutyValues[DutyValues.Length - 1];
            for (int i = 0; i < DutyPercents.Length - 1; i++)
            {
                if (percent <= DutyPercents[i + 1])
                {
                    double t = (percent - DutyPercents[i]) / (DutyPercents[i + 1] - DutyPercents[i]);
                    if (t < 0) t = 0;
                    if (t > 1) t = 1;
                    return (int)Math.Round(DutyValues[i] + t * (DutyValues[i + 1] - DutyValues[i]));
                }
            }
            return DutyValues[DutyValues.Length - 1];
        }

        public static int DutyToPercent(int duty)
        {
            if (duty <= DutyValues[0]) return DutyPercents[0];
            if (duty >= DutyValues[DutyValues.Length - 1]) return DutyPercents[DutyPercents.Length - 1];
            for (int i = 0; i < DutyValues.Length - 1; i++)
            {
                if (duty >= DutyValues[i] && duty <= DutyValues[i + 1])
                {
                    double t = (double)(duty - DutyValues[i]) / (DutyValues[i + 1] - DutyValues[i]);
                    return (int)Math.Round(DutyPercents[i] + t * (DutyPercents[i + 1] - DutyPercents[i]));
                }
            }
            return DutyPercents[0];
        }

        public static string PresetName(FanPreset p)
        {
            switch (p)
            {
                case FanPreset.Normal: return Loc.T("Normal", "Обычный");
                case FanPreset.Quiet: return Loc.T("Quiet", "Тихий");
                case FanPreset.Gaming: return Loc.T("Gaming", "Игровой");
                case FanPreset.Turbo: return Loc.T("Turbo", "Турбо");
                case FanPreset.Fixed: return Loc.T("Fixed", "Фиксированный");
                case FanPreset.Curve: return Loc.T("Custom curve", "Своя кривая");
            }
            return "—";
        }

        public void Dispose()
        {
            Stop();
            lock (_opLock)
            {
                try { StopIndependentInternal(); } catch { }
                try { _wmi.Dispose(); } catch { }
                try { NvidiaTemperature.Shutdown(); } catch { }
            }
        }
    }
}
