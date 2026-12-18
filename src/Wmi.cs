using System;
using System.Collections.Generic;
using System.Management;

namespace GigabyteLite
{
    internal sealed class GbWmi : IDisposable
    {
        /// <summary>EC-команды не должны ждать дольше двух секунд.</summary>
        public static readonly TimeSpan OperationTimeout = TimeSpan.FromSeconds(2);

        private readonly object _sync = new object();
        private readonly HashSet<string> _reportedSetErrors = new HashSet<string>();
        private readonly HashSet<string> _getMethods = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        private readonly HashSet<string> _setMethods = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        private readonly HashSet<string> _unsupportedGetters = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        private readonly HashSet<string> _unsupportedSetters = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        private ManagementScope _scope;
        private ManagementObject _get;
        private ManagementObject _set;
        private ManagementClass _getClass;
        private ManagementClass _setClass;

        public string InstanceName { get; private set; }

        public bool IsConnected
        {
            get { lock (_sync) { return _get != null && _set != null; } }
        }

        public bool TryConnect(out string error)
        {
            lock (_sync)
            {
                try
                {
                    ConnectInternal();
                    error = null;
                    return true;
                }
                catch (Exception ex)
                {
                    error = ex.Message;
                    DisconnectInternal();
                    return false;
                }
            }
        }

        private void ConnectInternal()
        {
            DisconnectInternal();

            var options = new ConnectionOptions
            {
                EnablePrivileges = true,
                Impersonation = ImpersonationLevel.Impersonate,
                Timeout = OperationTimeout
            };
            _scope = new ManagementScope(@"\\.\root\WMI", options);
            _scope.Connect();

            _get = FindInstance("GB_WMIACPI_Get");
            _set = FindInstance("GB_WMIACPI_Set");
            if (_get == null || _set == null)
            {
                throw new InvalidOperationException(
                    Loc.T("The GIGABYTE WMI interface was not found. Install the ACPI MOF component (acpimof) or run the Gigabyte Lite installer.",
                        "WMI-интерфейс GIGABYTE не найден. Установите компонент ACPI MOF (acpimof) или запустите установщик Gigabyte Lite."));
            }
            InstanceName = Convert.ToString(_get["InstanceName"]);
            _getClass = new ManagementClass(_scope, new ManagementPath("GB_WMIACPI_Get"), null);
            _setClass = new ManagementClass(_scope, new ManagementPath("GB_WMIACPI_Set"), null);
            LoadMethodNames(_getClass, _getMethods);
            LoadMethodNames(_setClass, _setMethods);
        }

        private static void LoadMethodNames(ManagementClass source, HashSet<string> target)
        {
            try
            {
                foreach (MethodData method in source.Methods)
                {
                    if (method != null && method.Name != null) target.Add(method.Name);
                }
            }
            catch (Exception ex)
            {
                Log.Error("WMI method enumeration", ex);
            }
        }

        public bool HasGetMethod(string method)
        {
            lock (_sync)
            {
                if (_getClass == null) return false;
                return _getMethods.Count == 0 || _getMethods.Contains(method);
            }
        }

        public bool HasSetMethod(string method)
        {
            lock (_sync)
            {
                if (_setClass == null) return false;
                return _setMethods.Count == 0 || _setMethods.Contains(method);
            }
        }

        private ManagementObject FindInstance(string className)
        {
            ManagementObject fallback = null;
            using (var searcher = new ManagementObjectSearcher(_scope, new ObjectQuery("SELECT * FROM " + className)))
            {
                foreach (ManagementObject obj in searcher.Get())
                {
                    string name = Convert.ToString(obj["InstanceName"]);
                    if (name.IndexOf("DCK_0", StringComparison.OrdinalIgnoreCase) >= 0)
                        return obj;
                    if (fallback == null)
                        fallback = obj;
                }
            }
            return fallback;
        }

        /// <summary>
        /// Быстрая проверка связи с контроллером перед показом интерфейса.
        /// </summary>
        public bool Probe(out string error)
        {
            error = null;
            if (!TryConnect(out error)) return false;

            int value;
            bool cpu = TryGetInt("getCpuTemp", out value);
            bool fan = TryGetInt("getRpm1", out value);
            if (cpu || fan) return true;

            error = Loc.T("The controller did not answer the read request.",
                "Контроллер не ответил на запрос чтения.");
            return false;
        }

        public int GetInt(string method)
        {
            lock (_sync)
            {
                if (_get == null) ConnectInternal();
                using (ManagementBaseObject result = _get.InvokeMethod(method, null, CreateInvokeOptions()))
                {
                    if (result == null)
                        throw new InvalidOperationException(Loc.T("WMI method ", "WMI-метод ") + method + Loc.T(" returned no result.", " не вернул результат."));
                    var prop = result.Properties["Data"];
                    if (prop == null || prop.Value == null)
                        throw new InvalidOperationException(Loc.T("WMI method ", "WMI-метод ") + method + Loc.T(" returned an empty value.", " вернул пустое значение."));
                    return Convert.ToInt32(prop.Value);
                }
            }
        }

        public bool TryGetInt(string method, out int value)
        {
            value = 0;
            try
            {
                value = GetInt(method);
                return true;
            }
            catch (Exception ex)
            {
                Log.Error("Getter " + method, ex);
                return false;
            }
        }

        /// <summary>
        /// Чтение необязательного метода (например, третьего вентилятора).
        /// Неподдерживаемый метод запоминается и больше не опрашивается,
        /// чтобы не засорять журнал и не тратить время.
        /// </summary>
        public bool TryGetIntOptional(string method, out int value)
        {
            value = 0;
            lock (_sync)
            {
                if (_unsupportedGetters.Contains(method)) return false;
            }
            try
            {
                value = GetInt(method);
                return true;
            }
            catch
            {
                lock (_sync) { _unsupportedGetters.Add(method); }
                return false;
            }
        }

        /// <summary>
        /// Тихий вариант чтения для фонового регулятора: ошибка не пишется в
        /// журнал при каждом такте, а метод не помечается навсегда неподдерживаемым.
        /// </summary>
        public bool TryGetIntQuiet(string method, out int value)
        {
            value = 0;
            try
            {
                value = GetInt(method);
                return true;
            }
            catch
            {
                return false;
            }
        }

        /// <summary>Записать необязательный параметр; отсутствие метода не ошибка.</summary>
        public bool TrySetOptional(string method, int data)
        {
            lock (_sync)
            {
                if (_unsupportedSetters.Contains(method)) return false;
                if (_setMethods.Count > 0 && !_setMethods.Contains(method))
                {
                    _unsupportedSetters.Add(method);
                    return false;
                }
            }
            try
            {
                Set(method, data);
                return true;
            }
            catch
            {
                lock (_sync) { _unsupportedSetters.Add(method); }
                return false;
            }
        }

        public void Set(string method, int data)
        {
            lock (_sync)
            {
                if (_set == null || _setClass == null) ConnectInternal();
                using (ManagementBaseObject inParams = _set.GetMethodParameters(method))
                {
                    SetParam(inParams, "Data", data);
                    InvokeSet(method, inParams);
                }
            }
        }

        /// <summary>Установить значение, не выбрасывая исключение (для необязательных методов).</summary>
        public bool TrySet(string method, int data, out string error)
        {
            error = null;
            try
            {
                Set(method, data);
                return true;
            }
            catch (Exception ex)
            {
                error = ex.Message;
                Log.Error("Setter " + method, ex);
                return false;
            }
        }

        private void InvokeSet(string method, ManagementBaseObject inParams)
        {
            try
            {
                using (ManagementBaseObject result = _set.InvokeMethod(method, inParams, CreateInvokeOptions()))
                {
                    CheckReturn(method, result);
                }
            }
            catch (ManagementException ex)
            {
                uint code = unchecked((uint)ex.ErrorCode);
                // The GIGABYTE ACPI provider on some BIOS versions reports these errors for
                // setters even though the EC command is applied. GIGABYTE Control Center
                // ignores them (see CWMI.CallMethod), so we do the same and rely on readback.
                if (code == 0x80041002 || code == 0x8004100F)
                {
                    string key = method + "/" + code.ToString("X8");
                    if (!_reportedSetErrors.Contains(key))
                    {
                        _reportedSetErrors.Add(key);
                        Log.Write("WMI " + method + Loc.T(": provider returned 0x", ": провайдер вернул 0x") + code.ToString("X8") + Loc.T(" (command applied)", " (команда применена)"));
                    }
                    return;
                }
                throw;
            }
        }

        public void GetFanPoint(int index, out int temperature, out int value)
        {
            lock (_sync)
            {
                if (_get == null || _getClass == null) ConnectInternal();
                using (ManagementBaseObject inParams = _getClass.GetMethodParameters("GetFanIndexValue"))
                {
                    SetParam(inParams, "Index", index);
                    using (ManagementBaseObject result = _get.InvokeMethod("GetFanIndexValue", inParams, CreateInvokeOptions()))
                    {
                        if (result == null)
                            throw new InvalidOperationException(Loc.T("GetFanIndexValue returned no result.", "GetFanIndexValue не вернул результат."));
                        temperature = Convert.ToInt32(result.Properties["Temperture"].Value);
                        value = Convert.ToInt32(result.Properties["Value"].Value);
                    }
                }
            }
        }

        public void SetFanPoint(int index, int temperature, int value)
        {
            lock (_sync)
            {
                if (_set == null || _setClass == null) ConnectInternal();
                using (ManagementBaseObject inParams = _set.GetMethodParameters("SetFanIndexValue"))
                {
                    SetParam(inParams, "Index", index);
                    SetParam(inParams, "Temperture", temperature);
                    SetParam(inParams, "Value", value);
                    InvokeSet("SetFanIndexValue", inParams);
                }
            }
        }

        /// <summary>
        /// Необязательная кривая для второго/третьего/четвёртого вентилятора.
        /// </summary>
        public bool TrySetFanPoint(string method, int index, int temperature, int value)
        {
            lock (_sync)
            {
                if (_unsupportedSetters.Contains(method)) return false;
                if (_set == null || _setClass == null) ConnectInternal();
                if (_setMethods.Count > 0 && !_setMethods.Contains(method))
                {
                    _unsupportedSetters.Add(method);
                    return false;
                }
                try
                {
                    using (ManagementBaseObject inParams = _set.GetMethodParameters(method))
                    {
                        SetParam(inParams, "Index", index);
                        SetParam(inParams, "Temperture", temperature);
                        SetParam(inParams, "Value", value);
                        InvokeSet(method, inParams);
                    }
                    return true;
                }
                catch
                {
                    _unsupportedSetters.Add(method);
                    return false;
                }
            }
        }

        private static InvokeMethodOptions CreateInvokeOptions()
        {
            return new InvokeMethodOptions { Timeout = OperationTimeout };
        }

        private static void SetParam(ManagementBaseObject inParams, string name, int value)
        {
            var prop = inParams.Properties[name];
            if (prop == null)
                throw new InvalidOperationException(Loc.T("Parameter ", "Параметр ") + name + Loc.T(" was not found.", " не найден."));
            switch (prop.Type)
            {
                case CimType.UInt8:
                    prop.Value = (byte)(value & 0xFF);
                    break;
                case CimType.SInt8:
                    prop.Value = (sbyte)value;
                    break;
                case CimType.UInt16:
                    prop.Value = (ushort)(value & 0xFFFF);
                    break;
                case CimType.SInt16:
                    prop.Value = (short)value;
                    break;
                case CimType.UInt32:
                    prop.Value = (uint)value;
                    break;
                default:
                    prop.Value = value;
                    break;
            }
        }

        private static void CheckReturn(string method, ManagementBaseObject result)
        {
            if (result == null) return;
            var prop = result.Properties["ReturnValue"];
            if (prop == null || prop.Value == null) return;
            bool ok;
            if (prop.Value is bool)
            {
                ok = (bool)prop.Value;
                if (!ok) throw new InvalidOperationException(Loc.T("WMI method ", "WMI-метод ") + method + Loc.T(" returned False.", " вернул False."));
            }
        }

        private void DisconnectInternal()
        {
            try { if (_get != null) _get.Dispose(); } catch { }
            try { if (_set != null) _set.Dispose(); } catch { }
            try { if (_getClass != null) _getClass.Dispose(); } catch { }
            try { if (_setClass != null) _setClass.Dispose(); } catch { }
            _get = null;
            _set = null;
            _getClass = null;
            _setClass = null;
        }

        public void Reset()
        {
            lock (_sync) { DisconnectInternal(); }
        }

        public void Dispose()
        {
            lock (_sync) { DisconnectInternal(); }
        }
    }
}
