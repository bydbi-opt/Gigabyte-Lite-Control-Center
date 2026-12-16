using System;
using System.Drawing;
using System.Windows.Forms;

namespace GigabyteLite
{
    internal sealed class RgbPage : AppPage
    {
        private readonly FlatButton[] _effectButtons;
        private readonly SwatchButton[] _swatches;
        private readonly Slider _brightness;
        private readonly Slider _speed;
        private readonly Label _brightnessValue;
        private readonly Label _speedValue;
        private readonly ComboBox _direction;
        private readonly FlatButton[] _zoneButtons;
        private readonly Slider _zoneBrightness;
        private readonly Label _zoneBrightnessValue;
        private readonly Timer _debounce;

        private FlatButton[] _barEffectButtons;
        private Slider _barBrightness;
        private Slider _barSpeed;
        private Label _barBrightnessValue;
        private Label _barSpeedValue;
        private SwatchButton[] _barSwatches;
        private Label _barStatus;
        private readonly Timer _barDebounce;

        private readonly Label _status;
        private bool _updating;

        private static readonly int[] PaletteColors = { 1, 2, 3, 4, 5, 6, 7, 8 };
        private static readonly int[] EffectValues = { 1, 2, 3, 4, 5, 6, 7, 9 };
        private readonly string[] _effectLabels;

        private static readonly int[] BarEffectValues = { 1, 2, 3, 5, 6, 8, 9, 13, 51 };
        private readonly string[] _barEffectLabels;

        public RgbPage(MainForm host)
            : base(host, Loc.T("Lighting", "Подсветка"),
                host.ProjectionLight
                    ? Loc.T("Keyboard RGB and AORUS projection light", "RGB клавиатуры и проекционная подсветка AORUS")
                    : (host.LightBarSupported
                        ? Loc.T("Keyboard RGB and under-screen light bar", "RGB клавиатуры и планка под экраном")
                        : Loc.T("Keyboard RGB", "RGB клавиатуры")))
        {
            _effectLabels = new[]
            {
                Loc.T("Static", "Статичная"),
                Loc.T("Breathing", "Дыхание"),
                Loc.T("Wave", "Волна"),
                Loc.T("Neon", "Неон"),
                Loc.T("Sunset", "Закат"),
                Loc.T("Sunset · breathing", "Закат · дыхание"),
                Loc.T("Sunset · neon", "Закат · неон"),
                Loc.T("Custom colors", "Свои цвета")
            };

            _barEffectLabels = new[]
            {
                Loc.T("Static", "Статичная"),
                Loc.T("Breathing", "Дыхание"),
                Loc.T("Wave", "Волна"),
                Loc.T("Marquee", "Бегущая строка"),
                Loc.T("Ripple", "Пульсация"),
                Loc.T("Neon", "Неон"),
                Loc.T("Rainbow", "Радуга"),
                Loc.T("Rotate", "Вращение"),
                Loc.T("Custom color", "Свой цвет")
            };

            _debounce = new Timer();
            _debounce.Interval = 350;
            _debounce.Tick += delegate
            {
                _debounce.Stop();
                if (!_updating)
                {
                    Host.Settings.Save();
                    Host.ApplyRgb();
                }
            };

            _barDebounce = new Timer();
            _barDebounce.Interval = 350;
            _barDebounce.Tick += delegate
            {
                _barDebounce.Stop();
                if (!_updating)
                {
                    Host.Settings.Save();
                    Host.ApplyLightBar();
                }
            };

            AddFeatureGate(Feature.Lighting);

            var effectCard = new CardPanel();
            var title = Theme.Title(Loc.T("Lighting effect", "Эффект подсветки"));
            title.Location = new Point(16, 14);
            effectCard.Controls.Add(title);

            var flow = new FlowLayoutPanel();
            flow.BackColor = Theme.Card;
            flow.Location = new Point(16, 44);
            flow.Size = new Size(700, 84);
            flow.WrapContents = true;
            flow.AutoScroll = false;
            _effectButtons = new FlatButton[EffectValues.Length];
            for (int i = 0; i < EffectValues.Length; i++)
            {
                var b = new FlatButton();
                b.Text = _effectLabels[i];
                b.Size = new Size(160, 34);
                b.Margin = new Padding(0, 0, 6, 0);
                int effect = EffectValues[i];
                b.Click += delegate { SelectEffect(effect); };
                _effectButtons[i] = b;
                flow.Controls.Add(b);
            }
            effectCard.Controls.Add(flow);
            Theme.BindWidth(effectCard, flow, 16, 16);

            var colorCaption = Theme.Caption(Loc.T("Color", "Цвет"));
            colorCaption.Location = new Point(16, 138);
            effectCard.Controls.Add(colorCaption);

            _swatches = new SwatchButton[PaletteColors.Length];
            for (int i = 0; i < PaletteColors.Length; i++)
            {
                var s = new SwatchButton();
                s.SwatchColor = KeyboardRgb.ColorValue(PaletteColors[i]);
                s.Location = new Point(58 + i * 36, 132);
                int color = PaletteColors[i];
                s.Click += delegate { SelectColor(color); };
                _swatches[i] = s;
                effectCard.Controls.Add(s);
            }

            var brightCaption = Theme.Caption(Loc.T("Brightness", "Яркость"));
            brightCaption.Location = new Point(16, 186);
            effectCard.Controls.Add(brightCaption);

            _brightness = new Slider();
            _brightness.Minimum = 0;
            _brightness.Maximum = 100;
            _brightness.Step = 5;
            _brightness.Value = host.Settings.RgbBrightness;
            _brightness.Location = new Point(92, 178);
            _brightness.Size = new Size(360, 30);
            _brightness.ValueChanged += delegate
            {
                _brightnessValue.Text = _brightness.Value + "%";
                Host.Settings.RgbBrightness = _brightness.Value;
                if (!_updating)
                {
                    // В режиме «Свои цвета» яркость зон задаётся отдельной командой,
                    // поэтому общий ползунок синхронизируем с яркостью зон.
                    if (Host.Settings.RgbEffect == KeyboardRgb.EffectCustom)
                    {
                        _updating = true;
                        try
                        {
                            _zoneBrightness.Value = _brightness.Value;
                            Host.Settings.ZoneBrightness = _brightness.Value;
                            _zoneBrightnessValue.Text = _brightness.Value + "%";
                        }
                        finally { _updating = false; }
                    }
                    ScheduleApply();
                }
            };
            effectCard.Controls.Add(_brightness);

            _brightnessValue = Theme.MakeLabel(host.Settings.RgbBrightness + "%", 9.5f, FontStyle.Bold, Theme.Text);
            _brightnessValue.Location = new Point(462, 184);
            effectCard.Controls.Add(_brightnessValue);

            var speedCaption = Theme.Caption(Loc.T("Speed", "Скорость"));
            speedCaption.Location = new Point(16, 222);
            effectCard.Controls.Add(speedCaption);

            _speed = new Slider();
            _speed.Minimum = 0;
            _speed.Maximum = 100;
            _speed.Step = 5;
            _speed.Value = host.Settings.RgbSpeed;
            _speed.Location = new Point(92, 214);
            _speed.Size = new Size(360, 30);
            _speed.ValueChanged += delegate
            {
                _speedValue.Text = _speed.Value + "%";
                Host.Settings.RgbSpeed = _speed.Value;
                if (!_updating) ScheduleApply();
            };
            effectCard.Controls.Add(_speed);

            _speedValue = Theme.MakeLabel(host.Settings.RgbSpeed + "%", 9.5f, FontStyle.Bold, Theme.Text);
            _speedValue.Location = new Point(462, 220);
            effectCard.Controls.Add(_speedValue);

            var dirCaption = Theme.Caption(Loc.T("Direction", "Направление"));
            dirCaption.Location = new Point(16, 258);
            effectCard.Controls.Add(dirCaption);

            _direction = new ComboBox();
            _direction.DropDownStyle = ComboBoxStyle.DropDownList;
            _direction.FlatStyle = FlatStyle.Flat;
            _direction.BackColor = Theme.Surface;
            _direction.ForeColor = Theme.Text;
            _direction.Font = Theme.FontNormal;
            _direction.Location = new Point(100, 254);
            _direction.Size = new Size(180, 26);
            _direction.Items.AddRange(new object[]
            {
                KeyboardRgb.DirectionName(1),
                KeyboardRgb.DirectionName(2),
                KeyboardRgb.DirectionName(3),
                KeyboardRgb.DirectionName(4)
            });
            _direction.SelectedIndex = Settings.Clamp(host.Settings.RgbDirection, 1, 4) - 1;
            _direction.SelectedIndexChanged += delegate
            {
                Host.Settings.RgbDirection = _direction.SelectedIndex + 1;
                if (!_updating) ScheduleApply();
            };
            effectCard.Controls.Add(_direction);

            var apply = new FlatButton();
            apply.Text = Loc.T("Apply", "Применить");
            apply.Selected = true;
            apply.Size = new Size(130, 32);
            apply.Location = new Point(16, 290);
            apply.Click += delegate
            {
                _debounce.Stop();
                Host.ApplyRgb();
            };
            effectCard.Controls.Add(apply);

            var off = new FlatButton();
            off.Text = Loc.T("Turn off all", "Выключить всё");
            off.Size = new Size(180, 32);
            off.Location = new Point(154, 290);
            off.Click += delegate
            {
                _debounce.Stop();
                _barDebounce.Stop();
                Host.TurnOffAllRgb();
                RefreshBarSelection();
            };
            effectCard.Controls.Add(off);
            AddControl(effectCard, 336);

            AddLightBarCardIfSupported();

            var zoneCard = new CardPanel();
            var zoneTitle = Theme.Title(Loc.T("Custom colors · three zones", "Свои цвета · три зоны"));
            zoneTitle.Location = new Point(16, 14);
            zoneCard.Controls.Add(zoneTitle);

            var zoneHint = Theme.Caption(Loc.T(
                "Select “Custom colors” or click “Apply zones”.",
                "Выберите «Свои цвета» или нажмите «Применить зоны»."));
            zoneHint.Location = new Point(16, 42);
            zoneCard.Controls.Add(zoneHint);

            string[] zoneNames =
            {
                Loc.T("Left", "Слева"),
                Loc.T("Center", "Центр"),
                Loc.T("Right", "Справа")
            };
            _zoneButtons = new FlatButton[3];
            for (int i = 0; i < 3; i++)
            {
                var cap = Theme.Caption(zoneNames[i]);
                cap.Location = new Point(16 + i * 176, 70);
                zoneCard.Controls.Add(cap);

                var b = new FlatButton();
                b.Size = new Size(150, 40);
                b.Location = new Point(16 + i * 176, 90);
                b.Radius = 8;
                int zone = i;
                b.Click += delegate { PickZoneColor(zone); };
                _zoneButtons[i] = b;
                zoneCard.Controls.Add(b);
            }

            var zbCaption = Theme.Caption(Loc.T("Zone brightness", "Яркость зон"));
            zbCaption.Location = new Point(548, 70);
            zoneCard.Controls.Add(zbCaption);

            _zoneBrightness = new Slider();
            _zoneBrightness.Minimum = 0;
            _zoneBrightness.Maximum = 100;
            _zoneBrightness.Step = 5;
            _zoneBrightness.Value = host.Settings.ZoneBrightness;
            _zoneBrightness.Location = new Point(548, 88);
            _zoneBrightness.Size = new Size(140, 30);
            _zoneBrightness.ValueChanged += delegate
            {
                _zoneBrightnessValue.Text = _zoneBrightness.Value + "%";
                Host.Settings.ZoneBrightness = _zoneBrightness.Value;
                if (!_updating)
                {
                    if (Host.Settings.RgbEffect == KeyboardRgb.EffectCustom)
                    {
                        _updating = true;
                        try
                        {
                            _brightness.Value = _zoneBrightness.Value;
                            _brightnessValue.Text = _brightness.Value + "%";
                        }
                        finally { _updating = false; }
                    }
                    ScheduleApply();
                }
            };
            zoneCard.Controls.Add(_zoneBrightness);

            _zoneBrightnessValue = Theme.MakeLabel(host.Settings.ZoneBrightness + "%", 9.5f, FontStyle.Bold, Theme.Text);
            _zoneBrightnessValue.Location = new Point(692, 94);
            zoneCard.Controls.Add(_zoneBrightnessValue);

            var applyZones = new FlatButton();
            applyZones.Text = Loc.T("Apply zones", "Применить зоны");
            applyZones.Selected = true;
            applyZones.Size = new Size(160, 36);
            applyZones.Location = new Point(16, 144);
            applyZones.Click += delegate
            {
                Host.Settings.RgbEffect = KeyboardRgb.EffectCustom;
                Host.Settings.Save();
                RefreshSelection();
                Host.ApplyRgb();
            };
            zoneCard.Controls.Add(applyZones);

            var allRandom = new FlatButton();
            allRandom.Text = Loc.T("Random colors", "Случайные цвета");
            allRandom.Size = new Size(160, 36);
            allRandom.Location = new Point(184, 144);
            allRandom.Click += delegate
            {
                var rnd = new Random();
                Host.Settings.ZoneLeftR = rnd.Next(1, 256); Host.Settings.ZoneLeftG = rnd.Next(0, 256); Host.Settings.ZoneLeftB = rnd.Next(0, 256);
                Host.Settings.ZoneCenterR = rnd.Next(1, 256); Host.Settings.ZoneCenterG = rnd.Next(0, 256); Host.Settings.ZoneCenterB = rnd.Next(0, 256);
                Host.Settings.ZoneRightR = rnd.Next(1, 256); Host.Settings.ZoneRightG = rnd.Next(0, 256); Host.Settings.ZoneRightB = rnd.Next(0, 256);
                Host.Settings.Save();
                RefreshSelection();
                if (Host.Settings.RgbEffect == KeyboardRgb.EffectCustom) Host.ApplyRgb();
            };
            zoneCard.Controls.Add(allRandom);

            _status = Theme.Caption("");
            _status.Location = new Point(360, 152);
            zoneCard.Controls.Add(_status);
            AddControl(zoneCard, 200);

            var noteCard = new CardPanel();
            string lightingNote = Host.ProjectionLight
                ? Loc.T("Lighting is controlled directly via HID without the GCC service: keyboard — VID_0414 / PID_7A44 (three zones), AORUS projection light — a separate HID channel. Settings are saved and applied at startup.",
                    "Подсветка управляется напрямую через HID без службы GCC: клавиатура — VID_0414 / PID_7A44 (три зоны), проекционная подсветка AORUS — отдельный HID-канал. Настройки сохраняются и применяются при запуске.")
                : (Host.LightBarSupported
                    ? Loc.T("Lighting is controlled directly via HID without the GCC service: keyboard — VID_0414 / PID_7A44 (three zones), under-screen light bar — VID_0414 / PID_7A43. Settings are saved and applied at startup.",
                        "Подсветка управляется напрямую через HID без службы GCC: клавиатура — VID_0414 / PID_7A44 (три зоны), планка под экраном — VID_0414 / PID_7A43. Настройки сохраняются и применяются при запуске.")
                    : Loc.T("Lighting is controlled directly via HID without the GCC service: keyboard — VID_0414 / PID_7A44. This model has no under-screen light bar. Settings are saved and applied at startup.",
                        "Подсветка управляется напрямую через HID без службы GCC: клавиатура — VID_0414 / PID_7A44. У этой модели нет планки под экраном. Настройки сохраняются и применяются при запуске."));
            var note = Theme.Caption(lightingNote);
            note.Location = new Point(16, 14);
            note.AutoSize = false;
            note.Size = new Size(700, 44);
            noteCard.Controls.Add(note);
            Theme.BindWidth(noteCard, note, 16, 16);
            AddControl(noteCard, 68);

            RefreshSelection();
        }

        protected override void Dispose(bool disposing)
        {
            if (disposing)
            {
                if (_debounce != null) { _debounce.Stop(); _debounce.Dispose(); }
                if (_barDebounce != null) { _barDebounce.Stop(); _barDebounce.Dispose(); }
            }
            base.Dispose(disposing);
        }

        private void AddLightBarCardIfSupported()
        {
            if (!Host.LightBarSupported) return;
            AddLightBarCard();
        }

        private void AddLightBarCard()
        {
            var card = new CardPanel();
            var title = Theme.Title(Host.ProjectionLight
                ? Loc.T("AORUS projection light", "Проекционная подсветка AORUS")
                : Loc.T("Under-screen light bar", "Планка под экраном"));
            title.Location = new Point(16, 14);
            card.Controls.Add(title);

            _barStatus = Theme.Caption("");
            _barStatus.Location = new Point(300, 18);
            _barStatus.AutoSize = true;
            card.Controls.Add(_barStatus);

            var flow = new FlowLayoutPanel();
            flow.BackColor = Theme.Card;
            flow.Location = new Point(16, 44);
            flow.Size = new Size(700, 112);
            flow.WrapContents = true;
            flow.AutoScroll = false;
            _barEffectButtons = new FlatButton[BarEffectValues.Length];
            for (int i = 0; i < BarEffectValues.Length; i++)
            {
                var b = new FlatButton();
                b.Text = _barEffectLabels[i];
                b.Size = new Size(148, 32);
                b.Margin = new Padding(0, 0, 6, 6);
                int effect = BarEffectValues[i];
                b.Click += delegate { SelectBarEffect(effect); };
                _barEffectButtons[i] = b;
                flow.Controls.Add(b);
            }
            card.Controls.Add(flow);
            Theme.BindWidth(card, flow, 16, 16);

            var colorCaption = Theme.Caption(Loc.T("Color", "Цвет"));
            colorCaption.Location = new Point(16, 168);
            card.Controls.Add(colorCaption);

            _barSwatches = new SwatchButton[PaletteColors.Length];
            for (int i = 0; i < PaletteColors.Length; i++)
            {
                var s = new SwatchButton();
                s.SwatchColor = KeyboardRgb.ColorValue(PaletteColors[i]);
                s.Location = new Point(58 + i * 36, 162);
                int color = PaletteColors[i];
                s.Click += delegate { SelectBarColor(color); };
                _barSwatches[i] = s;
                card.Controls.Add(s);
            }

            var brightCaption = Theme.Caption(Loc.T("Brightness", "Яркость"));
            brightCaption.Location = new Point(16, 210);
            card.Controls.Add(brightCaption);

            _barBrightness = new Slider();
            _barBrightness.Minimum = 0;
            _barBrightness.Maximum = 100;
            _barBrightness.Step = 5;
            _barBrightness.Value = Host.Settings.LightBarBrightness;
            _barBrightness.Location = new Point(100, 202);
            _barBrightness.Size = new Size(360, 30);
            _barBrightness.ValueChanged += delegate
            {
                _barBrightnessValue.Text = _barBrightness.Value + "%";
                Host.Settings.LightBarBrightness = _barBrightness.Value;
                if (!_updating) ScheduleBarApply();
            };
            card.Controls.Add(_barBrightness);

            _barBrightnessValue = Theme.MakeLabel(Host.Settings.LightBarBrightness + "%", 9.5f, FontStyle.Bold, Theme.Text);
            _barBrightnessValue.Location = new Point(470, 208);
            card.Controls.Add(_barBrightnessValue);

            var speedCaption = Theme.Caption(Loc.T("Speed", "Скорость"));
            speedCaption.Location = new Point(16, 246);
            card.Controls.Add(speedCaption);

            _barSpeed = new Slider();
            _barSpeed.Minimum = 0;
            _barSpeed.Maximum = 100;
            _barSpeed.Step = 5;
            _barSpeed.Value = Host.Settings.LightBarSpeed;
            _barSpeed.Location = new Point(100, 238);
            _barSpeed.Size = new Size(360, 30);
            _barSpeed.ValueChanged += delegate
            {
                _barSpeedValue.Text = _barSpeed.Value + "%";
                Host.Settings.LightBarSpeed = _barSpeed.Value;
                if (!_updating) ScheduleBarApply();
            };
            card.Controls.Add(_barSpeed);

            _barSpeedValue = Theme.MakeLabel(Host.Settings.LightBarSpeed + "%", 9.5f, FontStyle.Bold, Theme.Text);
            _barSpeedValue.Location = new Point(470, 244);
            card.Controls.Add(_barSpeedValue);

            var apply = new FlatButton();
            apply.Text = Loc.T("Apply", "Применить");
            apply.Selected = true;
            apply.Size = new Size(130, 32);
            apply.Location = new Point(16, 278);
            apply.Click += delegate
            {
                _barDebounce.Stop();
                Host.ApplyLightBar();
                RefreshBarSelection();
            };
            card.Controls.Add(apply);

            var off = new FlatButton();
            off.Text = Loc.T("Turn off bar", "Выключить планку");
            off.Size = new Size(170, 32);
            off.Location = new Point(154, 278);
            off.Click += delegate
            {
                _barDebounce.Stop();
                Host.TurnOffLightBar();
                RefreshBarSelection();
            };
            card.Controls.Add(off);

            var custom = new FlatButton();
            custom.Text = Loc.T("Custom color…", "Свой цвет…");
            custom.Size = new Size(150, 32);
            custom.Location = new Point(332, 278);
            custom.Click += delegate { PickBarColor(); };
            card.Controls.Add(custom);

            AddControl(card, 324);
        }

        private void ScheduleApply()
        {
            _debounce.Stop();
            _debounce.Start();
        }

        private void ScheduleBarApply()
        {
            _barDebounce.Stop();
            _barDebounce.Start();
        }

        private void SelectBarEffect(int effect)
        {
            _barDebounce.Stop();
            Host.Settings.LightBarEffect = effect;
            Host.Settings.Save();
            Host.ApplyLightBar();
            RefreshBarSelection();
        }

        private void SelectBarColor(int color)
        {
            _barDebounce.Stop();
            Host.Settings.LightBarColor = color;
            Host.Settings.Save();
            if (Host.Settings.LightBarEffect != LightBarRgb.EffectCustom) Host.ApplyLightBar();
            RefreshBarSelection();
        }

        private void PickBarColor()
        {
            _barDebounce.Stop();
            using (var dialog = new ColorDialog())
            {
                Settings s = Host.Settings;
                dialog.Color = Color.FromArgb(s.LightBarCustomR, s.LightBarCustomG, s.LightBarCustomB);
                dialog.FullOpen = true;
                dialog.AnyColor = true;
                if (dialog.ShowDialog(this) != DialogResult.OK) return;

                Color c = dialog.Color;
                s.LightBarCustomR = c.R;
                s.LightBarCustomG = c.G;
                s.LightBarCustomB = c.B;
                s.LightBarEffect = LightBarRgb.EffectCustom;
                s.Save();
                Host.ApplyLightBar();
                RefreshBarSelection();
            }
        }

        private void RefreshBarSelection()
        {
            if (_barEffectButtons == null) return;
            Settings s = Host.Settings;
            bool prevUpdating = _updating;
            _updating = true;
            try
            {
                for (int i = 0; i < _barEffectButtons.Length; i++)
                    _barEffectButtons[i].Selected = s.LightBarEffect == BarEffectValues[i];
                for (int i = 0; i < _barSwatches.Length; i++)
                {
                    _barSwatches[i].Selected = s.LightBarEffect != LightBarRgb.EffectCustom && s.LightBarColor == PaletteColors[i];
                    _barSwatches[i].Invalidate();
                }
                _barBrightness.Value = s.LightBarBrightness;
                _barSpeed.Value = s.LightBarSpeed;
                bool animated = s.LightBarEffect != LightBarRgb.EffectStatic && s.LightBarEffect != LightBarRgb.EffectCustom;
                _barSpeed.Enabled = animated;
                _barBrightnessValue.Text = _barBrightness.Value + "%";
                _barSpeedValue.Text = animated ? _barSpeed.Value + "%" : "—";
                if (!s.LightBarEnabled)
                {
                    _barStatus.Text = BarDeviceName + Loc.T(" is off", " выключена");
                    _barStatus.ForeColor = Theme.Muted;
                }
                else
                {
                    _barStatus.Text = Host.LightBarAvailable
                        ? BarDeviceName + Loc.T(" connected", " подключена")
                        : BarDeviceName + Loc.T(" not found", " не найдена");
                    _barStatus.ForeColor = Host.LightBarAvailable ? Theme.Green : Theme.Red;
                }
            }
            finally
            {
                _updating = prevUpdating;
            }
        }

        private string BarDeviceName
        {
            get
            {
                return Host.ProjectionLight
                    ? Loc.T("Projection light", "Проекционная подсветка")
                    : Loc.T("Light bar", "Планка");
            }
        }

        private void SelectEffect(int effect)
        {
            _debounce.Stop();
            Host.Settings.RgbEffect = effect;
            Host.Settings.Save();
            RefreshSelection();
            Host.ApplyRgb();
        }

        private void SelectColor(int color)
        {
            _debounce.Stop();
            Host.Settings.RgbColor = color;
            Host.Settings.Save();
            RefreshSelection();
            if (Host.Settings.RgbEffect != KeyboardRgb.EffectCustom) Host.ApplyRgb();
        }

        private void PickZoneColor(int zone)
        {
            _debounce.Stop();
            using (var dialog = new ColorDialog())
            {
                Color current = GetZoneColor(zone);
                dialog.Color = current;
                dialog.FullOpen = true;
                dialog.AnyColor = true;
                if (dialog.ShowDialog(this) != DialogResult.OK) return;

                Color c = dialog.Color;
                if (zone == 0) { Host.Settings.ZoneLeftR = c.R; Host.Settings.ZoneLeftG = c.G; Host.Settings.ZoneLeftB = c.B; }
                else if (zone == 1) { Host.Settings.ZoneCenterR = c.R; Host.Settings.ZoneCenterG = c.G; Host.Settings.ZoneCenterB = c.B; }
                else { Host.Settings.ZoneRightR = c.R; Host.Settings.ZoneRightG = c.G; Host.Settings.ZoneRightB = c.B; }
                Host.Settings.Save();
                RefreshSelection();
                if (Host.Settings.RgbEffect == KeyboardRgb.EffectCustom) Host.ApplyRgb();
            }
        }

        private Color GetZoneColor(int zone)
        {
            Settings s = Host.Settings;
            if (zone == 0) return Color.FromArgb(s.ZoneLeftR, s.ZoneLeftG, s.ZoneLeftB);
            if (zone == 1) return Color.FromArgb(s.ZoneCenterR, s.ZoneCenterG, s.ZoneCenterB);
            return Color.FromArgb(s.ZoneRightR, s.ZoneRightG, s.ZoneRightB);
        }

        private void RefreshSelection()
        {
            _updating = true;
            try
            {
                Settings s = Host.Settings;
                for (int i = 0; i < _effectButtons.Length; i++)
                    _effectButtons[i].Selected = s.RgbEffect == EffectValues[i];
                for (int i = 0; i < _swatches.Length; i++)
                {
                    _swatches[i].Selected = s.RgbColor == PaletteColors[i];
                    _swatches[i].Invalidate();
                }
                _brightness.Value = s.RgbBrightness;
                _speed.Value = s.RgbSpeed;
                _brightnessValue.Text = _brightness.Value + "%";
                bool animated = s.RgbEffect != KeyboardRgb.EffectStatic && s.RgbEffect != KeyboardRgb.EffectCustom;
                _speed.Enabled = animated;
                _direction.Enabled = animated;
                _speedValue.Text = animated ? _speed.Value + "%" : "—";
                _direction.SelectedIndex = Settings.Clamp(s.RgbDirection, 1, 4) - 1;

                for (int i = 0; i < 3; i++)
                {
                    Color c = GetZoneColor(i);
                    var b = _zoneButtons[i];
                    b.NormalColor = c;
                    b.HoverColor = ControlPaint.Light(c, 0.18f);
                    b.PressedColor = ControlPaint.Dark(c, 0.08f);
                    b.OutlineColor = Theme.Border;
                    b.ForeColor = (c.R + c.G + c.B) > 380 ? Color.Black : Color.White;
                    b.Text = "#" + c.R.ToString("X2") + c.G.ToString("X2") + c.B.ToString("X2");
                    b.Invalidate();
                }
                _zoneBrightness.Value = s.ZoneBrightness;
                _zoneBrightnessValue.Text = _zoneBrightness.Value + "%";
                RefreshBarSelection();
                _status.Text = Host.RgbAvailable
                    ? Loc.T("Keyboard connected", "Клавиатура подключена")
                    : Loc.T("Keyboard not found", "Клавиатура не найдена");
                _status.ForeColor = Host.RgbAvailable ? Theme.Green : Theme.Red;
            }
            finally
            {
                _updating = false;
            }
        }

        public override void OnActivated()
        {
            RefreshSelection();
        }

        public override void UpdateSnapshot(Snapshot s)
        {
            if (_status != null)
            {
                _status.Text = Host.RgbAvailable
                    ? Loc.T("Keyboard connected", "Клавиатура подключена")
                    : Loc.T("Keyboard not found", "Клавиатура не найдена");
                _status.ForeColor = Host.RgbAvailable ? Theme.Green : Theme.Red;
            }
            if (_barStatus != null)
            {
                if (!Host.Settings.LightBarEnabled)
                {
                    _barStatus.Text = BarDeviceName + Loc.T(" is off", " выключена");
                    _barStatus.ForeColor = Theme.Muted;
                }
                else
                {
                    _barStatus.Text = Host.LightBarAvailable
                        ? BarDeviceName + Loc.T(" connected", " подключена")
                        : BarDeviceName + Loc.T(" not found", " не найдена");
                    _barStatus.ForeColor = Host.LightBarAvailable ? Theme.Green : Theme.Red;
                }
            }
        }
    }
}
