using System;
using System.Drawing;
using System.Windows.Forms;

namespace GigabyteLite
{
    internal static class FirstRunDialogs
    {
        public static void ChooseLanguage(Settings settings)
        {
            using (var dialog = new LanguageDialog())
            {
                dialog.ShowDialog();
                settings.Language = dialog.SelectedLanguage;
            }
            settings.LanguageSelected = true;
            settings.Save();
            Loc.Set(settings.Language);
        }

        public static bool OfferHardwareTest()
        {
            using (var dialog = new TestOfferDialog())
            {
                dialog.ShowDialog();
                return dialog.StartTest;
            }
        }

        public static void ShowTestReport(IWin32Window owner, TestReport report)
        {
            using (var dialog = new TestReportDialog(report))
                dialog.ShowDialog(owner);
        }
    }

    internal sealed class LanguageDialog : Form
    {
        public string SelectedLanguage { get; private set; }

        public LanguageDialog()
        {
            SelectedLanguage = Loc.English;
            Text = "Gigabyte Lite " + AppInfo.Version;
            ClientSize = new Size(520, 330);
            FormBorderStyle = FormBorderStyle.FixedDialog;
            MaximizeBox = false;
            MinimizeBox = false;
            StartPosition = FormStartPosition.CenterScreen;
            BackColor = Theme.Bg;
            ForeColor = Theme.Text;
            Font = Theme.FontNormal;
            TopMost = true;

            var logo = new Label();
            logo.Text = "GIGABYTE";
            logo.Font = new Font("Segoe UI Semibold", 20f, FontStyle.Regular);
            logo.ForeColor = Theme.Accent;
            logo.BackColor = Color.Transparent;
            logo.AutoSize = true;
            logo.Location = new Point(28, 22);
            Controls.Add(logo);

            var lite = new Label();
            lite.Text = "LITE";
            lite.Font = new Font("Segoe UI Semibold", 12f, FontStyle.Regular);
            lite.ForeColor = Theme.Text;
            lite.BackColor = Color.Transparent;
            lite.AutoSize = true;
            lite.Location = new Point(30, 60);
            Controls.Add(lite);

            var heading = new Label();
            heading.Text = "Choose interface language";
            heading.Font = new Font("Segoe UI Semibold", 14f, FontStyle.Regular);
            heading.ForeColor = Theme.Text;
            heading.BackColor = Color.Transparent;
            heading.AutoSize = true;
            heading.Location = new Point(28, 108);
            Controls.Add(heading);

            var sub = new Label();
            sub.Text = "Выберите язык интерфейса. Его можно изменить позже в настройках.";
            sub.Font = Theme.FontNormal;
            sub.ForeColor = Theme.Muted;
            sub.BackColor = Color.Transparent;
            sub.AutoSize = true;
            sub.Location = new Point(30, 144);
            Controls.Add(sub);

            var english = new FlatButton();
            english.Text = "English";
            english.Font = new Font("Segoe UI Semibold", 11f, FontStyle.Regular);
            english.Location = new Point(30, 194);
            english.Size = new Size(215, 52);
            english.Click += delegate
            {
                SelectedLanguage = Loc.English;
                DialogResult = DialogResult.OK;
                Close();
            };
            Controls.Add(english);

            var russian = new FlatButton();
            russian.Text = "Русский";
            russian.Font = new Font("Segoe UI Semibold", 11f, FontStyle.Regular);
            russian.Location = new Point(260, 194);
            russian.Size = new Size(215, 52);
            russian.Click += delegate
            {
                SelectedLanguage = Loc.Russian;
                DialogResult = DialogResult.OK;
                Close();
            };
            Controls.Add(russian);

            var note = new Label();
            note.Text = "Gigabyte Lite works directly with the laptop controller.\r\n" +
                        "Gigabyte Lite работает напрямую с контроллером ноутбука.";
            note.Font = Theme.FontSmall;
            note.ForeColor = Theme.Muted;
            note.BackColor = Color.Transparent;
            note.AutoSize = true;
            note.Location = new Point(30, 266);
            Controls.Add(note);
        }
    }

    internal sealed class TestOfferDialog : Form
    {
        public bool StartTest { get; private set; }

        public TestOfferDialog()
        {
            Text = "Gigabyte Lite " + AppInfo.Version;
            ClientSize = new Size(620, 360);
            FormBorderStyle = FormBorderStyle.FixedDialog;
            MaximizeBox = false;
            MinimizeBox = false;
            StartPosition = FormStartPosition.CenterScreen;
            BackColor = Theme.Bg;
            ForeColor = Theme.Text;
            Font = Theme.FontNormal;
            TopMost = true;

            var heading = new Label();
            heading.Text = Loc.T("Test the laptop hardware?", "Проверить оборудование ноутбука?");
            heading.Font = new Font("Segoe UI Semibold", 16f, FontStyle.Regular);
            heading.ForeColor = Theme.Text;
            heading.BackColor = Color.Transparent;
            heading.AutoSize = true;
            heading.Location = new Point(26, 24);
            Controls.Add(heading);

            var text = new Label();
            text.Text = Loc.T(
                "Gigabyte Lite can check whether fan control, the MUX status, the battery charge limit and the lighting work on this laptop.\r\n\r\n" +
                "The test is safe and restores the previous settings. The fan step changes speed for a few seconds and may be loud. " +
                "If you skip the test, each section will show a Quick Test button and stay locked until its test is passed.",
                "Gigabyte Lite может проверить, работают ли на этом ноутбуке управление вентиляторами, статус MUX, лимит заряда батареи и подсветка.\r\n\r\n" +
                "Тест безопасен и возвращает прежние настройки. На шаге вентиляторов скорость на несколько секунд изменится, ноутбук может стать громче. " +
                "Если пропустить тест, в каждом разделе появится кнопка «Быстрый тест», а функции будут заблокированы до его прохождения.");
            text.Font = Theme.FontNormal;
            text.ForeColor = Theme.Muted;
            text.BackColor = Color.Transparent;
            text.AutoSize = false;
            text.Size = new Size(560, 190);
            text.Location = new Point(28, 76);
            Controls.Add(text);

            var yes = new FlatButton();
            yes.Text = Loc.T("Yes, test now", "Да, проверить");
            yes.Font = new Font("Segoe UI Semibold", 10.5f, FontStyle.Regular);
            yes.Location = new Point(28, 286);
            yes.Size = new Size(250, 48);
            yes.Selected = true;
            yes.Click += delegate
            {
                StartTest = true;
                DialogResult = DialogResult.OK;
                Close();
            };
            Controls.Add(yes);

            var no = new FlatButton();
            no.Text = Loc.T("No, I will test later", "Нет, проверю позже");
            no.Font = new Font("Segoe UI Semibold", 10.5f, FontStyle.Regular);
            no.Location = new Point(292, 286);
            no.Size = new Size(300, 48);
            no.Click += delegate
            {
                StartTest = false;
                DialogResult = DialogResult.Cancel;
                Close();
            };
            Controls.Add(no);
        }
    }

    internal sealed class TestReportDialog : Form
    {
        public TestReportDialog(TestReport report)
        {
            int count = report == null ? 0 : report.Results.Count;
            int height = 250 + Math.Max(1, count) * 52;

            Text = "Gigabyte Lite " + AppInfo.Version;
            ClientSize = new Size(660, Math.Min(height, 620));
            FormBorderStyle = FormBorderStyle.FixedDialog;
            MaximizeBox = false;
            MinimizeBox = false;
            StartPosition = FormStartPosition.CenterScreen;
            BackColor = Theme.Bg;
            ForeColor = Theme.Text;
            Font = Theme.FontNormal;
            TopMost = true;

            var heading = new Label();
            heading.Font = new Font("Segoe UI Semibold", 16f, FontStyle.Regular);
            heading.ForeColor = Theme.Text;
            heading.BackColor = Color.Transparent;
            heading.AutoSize = false;
            heading.Location = new Point(24, 18);
            heading.Size = new Size(610, 30);
            if (report == null || count == 0)
                heading.Text = Loc.T("The test did not produce a result", "Тест не дал результата");
            else if (report.AllPassed)
                heading.Text = Loc.T("All tested functions work", "Все проверенные функции работают");
            else if (report.AnyFailed)
                heading.Text = Loc.T("Some functions are blocked", "Некоторые функции заблокированы");
            else
                heading.Text = Loc.T("Test completed", "Тест завершён");
            Controls.Add(heading);

            var summary = new Label();
            summary.Font = Theme.FontSmall;
            summary.ForeColor = Theme.Muted;
            summary.BackColor = Color.Transparent;
            summary.AutoSize = false;
            summary.Location = new Point(26, 54);
            summary.Size = new Size(610, 36);
            summary.Text = report != null && report.AllPassed
                ? Loc.T("The tested functions are unlocked. Failed functions stay blocked permanently.",
                    "Проверенные функции разблокированы. Не прошедшие тест функции блокируются навсегда.")
                : Loc.T("Failed functions are permanently blocked. Untested functions can still be checked with the Quick Test button.",
                    "Не прошедшие тест функции заблокированы навсегда. Непроверенные функции можно проверить кнопкой «Быстрый тест».");
            Controls.Add(summary);

            var panel = new Panel();
            panel.BackColor = Theme.Bg;
            panel.Location = new Point(24, 96);
            panel.Size = new Size(612, Math.Max(90, Math.Min(height - 210, 440)));
            panel.AutoScroll = true;
            Controls.Add(panel);

            int y = 0;
            if (report != null)
            {
                foreach (TestResult result in report.Results)
                {
                    var card = new CardPanel();
                    card.FillColor = result.Outcome == TestOutcome.Passed
                        ? Color.FromArgb(22, 38, 31)
                        : (result.Outcome == TestOutcome.Failed
                            ? Color.FromArgb(44, 25, 29)
                            : Color.FromArgb(43, 36, 24));
                    card.BorderColor = result.Outcome == TestOutcome.Passed
                        ? Color.FromArgb(43, 94, 65)
                        : (result.Outcome == TestOutcome.Failed
                            ? Color.FromArgb(105, 44, 53)
                            : Color.FromArgb(112, 86, 34));
                    card.Location = new Point(0, y);
                    card.Size = new Size(590, 46);

                    var mark = new Label();
                    mark.Text = result.Outcome == TestOutcome.Passed ? "✓"
                        : (result.Outcome == TestOutcome.Failed ? "✕" : "·");
                    mark.Font = new Font("Segoe UI Semibold", 12f, FontStyle.Regular);
                    mark.ForeColor = result.Outcome == TestOutcome.Passed ? Theme.Green
                        : (result.Outcome == TestOutcome.Failed ? Theme.Red : Theme.Yellow);
                    mark.BackColor = Color.Transparent;
                    mark.AutoSize = false;
                    mark.TextAlign = ContentAlignment.MiddleCenter;
                    mark.Location = new Point(8, 8);
                    mark.Size = new Size(28, 28);
                    card.Controls.Add(mark);

                    var name = new Label();
                    name.Text = FeatureCatalog.Name(result.Feature) + " — " +
                        (result.Outcome == TestOutcome.Passed
                            ? Loc.T("works", "работает")
                            : (result.Outcome == TestOutcome.Failed
                                ? Loc.T("failed", "не работает")
                                : Loc.T("skipped", "пропущено")));
                    name.Font = new Font("Segoe UI Semibold", 9.5f, FontStyle.Regular);
                    name.ForeColor = Theme.Text;
                    name.BackColor = Color.Transparent;
                    name.AutoSize = false;
                    name.AutoEllipsis = true;
                    name.Location = new Point(42, 5);
                    name.Size = new Size(534, 19);
                    card.Controls.Add(name);

                    var text = new Label();
                    text.Text = result.Message ?? "";
                    text.Font = Theme.FontSmall;
                    text.ForeColor = Theme.Muted;
                    text.BackColor = Color.Transparent;
                    text.AutoSize = false;
                    text.AutoEllipsis = true;
                    text.Location = new Point(42, 23);
                    text.Size = new Size(534, 17);
                    card.Controls.Add(text);

                    panel.Controls.Add(card);
                    y += 52;
                }
            }

            var ok = new FlatButton();
            ok.Text = Loc.T("Close", "Закрыть");
            ok.Font = new Font("Segoe UI Semibold", 10f, FontStyle.Regular);
            ok.Selected = true;
            ok.Size = new Size(180, 42);
            ok.Location = new Point(ClientSize.Width - 204, ClientSize.Height - 58);
            ok.Click += delegate { Close(); };
            Controls.Add(ok);
        }
    }
}
