using System;
using System.Security.Principal;

namespace GigabyteLite
{
    internal static class Autostart
    {
        private const int TaskCreateOrUpdate = 6;
        private const int TaskLogonInteractiveToken = 3;
        private const int TaskTriggerLogon = 9;
        private const int TaskRunLevelHighest = 1;
        private const int TaskInstancesIgnoreNew = 2;

        public static bool IsEnabled()
        {
            try
            {
                dynamic service = Activator.CreateInstance(Type.GetTypeFromProgID("Schedule.Service"));
                service.Connect();
                dynamic folder = service.GetFolder("\\");
                dynamic task = folder.GetTask(AppInfo.TaskName);
                bool enabled = task.Enabled;
                return enabled;
            }
            catch
            {
                return false;
            }
        }

        public static bool SetEnabled(bool enabled, string exePath, out string error)
        {
            error = null;
            try
            {
                dynamic service = Activator.CreateInstance(Type.GetTypeFromProgID("Schedule.Service"));
                service.Connect();
                dynamic folder = service.GetFolder("\\");

                if (!enabled)
                {
                    try { folder.DeleteTask(AppInfo.TaskName, 0); }
                    catch { }
                    return true;
                }

                dynamic definition = service.NewTask(0);
                definition.RegistrationInfo.Description = Loc.T("Gigabyte Lite - a lightweight laptop control center", "Gigabyte Lite — лёгкий центр управления ноутбуком");
                definition.RegistrationInfo.Author = "GigabyteLite";

                dynamic settings = definition.Settings;
                settings.DisallowStartIfOnBatteries = false;
                settings.StopIfGoingOnBatteries = false;
                settings.ExecutionTimeLimit = "PT0S";
                settings.MultipleInstances = TaskInstancesIgnoreNew;
                settings.StartWhenAvailable = true;

                dynamic action = definition.Actions.Create(0);
                action.Path = exePath;
                action.Arguments = "--tray";
                action.WorkingDirectory = System.IO.Path.GetDirectoryName(exePath);

                dynamic trigger = definition.Triggers.Create(TaskTriggerLogon);
                trigger.UserId = WindowsIdentity.GetCurrent().Name;

                dynamic principal = definition.Principal;
                principal.UserId = WindowsIdentity.GetCurrent().Name;
                principal.LogonType = TaskLogonInteractiveToken;
                principal.RunLevel = TaskRunLevelHighest;

                folder.RegisterTaskDefinition(AppInfo.TaskName, definition, TaskCreateOrUpdate, null, null, TaskLogonInteractiveToken);
                return true;
            }
            catch (Exception ex)
            {
                error = ex.Message;
                Log.Error("Autostart setup", ex);
                return false;
            }
        }
    }
}
