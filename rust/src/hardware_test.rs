//! Five-step hardware test runner. Port of V0.3 `HardwareTestRunner`:
//! EcRead, Mux (read-only), Lighting (safe red write + readback), Battery
//! (100% -> 80% readback) and Fans (Quiet -> Fixed 80% with confirmation).
//! A failed test permanently blocks the corresponding feature.

use std::thread::sleep;
use std::time::Duration;

use crate::hardware::{FanPreset, HardwareManager};
use crate::i18n::t;
use crate::log;
use crate::rgb::{KeyboardRgb, LightBarRgb, KB_EFFECT_STATIC, BAR_EFFECT_STATIC};
use crate::settings::{Feature, FeatureState, Settings};
use crate::test_snapshot;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TestOutcome {
    Passed,
    Failed,
    Skipped,
}

#[derive(Debug, Clone)]
pub struct TestResult {
    pub feature: Feature,
    pub outcome: TestOutcome,
    pub message: String,
}

#[derive(Debug, Clone, Default)]
pub struct TestReport {
    pub results: Vec<TestResult>,
    /// True when Quick Test was requested but every function was already
    /// tested (passed or permanently blocked).
    pub nothing_to_test: bool,
}

impl TestReport {
    pub fn ran_any(&self) -> bool {
        !self.results.is_empty()
    }
    pub fn all_passed(&self) -> bool {
        !self.results.is_empty() && self.results.iter().all(|r| r.outcome == TestOutcome::Passed)
    }
    pub fn any_failed(&self) -> bool {
        self.results.iter().any(|r| r.outcome == TestOutcome::Failed)
    }
    pub fn has_skipped(&self) -> bool {
        self.results.iter().any(|r| r.outcome == TestOutcome::Skipped)
    }
    pub fn passed_count(&self) -> usize {
        self.results.iter().filter(|r| r.outcome == TestOutcome::Passed).count()
    }
    pub fn failed_count(&self) -> usize {
        self.results.iter().filter(|r| r.outcome == TestOutcome::Failed).count()
    }
    pub fn skipped_count(&self) -> usize {
        self.results.iter().filter(|r| r.outcome == TestOutcome::Skipped).count()
    }
}

fn pass(feature: Feature, message: String) -> TestResult {
    TestResult { feature, outcome: TestOutcome::Passed, message }
}
fn fail(feature: Feature, message: String) -> TestResult {
    TestResult { feature, outcome: TestOutcome::Failed, message }
}

fn add(report: &mut TestReport, settings: &mut Settings, result: TestResult) {
    match result.outcome {
        TestOutcome::Passed => settings.set_feature_state(result.feature, FeatureState::Passed),
        TestOutcome::Failed => settings.set_feature_state(result.feature, FeatureState::Failed),
        TestOutcome::Skipped => {}
    }
    report.results.push(result);
}

/// Run the hardware test. `progress(text, percent)` reports the current step;
/// `confirm_fans()` asks the user before the fan test (blocking is fine).
/// `lang` selects the language for result messages.
pub fn execute(
    lang: &str,
    settings: &mut Settings,
    only: Option<Feature>,
    progress: &dyn Fn(&str, i32),
    confirm_fans: &dyn Fn() -> bool,
) -> TestReport {
    let mut report = TestReport::default();
    // Only untested functions are executed. Passed functions stay passed and
    // failed functions stay permanently blocked (the snapshot still restores
    // the saved settings and hardware state afterwards).
    let candidates: Vec<Feature> = Feature::ALL
        .iter()
        .copied()
        .filter(|f| only.is_none() || only == Some(*f))
        .filter(|f| settings.feature_state(*f) == FeatureState::Unknown)
        .collect();
    if candidates.is_empty() {
        report.nothing_to_test = true;
        progress(t(lang, "test_complete"), 100);
        return report;
    }
    let want = |f: Feature| candidates.contains(&f);
    let hardware = HardwareManager::new();

    progress(t(lang, "test_reading_state"), 4);
    let before = match hardware.capture(true) {
        Ok(b) => b,
        Err(e) => {
            log::error("Hardware test", &e);
            let msg = format!("{}: {}", t(lang, "test_stopped_error"), e);
            report.results.push(fail(only.unwrap_or(Feature::EcRead), msg));
            progress(t(lang, "test_complete"), 100);
            return report;
        }
    };
    test_snapshot::begin(settings, Some(&before));

    if want(Feature::EcRead) {
        progress(t(lang, "test_step_ec"), 12);
        let r = test_ec_read(&hardware, lang);
        add(&mut report, settings, r);
    }
    if want(Feature::Mux) {
        progress(t(lang, "test_step_mux"), 28);
        let r = test_mux(&hardware, lang);
        add(&mut report, settings, r);
    }
    if want(Feature::Lighting) {
        progress(t(lang, "test_step_lighting"), 46);
        let r = test_lighting(lang);
        add(&mut report, settings, r);
    }
    if want(Feature::Battery) {
        progress(t(lang, "test_step_battery"), 64);
        let r = test_battery(&hardware, lang);
        add(&mut report, settings, r);
    }
    if want(Feature::Fans) {
        progress(t(lang, "test_step_fans"), 82);
        if confirm_fans() {
            let r = test_fans(&hardware, lang);
            add(&mut report, settings, r);
        } else {
            report.results.push(TestResult {
                feature: Feature::Fans,
                outcome: TestOutcome::Skipped,
                message: t(lang, "test_fan_cancelled").to_string(),
            });
        }
    }

    progress(t(lang, "test_restoring_state"), 94);
    // The snapshot is applied right after the test. If restoring fails, the
    // file stays and is applied on the next launch.
    if let Err(e) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| test_snapshot::restore_pending(settings))) {
        log::error("Test restore", format!("{e:?}"));
    }
    settings.save();
    progress(t(lang, "test_complete"), 100);
    report
}

fn test_ec_read(hardware: &HardwareManager, lang: &str) -> TestResult {
    match hardware.capture(true) {
        Ok(s) => {
            if !s.hardware_ok {
                return fail(Feature::EcRead, t(lang, "test_ec_no_answer").to_string());
            }
            if s.cpu_temp >= 0 || s.gpu_temp >= 0 || s.fan1_raw > 0 || s.fan2_raw > 0 {
                pass(Feature::EcRead, t(lang, "test_ec_ok").to_string())
            } else {
                fail(Feature::EcRead, t(lang, "test_ec_no_sensors").to_string())
            }
        }
        Err(e) => fail(Feature::EcRead, e),
    }
}

fn test_mux(hardware: &HardwareManager, lang: &str) -> TestResult {
    match hardware.try_read_mux() {
        Some(mux) => {
            let kind = if mux == 1 { t(lang, "mux_discrete") } else { t(lang, "mux_hybrid") };
            pass(Feature::Mux, t(lang, "test_mux_ok").replace("{}", kind))
        }
        None => fail(Feature::Mux, t(lang, "test_mux_fail").to_string()),
    }
}

fn test_lighting(lang: &str) -> TestResult {
    let mut device = false;
    let mut wrote = false;
    let mut read_back = false;
    let mut error: Option<String> = None;

    let mut kb = KeyboardRgb::new();
    if kb.is_available() {
        device = true;
        wrote |= kb.set_effect(KB_EFFECT_STATIC, 50, 60, 1, 1);
        read_back |= kb.read_effect().is_some();
        if !kb.last_error().is_empty() {
            error = Some(kb.last_error().to_string());
        }
    }
    let mut bar = LightBarRgb::new();
    if bar.is_available() {
        device = true;
        wrote |= bar.set_effect(BAR_EFFECT_STATIC, 50, 60, 1, 1);
        read_back |= bar.read_effect().is_some();
        if !bar.last_error().is_empty() {
            error = Some(bar.last_error().to_string());
        }
    }

    if !device {
        return fail(Feature::Lighting, t(lang, "test_lighting_no_device").to_string());
    }
    if wrote || read_back {
        return pass(Feature::Lighting, t(lang, "test_lighting_ok").to_string());
    }
    fail(Feature::Lighting, error.unwrap_or_else(|| t(lang, "test_lighting_fail").to_string()))
}

fn test_battery(hardware: &HardwareManager, lang: &str) -> TestResult {
    if let Err(e) = hardware.set_charge_limit(100) {
        return fail(Feature::Battery, e);
    }
    sleep(Duration::from_millis(450));
    if let Err(e) = hardware.set_charge_limit(80) {
        return fail(Feature::Battery, e);
    }
    sleep(Duration::from_millis(900));
    match hardware.capture(true) {
        Ok(s) => {
            if s.charge_limit() == 80 || (s.charge_stop > 0 && s.charge_stop <= 80) {
                pass(Feature::Battery, t(lang, "test_battery_ok").to_string())
            } else {
                fail(Feature::Battery, t(lang, "test_battery_fail").replace("{}", &s.charge_limit().to_string()))
            }
        }
        Err(e) => fail(Feature::Battery, e),
    }
}

fn test_fans(hardware: &HardwareManager, lang: &str) -> TestResult {
    // Lower the fans first for a reliable baseline, then switch to a fixed
    // speed and wait for a response.
    if let Err(e) = hardware.apply_fan_preset(FanPreset::Quiet, 0, None, None) {
        return fail(Feature::Fans, e);
    }
    sleep(Duration::from_millis(1600));

    let Some((base1, base2, _, _)) = hardware.try_read_fan_rpm() else {
        return fail(Feature::Fans, t(lang, "test_fans_no_rpm").to_string());
    };
    let before = match hardware.capture(false) {
        Ok(s) => s,
        Err(e) => return fail(Feature::Fans, e),
    };
    if let Err(e) = hardware.apply_fan_preset(FanPreset::Fixed, 80, None, None) {
        return fail(Feature::Fans, e);
    }

    let mut after1 = base1;
    let mut after2 = base2;
    let mut duty_changed = false;
    let mut first_changed_duty = before.cpu_duty;
    for _ in 0..10 {
        sleep(Duration::from_millis(600));
        if let Some((a1, a2, _, _)) = hardware.try_read_fan_rpm() {
            after1 = a1;
            after2 = a2;
        }
        let now = hardware.capture(false).unwrap_or_default();
        if (now.cpu_duty - before.cpu_duty).abs() >= 15 {
            if !duty_changed {
                first_changed_duty = now.cpu_duty;
            }
            duty_changed = true;
        }
        if after1 >= base1 + 250 || after2 >= base2 + 250 {
            return pass(
                Feature::Fans,
                t(lang, "test_fans_rpm_ok")
                    .replacen("{}", &base1.to_string(), 1)
                    .replacen("{}", &base2.to_string(), 1)
                    .replacen("{}", &after1.to_string(), 1)
                    .replacen("{}", &after2.to_string(), 1),
            );
        }
    }

    // Fans may react to the PWM command before the tachometer shows spin-up.
    // Report honestly when only the PWM response was confirmed.
    if duty_changed {
        return pass(
            Feature::Fans,
            t(lang, "test_fans_pwm_ok")
                .replacen("{}", &before.cpu_duty.to_string(), 1)
                .replacen("{}", &first_changed_duty.to_string(), 1)
                .replacen("{}", &base1.to_string(), 1)
                .replacen("{}", &base2.to_string(), 1)
                .replacen("{}", &after1.to_string(), 1)
                .replacen("{}", &after2.to_string(), 1),
        );
    }

    fail(
        Feature::Fans,
        t(lang, "test_fans_fail")
            .replacen("{}", &base1.to_string(), 1)
            .replacen("{}", &base2.to_string(), 1)
            .replacen("{}", &after1.to_string(), 1)
            .replacen("{}", &after2.to_string(), 1),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn report_flags() {
        let mut r = TestReport::default();
        assert!(!r.all_passed());
        r.results.push(TestResult { feature: Feature::EcRead, outcome: TestOutcome::Passed, message: String::new() });
        assert!(r.all_passed());
        r.results.push(TestResult { feature: Feature::Fans, outcome: TestOutcome::Skipped, message: String::new() });
        assert!(!r.all_passed());
        assert!(r.has_skipped());
        assert!(!r.any_failed());
        r.results.push(TestResult { feature: Feature::Mux, outcome: TestOutcome::Failed, message: String::new() });
        assert!(r.any_failed());
        assert_eq!(r.passed_count(), 1);
        assert_eq!(r.failed_count(), 1);
        assert_eq!(r.skipped_count(), 1);
    }
}
