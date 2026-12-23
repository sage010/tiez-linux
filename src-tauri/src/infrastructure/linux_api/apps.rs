//! Application discovery / icon helpers for Linux desktops (XDG .desktop
//! entries), mirroring the Windows `apps` module used by the settings UI.

use base64::Engine as _;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

fn desktop_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(home) = std::env::var("HOME") {
        dirs.push(PathBuf::from(&home).join(".local/share/applications"));
    }
    if let Ok(xdg) = std::env::var("XDG_DATA_DIRS") {
        for part in xdg.split(':').filter(|p| !p.is_empty()) {
            dirs.push(PathBuf::from(part).join("applications"));
        }
    }
    if dirs.len() <= 1 {
        dirs.push(PathBuf::from("/usr/share/applications"));
        dirs.push(PathBuf::from("/usr/local/share/applications"));
    }
    dirs
}

#[derive(Debug, Clone)]
struct DesktopEntry {
    name: String,
    exec: String,
    icon: Option<String>,
    no_display: bool,
}

fn parse_desktop_file(path: &Path) -> Option<DesktopEntry> {
    let content = fs::read_to_string(path).ok()?;
    let mut in_main = false;
    let mut name = None;
    let mut name_zh = None;
    let mut exec = None;
    let mut icon = None;
    let mut no_display = false;
    let mut hidden = false;
    let mut entry_type = None;
    for line in content.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_main = line == "[Desktop Entry]";
            continue;
        }
        if !in_main {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        match key {
            "Name" => name = Some(value.trim().to_string()),
            "Name[zh_CN]" => name_zh = Some(value.trim().to_string()),
            "Exec" => exec = Some(value.trim().to_string()),
            "Icon" => icon = Some(value.trim().to_string()),
            "NoDisplay" if value.trim() == "true" => no_display = true,
            "Hidden" if value.trim() == "true" => hidden = true,
            "Type" => entry_type = Some(value.trim().to_string()),
            _ => {}
        }
    }
    if hidden || no_display {
        return None;
    }
    if let Some(t) = &entry_type {
        if t != "Application" {
            return None;
        }
    }
    Some(DesktopEntry {
        name: name_zh.or(name)?,
        exec: exec?,
        icon,
        no_display,
    })
}

/// Extracts the program path from an `Exec=` line (drops field codes and args).
fn exec_program(exec: &str) -> String {
    let trimmed = exec.trim();
    if let Some(rest) = trimmed.strip_prefix('"') {
        if let Some(end) = rest.find('"') {
            return rest[..end].to_string();
        }
    }
    trimmed
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .to_string()
}

fn scan_entries() -> Vec<DesktopEntry> {
    let mut seen = HashMap::new();
    for dir in desktop_dirs() {
        let Ok(read_dir) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in read_dir.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("desktop") {
                continue;
            }
            let Some(file_stem) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            if let Some(parsed) = parse_desktop_file(&path) {
                seen.entry(file_stem.to_string()).or_insert(parsed);
            }
        }
    }
    let mut entries: Vec<DesktopEntry> = seen.into_values().collect();
    entries.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    entries
}

/// Installed applications for the "choose app" picker: `{ name, path }`.
pub fn scan_installed_apps() -> Vec<serde_json::Value> {
    let mut out = Vec::new();
    let mut seen_paths = std::collections::HashSet::new();
    for entry in scan_entries() {
        let program = exec_program(&entry.exec);
        if program.is_empty() || !seen_paths.insert(program.clone()) {
            continue;
        }
        out.push(serde_json::json!({
            "name": entry.name,
            "path": program,
        }));
    }
    out
}

/// Best-effort lookup of the desktop entry that launches `executable_path`.
fn entry_for_executable(executable_path: &str) -> Option<DesktopEntry> {
    let normalized = executable_path.trim();
    let file_name = Path::new(normalized)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(normalized);
    let entries = scan_entries();
    entries
        .iter()
        .find(|entry| exec_program(&entry.exec) == normalized)
        .or_else(|| {
            entries.iter().find(|entry| {
                let program = exec_program(&entry.exec);
                let program_name = Path::new(&program)
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or(&program);
                program_name == file_name
            })
        })
        .cloned()
}

fn icon_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(home) = std::env::var("HOME") {
        dirs.push(PathBuf::from(&home).join(".local/share/icons"));
        dirs.push(PathBuf::from(&home).join(".icons"));
    }
    dirs.push(PathBuf::from("/usr/share/icons"));
    dirs.push(PathBuf::from("/usr/share/pixmaps"));
    dirs
}

/// Resolves an icon name (from a .desktop file) to an image file on disk.
fn resolve_icon_file(icon: &str) -> Option<PathBuf> {
    let icon = icon.trim();
    if icon.is_empty() {
        return None;
    }
    let direct = Path::new(icon);
    if direct.is_absolute() && direct.exists() {
        return Some(direct.to_path_buf());
    }
    // Preferred sizes first so the picker gets a crisp icon.
    const THEME_ORDER: [&str; 8] = [
        "hicolor", "ukui", "breeze", "Adwaita", "gnome", "Humanity", "elementary", "Papirus",
    ];
    const SIZE_ORDER: [&str; 10] = [
        "64x64", "48x48", "32x32", "128x128", "256x256", "96x96", "24x24", "512x512", "scalable",
        "16x16",
    ];
    const EXTS: [&str; 3] = ["png", "svg", "xpm"];
    for base in icon_dirs() {
        for theme in THEME_ORDER {
            for size in SIZE_ORDER {
                for ext in EXTS {
                    let candidate = base
                        .join(theme)
                        .join(size)
                        .join("apps")
                        .join(format!("{icon}.{ext}"));
                    if candidate.exists() {
                        return Some(candidate);
                    }
                    // Flat layouts (e.g. /usr/share/pixmaps/foo.png).
                    if theme == "hicolor" && size == "64x64" {
                        let flat = base.join(format!("{icon}.{ext}"));
                        if flat.exists() {
                            return Some(flat);
                        }
                    }
                }
            }
        }
    }
    None
}

fn data_url_for_icon_file(path: &Path) -> Option<String> {
    let bytes = fs::read(path).ok()?;
    if bytes.is_empty() {
        return None;
    }
    let mime = match path.extension().and_then(|e| e.to_str()) {
        Some("svg") => "image/svg+xml",
        Some("xpm") => "image/x-xpm",
        _ => "image/png",
    };
    Some(format!(
        "data:{};base64,{}",
        mime,
        base64::engine::general_purpose::STANDARD.encode(bytes)
    ))
}

static ICON_CACHE: OnceLock<Mutex<HashMap<String, Option<String>>>> = OnceLock::new();

/// Icon of an installed application as a data URL (for the source-app badge).
pub fn get_executable_icon(executable_path: String) -> Result<Option<String>, String> {
    let cache = ICON_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(hit) = cache.lock().unwrap().get(&executable_path).cloned() {
        return Ok(hit);
    }
    let icon = entry_for_executable(&executable_path)
        .and_then(|entry| entry.icon)
        .and_then(|name| resolve_icon_file(&name))
        .and_then(|path| data_url_for_icon_file(&path));
    cache.lock().unwrap().insert(executable_path, icon.clone());
    Ok(icon)
}

/// File-type icon: not implemented on the Linux port (the UI falls back to a
/// generic glyph when this returns `None`).
pub fn get_file_icon(_file_path: String) -> Result<Option<String>, String> {
    Ok(None)
}

pub fn get_system_default_app(_ext: &str) -> String {
    String::new()
}

pub fn get_associated_apps(_ext: &str) -> Vec<serde_json::Value> {
    Vec::new()
}

pub fn launch_uwp_with_file(
    _package: &str,
    _file: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    Ok(())
}
