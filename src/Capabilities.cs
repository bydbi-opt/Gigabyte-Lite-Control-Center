using System;

namespace GigabyteLite
{
    internal enum Feature
    {
        EcRead = 0,
        Fans = 1,
        Mux = 2,
        Lighting = 3,
        Battery = 4
    }

    internal enum FeatureState
    {
        Unknown = 0,
        Passed = 1,
        Failed = 2
    }

    internal static class FeatureCatalog
    {
        public static string Name(Feature feature)
        {
            switch (feature)
            {
                case Feature.EcRead: return Loc.T("Controller read", "Чтение контроллера");
                case Feature.Fans: return Loc.T("Fan control", "Управление вентиляторами");
                case Feature.Mux: return Loc.T("MUX Switch status", "Статус MUX Switch");
                case Feature.Lighting: return Loc.T("Lighting", "Подсветка");
                case Feature.Battery: return Loc.T("Battery charge limit", "Лимит заряда батареи");
            }
            return "—";
        }

        public static string Description(Feature feature)
        {
            switch (feature)
            {
                case Feature.EcRead:
                    return Loc.T("Reading temperature and fan data from the Embedded Controller.",
                        "Чтение температуры и оборотов из Embedded Controller.");
                case Feature.Fans:
                    return Loc.T("The test changes fan speed for a few seconds. The laptop may become louder.",
                        "Тест на несколько секунд меняет скорость вентиляторов. Ноутбук может стать громче.");
                case Feature.Mux:
                    return Loc.T("Checks whether the graphics mode can be read. The MUX mode is not changed.",
                        "Проверяет, читается ли режим графики. Сам MUX Switch не переключается.");
                case Feature.Lighting:
                    return Loc.T("Writes a safe red colour and restores the previous lighting.",
                        "Записывает безопасный красный цвет и возвращает прежнюю подсветку.");
                case Feature.Battery:
                    return Loc.T("Temporarily sets the charge limit to 80% and restores it.",
                        "Временно устанавливает лимит заряда 80% и возвращает прежний.");
            }
            return "";
        }

        public static string GateMessage(Feature feature, FeatureState state)
        {
            if (state == FeatureState.Failed)
            {
                return Loc.T(
                    "This function is permanently blocked because its hardware test failed.\r\n" +
                    "Restart the laptop and reinstall Gigabyte Lite only if you are sure the controller is healthy.",
                    "Эта функция навсегда заблокирована, потому что аппаратный тест не прошёл.\r\n" +
                    "Перезагрузите ноутбук и переустановите Gigabyte Lite, только если уверены, что контроллер исправен.");
            }
            return Loc.T(
                "This function has not been tested yet. Run Quick Test to unlock it.",
                "Эта функция ещё не проверена. Запустите «Быстрый тест», чтобы разблокировать её.");
        }
    }
}
