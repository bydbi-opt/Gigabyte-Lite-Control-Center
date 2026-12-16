using System;

namespace GigabyteLite
{
    internal sealed class ProfileDefinition
    {
        public int Index;
        public string Name;
        public FanPreset Fan;
        public int PowerMode;
        public CpuLimit Limit;
        public string Description;
    }

    internal static class ProfileCatalog
    {
        public static ProfileDefinition[] Build(CpuProfileSet data)
        {
            CpuLimit quiet = data != null ? data.Quiet : null;
            CpuLimit balanced = data != null ? data.Balanced : null;
            CpuLimit gaming = data != null ? data.Gaming : null;
            CpuLimit turbo = data != null ? data.Turbo : null;

            if (quiet == null) quiet = new CpuLimit(35, 65, 56);
            if (balanced == null) balanced = new CpuLimit(55, 100, 56);
            if (gaming == null) gaming = new CpuLimit(70, 125, 56);
            if (turbo == null) turbo = new CpuLimit(75, 135, 56);

            return new[]
            {
                new ProfileDefinition
                {
                    Index = 1,
                    Name = Loc.T("Quiet", "Тихий"),
                    Fan = FanPreset.Quiet,
                    PowerMode = 2,
                    Limit = quiet,
                    Description = Loc.T("Lowest noise and power. For office work and battery life.",
                        "Минимальный шум и энергопотребление. Для офиса и работы от батареи.")
                },
                new ProfileDefinition
                {
                    Index = 2,
                    Name = Loc.T("Balanced", "Баланс"),
                    Fan = FanPreset.Normal,
                    PowerMode = 0,
                    Limit = balanced,
                    Description = Loc.T("Everyday work: quiet when idle, power when needed.",
                        "Ежедневная работа: тихо в простое, мощность при нагрузке.")
                },
                new ProfileDefinition
                {
                    Index = 3,
                    Name = Loc.T("Gaming", "Игровой"),
                    Fan = FanPreset.Gaming,
                    PowerMode = 1,
                    Limit = gaming,
                    Description = Loc.T("High performance without maximum fan noise.",
                        "Высокая производительность без максимального шума.")
                },
                new ProfileDefinition
                {
                    Index = 4,
                    Name = Loc.T("Turbo", "Турбо"),
                    Fan = FanPreset.Turbo,
                    PowerMode = 1,
                    Limit = turbo,
                    Description = Loc.T("Maximum cooling and the highest power limits for this model.",
                        "Максимальное охлаждение и самые высокие лимиты мощности для этой модели.")
                }
            };
        }

        public static string LimitText(CpuLimit limit)
        {
            if (limit == null) return "—";
            return "PL1 " + limit.Pl1 + " W · PL2 " + limit.Pl2 + " W";
        }
    }
}
