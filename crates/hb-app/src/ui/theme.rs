use super::theme_data::{ThemeDef, THEMES};
use macroquad::prelude::Color;
use std::sync::{OnceLock, RwLock, RwLockReadGuard};

use super::theme_custom;
pub use super::theme_custom::all_themes;

fn rgba(r: u8, g: u8, b: u8, a: f32) -> Color {
    Color::new(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, a)
}

fn hex(value: &str) -> Color {
    let s = value.trim().trim_start_matches('#');
    if s.len() < 6 {
        return Color::new(1.0, 0.0, 1.0, 1.0);
    }
    let r = u8::from_str_radix(&s[0..2], 16).unwrap_or(0);
    let g = u8::from_str_radix(&s[2..4], 16).unwrap_or(0);
    let b = u8::from_str_radix(&s[4..6], 16).unwrap_or(0);
    rgba(r, g, b, 1.0)
}

fn rgb_var(value: &str) -> Color {
    let parts: Vec<u8> = value
        .split(',')
        .filter_map(|p| p.trim().parse::<u8>().ok())
        .collect();
    if parts.len() < 3 {
        return hex("#7bc980");
    }
    rgba(parts[0], parts[1], parts[2], 1.0)
}

fn lighten(color: Color, amount: f32) -> Color {
    Color::new(
        color.r + (1.0 - color.r) * amount,
        color.g + (1.0 - color.g) * amount,
        color.b + (1.0 - color.b) * amount,
        color.a,
    )
}

#[allow(non_snake_case)]
#[derive(Clone)]
pub struct Palette {
    pub ACCENT: Color,
    pub ACCENT_RGB: Color,
    pub ACCENT_BRIGHT: Color,
    pub BTN_A: Color,
    pub BTN_A_RGB: Color,
    pub BTN_B: Color,
    pub BTN_HOVER_A: Color,
    pub BTN_HOVER_B: Color,
    pub OK_B: Color,
    pub GREEN_A: Color,
    pub GREEN_B: Color,
    pub RED_A: Color,
    pub RED_B: Color,
    pub PANEL_A: Color,
    pub PANEL_B: Color,
    pub PANEL2_A: Color,
    pub PANEL2_B: Color,
    pub PANEL3_A: Color,
    pub PANEL3_MID: Color,
    pub PANEL3_B: Color,
    pub PANEL4_A: Color,
    pub PANEL4_B: Color,
    pub PANEL5_A: Color,
    pub PANEL5_B: Color,
    pub INPUT: Color,
    pub INPUT_SOFT: Color,
    pub CHIP: Color,
    pub TEXT: Color,
    pub TEXT_HEAD: Color,
    pub TEXT_SOFT: Color,
    pub TEXT_DIM: Color,
    pub TEXT_MID: Color,
    pub TEXT_MUTED: Color,
    pub GOLD: Color,
    pub COVER_RGB: Color,
    pub STRONG_RGB: Color,
    pub REPLAY_RGB: Color,
    pub LOADER_RGB: Color,
    pub BODY_A: Color,
    pub BODY_B: Color,
    pub BODY_C: Color,
    pub HEAD_A: Color,
    pub HEAD_A_RGB: Color,
    pub HEAD_B: Color,
    pub HEAD_B_RGB: Color,
    pub HEAD_C: Color,
    pub HEAD_C_RGB: Color,
    pub MUSIC_A: Color,
    pub MUSIC_B: Color,
    pub MUSIC_H_A: Color,
    pub MUSIC_H_A_RGB: Color,
    pub MUSIC_H_B: Color,
    pub MUSIC_H_B_RGB: Color,
    pub FOCUS: Color,
    pub FOCUS_RGB: Color,

    pub TEXT_BUTTON: Color,
    pub STAR_OFF: Color,
    pub STAR_ON: Color,
    pub NOTICE: Color,
    pub GAME_BAR: Color,
    pub DISABLED: Color,
    pub CONNECT: Color,
    pub CONNECT_HOVER: Color,
    pub LINK_BLUE: Color,
    pub LINK_BLUE_HOVER: Color,
    pub TEAM_RED: Color,
    pub TEAM_BLUE: Color,
    pub TEAM_RED_TEXT: Color,
    pub TEAM_BLUE_TEXT: Color,
    pub OVERLAY: Color,
    pub PANEL: Color,
    pub PANEL_DARK: Color,
    pub PANEL_LIGHT: Color,
    pub PANEL_HOVER: Color,
    pub MUTED: Color,
    pub BUTTON: Color,
    pub BUTTON_HOVER: Color,
    pub GREEN: Color,
    pub GREEN_HOVER: Color,
    pub STOP: Color,
    pub STOP_HOVER: Color,
    pub ACCENT_HOVER: Color,
    pub COVER: Color,
    pub STRONG: Color,
}

impl Palette {

    pub fn accent(&self, a: f32) -> Color {
        with_alpha(self.ACCENT_RGB, a)
    }

    pub fn strong(&self, a: f32) -> Color {
        with_alpha(self.STRONG_RGB, a)
    }
    pub fn with_alpha(&self, color: Color, a: f32) -> Color {
        with_alpha(color, a)
    }
}

pub fn with_alpha(color: Color, a: f32) -> Color {
    Color::new(color.r, color.g, color.b, a)
}

fn relative_luminance(color: Color) -> f32 {
    let channel = |value: f32| {
        if value <= 0.04045 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(color.r) + 0.7152 * channel(color.g) + 0.0722 * channel(color.b)
}

fn contrast_ratio(a: Color, b: Color) -> f32 {
    let first = relative_luminance(a);
    let second = relative_luminance(b);
    let (lighter, darker) = if first >= second {
        (first, second)
    } else {
        (second, first)
    };
    (lighter + 0.05) / (darker + 0.05)
}

pub fn readable_on(bg: Color) -> Color {
    let light = rgba(0xff, 0xff, 0xff, 1.0);
    let dark = rgba(0x00, 0x00, 0x00, 1.0);
    if contrast_ratio(bg, light) >= contrast_ratio(bg, dark) {
        light
    } else {
        dark
    }
}

fn build(def: &ThemeDef) -> Palette {
    build_vars(def.vars.iter().map(|(key, value)| (*key, *value)))
}

fn build_vars<'a>(vars: impl IntoIterator<Item = (&'a str, &'a str)>) -> Palette {
    let mut p = Palette {
        ACCENT: Color::new(0.0, 0.0, 0.0, 1.0),
        ACCENT_RGB: Color::new(0.0, 0.0, 0.0, 1.0),
        ACCENT_BRIGHT: Color::new(0.0, 0.0, 0.0, 1.0),
        BTN_A: Color::new(0.0, 0.0, 0.0, 1.0),
        BTN_A_RGB: Color::new(0.0, 0.0, 0.0, 1.0),
        BTN_B: Color::new(0.0, 0.0, 0.0, 1.0),
        BTN_HOVER_A: Color::new(0.0, 0.0, 0.0, 1.0),
        BTN_HOVER_B: Color::new(0.0, 0.0, 0.0, 1.0),
        OK_B: Color::new(0.0, 0.0, 0.0, 1.0),
        GREEN_A: Color::new(0.0, 0.0, 0.0, 1.0),
        GREEN_B: Color::new(0.0, 0.0, 0.0, 1.0),
        RED_A: Color::new(0.0, 0.0, 0.0, 1.0),
        RED_B: Color::new(0.0, 0.0, 0.0, 1.0),
        PANEL_A: Color::new(0.0, 0.0, 0.0, 1.0),
        PANEL_B: Color::new(0.0, 0.0, 0.0, 1.0),
        PANEL2_A: Color::new(0.0, 0.0, 0.0, 1.0),
        PANEL2_B: Color::new(0.0, 0.0, 0.0, 1.0),
        PANEL3_A: Color::new(0.0, 0.0, 0.0, 1.0),
        PANEL3_MID: Color::new(0.0, 0.0, 0.0, 1.0),
        PANEL3_B: Color::new(0.0, 0.0, 0.0, 1.0),
        PANEL4_A: Color::new(0.0, 0.0, 0.0, 1.0),
        PANEL4_B: Color::new(0.0, 0.0, 0.0, 1.0),
        PANEL5_A: Color::new(0.0, 0.0, 0.0, 1.0),
        PANEL5_B: Color::new(0.0, 0.0, 0.0, 1.0),
        INPUT: Color::new(0.0, 0.0, 0.0, 1.0),
        INPUT_SOFT: Color::new(0.0, 0.0, 0.0, 1.0),
        CHIP: Color::new(0.0, 0.0, 0.0, 1.0),
        TEXT: Color::new(0.0, 0.0, 0.0, 1.0),
        TEXT_HEAD: Color::new(0.0, 0.0, 0.0, 1.0),
        TEXT_SOFT: Color::new(0.0, 0.0, 0.0, 1.0),
        TEXT_DIM: Color::new(0.0, 0.0, 0.0, 1.0),
        TEXT_MID: Color::new(0.0, 0.0, 0.0, 1.0),
        TEXT_MUTED: Color::new(0.0, 0.0, 0.0, 1.0),
        GOLD: Color::new(0.0, 0.0, 0.0, 1.0),
        COVER_RGB: Color::new(0.0, 0.0, 0.0, 1.0),
        STRONG_RGB: Color::new(0.0, 0.0, 0.0, 1.0),
        REPLAY_RGB: Color::new(0.0, 0.0, 0.0, 1.0),
        LOADER_RGB: Color::new(0.0, 0.0, 0.0, 1.0),
        BODY_A: Color::new(0.0, 0.0, 0.0, 1.0),
        BODY_B: Color::new(0.0, 0.0, 0.0, 1.0),
        BODY_C: Color::new(0.0, 0.0, 0.0, 1.0),
        HEAD_A: Color::new(0.0, 0.0, 0.0, 1.0),
        HEAD_A_RGB: Color::new(0.0, 0.0, 0.0, 1.0),
        HEAD_B: Color::new(0.0, 0.0, 0.0, 1.0),
        HEAD_B_RGB: Color::new(0.0, 0.0, 0.0, 1.0),
        HEAD_C: Color::new(0.0, 0.0, 0.0, 1.0),
        HEAD_C_RGB: Color::new(0.0, 0.0, 0.0, 1.0),
        MUSIC_A: Color::new(0.0, 0.0, 0.0, 1.0),
        MUSIC_B: Color::new(0.0, 0.0, 0.0, 1.0),
        MUSIC_H_A: Color::new(0.0, 0.0, 0.0, 1.0),
        MUSIC_H_A_RGB: Color::new(0.0, 0.0, 0.0, 1.0),
        MUSIC_H_B: Color::new(0.0, 0.0, 0.0, 1.0),
        MUSIC_H_B_RGB: Color::new(0.0, 0.0, 0.0, 1.0),
        FOCUS: Color::new(0.0, 0.0, 0.0, 1.0),
        FOCUS_RGB: Color::new(0.0, 0.0, 0.0, 1.0),
        TEXT_BUTTON: rgba(0xf5, 0xfb, 0xf1, 1.0),
        STAR_OFF: rgba(0xff, 0xff, 0xff, 0.45),
        STAR_ON: rgba(0xff, 0xd2, 0x4a, 1.0),
        NOTICE: rgba(0x8e, 0xd2, 0xab, 1.0),
        GAME_BAR: rgba(0x1a, 0x21, 0x25, 1.0),
        DISABLED: rgba(0x33, 0x3f, 0x37, 1.0),
        CONNECT: rgba(0xdb, 0x2a, 0x2a, 1.0),
        CONNECT_HOVER: rgba(0xe1, 0x4d, 0x4d, 1.0),
        LINK_BLUE: rgba(0x8a, 0xb4, 0xff, 1.0),
        LINK_BLUE_HOVER: rgba(0xa6, 0xc6, 0xff, 1.0),
        TEAM_RED: rgba(0xe5, 0x6e, 0x56, 1.0),
        TEAM_BLUE: rgba(0x56, 0x89, 0xe5, 1.0),
        TEAM_RED_TEXT: rgba(0xff, 0x8a, 0x7a, 1.0),
        TEAM_BLUE_TEXT: rgba(0x8a, 0xb4, 0xff, 1.0),
        OVERLAY: rgba(0x73, 0x88, 0x5c, 0.5),
        PANEL: Color::new(0.0, 0.0, 0.0, 1.0),
        PANEL_DARK: Color::new(0.0, 0.0, 0.0, 1.0),
        PANEL_LIGHT: Color::new(0.0, 0.0, 0.0, 1.0),
        PANEL_HOVER: Color::new(0.0, 0.0, 0.0, 1.0),
        MUTED: Color::new(0.0, 0.0, 0.0, 1.0),
        BUTTON: Color::new(0.0, 0.0, 0.0, 1.0),
        BUTTON_HOVER: Color::new(0.0, 0.0, 0.0, 1.0),
        GREEN: Color::new(0.0, 0.0, 0.0, 1.0),
        GREEN_HOVER: Color::new(0.0, 0.0, 0.0, 1.0),
        STOP: Color::new(0.0, 0.0, 0.0, 1.0),
        STOP_HOVER: Color::new(0.0, 0.0, 0.0, 1.0),
        ACCENT_HOVER: Color::new(0.0, 0.0, 0.0, 1.0),
        COVER: Color::new(0.0, 0.0, 0.0, 1.0),
        STRONG: Color::new(0.0, 0.0, 0.0, 1.0),
    };

    for (key, value) in vars {
        match key {
            "--panda-accent" => p.ACCENT = hex(value),
            "--panda-accent-bright" => p.ACCENT_BRIGHT = hex(value),
            "--panda-btn-a" => p.BTN_A = hex(value),
            "--panda-btn-b" => p.BTN_B = hex(value),
            "--panda-btn-hover-a" => p.BTN_HOVER_A = hex(value),
            "--panda-btn-hover-b" => p.BTN_HOVER_B = hex(value),
            "--panda-ok-b" => p.OK_B = hex(value),
            "--panda-green-a" => p.GREEN_A = hex(value),
            "--panda-green-b" => p.GREEN_B = hex(value),
            "--panda-red-a" => p.RED_A = hex(value),
            "--panda-red-b" => p.RED_B = hex(value),
            "--panda-panel-a" => p.PANEL_A = hex(value),
            "--panda-panel-b" => p.PANEL_B = hex(value),
            "--panda-panel2-a" => p.PANEL2_A = hex(value),
            "--panda-panel2-b" => p.PANEL2_B = hex(value),
            "--panda-panel3-a" => p.PANEL3_A = hex(value),
            "--panda-panel3-mid" => p.PANEL3_MID = hex(value),
            "--panda-panel3-b" => p.PANEL3_B = hex(value),
            "--panda-panel4-a" => p.PANEL4_A = hex(value),
            "--panda-panel4-b" => p.PANEL4_B = hex(value),
            "--panda-panel5-a" => p.PANEL5_A = hex(value),
            "--panda-panel5-b" => p.PANEL5_B = hex(value),
            "--panda-input" => p.INPUT = hex(value),
            "--panda-input-soft" => p.INPUT_SOFT = hex(value),
            "--panda-chip" => p.CHIP = hex(value),
            "--panda-text" => p.TEXT = hex(value),
            "--panda-text-head" => p.TEXT_HEAD = hex(value),
            "--panda-text-soft" => p.TEXT_SOFT = hex(value),
            "--panda-text-dim" => p.TEXT_DIM = hex(value),
            "--panda-text-mid" => p.TEXT_MID = hex(value),
            "--panda-text-muted" => p.TEXT_MUTED = hex(value),
            "--panda-gold" => p.GOLD = hex(value),
            "--panda-body-a" => p.BODY_A = hex(value),
            "--panda-body-b" => p.BODY_B = hex(value),
            "--panda-body-c" => p.BODY_C = hex(value),
            "--panda-head-a" => p.HEAD_A = hex(value),
            "--panda-head-b" => p.HEAD_B = hex(value),
            "--panda-head-c" => p.HEAD_C = hex(value),
            "--panda-music-a" => p.MUSIC_A = hex(value),
            "--panda-music-b" => p.MUSIC_B = hex(value),
            "--panda-music-h-a" => p.MUSIC_H_A = hex(value),
            "--panda-music-h-b" => p.MUSIC_H_B = hex(value),
            "--panda-focus" => p.FOCUS = hex(value),
            "--panda-accent-rgb" => p.ACCENT_RGB = rgb_var(value),
            "--panda-btn-a-rgb" => p.BTN_A_RGB = rgb_var(value),
            "--panda-cover-rgb" => p.COVER_RGB = rgb_var(value),
            "--panda-strong-rgb" => p.STRONG_RGB = rgb_var(value),
            "--panda-head-a-rgb" => p.HEAD_A_RGB = rgb_var(value),
            "--panda-head-b-rgb" => p.HEAD_B_RGB = rgb_var(value),
            "--panda-head-c-rgb" => p.HEAD_C_RGB = rgb_var(value),
            "--panda-music-h-a-rgb" => p.MUSIC_H_A_RGB = rgb_var(value),
            "--panda-music-h-b-rgb" => p.MUSIC_H_B_RGB = rgb_var(value),
            "--panda-focus-rgb" => p.FOCUS_RGB = rgb_var(value),
            _ => {}
        }
    }
    p.PANEL = p.PANEL_B;
    p.PANEL_DARK = p.INPUT;
    p.PANEL_LIGHT = p.PANEL3_MID;
    p.PANEL_HOVER = p.CHIP;
    p.MUTED = p.TEXT_DIM;
    p.BUTTON = p.BTN_A;
    p.BUTTON_HOVER = p.BTN_HOVER_A;
    p.GREEN = p.GREEN_B;
    p.GREEN_HOVER = p.GREEN_A;
    p.STOP = p.RED_A;
    p.STOP_HOVER = lighten(p.RED_A, 0.12);
    p.ACCENT_HOVER = lighten(p.ACCENT, 0.12);
    p.COVER = with_alpha(p.COVER_RGB, 0.35);
    p.STRONG = p.STRONG_RGB;
    p
}

static REVISION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub(crate) fn revision() -> u64 {
    REVISION.load(std::sync::atomic::Ordering::Relaxed)
}

static CURRENT: OnceLock<RwLock<Palette>> = OnceLock::new();
static ACTIVE: OnceLock<RwLock<String>> = OnceLock::new();

fn lock() -> &'static RwLock<Palette> {
    CURRENT.get_or_init(|| RwLock::new(build(&THEMES[0])))
}

pub fn get() -> RwLockReadGuard<'static, Palette> {
    lock().read().unwrap_or_else(|error| error.into_inner())
}

pub fn defs() -> &'static [ThemeDef] {
    THEMES
}

pub fn active_id() -> String {
    ACTIVE
        .get_or_init(|| RwLock::new("panda".to_string()))
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

fn custom_palette(vars: &[(String, String)]) -> Palette {
    let mut base = theme_custom::theme_vars("panda");
    for (key, value) in vars {
        if let Some(existing) = base.iter_mut().find(|(k, _)| k == key) {
            existing.1 = value.clone();
        } else {
            base.push((key.clone(), value.clone()));
        }
    }
    build_vars(
        base.iter()
            .map(|(key, value)| (key.as_str(), value.as_str())),
    )
}

pub fn set(id: &str) -> bool {
    let palette = if let Some(def) = THEMES.iter().find(|theme| theme.id == id) {
        build(def)
    } else if let Some(theme) = theme_custom::custom_themes()
        .into_iter()
        .find(|theme| theme.id == id)
    {
        custom_palette(&theme.vars)
    } else {
        return false;
    };
    *lock().write().unwrap_or_else(|e| e.into_inner()) = palette;
    REVISION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    *ACTIVE
        .get_or_init(|| RwLock::new("panda".to_string()))
        .write()
        .unwrap_or_else(|e| e.into_inner()) = id.to_string();
    true
}

pub fn config_dir() -> std::path::PathBuf {
    crate::content::local_storage::config_dir()
}

pub fn load_saved() {
    if let Ok(id) = std::fs::read_to_string(config_dir().join("theme")) {
        set(id.trim());
    }
}

fn save(id: &str) {
    let _ = std::fs::write(config_dir().join("theme"), id);
}

pub fn select(id: &str) -> bool {
    if set(id) {
        save(id);
        true
    } else {
        false
    }
}

