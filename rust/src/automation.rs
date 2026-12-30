//! V1.1 automation rules: power-source switching, app profile bindings and
//! time schedules. The rule evaluation, restore target and process-name cache
//! here are pure (no hardware access) so they can be unit tested on any
//! machine.

use crate::settings::{Settings, ALL_DAYS_MASK};

/// Interval between process-list refreshes while enabled app rules exist.
pub const APP_POLL_MS: u64 = 2000;
/// Interval between automation evaluations on the UI thread.
pub const TICK_MS: u64 = 1000;
/// Profile preselected for a newly added application rule (Gaming).
pub const DEFAULT_APP_PROFILE: i32 = 3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuleSource {
    /// Index into `Settings::app_profile_rules`.
    App(usize),
    /// Index into `Settings::schedule_rules`.
    Schedule(usize),
    /// AC/battery rule (`auto_ac_profile` / `auto_battery_profile`).
    Power,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesiredRule {
    pub source: RuleSource,
    pub profile: i32,
}

/// Snapshot of the profile-related state captured when an automation rule
/// takes over, so the exact previous state can be restored when no rule is
/// active any more. It also records which ready-made profile was selected
/// (`active_profile`, 0 = custom state).
#[derive(Debug, Clone)]
pub struct CustomSnapshot {
    pub fan_control_type: i32,
    pub fan_mode: i32,
    pub fan_fixed_percent: i32,
    pub curve_temps: Vec<i32>,
    pub curve_duties: Vec<i32>,
    pub independent_cpu_temps: Vec<i32>,
    pub independent_cpu_duties: Vec<i32>,
    pub independent_gpu_temps: Vec<i32>,
    pub independent_gpu_duties: Vec<i32>,
    pub power_mode: i32,
    pub pl1_target: i32,
    pub pl2_target: i32,
}

impl CustomSnapshot {
    pub fn capture(s: &Settings) -> Self {
        Self {
            fan_control_type: s.fan_control_type,
            fan_mode: s.fan_mode,
            fan_fixed_percent: s.fan_fixed_percent,
            curve_temps: s.curve_temps.clone(),
            curve_duties: s.curve_duties.clone(),
            independent_cpu_temps: s.independent_cpu_temps.clone(),
            independent_cpu_duties: s.independent_cpu_duties.clone(),
            independent_gpu_temps: s.independent_gpu_temps.clone(),
            independent_gpu_duties: s.independent_gpu_duties.clone(),
            power_mode: s.power_mode,
            pl1_target: s.pl1_target,
            pl2_target: s.pl2_target,
        }
    }
}

/// Everything that has to be put back when automation ends.
#[derive(Debug, Clone)]
pub struct RestoreTarget {
    pub active_profile: i32,
    pub snapshot: CustomSnapshot,
}

impl RestoreTarget {
    pub fn capture(s: &Settings) -> Self {
        Self { active_profile: s.active_profile, snapshot: CustomSnapshot::capture(s) }
    }
}

/// The rule currently in effect and the state captured before it took over.
#[derive(Debug, Clone)]
pub struct ActiveAutomation {
    pub source: RuleSource,
    /// Localized source description captured when the rule activated, e.g.
    /// `app: game.exe` or `schedule 23:00–08:00`.
    pub source_label: String,
    pub profile: i32,
    pub since_ms: u64,
}

/// UI-side automation state. The rule evaluation itself is stateless; this
/// struct only remembers the active rule, its restore baseline, cached
/// process names for the app rules and a separate frozen snapshot for the
/// running-processes picker.
#[derive(Debug, Clone)]
pub struct AutomationRuntime {
    pub active: Option<ActiveAutomation>,
    pub restore: Option<RestoreTarget>,
    pub last_tick_ms: u64,
    pub process_names: Vec<String>,
    pub process_names_lower: Vec<String>,
    pub processes_at_ms: u64,
    pub processes_loaded: bool,
    /// Snapshot displayed in the running-processes picker. It is refreshed
    /// only when the picker opens and never touched by the automation poll,
    /// so the open list cannot reorder or jump back to the top.
    pub picker_names: Vec<String>,
    pub show_running: bool,
    pub exe_input: String,
    pub new_app_profile: i32,
    pub app_input_error: Option<&'static str>,
}

impl Default for AutomationRuntime {
    fn default() -> Self {
        Self {
            active: None,
            restore: None,
            last_tick_ms: 0,
            process_names: Vec::new(),
            process_names_lower: Vec::new(),
            processes_at_ms: 0,
            processes_loaded: false,
            picker_names: Vec::new(),
            show_running: false,
            exe_input: String::new(),
            new_app_profile: DEFAULT_APP_PROFILE,
            app_input_error: None,
        }
    }
}

impl AutomationRuntime {
    /// Forget the active rule and its baseline (settings reset / tests).
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Remember a manual user change as the new state to restore when the
    /// active rule ends. Does nothing while no rule is active.
    pub fn note_manual_change(&mut self, settings: &Settings) {
        if self.active.is_some() {
            self.restore = Some(RestoreTarget::capture(settings));
        }
    }

    /// Refresh the cached list of running executable names.
    pub fn refresh_processes(&mut self, now_ms: u64) {
        let names = list_process_names();
        self.process_names_lower = names.iter().map(|n| n.to_lowercase()).collect();
        self.process_names = names;
        self.processes_at_ms = now_ms;
        self.processes_loaded = true;
    }

    pub fn drop_process_cache(&mut self) {
        self.process_names.clear();
        self.process_names_lower.clear();
        self.processes_loaded = false;
    }

    /// Take a fresh snapshot of running executable names for the
    /// running-processes picker. Kept separate from the automation poll cache
    /// and refreshed only when the picker opens, so rows stay still and the
    /// list keeps its scroll position while the user browses it.
    pub fn refresh_picker_processes(&mut self) {
        self.picker_names = list_process_names();
    }

    /// True when automation is on and at least one enabled app rule exists, so
    /// the process list actually has to be polled.
    pub fn needs_process_poll(settings: &Settings) -> bool {
        settings.automation_enabled
            && settings.app_profile_rules.iter().any(|r| r.enabled && !r.exe.trim().is_empty())
    }
}

/// Normalize a user-entered executable name: trim, keep only the file name,
/// drop quotes/control characters and add `.exe` when no extension is given.
/// Returns an empty string when the input is not a usable executable name.
pub fn normalize_exe(input: &str) -> String {
    let trimmed = input.trim().trim_matches('"').trim();
    let base = trimmed.rsplit(['\\', '/']).next().unwrap_or(trimmed).trim();
    let mut name: String = base.chars().filter(|c| !c.is_control()).take(120).collect();
    if name.is_empty() {
        return String::new();
    }
    if !name.contains('.') {
        name.push_str(".exe");
    }
    let lower = name.to_lowercase();
    let stem = lower.strip_suffix(".exe").unwrap_or(&lower);
    let stem = stem.trim();
    if stem.is_empty() || stem == "." || stem == ".." {
        return String::new();
    }
    name
}

/// First enabled app rule (list order = priority) whose executable is running.
/// `running_lower` contains lower-cased process file names.
pub fn match_app_rule(
    rules: &[crate::settings::AppProfileRule],
    running_lower: &[String],
) -> Option<(usize, i32)> {
    for (i, rule) in rules.iter().enumerate() {
        if !rule.enabled || !(1..=4).contains(&rule.profile) {
            continue;
        }
        let exe = normalize_exe(&rule.exe);
        if exe.is_empty() {
            continue;
        }
        let needle = exe.to_lowercase();
        if running_lower.iter().any(|p| *p == needle) {
            return Some((i, rule.profile));
        }
    }
    None
}

fn day_selected(mask: i32, day: i32) -> bool {
    (0..7).contains(&day) && (mask & (1 << day)) != 0
}

/// True when a schedule is active at the given local time.
/// `weekday`: 0 = Monday .. 6 = Sunday. `minutes`: 0..1440 since midnight.
///
/// A schedule's day mask refers to the day the schedule starts: an overnight
/// rule 23:00-08:00 enabled for Friday is active on Friday 23:00-24:00 and
/// Saturday 00:00-08:00, but not Saturday 23:00.
pub fn schedule_active(rule: &crate::settings::ScheduleRule, weekday: i32, minutes: i32) -> bool {
    if !rule.enabled || !(1..=4).contains(&rule.profile) {
        return false;
    }
    if !(0..1440).contains(&minutes) {
        return false;
    }
    let start = rule.start_min.clamp(0, 1439);
    let end = rule.end_min.clamp(0, 1439);
    if start == end {
        return false;
    }
    let wd = weekday.rem_euclid(7);
    let prev = (wd + 6) % 7;
    let mask = rule.days_mask & ALL_DAYS_MASK;
    if start < end {
        day_selected(mask, wd) && minutes >= start && minutes < end
    } else {
        (day_selected(mask, wd) && minutes >= start) || (day_selected(mask, prev) && minutes < end)
    }
}

/// Evaluate which automation rule (if any) should currently be in effect.
/// Priority: application rule > schedule > power source.
pub fn evaluate(
    settings: &Settings,
    weekday: i32,
    minutes: i32,
    ac_online: Option<bool>,
    running_lower: &[String],
) -> Option<DesiredRule> {
    if !settings.automation_enabled {
        return None;
    }
    if let Some((idx, profile)) = match_app_rule(&settings.app_profile_rules, running_lower) {
        return Some(DesiredRule { source: RuleSource::App(idx), profile });
    }
    for (idx, rule) in settings.schedule_rules.iter().enumerate() {
        if schedule_active(rule, weekday, minutes) {
            return Some(DesiredRule { source: RuleSource::Schedule(idx), profile: rule.profile });
        }
    }
    if settings.auto_ac_enabled {
        if let Some(ac) = ac_online {
            let profile = if ac { settings.auto_ac_profile } else { settings.auto_battery_profile };
            if (1..=4).contains(&profile) {
                return Some(DesiredRule { source: RuleSource::Power, profile });
            }
        }
    }
    None
}

/// Current local weekday (0 = Monday .. 6 = Sunday) and minutes since midnight.
pub fn local_weekday_minutes() -> (i32, i32) {
    #[cfg(windows)]
    unsafe {
        let mut st: windows_sys::Win32::Foundation::SYSTEMTIME = std::mem::zeroed();
        windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut st);
        // SYSTEMTIME.wDayOfWeek: 0 = Sunday .. 6 = Saturday.
        let weekday = ((st.wDayOfWeek as i32) + 6) % 7;
        (weekday, st.wHour as i32 * 60 + st.wMinute as i32)
    }
    #[cfg(not(windows))]
    {
        (0, 0)
    }
}

pub fn format_minutes(minutes: i32) -> String {
    let m = minutes.clamp(0, 1439);
    format!("{:02}:{:02}", m / 60, m % 60)
}

/// Snapshot of running process executable names (display case, deduplicated
/// case-insensitively, sorted). Read-only enumeration.
#[cfg(windows)]
pub fn list_process_names() -> Vec<String> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
    };
    let mut names: Vec<String> = Vec::new();
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap.is_null() || snap == INVALID_HANDLE_VALUE {
            return names;
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        if Process32FirstW(snap, &mut entry) != 0 {
            loop {
                let end = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(entry.szExeFile.len());
                if end > 0 {
                    let name = String::from_utf16_lossy(&entry.szExeFile[..end]).trim().to_string();
                    if !name.is_empty() {
                        names.push(name);
                    }
                }
                if Process32NextW(snap, &mut entry) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snap);
    }
    names.sort_by_key(|n| n.to_lowercase());
    names.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    names
}

#[cfg(not(windows))]
pub fn list_process_names() -> Vec<String> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{AppProfileRule, ScheduleRule};

    fn schedule(days_mask: i32, start_min: i32, end_min: i32, profile: i32) -> ScheduleRule {
        ScheduleRule { enabled: true, days_mask, start_min, end_min, profile }
    }

    #[test]
    fn normalize_exe_extracts_names() {
        assert_eq!(normalize_exe("  Cyberpunk2077.exe  "), "Cyberpunk2077.exe");
        assert_eq!(normalize_exe("\"C:\\Games\\Foo Bar\\game.EXE\""), "game.EXE");
        assert_eq!(normalize_exe("D:/Steam/game"), "game.exe");
        assert_eq!(normalize_exe("notepad"), "notepad.exe");
        assert_eq!(normalize_exe(""), "");
        assert_eq!(normalize_exe("   "), "");
        assert_eq!(normalize_exe(".exe"), "");
        assert_eq!(normalize_exe("folder/"), "");
    }

    #[test]
    fn same_day_schedule_boundaries() {
        // Monday 09:00-17:00.
        let r = schedule(1 << 0, 9 * 60, 17 * 60, 2);
        assert!(!schedule_active(&r, 0, 8 * 60 + 59));
        assert!(schedule_active(&r, 0, 9 * 60));
        assert!(schedule_active(&r, 0, 16 * 60 + 59));
        assert!(!schedule_active(&r, 0, 17 * 60));
        assert!(!schedule_active(&r, 1, 12 * 60)); // Tuesday not selected
        let mut off = r.clone();
        off.enabled = false;
        assert!(!schedule_active(&off, 0, 12 * 60));
        let mut equal = r.clone();
        equal.start_min = equal.end_min;
        assert!(!schedule_active(&equal, 0, 12 * 60));
    }

    #[test]
    fn overnight_schedule_uses_start_day() {
        // Friday 23:00-08:00 (only bit 4 = Friday).
        let r = schedule(1 << 4, 23 * 60, 8 * 60, 1);
        assert!(!schedule_active(&r, 4, 22 * 60 + 59));
        assert!(schedule_active(&r, 4, 23 * 60));
        assert!(schedule_active(&r, 4, 23 * 60 + 59));
        // Saturday early morning belongs to Friday's schedule.
        assert!(schedule_active(&r, 5, 0));
        assert!(schedule_active(&r, 5, 7 * 60 + 59));
        assert!(!schedule_active(&r, 5, 8 * 60));
        // Saturday night is not included (Saturday bit is off).
        assert!(!schedule_active(&r, 5, 23 * 60 + 30));
        // Monday early morning is not included either.
        assert!(!schedule_active(&r, 0, 2 * 60));
        // All days 23:00-08:00 is active Sunday night into Monday morning.
        let all = schedule(ALL_DAYS_MASK, 23 * 60, 8 * 60, 1);
        assert!(schedule_active(&all, 6, 23 * 60 + 30));
        assert!(schedule_active(&all, 0, 1 * 60));
        assert!(!schedule_active(&all, 0, 12 * 60));
        // Out-of-range minutes are rejected.
        assert!(!schedule_active(&all, 0, -1));
        assert!(!schedule_active(&all, 0, 1440));
        // A zero day mask never matches.
        let none = schedule(0, 9 * 60, 17 * 60, 2);
        assert!(!schedule_active(&none, 0, 12 * 60));
    }

    #[test]
    fn app_rules_match_case_insensitively_in_order() {
        let rules = vec![
            AppProfileRule { enabled: false, exe: "game.exe".into(), profile: 3 },
            AppProfileRule { enabled: true, exe: "other.exe".into(), profile: 4 },
            AppProfileRule { enabled: true, exe: "Game.EXE".into(), profile: 3 },
        ];
        let running = vec!["game.exe".to_string(), "explorer.exe".to_string()];
        assert_eq!(match_app_rule(&rules, &running), Some((2, 3)));
        let mut r2 = rules.clone();
        r2[1].exe = "GAME.exe".into();
        // Both match; the earlier enabled rule wins.
        assert_eq!(match_app_rule(&r2, &running), Some((1, 4)));
        let none = vec!["explorer.exe".to_string()];
        assert_eq!(match_app_rule(&rules, &none), None);
        // Paths stored in rules are normalized before matching.
        let path_rules = vec![AppProfileRule { enabled: true, exe: "C:\\Games\\Game.exe".into(), profile: 3 }];
        assert_eq!(match_app_rule(&path_rules, &running), Some((0, 3)));
    }

    #[test]
    fn evaluate_priority_and_master_switch() {
        let mut s = Settings::default();
        assert!(!s.auto_ac_enabled);
        assert!(s.automation_enabled);
        s.auto_ac_enabled = true;
        s.auto_ac_profile = 2;
        s.auto_battery_profile = 1;
        s.schedule_rules.push(schedule(ALL_DAYS_MASK, 23 * 60, 8 * 60, 1));
        s.app_profile_rules.push(AppProfileRule { enabled: true, exe: "game.exe".into(), profile: 3 });

        let running_game = vec!["game.exe".to_string()];
        let idle: Vec<String> = Vec::new();

        // App rule beats schedule and power source.
        assert_eq!(
            evaluate(&s, 1, 23 * 60 + 30, Some(true), &running_game),
            Some(DesiredRule { source: RuleSource::App(0), profile: 3 })
        );
        // Schedule beats power source.
        assert_eq!(
            evaluate(&s, 1, 23 * 60 + 30, Some(true), &idle),
            Some(DesiredRule { source: RuleSource::Schedule(0), profile: 1 })
        );
        // Outside the schedule, the power source rule applies.
        assert_eq!(
            evaluate(&s, 1, 12 * 60, Some(true), &idle),
            Some(DesiredRule { source: RuleSource::Power, profile: 2 })
        );
        assert_eq!(
            evaluate(&s, 1, 12 * 60, Some(false), &idle),
            Some(DesiredRule { source: RuleSource::Power, profile: 1 })
        );
        // Unknown power source: no power rule.
        assert_eq!(evaluate(&s, 1, 12 * 60, None, &idle), None);
        // Disabled power rule: no rule outside the schedule.
        s.auto_ac_enabled = false;
        assert_eq!(evaluate(&s, 1, 12 * 60, Some(true), &idle), None);
        // Master switch disables everything.
        s.auto_ac_enabled = true;
        s.automation_enabled = false;
        assert_eq!(evaluate(&s, 1, 23 * 60 + 30, Some(true), &running_game), None);
    }

    #[test]
    fn restore_target_captures_the_full_previous_state() {
        let mut s = Settings::default();
        s.active_profile = 3;
        s.power_mode = 1;
        s.pl1_target = 60;
        s.pl2_target = 95;
        let t = RestoreTarget::capture(&s);
        assert_eq!(t.active_profile, 3);
        assert_eq!(t.snapshot.power_mode, 1);
        assert_eq!(t.snapshot.pl1_target, 60);
        assert_eq!(t.snapshot.pl2_target, 95);

        s.active_profile = 0;
        s.fan_mode = 1;
        s.fan_fixed_percent = 55;
        s.power_mode = 2;
        s.pl1_target = 45;
        s.pl2_target = 70;
        s.independent_cpu_duties[0] = 33;
        let t = RestoreTarget::capture(&s);
        assert_eq!(t.active_profile, 0);
        assert_eq!(t.snapshot.fan_mode, 1);
        assert_eq!(t.snapshot.fan_fixed_percent, 55);
        assert_eq!(t.snapshot.power_mode, 2);
        assert_eq!(t.snapshot.pl1_target, 45);
        assert_eq!(t.snapshot.pl2_target, 70);
        assert_eq!(t.snapshot.independent_cpu_duties[0], 33);
    }

    #[test]
    fn runtime_remembers_manual_changes_only_while_active() {
        let mut rt = AutomationRuntime::default();
        assert_eq!(rt.new_app_profile, DEFAULT_APP_PROFILE);
        let mut s = Settings::default();
        s.active_profile = 2;
        rt.note_manual_change(&s);
        assert!(rt.restore.is_none());

        rt.active = Some(ActiveAutomation {
            source: RuleSource::Power,
            source_label: "power source".into(),
            profile: 3,
            since_ms: 0,
        });
        s.active_profile = 0;
        s.fan_mode = 2;
        s.power_mode = 2;
        let marker = s.pl1_target;
        rt.note_manual_change(&s);
        let target = rt.restore.as_ref().expect("baseline captured while active");
        assert_eq!(target.active_profile, 0);
        assert_eq!(target.snapshot.fan_mode, 2);
        assert_eq!(target.snapshot.power_mode, 2);
        assert_eq!(target.snapshot.pl1_target, marker);

        // A later manual choice replaces the baseline again.
        s.power_mode = 1;
        rt.note_manual_change(&s);
        assert_eq!(rt.restore.as_ref().unwrap().snapshot.power_mode, 1);

        rt.reset();
        assert!(rt.active.is_none());
        assert!(rt.restore.is_none());
    }

    #[test]
    fn picker_snapshot_is_isolated_from_the_poll_cache() {
        let mut rt = AutomationRuntime::default();
        rt.picker_names = vec!["game.exe".to_string(), "notepad.exe".to_string()];
        rt.process_names = vec!["game.exe".to_string()];
        rt.process_names_lower = vec!["game.exe".to_string()];
        rt.processes_loaded = true;
        // The automation tick drops or refreshes its own poll cache; the open
        // picker snapshot must stay untouched so the list does not jump.
        rt.drop_process_cache();
        assert_eq!(rt.picker_names, vec!["game.exe", "notepad.exe"]);
        rt.refresh_processes(1234);
        assert_eq!(rt.picker_names, vec!["game.exe", "notepad.exe"]);
        // Reset clears everything, including the picker snapshot.
        rt.reset();
        assert!(rt.picker_names.is_empty());
        assert!(rt.process_names.is_empty());
    }

    #[cfg(windows)]
    #[test]
    fn picker_snapshot_loads_sorted_process_names() {
        let mut rt = AutomationRuntime::default();
        rt.refresh_picker_processes();
        assert!(!rt.picker_names.is_empty());
        assert!(rt.picker_names.windows(2).all(|w| w[0].to_lowercase() <= w[1].to_lowercase()));
    }

    #[test]
    fn process_poll_is_needed_only_for_enabled_app_rules() {
        let mut s = Settings::default();
        assert!(!AutomationRuntime::needs_process_poll(&s));
        s.app_profile_rules.push(AppProfileRule { enabled: false, exe: "game.exe".into(), profile: 3 });
        assert!(!AutomationRuntime::needs_process_poll(&s));
        s.app_profile_rules[0].enabled = true;
        assert!(AutomationRuntime::needs_process_poll(&s));
        s.automation_enabled = false;
        assert!(!AutomationRuntime::needs_process_poll(&s));
    }

    #[test]
    fn local_time_parts_are_in_range() {
        let (weekday, minutes) = local_weekday_minutes();
        assert!((0..7).contains(&weekday));
        assert!((0..1440).contains(&minutes));
        assert_eq!(format_minutes(23 * 60), "23:00");
        assert_eq!(format_minutes(8 * 60 + 5), "08:05");
    }

    #[cfg(windows)]
    #[test]
    fn process_list_contains_current_executable() {
        let names = list_process_names();
        assert!(!names.is_empty());
        if let Ok(exe) = std::env::current_exe() {
            if let Some(file) = exe.file_name().map(|f| f.to_string_lossy().to_string()) {
                assert!(
                    names.iter().any(|n| n.eq_ignore_ascii_case(&file)),
                    "process list should contain the test executable {file}"
                );
            }
        }
        // Sorted and deduplicated.
        assert!(names.windows(2).all(|w| w[0].to_lowercase() <= w[1].to_lowercase()));
    }
}
