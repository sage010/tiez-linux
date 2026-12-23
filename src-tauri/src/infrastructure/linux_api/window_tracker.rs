//! Foreground window / source-application tracking for X11 (EWMH).
//!
//! Mirrors `windows_api::window_tracker` and `macos_api::window_tracker`:
//! tells TieZ which application owned the clipboard by reading
//! `_NET_ACTIVE_WINDOW`, the window's `WM_CLASS` and `_NET_WM_PID`.

use std::fs;
use std::path::PathBuf;

use x11rb::connection::Connection;
use x11rb::protocol::xproto::{AtomEnum, ClientMessageEvent, ConnectionExt as _, EventMask};

#[derive(Debug, Clone, Default)]
pub struct ActiveAppInfo {
    pub app_name: String,
    pub process_path: Option<String>,
}

pub fn start_window_tracking(_app_handle: tauri::AppHandle) {
    // X11 is queried on demand in `get_active_app_info`; no background hook needed.
}

fn intern(conn: &impl Connection, name: &str) -> Option<u32> {
    conn.intern_atom(false, name.as_bytes())
        .ok()?
        .reply()
        .ok()
        .map(|reply| reply.atom)
}

fn window_property_bytes(
    conn: &impl Connection,
    window: u32,
    property: u32,
    type_: u32,
) -> Option<Vec<u8>> {
    let reply = conn
        .get_property(false, window, property, type_, 0, 1024)
        .ok()?
        .reply()
        .ok()?;
    if reply.value.is_empty() {
        None
    } else {
        Some(reply.value)
    }
}

/// Returns the X11 window id of the currently active top-level window.
pub fn active_window_id() -> Option<u32> {
    let (conn, screen_num) = x11rb::connect(None).ok()?;
    let root = conn.setup().roots.get(screen_num)?.root;
    let atom = intern(&conn, "_NET_ACTIVE_WINDOW")?;
    let bytes = window_property_bytes(&conn, root, atom, AtomEnum::WINDOW.into())?;
    let id = bytes
        .chunks_exact(4)
        .next()
        .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))?;
    if id == 0 {
        None
    } else {
        Some(id)
    }
}

/// `(instance, class)` from the window's `WM_CLASS` property.
fn window_class(window: u32) -> Option<(String, String)> {
    let (conn, _) = x11rb::connect(None).ok()?;
    let bytes = window_property_bytes(&conn, window, AtomEnum::WM_CLASS.into(), AtomEnum::STRING.into())?;
    let mut parts = bytes
        .split(|b| *b == 0)
        .filter(|part| !part.is_empty())
        .map(|part| String::from_utf8_lossy(part).to_string());
    let instance = parts.next().unwrap_or_default();
    let class = parts.next().unwrap_or_else(|| instance.clone());
    Some((instance, class))
}

fn window_pid(window: u32) -> Option<u32> {
    let (conn, _) = x11rb::connect(None).ok()?;
    let atom = intern(&conn, "_NET_WM_PID")?;
    let bytes = window_property_bytes(&conn, window, atom, AtomEnum::CARDINAL.into())?;
    bytes
        .chunks_exact(4)
        .next()
        .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
}

fn process_path_for_pid(pid: u32) -> Option<String> {
    let exe = fs::read_link(PathBuf::from(format!("/proc/{pid}/exe"))).ok()?;
    let path = exe.to_string_lossy().to_string();
    // Strip the " (deleted)" suffix the kernel appends after an upgrade.
    Some(path.trim_end_matches(" (deleted)").to_string())
}

fn process_comm_for_pid(pid: u32) -> Option<String> {
    fs::read_to_string(format!("/proc/{pid}/comm"))
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Active application right now (used when the clipboard changes).
pub fn get_active_app_info() -> ActiveAppInfo {
    let Some(window) = active_window_id() else {
        return ActiveAppInfo::default();
    };
    let (instance, class) = window_class(window).unwrap_or_default();
    let pid = window_pid(window);
    let process_path = pid.and_then(process_path_for_pid);
    let app_name = if !class.is_empty() {
        class
    } else if !instance.is_empty() {
        instance
    } else {
        pid.and_then(process_comm_for_pid).unwrap_or_default()
    };
    ActiveAppInfo {
        app_name,
        process_path,
    }
}

/// The source application for a clipboard event on X11: the foreground
/// window at the moment the selection changed.
pub fn get_clipboard_source_app_info() -> ActiveAppInfo {
    get_active_app_info()
}

/// Asks the window manager (EWMH `_NET_ACTIVE_WINDOW`) to activate a window.
/// Used to hand keyboard focus back to the paste target after TieZ hides.
pub fn activate_window(window: u32) {
    if window == 0 {
        return;
    }
    let Ok((conn, screen_num)) = x11rb::connect(None) else {
        return;
    };
    let Some(root) = conn.setup().roots.get(screen_num).map(|screen| screen.root) else {
        return;
    };
    let Some(atom) = intern(&conn, "_NET_ACTIVE_WINDOW") else {
        return;
    };
    // source indication 2 = pager / direct user action, timestamp CurrentTime.
    let event = ClientMessageEvent::new(32, window, atom, [2u32, x11rb::CURRENT_TIME, 0, 0, 0]);
    let _ = conn.send_event(
        false,
        root,
        EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
        event,
    );
    let _ = conn.flush();
}
