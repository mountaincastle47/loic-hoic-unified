//! Shared `.hoic` booster discovery and loading for GUI and headless modes.

use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;

use crate::hoic::booster::Booster;

const EMBEDDED_GENERIC: &str = include_str!("boosters/GenericBoost.hoic");

fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

fn booster_search_dirs() -> Vec<PathBuf> {
    let mut dirs = vec![exe_dir()];
    if let Ok(cwd) = std::env::current_dir() {
        if !dirs.contains(&cwd) {
            dirs.push(cwd);
        }
    }
    dirs.push(exe_dir().join("boosters"));
    dirs
}

pub fn discover_boosters() -> Vec<String> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut out: Vec<String> = Vec::new();
    for dir in booster_search_dirs() {
        if let Ok(entries) = fs::read_dir(&dir) {
            for e in entries.flatten() {
                let path = e.path();
                if path
                    .extension()
                    .map(|x| x.eq_ignore_ascii_case("hoic"))
                    .unwrap_or(false)
                {
                    if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                        if seen.insert(name.to_ascii_lowercase()) {
                            out.push(name.to_string());
                        }
                    }
                }
            }
        }
    }
    out.sort_by(|a, b| a.to_ascii_lowercase().cmp(&b.to_ascii_lowercase()));
    if out.is_empty() {
        out.push("GenericBoost.hoic".into());
    }
    out
}

fn load_booster_text(name: &str) -> Option<String> {
    if name.trim().is_empty() {
        return None;
    }
    for dir in booster_search_dirs() {
        let path = dir.join(name);
        if path.is_file() {
            if let Ok(s) = fs::read_to_string(&path) {
                return Some(s);
            }
        }
    }
    if name.eq_ignore_ascii_case("GenericBoost.hoic") {
        return Some(EMBEDDED_GENERIC.to_string());
    }
    None
}

pub fn load_booster(name: &str) -> Option<Booster> {
    let text = load_booster_text(name)?;
    Some(Booster::parse(name, &text))
}
