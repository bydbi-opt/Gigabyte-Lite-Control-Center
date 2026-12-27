//! Windows autostart through a Task Scheduler logon task (same task name as
//! V0.3: `GigabyteLite`). Uses the built-in `schtasks.exe` so no COM interop
//! or extra dependencies are required.

use std::os::windows::process::CommandExt;
use std::process::Command;

use crate::log;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Run a console tool without showing a window. Returns (exit code, stdout+stderr).
pub fn run_hidden(program: &str, args: &[&str]) -> (i32, String) {
    let mut cmd = Command::new(program);
    cmd.args(args);
    cmd.creation_flags(CREATE_NO_WINDOW);
    match cmd.output() {
        Ok(out) => {
            let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
            if !out.stderr.is_empty() {
                if !text.is_empty() {
                    text.push('\n');
                }
                text.push_str(&String::from_utf8_lossy(&out.stderr));
            }
            (out.status.code().unwrap_or(-1), text)
        }
        Err(e) => (-1, e.to_string()),
    }
}

pub fn is_enabled() -> bool {
    let (code, _) = run_hidden("schtasks.exe", &["/Query", "/TN", log::TASK_NAME]);
    code == 0
}

pub fn set_enabled(enabled: bool, exe_path: &str) -> Result<(), String> {
    if !enabled {
        let (code, out) = run_hidden("schtasks.exe", &["/Delete", "/TN", log::TASK_NAME, "/F"]);
        if code == 0 || out.to_ascii_lowercase().contains("cannot find") || out.to_ascii_lowercase().contains("не удается найти") {
            return Ok(());
        }
        // Deleting a non-existent task is not an error for the caller.
        return Ok(());
    }
    let task_run = format!("\"{exe_path}\" --tray");
    let (code, out) = run_hidden(
        "schtasks.exe",
        &[
            "/Create",
            "/TN",
            log::TASK_NAME,
            "/TR",
            &task_run,
            "/SC",
            "ONLOGON",
            "/RL",
            "HIGHEST",
            "/F",
        ],
    );
    if code == 0 {
        Ok(())
    } else {
        let msg = out.trim().to_string();
        log::write(&format!("ERROR: Autostart setup failed: {msg}"));
        Err(if msg.is_empty() { format!("schtasks exited with code {code}") } else { msg })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_command_captures_output() {
        let (code, out) = run_hidden("cmd.exe", &["/C", "echo hello"]);
        assert_eq!(code, 0);
        assert!(out.contains("hello"));
    }
}
