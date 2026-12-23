//! Window helpers for Linux (Tauri/GTK window backend).

use tauri::WebviewWindow;

/// Toggle whether the window can take keyboard focus.
///
/// Mirrors `macos_api::window::set_window_focusable` / the Windows
/// `set_focusable` call: a non-focusable window keeps the previously focused
/// application active, which is what paste hand-off needs.
pub fn set_window_focusable(window: &WebviewWindow, focusable: bool) {
    let _ = window.set_focusable(focusable);
}
