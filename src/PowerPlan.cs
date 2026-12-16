using System;
using System.Runtime.InteropServices;

namespace GigabyteLite
{
    internal static class PowerPlan
    {
        [DllImport("powrprof.dll")]
        private static extern uint PowerSetActiveOverlayScheme(IntPtr overlayGuid);

        [DllImport("powrprof.dll")]
        private static extern uint PowerGetActualOverlayScheme(out Guid actualOverlayGuid);

        private static readonly Guid Saver = new Guid("961cc777-2547-4f9d-8174-7d86181b8a7a");
        private static readonly Guid Balanced = Guid.Empty;
        private static readonly Guid Performance = new Guid("ded574b5-45a0-4f42-8737-46345c09c238");
        private static readonly Guid Balanced1 = new Guid("381b4222-f694-41f0-9685-ff5bb260df2e");

        public static bool Set(int mode)
        {
            Guid g;
            switch (mode)
            {
                case 1: g = Performance; break;
                case 2: g = Saver; break;
                default: g = Balanced; break;
            }
            IntPtr ptr = Marshal.AllocHGlobal(Marshal.SizeOf(typeof(Guid)));
            try
            {
                Marshal.StructureToPtr(g, ptr, false);
                uint hr = PowerSetActiveOverlayScheme(ptr);
                if (hr != 0) Log.Write("PowerSetActiveOverlayScheme HRESULT=0x" + hr.ToString("X8"));
                return hr == 0;
            }
            catch (Exception ex)
            {
                Log.Error("Power mode change", ex);
                return false;
            }
            finally
            {
                Marshal.FreeHGlobal(ptr);
            }
        }

        public static int Get()
        {
            try
            {
                Guid g;
                uint hr = PowerGetActualOverlayScheme(out g);
                if (hr != 0) return 0;
                if (g == Performance) return 1;
                if (g == Saver) return 2;
                if (g == Balanced || g == Balanced1) return 0;
                return 0;
            }
            catch
            {
                return 0;
            }
        }

        public static string Name(int mode)
        {
            switch (mode)
            {
                case 1: return Loc.T("Performance", "Производительность");
                case 2: return Loc.T("Power saving", "Экономия энергии");
                default: return Loc.T("Balanced", "Сбалансированный");
            }
        }

        public static string Description(int mode)
        {
            switch (mode)
            {
                case 1: return Loc.T("Maximum CPU and GPU performance", "Максимальная производительность процессора и видеочипа");
                case 2: return Loc.T("Lower power consumption and temperatures", "Снижение энергопотребления и температуры");
                default: return Loc.T("Optimal balance of performance and power consumption", "Оптимальный баланс мощности и энергопотребления");
            }
        }
    }
}
