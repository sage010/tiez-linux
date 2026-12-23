//! Keyboard input synthesis for Linux/X11.
//!
//! Paste is dispatched by sending the paste accelerator to the currently
//! focused window through XTEST (via the `xdotool` helper that ships with
//! Kylin/UKUI). When xdotool is unavailable the call fails softly and the
//! caller still leaves the payload on the clipboard so a manual paste works.

use std::process::Command;

fn xdotool_available() -> bool {
    Command::new("xdotool")
        .arg("version")
        .output()
        .map(|out| out.status.success())
        .unwrap_or(false)
}

/// Active window class (lowercased), e.g. `"gnome-terminal"` or `"konsole"`.
fn active_window_class() -> Option<String> {
    let output = Command::new("xdotool")
        .args(["getactivewindow", "getwindowclassname"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let class = String::from_utf8_lossy(&output.stdout).trim().to_lowercase();
    if class.is_empty() {
        None
    } else {
        Some(class)
    }
}

/// Terminals use Ctrl+Shift+V (or Shift+Insert) instead of Ctrl+V.
fn is_terminal_class(class: &str) -> bool {
    [
        "terminal",
        "konsole",
        "xterm",
        "urxvt",
        "rxvt",
        "alacritty",
        "kitty",
        "wezterm",
        "tilix",
        "terminator",
        "mate-terminal",
        "lxterminal",
        "qterminal",
        "deepin-terminal",
    ]
    .iter()
    .any(|needle| class.contains(needle))
}

/// Send the paste accelerator (Ctrl+V, or Ctrl+Shift+V in terminals) to the
/// focused window. Returns true when the keystroke was dispatched.
pub fn send_paste_keystroke() -> bool {
    if !xdotool_available() {
        eprintln!("[WARN] xdotool is not installed; cannot synthesize the paste keystroke");
        return false;
    }

    let accelerator = match active_window_class() {
        Some(class) if is_terminal_class(&class) => "ctrl+shift+v",
        _ => "ctrl+v",
    };

    let status = Command::new("xdotool")
        .args(["key", "--clearmodifiers", "--delay", "12", accelerator])
        .status();

    match status {
        Ok(status) if status.success() => true,
        Ok(status) => {
            eprintln!("[WARN] xdotool key exited with {status}");
            false
        }
        Err(err) => {
            eprintln!("[WARN] failed to run xdotool: {err}");
            false
        }
    }
}

/// Simulate a mouse click at the current pointer position (used by
/// "click to paste" style flows where the platform supports it).
pub fn click_at_cursor() -> bool {
    Command::new("xdotool")
        .args(["click", "1"])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}
