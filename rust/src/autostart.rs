//! Windows autostart through a Task Scheduler logon task (same task name as
//! V0.3: `GigabyteLite`). Uses the built-in `schtasks.exe` so no COM interop
//! or extra dependencies are required.

use std::os::windows::process::CommandExt;
use std::process::Command;

use crate::log;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Decode redirected console output the same way .NET's StreamReader does:
/// honour a UTF-16LE/BE or UTF-8 byte-order mark (`schtasks.exe` and `sc.exe`
/// emit UTF-16LE when their stdout is redirected), otherwise fall back to
/// UTF-8 with lossy replacement.
pub fn decode_console_output(bytes: &[u8]) -> String {
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        let units: Vec<u16> = rest
            .chunks_exact(2)
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .collect();
        return String::from_utf16_lossy(&units);
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        let units: Vec<u16> = rest
            .chunks_exact(2)
            .map(|pair| u16::from_be_bytes([pair[0], pair[1]]))
            .collect();
        return String::from_utf16_lossy(&units);
    }
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    String::from_utf8_lossy(bytes).into_owned()
}

/// Run a console tool without showing a window. Returns (exit code, stdout+stderr).
pub fn run_hidden(program: &str, args: &[&str]) -> (i32, String) {
    let mut cmd = Command::new(program);
    cmd.args(args);
    cmd.creation_flags(CREATE_NO_WINDOW);
    match cmd.output() {
        Ok(out) => {
            let mut text = decode_console_output(&out.stdout);
            if !out.stderr.is_empty() {
                if !text.is_empty() {
                    text.push('\n');
                }
                text.push_str(&decode_console_output(&out.stderr));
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

    #[test]
    fn console_output_decoding_honours_byte_order_marks() {
        let mut utf16le = vec![0xFF, 0xFE];
        for unit in "\"\\GCC\",\"Ready\"\r\n".encode_utf16() {
            utf16le.extend_from_slice(&unit.to_le_bytes());
        }
        assert_eq!(decode_console_output(&utf16le), "\"\\GCC\",\"Ready\"\r\n");
        let mut utf16be = vec![0xFE, 0xFF];
        for unit in "Привет".encode_utf16() {
            utf16be.extend_from_slice(&unit.to_be_bytes());
        }
        assert_eq!(decode_console_output(&utf16be), "Привет");
        assert_eq!(decode_console_output(&[0xEF, 0xBB, 0xBF, b'o', b'k']), "ok");
        assert_eq!(decode_console_output(b"plain"), "plain");
    }
}
