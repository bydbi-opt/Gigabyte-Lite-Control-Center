//! V0.4 telemetry: bounded in-memory history, session statistics, CSV export
//! and the thermal-alert state machine (with optional emergency fan override).

use std::collections::VecDeque;
use std::fs;
use std::path::PathBuf;

use crate::log;

pub const HISTORY_CAPACITY: usize = 3600; // one hour at one sample per second
pub const ALERT_HYSTERESIS: i32 = 5;

#[derive(Debug, Clone, Copy, Default)]
pub struct Sample {
    pub time_ms: u64,
    pub cpu_temp: i32,
    pub gpu_temp: i32,
    pub cpu_rpm: i32,
    pub gpu_rpm: i32,
    pub cpu_duty: i32,
    pub gpu_duty: i32,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct SeriesStats {
    pub min: i32,
    pub max: i32,
    pub avg: f64,
    pub now: i32,
    pub count: u32,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct SessionStats {
    pub cpu_temp: SeriesStats,
    pub gpu_temp: SeriesStats,
    pub cpu_rpm: SeriesStats,
    pub gpu_rpm: SeriesStats,
    pub samples: u32,
    pub started_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlertEvent {
    None,
    Triggered,
    Cleared,
    OverrideOn,
    OverrideOff,
}

#[derive(Debug, Clone, Default)]
pub struct AlertState {
    pub active: bool,
    pub override_active: bool,
    pub last_event: Option<AlertEvent>,
}

pub struct Telemetry {
    samples: VecDeque<Sample>,
    cpu_t: Acc,
    gpu_t: Acc,
    cpu_r: Acc,
    gpu_r: Acc,
    pub started_ms: u64,
    pub alert: AlertState,
}

#[derive(Debug, Clone, Copy, Default)]
struct Acc {
    min: i32,
    max: i32,
    sum: i64,
    count: u32,
}

impl Acc {
    fn add(&mut self, v: i32) {
        if v <= 0 {
            return;
        }
        if self.count == 0 {
            self.min = v;
            self.max = v;
        } else {
            self.min = self.min.min(v);
            self.max = self.max.max(v);
        }
        self.sum += v as i64;
        self.count += 1;
    }
    fn stats(&self, now: i32) -> SeriesStats {
        if self.count == 0 {
            return SeriesStats { min: 0, max: 0, avg: 0.0, now: now.max(0), count: 0 };
        }
        SeriesStats {
            min: self.min,
            max: self.max,
            avg: self.sum as f64 / self.count as f64,
            now: now.max(0),
            count: self.count,
        }
    }
}

impl Telemetry {
    pub fn new() -> Self {
        Self {
            samples: VecDeque::with_capacity(HISTORY_CAPACITY),
            cpu_t: Acc::default(),
            gpu_t: Acc::default(),
            cpu_r: Acc::default(),
            gpu_r: Acc::default(),
            started_ms: 0,
            alert: AlertState::default(),
        }
    }

    pub fn push(&mut self, sample: Sample) {
        if self.started_ms == 0 {
            self.started_ms = sample.time_ms;
        }
        self.cpu_t.add(sample.cpu_temp);
        self.gpu_t.add(sample.gpu_temp);
        self.cpu_r.add(sample.cpu_rpm);
        self.gpu_r.add(sample.gpu_rpm);
        if self.samples.len() >= HISTORY_CAPACITY {
            self.samples.pop_front();
        }
        self.samples.push_back(sample);
    }

    pub fn samples(&self) -> &VecDeque<Sample> {
        &self.samples
    }

    pub fn stats(&self) -> SessionStats {
        let (mut ct, mut gt, mut cr, mut gr) = (0, 0, 0, 0);
        if let Some(s) = self.samples.back() {
            ct = s.cpu_temp;
            gt = s.gpu_temp;
            cr = s.cpu_rpm;
            gr = s.gpu_rpm;
        }
        SessionStats {
            cpu_temp: self.cpu_t.stats(ct),
            gpu_temp: self.gpu_t.stats(gt),
            cpu_rpm: self.cpu_r.stats(cr),
            gpu_rpm: self.gpu_r.stats(gr),
            samples: self.cpu_t.count,
            started_ms: self.started_ms,
        }
    }

    pub fn clear(&mut self) {
        self.samples.clear();
        self.cpu_t = Acc::default();
        self.gpu_t = Acc::default();
        self.cpu_r = Acc::default();
        self.gpu_r = Acc::default();
        self.started_ms = 0;
    }

    /// Evaluate the thermal alert state machine. `cpu_temp` <= 0 is ignored.
    /// Returns the event produced by this sample, if any.
    pub fn evaluate_alert(
        &mut self,
        cpu_temp: i32,
        enabled: bool,
        threshold: i32,
        override_enabled: bool,
    ) -> AlertEvent {
        if !enabled || cpu_temp <= 0 {
            if self.alert.active || self.alert.override_active {
                let was_override = self.alert.override_active;
                self.alert.active = false;
                self.alert.override_active = false;
                let ev = if was_override { AlertEvent::OverrideOff } else { AlertEvent::Cleared };
                self.alert.last_event = Some(ev);
                return ev;
            }
            return AlertEvent::None;
        }
        let threshold = threshold.clamp(60, 105);
        if !self.alert.active && cpu_temp >= threshold {
            self.alert.active = true;
            if override_enabled {
                self.alert.override_active = true;
                self.alert.last_event = Some(AlertEvent::OverrideOn);
                return AlertEvent::OverrideOn;
            }
            self.alert.last_event = Some(AlertEvent::Triggered);
            return AlertEvent::Triggered;
        }
        if self.alert.active && cpu_temp <= threshold - ALERT_HYSTERESIS {
            self.alert.active = false;
            if self.alert.override_active {
                self.alert.override_active = false;
                self.alert.last_event = Some(AlertEvent::OverrideOff);
                return AlertEvent::OverrideOff;
            }
            self.alert.last_event = Some(AlertEvent::Cleared);
            return AlertEvent::Cleared;
        }
        AlertEvent::None
    }

    /// Export the history as CSV into the exports directory. Returns the path.
    pub fn export_csv(&self) -> Result<PathBuf, String> {
        let dir = log::exports_dir();
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let stamp = log::stamp_compact();
        let path = dir.join(format!("telemetry-{stamp}.csv"));
        let mut out = String::from(
            "timestamp_iso,uptime_s,cpu_temp_c,gpu_temp_c,cpu_fan_rpm,gpu_fan_rpm,cpu_duty_pct,gpu_duty_pct\n",
        );
        let base = self.started_ms;
        for s in &self.samples {
            let uptime = if base > 0 && s.time_ms >= base { (s.time_ms - base) as f64 / 1000.0 } else { 0.0 };
            out.push_str(&format!(
                "{},{:.1},{},{},{},{},{},{}\n",
                ms_to_iso(s.time_ms),
                uptime,
                s.cpu_temp.max(0),
                s.gpu_temp.max(0),
                s.cpu_rpm.max(0),
                s.gpu_rpm.max(0),
                s.cpu_duty.max(0),
                s.gpu_duty.max(0),
            ));
        }
        fs::write(&path, out.as_bytes()).map_err(|e| e.to_string())?;
        Ok(path)
    }
}

/// Convert Unix milliseconds to a local-ish ISO-like timestamp (UTC).
pub fn ms_to_iso(ms: u64) -> String {
    let secs = (ms / 1000) as i64;
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", rem / 3600, (rem % 3600) / 60, rem % 60)
}

/// Howard Hinnant's civil-from-days algorithm.
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(t: u64, cpu: i32, gpu: i32) -> Sample {
        Sample { time_ms: t, cpu_temp: cpu, gpu_temp: gpu, cpu_rpm: 2000, gpu_rpm: 1800, cpu_duty: 100, gpu_duty: 90 }
    }

    #[test]
    fn history_is_bounded_and_stats_accumulate() {
        let mut t = Telemetry::new();
        for i in 0..(HISTORY_CAPACITY + 25) {
            t.push(sample(1000 + i as u64 * 1000, 50 + (i % 10) as i32, 45));
        }
        assert_eq!(t.samples().len(), HISTORY_CAPACITY);
        let st = t.stats();
        assert_eq!(st.samples as usize, HISTORY_CAPACITY + 25);
        assert_eq!(st.cpu_temp.min, 50);
        assert_eq!(st.cpu_temp.max, 59);
        assert_eq!(st.gpu_temp.avg, 45.0);
        assert_eq!(st.cpu_rpm.max, 2000);
        t.clear();
        assert_eq!(t.samples().len(), 0);
        assert_eq!(t.stats().samples, 0);
    }

    #[test]
    fn alert_hysteresis_and_override() {
        let mut t = Telemetry::new();
        assert_eq!(t.evaluate_alert(80, true, 90, false), AlertEvent::None);
        assert_eq!(t.evaluate_alert(90, true, 90, false), AlertEvent::Triggered);
        assert!(t.alert.active);
        assert_eq!(t.evaluate_alert(86, true, 90, false), AlertEvent::None);
        assert_eq!(t.evaluate_alert(85, true, 90, false), AlertEvent::Cleared);
        assert!(!t.alert.active);

        assert_eq!(t.evaluate_alert(95, true, 90, true), AlertEvent::OverrideOn);
        assert!(t.alert.override_active);
        assert_eq!(t.evaluate_alert(88, true, 90, true), AlertEvent::None);
        assert_eq!(t.evaluate_alert(84, true, 90, true), AlertEvent::OverrideOff);
        assert!(!t.alert.override_active);

        // Disabling alerts while active must release the override.
        assert_eq!(t.evaluate_alert(99, true, 90, true), AlertEvent::OverrideOn);
        assert_eq!(t.evaluate_alert(99, false, 90, true), AlertEvent::OverrideOff);
        assert!(!t.alert.active);
    }

    #[test]
    fn iso_conversion() {
        assert_eq!(ms_to_iso(0), "1970-01-01T00:00:00Z");
        assert_eq!(ms_to_iso(1_798_292_493_820), "2026-12-26T13:41:33Z");
    }
}
