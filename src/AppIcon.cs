using System;
using System.Drawing;
using System.IO;
using System.Reflection;
using System.Windows.Forms;

namespace GigabyteLite
{
    /// <summary>
    /// Единая точка загрузки иконки приложения. Иконка встроена в exe как
    /// управляемый ресурс, поэтому окно, трей и ярлыки всегда показывают «G»,
    /// даже если оболочка Windows ещё хранит старую иконку в кэше.
    /// </summary>
    internal static class AppIcon
    {
        private const string ResourceName = "GigabyteLite.app.ico";

        public static Icon Load()
        {
            try
            {
                Assembly asm = Assembly.GetExecutingAssembly();
                using (Stream stream = asm.GetManifestResourceStream(ResourceName))
                {
                    if (stream != null)
                    {
                        using (var icon = new Icon(stream))
                            return (Icon)icon.Clone();
                    }
                }
            }
            catch (Exception ex)
            {
                Log.Error("Embedded icon", ex);
            }

            try
            {
                Icon associated = Icon.ExtractAssociatedIcon(Application.ExecutablePath);
                if (associated != null) return associated;
            }
            catch { }
            return SystemIcons.Application;
        }
    }
}
