//! X11 clipboard access for the Linux port.
//!
//! * Reading: asks the CLIPBOARD owner for a target (`text/html`,
//!   `text/uri-list`, `UTF8_STRING`, …) through `ConvertSelection`.
//! * Writing: takes ownership of the CLIPBOARD selection on a dedicated
//!   connection and serves `SelectionRequest`s until another client takes
//!   over, which is how X11 applications publish HTML / file lists.
//!
//! Plain text and bitmaps are handled by `arboard` in the service layer; this
//! module adds the rich formats WebKitGTK/Tauri need on X11.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use x11rb::connection::Connection;
use x11rb::protocol::xfixes::{self, ConnectionExt as _};
use x11rb::protocol::xproto::*;
use x11rb::protocol::Event;
use x11rb::wrapper::ConnectionExt as _;
use x11rb::CURRENT_TIME;

static OWNER_GENERATION: AtomicU64 = AtomicU64::new(0);

fn connect() -> Option<(x11rb::rust_connection::RustConnection, usize)> {
    x11rb::connect(None).ok()
}

fn intern(conn: &impl Connection, name: &str) -> Option<Atom> {
    conn.intern_atom(false, name.as_bytes())
        .ok()?
        .reply()
        .ok()
        .map(|reply| reply.atom)
}

fn atom_name(conn: &impl Connection, atom: Atom) -> Option<String> {
    conn.get_atom_name(atom)
        .ok()?
        .reply()
        .ok()
        .map(|reply| String::from_utf8_lossy(&reply.name).to_string())
}

/// Creates a tiny InputOnly window used as the selection requestor.
fn create_requestor_window(
    conn: &impl Connection,
    root: Window,
) -> Option<Window> {
    let win = conn.generate_id().ok()?;
    conn.create_window(
        x11rb::COPY_DEPTH_FROM_PARENT,
        win,
        root,
        0,
        0,
        1,
        1,
        0,
        WindowClass::INPUT_ONLY,
        x11rb::COPY_FROM_PARENT,
        &CreateWindowAux::new().event_mask(EventMask::PROPERTY_CHANGE),
    )
    .ok()?
    .check()
    .ok()?;
    Some(win)
}

/// Reads the raw bytes of the first available CLIPBOARD target among
/// `target_names`. Returns `None` when nothing owns the clipboard or none of
/// the targets is offered.
pub fn read_targets(target_names: &[&str]) -> Option<Vec<u8>> {
    let (conn, screen_num) = connect()?;
    let root = conn.setup().roots.get(screen_num)?.root;
    let clipboard = intern(&conn, "CLIPBOARD")?;
    let property = intern(&conn, "TIEZ_CLIPBOARD_DATA")?;

    let owner = conn
        .get_selection_owner(clipboard)
        .ok()?
        .reply()
        .ok()?
        .owner;
    if owner == x11rb::NONE {
        return None;
    }

    let win = create_requestor_window(&conn, root)?;
    let deadline = Instant::now() + Duration::from_millis(800);

    for name in target_names {
        let Some(target) = intern(&conn, name) else {
            continue;
        };
        if conn
            .convert_selection(win, clipboard, target, property, CURRENT_TIME)
            .is_err()
        {
            continue;
        }
        let _ = conn.flush();

        loop {
            match conn.poll_for_event() {
                Ok(Some(Event::SelectionNotify(event))) if event.requestor == win => {
                    if event.property == x11rb::NONE {
                        break; // conversion refused
                    }
                    let probe = conn
                        .get_property(false, win, property, AtomEnum::ANY, 0, 0)
                        .ok()?
                        .reply()
                        .ok()?;
                    if probe.type_ == x11rb::NONE {
                        break;
                    }
                    let units = probe.bytes_after.div_ceil(4) + 1;
                    let reply = conn
                        .get_property(true, win, property, AtomEnum::ANY, 0, units)
                        .ok()?
                        .reply()
                        .ok()?;
                    let _ = conn.destroy_window(win);
                    if reply.value.is_empty() {
                        return None;
                    }
                    return Some(reply.value);
                }
                Ok(Some(_)) => continue,
                Ok(None) => {
                    if Instant::now() >= deadline {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(5));
                }
                Err(_) => break,
            }
        }
    }

    let _ = conn.destroy_window(win);
    None
}

/// Lists the TARGETS currently offered by the CLIPBOARD owner.
pub fn list_targets() -> Vec<String> {
    let Some((conn, screen_num)) = connect() else {
        return Vec::new();
    };
    let Some(bytes) = read_targets(&["TARGETS"]) else {
        return Vec::new();
    };
    let _ = screen_num;
    let atoms: Vec<u32> = bytes
        .chunks_exact(4)
        .map(|chunk| u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]))
        .collect();
    atoms
        .into_iter()
        .filter_map(|atom| atom_name(&conn, atom))
        .collect()
}

/// Rich-text (HTML) flavour of the clipboard, if the source application
/// offered one. Chromium/GTK apps publish `text/html`.
pub fn get_clipboard_html() -> Option<String> {
    let bytes = read_targets(&[
        "text/html",
        "text/html;charset=utf-8",
        "text/html;charset=UTF-8",
        "HTML (Hypertext Markup Language)",
    ])?;
    String::from_utf8(bytes).ok().filter(|html| !html.trim().is_empty())
}

/// RTF flavour (LibreOffice, some editors), if offered.
pub fn get_clipboard_rtf() -> Option<String> {
    let bytes = read_targets(&["text/rtf", "application/rtf", "Rich Text Format"])?;
    String::from_utf8(bytes).ok().filter(|rtf| !rtf.trim().is_empty())
}

/// File list (`text/uri-list`) of the clipboard as local paths.
pub fn get_clipboard_files() -> Option<Vec<String>> {
    let bytes = read_targets(&["text/uri-list", "x-special/gnome-copied-files"])?;
    let text = String::from_utf8_lossy(&bytes);
    let mut files: Vec<String> = Vec::new();
    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        // gnome-copied-files prefixes the first line with "copy"/"cut".
        let line = if line == "copy" || line == "cut" {
            continue;
        } else {
            line
        };
        if let Some(path) = uri_to_local_path(line) {
            if !files.contains(&path) {
                files.push(path);
            }
        }
    }
    if files.is_empty() {
        None
    } else {
        Some(files)
    }
}

/// Converts a `file://` URI to a local filesystem path.
pub fn uri_to_local_path(uri: &str) -> Option<String> {
    let rest = uri.strip_prefix("file://")?;
    // Strip an optional host part ("file://localhost/path").
    let path_part = match rest.find('/') {
        Some(idx) => {
            let host = &rest[..idx];
            if host.is_empty() || host.eq_ignore_ascii_case("localhost") {
                &rest[idx..]
            } else {
                return None;
            }
        }
        None => return None,
    };
    let decoded = percent_encoding::percent_decode_str(path_part)
        .decode_utf8()
        .ok()?;
    Some(decoded.to_string())
}

/// Converts a local path to a `file://` URI.
pub fn local_path_to_uri(path: &str) -> String {
    let mut encoded = String::from("file://");
    for byte in path.as_bytes() {
        let ch = *byte as char;
        let keep = ch.is_ascii_alphanumeric()
            || matches!(ch, '/' | '-' | '_' | '.' | '~' | ':');
        if keep {
            encoded.push(ch);
        } else {
            encoded.push_str(&format!("%{:02X}", byte));
        }
    }
    encoded
}

// ---------------------------------------------------------------------------
// Clipboard ownership: publish plain text + optional HTML / file list.
// ---------------------------------------------------------------------------

struct Payload {
    /// target atom -> bytes
    targets: Vec<(Atom, Vec<u8>)>,
}

fn serve_selection_request(conn: &impl Connection, event: &SelectionRequestEvent, payload: &Payload) {
    let property = if event.property == x11rb::NONE {
        event.target
    } else {
        event.property
    };
    let mut ok = false;
    if let Some(targets_atom) = intern(conn, "TARGETS") {
        if event.target == targets_atom {
            let mut list: Vec<u32> = vec![targets_atom];
            list.extend(payload.targets.iter().map(|(atom, _)| *atom));
            if conn
                .change_property32(PropMode::REPLACE, event.requestor, property, AtomEnum::ATOM, &list)
                .is_ok()
            {
                ok = true;
            }
        }
    }
    if !ok {
        if let Some((_, data)) = payload.targets.iter().find(|(atom, _)| *atom == event.target) {
            if conn
                .change_property8(
                    PropMode::REPLACE,
                    event.requestor,
                    property,
                    event.target,
                    data,
                )
                .is_ok()
            {
                ok = true;
            }
        }
    }
    let property_atom = if ok { property } else { x11rb::NONE };
    let _ = conn.send_event(
        false,
        event.requestor,
        EventMask::NO_EVENT,
        SelectionNotifyEvent {
            response_type: SELECTION_NOTIFY_EVENT,
            sequence: event.sequence,
            time: event.time,
            requestor: event.requestor,
            selection: event.selection,
            target: event.target,
            property: property_atom,
        },
    );
    let _ = conn.flush();
}

/// Takes ownership of the CLIPBOARD selection and serves `plain_text` plus
/// the optional rich flavours. Returns an error when the X server is
/// unreachable or ownership could not be acquired.
pub fn publish_clipboard(
    plain_text: &str,
    html: Option<&str>,
    files: Option<&[String]>,
    png: Option<&[u8]>,
) -> Result<(), String> {
    let (conn, screen_num) = connect().ok_or_else(|| "cannot connect to X11 display".to_string())?;
    let root = conn
        .setup()
        .roots
        .get(screen_num)
        .ok_or_else(|| "no X11 screen".to_string())?
        .root;
    let clipboard = intern(&conn, "CLIPBOARD").ok_or_else(|| "cannot intern CLIPBOARD".to_string())?;
    let win = create_requestor_window(&conn, root).ok_or_else(|| "cannot create window".to_string())?;

    let mut targets: Vec<(Atom, Vec<u8>)> = Vec::new();
    let text_bytes = plain_text.as_bytes().to_vec();
    for name in [
        "UTF8_STRING",
        "text/plain;charset=utf-8",
        "text/plain;charset=UTF-8",
        "text/plain",
        "STRING",
        "TEXT",
    ] {
        if let Some(atom) = intern(&conn, name) {
            targets.push((atom, text_bytes.clone()));
        }
    }
    if let Some(html) = html {
        for name in ["text/html", "text/html;charset=utf-8"] {
            if let Some(atom) = intern(&conn, name) {
                targets.push((atom, html.as_bytes().to_vec()));
            }
        }
    }
    if let Some(png) = png {
        for name in ["image/png", "image/x-png"] {
            if let Some(atom) = intern(&conn, name) {
                targets.push((atom, png.to_vec()));
            }
        }
    }
    if let Some(files) = files {
        let uris: Vec<String> = files.iter().map(|p| local_path_to_uri(p)).collect();
        let uri_list = format!("{}\r\n", uris.join("\r\n"));
        if let Some(atom) = intern(&conn, "text/uri-list") {
            targets.push((atom, uri_list.clone().into_bytes()));
        }
        if let Some(atom) = intern(&conn, "x-special/gnome-copied-files") {
            targets.push((atom, format!("copy\n{}", uris.join("\n")).into_bytes()));
        }
    }

    // Stop any previous owner thread from this process before claiming ownership.
    let generation = OWNER_GENERATION.fetch_add(1, Ordering::SeqCst) + 1;

    conn.set_selection_owner(win, clipboard, CURRENT_TIME)
        .map_err(|e| format!("set_selection_owner failed: {e}"))?
        .check()
        .map_err(|e| format!("set_selection_owner check failed: {e}"))?;

    let owned = conn
        .get_selection_owner(clipboard)
        .ok()
        .and_then(|cookie| cookie.reply().ok())
        .map(|reply| reply.owner == win)
        .unwrap_or(false);
    if !owned {
        let _ = conn.destroy_window(win);
        return Err("another client kept the clipboard ownership".to_string());
    }

    let payload = Payload { targets };
    std::thread::spawn(move || {
        loop {
            if OWNER_GENERATION.load(Ordering::SeqCst) != generation {
                break;
            }
            match conn.poll_for_event() {
                Ok(Some(Event::SelectionClear(event))) if event.selection == clipboard => break,
                Ok(Some(Event::SelectionRequest(event))) => {
                    serve_selection_request(&conn, &event, &payload);
                }
                Ok(Some(_)) => {}
                Ok(None) => std::thread::sleep(Duration::from_millis(15)),
                Err(_) => break,
            }
        }
        let _ = conn.destroy_window(win);
    });

    Ok(())
}

/// Publish a file list (plus the newline-joined paths as plain text, which is
/// what file managers paste into text fields).
pub fn set_clipboard_files(paths: Vec<String>) -> Result<(), String> {
    let plain = paths.join("\n");
    publish_clipboard(&plain, None, Some(&paths), None)
}

/// Publish text and its HTML flavour (rich-text paste).
pub fn set_clipboard_text_and_html(text: &str, html: &str) -> Result<(), String> {
    let html = if html.trim().is_empty() { None } else { Some(html) };
    publish_clipboard(text, html, None, None)
}

/// Publish plain text only. The selection stays owned by this process until
/// another application copies something (arboard releases ownership when its
/// Clipboard handle drops, which loses the clipboard on desktops without a
/// clipboard manager).
pub fn set_clipboard_text(text: &str) -> Result<(), String> {
    publish_clipboard(text, None, None, None)
}

/// Publish an image (PNG bytes) plus optional plain-text fallback.
pub fn set_clipboard_image(png: &[u8], text: &str) -> Result<(), String> {
    publish_clipboard(text, None, None, Some(png))
}

/// Watches the CLIPBOARD selection through XFixes and calls `on_change`
/// whenever another client takes ownership (i.e. the clipboard changed).
/// Blocks until the X connection ends.
pub fn watch_clipboard_changes(
    on_change: std::sync::Arc<dyn Fn() + Send + Sync + 'static>,
) -> Result<(), String> {
    let (conn, screen_num) = connect().ok_or_else(|| "cannot connect to X11 display".to_string())?;
    let root = conn
        .setup()
        .roots
        .get(screen_num)
        .ok_or_else(|| "no X11 screen".to_string())?
        .root;
    let clipboard = intern(&conn, "CLIPBOARD").ok_or_else(|| "cannot intern CLIPBOARD".to_string())?;

    xfixes::query_version(&conn, 5, 0)
        .map_err(|e| format!("XFixes query failed: {e}"))?
        .reply()
        .map_err(|e| format!("XFixes not available: {e}"))?;

    let mask = xfixes::SelectionEventMask::SET_SELECTION_OWNER
        | xfixes::SelectionEventMask::SELECTION_CLIENT_CLOSE
        | xfixes::SelectionEventMask::SELECTION_WINDOW_DESTROY;
    xfixes::select_selection_input(&conn, root, clipboard, mask)
        .map_err(|e| format!("XFixes select failed: {e}"))?
        .check()
        .map_err(|e| format!("XFixes select rejected: {e}"))?;
    let _ = conn.flush();

    loop {
        match conn.wait_for_event() {
            Ok(Event::XfixesSelectionNotify(event)) => {
                if event.subtype == xfixes::SelectionEvent::SET_SELECTION_OWNER {
                    on_change();
                }
            }
            Ok(_) => {}
            Err(err) => return Err(format!("X11 connection error: {err}")),
        }
    }
}
