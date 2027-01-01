//! Shared installer constants and cancellation/progress state used by the
//! background installer workers and the egui front-end.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

pub const PRODUCT: &str = "Gigabyte Lite";
pub const TASK_NAME: &str = "GigabyteLite";
pub const LEGACY_TASK_NAME: &str = "AorusLite";

pub const UNINSTALL_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\GigabyteLite";
pub const RUN_ONCE_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\RunOnce";

/// Progress + cancellation state shared between the UI and a worker thread.
/// Mirrors the C# `SetupProgress` class.
pub struct Progress {
    status: Mutex<String>,
    percent: Mutex<Option<u32>>,
    cancel: AtomicBool,
    cancel_enabled: AtomicBool,
}

impl Progress {
    pub fn new(initial_status: &str) -> Self {
        Self {
            status: Mutex::new(initial_status.to_string()),
            percent: Mutex::new(None),
            cancel: AtomicBool::new(false),
            cancel_enabled: AtomicBool::new(true),
        }
    }

    pub fn report(&self, text: &str) {
        if let Ok(mut s) = self.status.lock() {
            *s = text.to_string();
        }
    }

    pub fn report_percent(&self, percent: u32) {
        if let Ok(mut p) = self.percent.lock() {
            *p = Some(percent.min(100));
        }
    }

    pub fn status(&self) -> String {
        self.status.lock().map(|s| s.clone()).unwrap_or_default()
    }

    pub fn percent(&self) -> Option<u32> {
        self.percent.lock().ok().and_then(|p| *p)
    }

    pub fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::SeqCst)
    }

    pub fn cancel_enabled(&self) -> bool {
        self.cancel_enabled.load(Ordering::SeqCst)
    }

    pub fn request_cancel(&self) {
        self.cancel.store(true, Ordering::SeqCst);
        self.cancel_enabled.store(false, Ordering::SeqCst);
    }

    pub fn set_cancel_enabled(&self, enabled: bool) {
        self.cancel_enabled.store(enabled, Ordering::SeqCst);
    }

    pub fn disable_cancel(&self) {
        self.cancel_enabled.store(false, Ordering::SeqCst);
    }

    pub fn check_cancelled(&self) -> Result<(), String> {
        if self.cancelled() {
            Err(CANCELLED.to_string())
        } else {
            Ok(())
        }
    }
}

pub const CANCELLED: &str = "__GIGABYTELITE_CANCELLED__";

pub fn is_cancelled_error(err: &str) -> bool {
    err == CANCELLED
}
