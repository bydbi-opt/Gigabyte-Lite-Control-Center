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

    internal sealed class HardwareManager : IDisposable
    {
        public static readonly int[] DutyPercents = { 25, 30, 35, 40, 45, 50, 55, 60, 65, 70, 75, 80, 85, 90, 95, 100 };
        public static readonly int[] DutyValues = { 57, 68, 80, 91, 103, 114, 125, 137, 148, 160, 171, 183, 194, 206, 217, 229 };

        private readonly object _opLock = new object();
        private readonly GbWmi _wmi = new GbWmi();
        private System.Threading.Timer _timer;
        private int _busy;
        private int _tick;
        private int _forceFull;
        private volatile bool _running;
        private volatile bool _paused;
        private string _lastError;

        public event EventHandler<Snapshot> Updated;
        public event EventHandler<string> ConnectionError;

        public Snapshot Last { get; private set; }
        public bool HasHardware { get { return _wmi.IsConnected; } }
        public string InstanceName { get { return _wmi.InstanceName; } }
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

        /// <summary>Приостановить фоновый опрос на время аппаратного теста.</summary>
        public void Pause()
        {
            _paused = true;
        }

        public void Resume()
        {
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

            if (_wmi.TryGetInt("getCpuTemp", out v)) s.CpuTemp = v;
            if (_wmi.TryGetInt("getGpuTemp1", out v)) s.GpuTemp = v;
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

        public void ApplyFanPreset(FanPreset preset, int fixedPercent, int[] temps, int[] duties)
        {
            lock (_opLock)
            {
                if (!_wmi.IsConnected)
                {
                    string err;
                    if (!_wmi.TryConnect(out err)) throw new InvalidOperationException(err);
                }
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
            if (percent <= DutyPercents[0]) return DutyValues[0];
            if (percent >= DutyPercents[DutyPercents.Length - 1]) return DutyValues[DutyValues.Length - 1];
            for (int i = 0; i < DutyPercents.Length - 1; i++)
            {
                if (percent >= DutyPercents[i] && percent <= DutyPercents[i + 1])
                {
                    double t = (double)(percent - DutyPercents[i]) / (DutyPercents[i + 1] - DutyPercents[i]);
                    return (int)Math.Round(DutyValues[i] + t * (DutyValues[i + 1] - DutyValues[i]));
                }
            }
            return DutyValues[0];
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
            _wmi.Dispose();
        }
    }
}
