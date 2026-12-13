use std::path::PathBuf;
use std::sync::OnceLock;

const FALLBACK: &str = env!("CARGO_PKG_VERSION");

static VERSION: OnceLock<String> = OnceLock::new();

pub fn current() -> &'static str {
    VERSION.get_or_init(load)
}

pub fn normalize(raw: &str) -> String {
    let value = raw.trim().trim_matches('"').trim();
    let value = value
        .strip_prefix('v')
        .or_else(|| value.strip_prefix('V'))
        .unwrap_or(value)
        .trim();
    if value.is_empty() {
        FALLBACK.to_string()
    } else {
        value.to_string()
    }
}

pub fn is_newer(remote: &str, current: &str) -> bool {
    let remote = numbers(remote);
    let current = numbers(current);
    for i in 0..remote.len().max(current.len()) {
        let a = remote.get(i).copied().unwrap_or(0);
        let b = current.get(i).copied().unwrap_or(0);
        if a != b {
            return a > b;
        }
    }
    false
}

fn numbers(value: &str) -> Vec<u64> {
    value
        .split(|c: char| !c.is_ascii_digit())
        .filter(|part| !part.is_empty())
        .filter_map(|part| part.parse().ok())
        .collect()
}

fn load() -> String {
    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("version.txt"));
        }
    }
    if let Ok(dir) = std::env::current_dir() {
        candidates.push(dir.join("version.txt"));
    }

    for path in candidates {
        if let Some(text) = read(&path) {
            return text;
        }
    }
    FALLBACK.to_string()
}

fn read(path: &PathBuf) -> Option<String> {
    let raw = std::fs::read_to_string(path).ok()?;
    let value = normalize(&raw);
    Some(if numbers(&value).is_empty() {
        FALLBACK.to_string()
    } else {
        value
    })
}
