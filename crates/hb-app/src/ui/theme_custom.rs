use super::theme;
use super::theme::config_dir;
use super::theme_data::THEMES;
use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CustomTheme {
    pub id: String,
    pub name: String,
    pub vars: Vec<(String, String)>,
}

const CUSTOM_THEMES_FILE: &str = "custom-themes.json";

fn custom_path() -> std::path::PathBuf {
    config_dir().join(CUSTOM_THEMES_FILE)
}

pub fn custom_themes() -> Vec<CustomTheme> {
    let Ok(text) = std::fs::read_to_string(custom_path()) else {
        return Vec::new();
    };
    let Ok(items) = serde_json::from_str::<Vec<CustomTheme>>(&text) else {
        return Vec::new();
    };
    items
        .into_iter()

        .filter(|theme| theme.id.starts_with("custom-"))
        .collect()
}

fn write_custom(themes: &[CustomTheme]) -> Result<(), String> {
    let _ = std::fs::create_dir_all(config_dir());
    let json = serde_json::to_string_pretty(themes).map_err(|e| e.to_string())?;
    std::fs::write(custom_path(), json).map_err(|e| e.to_string())
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn theme_vars(id: &str) -> Vec<(String, String)> {
    if let Some(def) = THEMES.iter().find(|theme| theme.id == id) {
        return def
            .vars
            .iter()
            .map(|(key, value)| ((*key).to_string(), (*value).to_string()))
            .collect();
    }
    custom_themes()
        .into_iter()
        .find(|theme| theme.id == id)
        .map(|theme| theme.vars)
        .unwrap_or_default()
}

pub fn create_custom_theme(name: &str, base: Option<&str>) -> CustomTheme {
    let mut bytes = [0u8; 2];
    let _ = getrandom::getrandom(&mut bytes);
    CustomTheme {
        id: format!("custom-{}-{:02x}{:02x}", now_ms(), bytes[0], bytes[1]),
        name: if name.trim().is_empty() {
            "Tema personalizado".to_string()
        } else {
            name.trim().to_string()
        },
        vars: theme_vars(base.unwrap_or("panda")),
    }
}

pub fn update_custom_theme(
    id: &str,
    name: Option<&str>,
    vars: Option<Vec<(String, String)>>,
) -> Option<CustomTheme> {
    let mut themes = custom_themes();
    let theme = themes.iter_mut().find(|theme| theme.id == id)?;
    if let Some(name) = name {
        theme.name = name.to_string();
    }
    if let Some(patch) = vars {

        for (key, value) in patch {
            if let Some(existing) = theme.vars.iter_mut().find(|(k, _)| *k == key) {
                existing.1 = value;
            } else {
                theme.vars.push((key, value));
            }
        }
    }
    let updated = theme.clone();
    write_custom(&themes).ok()?;
    Some(updated)
}

pub fn save_custom_theme(theme: &CustomTheme) -> Result<(), String> {
    let mut themes = custom_themes();
    if let Some(existing) = themes.iter_mut().find(|item| item.id == theme.id) {
        *existing = theme.clone();
    } else {
        themes.push(theme.clone());
    }
    write_custom(&themes)
}

pub fn delete_custom_theme(id: &str) -> bool {
    let mut themes = custom_themes();
    let before = themes.len();
    themes.retain(|theme| theme.id != id);
    if themes.len() == before {
        return false;
    }
    if !write_custom(&themes).is_ok() {
        return false;
    }

    if theme::active_id() == id {
        theme::select("panda");
    }
    true
}

pub struct ThemeInfo {
    pub id: String,
    pub name: String,
    pub accent: String,
    pub panel_a: String,
    pub panel_b: String,
    pub custom: bool,
}

pub fn all_themes() -> Vec<ThemeInfo> {
    let mut out: Vec<ThemeInfo> = THEMES
        .iter()
        .map(|def| {
            let var = |key: &str| {
                def.vars
                    .iter()
                    .find(|(k, _)| *k == key)
                    .map(|(_, value)| (*value).to_string())
                    .unwrap_or_else(|| "#888888".into())
            };
            ThemeInfo {
                id: def.id.to_string(),
                name: def.name.to_string(),
                accent: var("--panda-accent"),
                panel_a: var("--panda-panel-a"),
                panel_b: var("--panda-panel-b"),
                custom: false,
            }
        })
        .collect();
    for theme in custom_themes() {
        let var = |key: &str| {
            theme
                .vars
                .iter()
                .find(|(k, _)| k == key)
                .map(|(_, value)| value.clone())
                .unwrap_or_else(|| "#888888".into())
        };
        out.push(ThemeInfo {
            id: theme.id,
            name: theme.name,
            accent: var("--panda-accent"),
            panel_a: var("--panda-panel-a"),
            panel_b: var("--panda-panel-b"),
            custom: true,
        });
    }
    out
}

