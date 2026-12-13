use serde::{Deserialize, Serialize};

use crate::content::player_cards::{self, FullDesign};
use crate::ui::player_cards_view::{CardFocus, CardUiAction, CardViewState};
use crate::ui::theme;

#[derive(Clone, Debug, Serialize, Deserialize)]
struct SavedCard {
    name: String,
    country: String,
    position: String,
    design: FullDesign,
}

#[derive(Clone, Debug)]
pub struct CardRuntime {
    pub name: String,
    pub country: String,
    pub position: String,
    pub stats: player_cards::CardStats,
    pub design: FullDesign,
    pub design_index: usize,
    pub designs: Vec<&'static str>,
    pub focus: CardFocus,
    pub editor: bool,
    pub visible: bool,
    pub export: bool,
    notice: Option<String>,
    pending_download: bool,
}

impl Default for CardRuntime {
    fn default() -> Self {
        Self::new()
    }
}

fn random_index(len: usize) -> usize {
    if len == 0 {
        return 0;
    }
    let mut bytes = [0_u8; 8];
    if getrandom::getrandom(&mut bytes).is_ok() {
        (u64::from_ne_bytes(bytes) % len as u64) as usize
    } else {
        0
    }
}

fn index_value(value: f64, len: usize) -> i32 {
    if len == 0 {
        return 0;
    }
    player_cards::clamp(player_cards::js_round(value), 0.0, (len - 1) as f64) as i32
}

fn range_value(value: f64, lo: f64, hi: f64) -> i32 {
    player_cards::clamp(player_cards::js_round(value), lo, hi) as i32
}

fn set_design_field(design: &mut FullDesign, field: &str, value: f64) -> bool {
    if !value.is_finite() {
        return false;
    }
    match field {
        "pat" => design.pat = index_value(value, player_cards::PATTERNS.len()),
        "shp" => design.shp = index_value(value, player_cards::SHAPES.len()),
        "fx" => design.fx = index_value(value, player_cards::FXS.len()),
        "grad" => design.grad = index_value(value, player_cards::GRADS.len()),
        "af" => design.af = index_value(value, player_cards::FRAMES.len()),
        "em" => design.em = index_value(value, player_cards::EMBLEMS.len()),
        "bs" => design.bs = index_value(value, player_cards::BORDERS.len()),
        "ts" => design.ts = index_value(value, player_cards::TSHADOWS.len()),
        "sl" => design.sl = index_value(value, player_cards::STAT_LAYOUTS.len()),
        "fd" | "fs" => design.fs = index_value(value, player_cards::FLAG_STYLES.len()),
        "ns" => design.ns = index_value(value, player_cards::NAME_CASES.len()),
        "fnt" => design.fnt = index_value(value, player_cards::FONTS.len()),
        "asz" => design.asz = range_value(value, 60.0, 115.0),
        "gl" => design.gl = range_value(value, 0.0, 100.0),
        "ang" => design.ang = range_value(value, 0.0, 360.0),
        "pi" => design.pi = range_value(value, 0.0, 100.0),
        "io" => design.io = range_value(value, 0.0, 100.0),
        "fo" => design.fo = range_value(value, -1.0, 100.0),
        "st" => design.st = range_value(value, 0.0, 100.0),
        "vg" => design.vg = range_value(value, 0.0, 100.0),
        "bw" => design.bw = range_value(value, 1.0, 8.0),
        _ => return false,
    }
    true
}

fn set_optional_color(slot: &mut Option<String>, value: Option<String>) {
    *slot = value
        .map(|color| color.trim().to_string())
        .filter(|color| !color.is_empty());
}

impl CardRuntime {

    pub fn new() -> Self {
        let designs: Vec<&'static str> = player_cards::DESIGNS
            .iter()
            .map(|design| design.name)
            .collect();
        let default = player_cards::defaultDesign();
        let mut runtime = Self {
            name: "Panda".to_string(),
            country: player_cards::playerCountry(),
            position: default.pos.clone(),
            stats: player_cards::zeroStats(),
            design: default,
            design_index: 0,
            designs,
            focus: CardFocus::Name,
            editor: false,
            visible: true,
            export: false,
            notice: None,
            pending_download: false,
        };
        if let Some(saved) = std::fs::read_to_string(Self::path())
            .ok()
            .and_then(|text| serde_json::from_str::<SavedCard>(&text).ok())
        {
            runtime.name = saved.name;
            runtime.country = saved.country;
            if let Ok(value) = serde_json::to_value(&saved.design) {
                runtime.design = player_cards::sanitizeDesign(&value);
            } else {
                runtime.design = saved.design;
            }
            runtime.position = runtime.design.pos.clone();
            player_cards::setPlayerCountry(&runtime.country);
        }
        runtime.sync_design_index();
        runtime
    }

    fn sync_design_index(&mut self) {
        let id = player_cards::designOf(&self.design.des).id;
        self.design_index = player_cards::DESIGNS
            .iter()
            .position(|design| design.id == id)
            .unwrap_or(0);
    }

    pub fn view_state(&self) -> CardViewState<'_> {
        CardViewState {
            visible: self.visible,
            editor: self.editor,
            export: self.export,
            name: &self.name,
            country: &self.country,
            position: &self.position,
            stats: &self.stats,
            design: &self.design,
            design_index: self.design_index,
            designs: &self.designs,
            focus: self.focus,
            notice: self.notice.as_deref(),
        }
    }

    pub fn take_download(&mut self) -> bool {
        std::mem::take(&mut self.pending_download)
    }

    pub fn set_stats(&mut self, stats: &crate::content::profiles::PandaStats) {
        self.stats = player_cards::CardStats {
            g: stats.g as f64,
            a: stats.a as f64,
            og: stats.og as f64,
            w: stats.w as f64,
            l: stats.l as f64,
            d: stats.d as f64,
            m: stats.m as f64,
            tc: stats.tc as f64,
            sh: stats.sh as f64,
            ps: stats.ps as f64,
            cl: stats.cl as f64,
            bm: stats.bm as f64,
            bn: stats.bn as f64,
        };
    }

    pub fn note_text_change(&mut self) {
        self.country = self.country.trim().to_uppercase();
        let candidate = self.position.trim().to_uppercase();
        if player_cards::POSITIONS_UNIQUE.contains(&candidate.as_str()) {
            self.position = candidate.clone();
            self.design.pos = candidate;
        }
        let _ = self.save();
    }

    pub fn apply(&mut self, action: CardUiAction) -> Option<String> {
        self.notice = None;
        self.focus = match &action {
            CardUiAction::SetName(_) => CardFocus::Name,
            CardUiAction::SetCountry(_) => CardFocus::Country,
            CardUiAction::SetPosition(_) => CardFocus::Position,
            CardUiAction::SetDesign(_) => CardFocus::Design,
            CardUiAction::SetColor1(_) => CardFocus::Color1,
            CardUiAction::SetColor2(_) => CardFocus::Color2,
            _ => self.focus,
        };
        match action {
            CardUiAction::Close => self.editor = false,
            CardUiAction::SetName(value) => self.name = value.chars().take(32).collect(),
            CardUiAction::SetCountry(value) => {
                self.country = value.trim().to_uppercase();
                player_cards::setPlayerCountry(&self.country);
            }
            CardUiAction::SetPosition(value) => {
                let value: String = value.trim().to_uppercase().chars().take(8).collect();
                self.position = value.clone();
                self.design.pos = value;
            }
            CardUiAction::SetDesign(index) => {
                if let Some(def) = player_cards::DESIGNS.get(index) {
                    player_cards::applyDesignPreset(&mut self.design, def.id);
                    self.sync_design_index();
                }
            }
            CardUiAction::SetColor1(value) => self.design.c1 = value,
            CardUiAction::SetColor2(value) => self.design.c2 = value,
            CardUiAction::SetIndex(field, index) => {
                set_design_field(&mut self.design, &field, index as f64);
            }
            CardUiAction::SetNumber(field, value) => {
                set_design_field(&mut self.design, &field, value);
            }
            CardUiAction::SetOptionalColor(field, value) => match field.as_str() {
                "ink" => set_optional_color(&mut self.design.ink, value),
                "ink2" => set_optional_color(&mut self.design.ink2, value),
                "ab" => set_optional_color(&mut self.design.ab, value),
                "ar" => set_optional_color(&mut self.design.ar, value),
                _ => {}
            },
            CardUiAction::Randomize => {
                let pool: Vec<&'static str> = player_cards::DESIGNS
                    .iter()
                    .filter(|def| def.id != "auto")
                    .map(|def| def.id)
                    .collect();
                if let Some(id) = pool.get(random_index(pool.len())) {
                    player_cards::applyDesignPreset(&mut self.design, id);
                    self.design.af = random_index(player_cards::FRAMES.len()) as i32;
                    self.design.em =
                        random_index(player_cards::EMBLEMS.len().saturating_sub(1)) as i32;
                    self.sync_design_index();
                }
            }
            CardUiAction::Reset => {
                let keep_pos = self.design.pos.clone();
                self.design = player_cards::defaultDesign();
                self.design.pos = keep_pos;
                self.position = self.design.pos.clone();
                self.sync_design_index();
                self.notice = Some("Diseño restablecido".to_string());
            }
            CardUiAction::Download => self.pending_download = true,
            CardUiAction::Save => {
                if let Err(error) = self.save() {
                    self.notice = Some(format!("No se pudo guardar la carta: {error}"));
                } else {
                    self.notice = Some("Carta guardada".to_string());
                }
                return self.notice.clone();
            }
        }

        if let Err(error) = self.save() {
            self.notice = Some(format!("No se pudo guardar la carta: {error}"));
        }
        self.notice.clone()
    }

    fn save(&self) -> std::io::Result<()> {
        let saved = SavedCard {
            name: self.name.clone(),
            country: self.country.clone(),
            position: self.design.pos.clone(),
            design: self.design.clone(),
        };
        let text = serde_json::to_string_pretty(&saved)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        let dir = theme::config_dir();
        std::fs::create_dir_all(&dir)?;
        player_cards::setPlayerCountry(&self.country);
        std::fs::write(Self::path(), text)
    }

    fn path() -> std::path::PathBuf {
        theme::config_dir().join("player-card.json")
    }
}

