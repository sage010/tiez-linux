//! Linux (X11) platform layer for the TieZ desktop port.
//!
//! Mirrors the role of `windows_api` / `macos_api` on their platforms. The
//! implementations here target X11 sessions (Kylin V10 SP1 / UKUI, GNOME on
//! Xorg, …) and degrade gracefully when an external helper is missing.

pub mod apps;
pub mod clipboard;
pub mod input;
pub mod window;
pub mod window_tracker;
