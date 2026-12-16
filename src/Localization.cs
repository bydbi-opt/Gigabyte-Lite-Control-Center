using System;

namespace GigabyteLite
{
    /// <summary>
    /// Простая локализация интерфейса. По умолчанию — английский язык.
    /// </summary>
    internal static class Loc
    {
        public const string English = "en";
        public const string Russian = "ru";

        private static string _language = English;

        public static string Language
        {
            get { return _language; }
        }

        public static bool IsRussian
        {
            get { return _language == Russian; }
        }

        public static void Set(string language)
        {
            _language = string.Equals(language, Russian, StringComparison.OrdinalIgnoreCase)
                ? Russian
                : English;
        }

        /// <summary>Возвращает английскую или русскую строку.</summary>
        public static string T(string english, string russian)
        {
            return _language == Russian ? russian : english;
        }

        /// <summary>Возвращает отформатированную английскую или русскую строку.</summary>
        public static string F(string english, string russian, params object[] args)
        {
            return string.Format(_language == Russian ? russian : english, args);
        }
    }
}
