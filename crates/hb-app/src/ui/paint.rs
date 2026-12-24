use super::glyphs::Font;
use macroquad::prelude::*;
use std::borrow::Cow;
use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, PI};

use super::emoji_data::{self, flag_sprite, sprite_for, EMOJI_PAGES, FLAG_PAGES};
use std::sync::atomic::{AtomicU32, Ordering};

pub const REGULAR_FONT: &[u8] = include_bytes!("../../fonts/OpenSans-Regular.ttf");
pub const SEMIBOLD_FONT: &[u8] = include_bytes!("../../fonts/OpenSans-SemiBold.ttf");
pub const BOLD_FONT: &[u8] = include_bytes!("../../fonts/OpenSans-Bold.ttf");
pub const FONTELLO_FONT: &[u8] = include_bytes!("../../fonts/fontello.ttf");

pub const EMOJI_FONT: &[u8] = include_bytes!("../../fonts/NotoEmoji.ttf");

pub const SYMBOL_FONT: &[u8] = include_bytes!("../../fonts/NotoSansMono-Regular.ttf");
pub const FLAGS_PNG: &[u8] = include_bytes!("../../images/flags.png");

pub const ASCENT: f32 = 1.0688;
pub const DESCENT: f32 = 0.293;
pub const FONT_BOX: f32 = ASCENT + DESCENT;

pub mod space {
    pub const XS: f32 = 4.0;
    pub const SM: f32 = 8.0;
    pub const MD: f32 = 12.0;
    pub const LG: f32 = 16.0;
    pub const XL: f32 = 24.0;
    pub const XXL: f32 = 32.0;
}

pub mod radius {
    pub const SM: f32 = 6.0;
    pub const CONTROL: f32 = 10.0;
    pub const MD: f32 = 12.0;
    pub const PANEL: f32 = 18.0;
    pub const DIALOG: f32 = 22.0;
}

pub mod type_scale {
    pub const CAPTION: f32 = 11.5;
    pub const META: f32 = 12.0;
    pub const BODY: f32 = 14.0;
    pub const LEAD: f32 = 16.0;
    pub const H2: f32 = 20.0;
    pub const H1: f32 = 22.0;
}

pub mod icon {
    pub const VOLUME_OFF: char = '\u{e81a}';
    pub const VOLUME_UP: char = '\u{e81b}';
    pub const VOLUME_DOWN: char = '\u{e800}';
    pub const COG: char = '\u{e802}';
    pub const CANCEL: char = '\u{e803}';
    pub const PLAY: char = '\u{e806}';
    pub const STOP: char = '\u{e807}';
    pub const PAUSE: char = '\u{e808}';
    pub const LOCK: char = '\u{e809}';
    pub const LOCK_OPEN: char = '\u{e80a}';
    pub const LINK: char = '\u{e80f}';
    pub const BLOCK: char = '\u{e813}';
    pub const CW: char = '\u{e815}';
    pub const LOGOUT: char = '\u{e816}';
    pub const LOGIN: char = '\u{e817}';
    pub const PLUS: char = '\u{e818}';
    pub const TO_START: char = '\u{e819}';
    pub const OK: char = '\u{e811}';
    pub const CIRCLE: char = '\u{f111}';
    pub const MENU: char = '\u{f0c9}';
}

pub mod svg_icon {
    pub const VIDEO: usize = 0;
    pub const AUDIO: usize = 1;
    pub const CONTROL: usize = 2;
    pub const MISC: usize = 3;
    pub const OPTIM: usize = 4;
    pub const VISUALES: usize = 5;
    pub const THEMES: usize = 6;
    pub const PERFIL: usize = 7;
    pub const GENERIC: usize = 8;
    pub const SETTINGS_COUNT: usize = 9;
    pub const SETTINGS: &[&str] = &[
        include_str!("../../images/icons/settings/video.svg"),
        include_str!("../../images/icons/settings/audio.svg"),
        include_str!("../../images/icons/settings/control.svg"),
        include_str!("../../images/icons/settings/misc.svg"),
        include_str!("../../images/icons/settings/optim.svg"),
        include_str!("../../images/icons/settings/visuales.svg"),
        include_str!("../../images/icons/settings/themes.svg"),
        include_str!("../../images/icons/settings/perfil.svg"),
        include_str!("../../images/icons/settings/generic.svg"),
    ];
    pub const DISCORD: &str = include_str!("../../images/icons/discord.svg");

    pub const PUZZLE: &str = include_str!("../../images/icons/puzzle.svg");
}

pub fn is_emoji(c: char) -> bool {
    let code = c as u32;
    if matches!(code, 0x2605 | 0x2606 | 0x2713 | 0x2715 | 0x25b6) {
        return false;
    }

    matches!(code, 0x200d | 0x20e3 | 0xfe0e | 0xfe0f)
        || (0x1f000..=0x1faff).contains(&code)
        || (0x2300..=0x2bff).contains(&code)
}

fn is_symbol(c: char) -> bool {
    let code = c as u32;
    if matches!(code, 0x2605 | 0x2606 | 0x2713 | 0x2715 | 0x25b6) {
        return false;
    }
    (0x2300..=0x2bff).contains(&code) || (0x1d400..=0x1d7ff).contains(&code)
}

fn is_emoji_ignorable(c: char) -> bool {
    matches!(c as u32, 0x200d | 0xfe0e | 0xfe0f)
}

fn visible_emoji_text(text: &str) -> Cow<'_, str> {
    if text.chars().any(is_emoji_ignorable) {
        Cow::Owned(
            text.chars()
                .filter(|character| !is_emoji_ignorable(*character))
                .collect(),
        )
    } else {
        Cow::Borrowed(text)
    }
}

pub fn color_emoji_index(c: char) -> Option<usize> {
    sprite_for(c as u32)
}

pub fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::new(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0)
}

static LAYOUT_WIDTH: AtomicU32 = AtomicU32::new(0);
static LAYOUT_HEIGHT: AtomicU32 = AtomicU32::new(0);

pub fn set_layout_size(width: u32, height: u32) {
    LAYOUT_WIDTH.store(width.max(1), Ordering::Relaxed);
    LAYOUT_HEIGHT.store(height.max(1), Ordering::Relaxed);
}

pub fn clear_layout_size() {
    LAYOUT_WIDTH.store(0, Ordering::Relaxed);
    LAYOUT_HEIGHT.store(0, Ordering::Relaxed);
}

pub(crate) struct LayoutOverride(u32, u32);
pub(crate) fn override_layout_size(width: u32, height: u32) -> LayoutOverride {
    LayoutOverride(
        LAYOUT_WIDTH.swap(width.max(1), Ordering::Relaxed),
        LAYOUT_HEIGHT.swap(height.max(1), Ordering::Relaxed),
    )
}
impl Drop for LayoutOverride {
    fn drop(&mut self) {
        LAYOUT_WIDTH.store(self.0, Ordering::Relaxed);
        LAYOUT_HEIGHT.store(self.1, Ordering::Relaxed);
    }
}

pub fn layout_width() -> f32 {
    let width = LAYOUT_WIDTH.load(Ordering::Relaxed);
    if width == 0 {
        screen_width()
    } else {
        width as f32
    }
}

pub fn layout_height() -> f32 {
    let height = LAYOUT_HEIGHT.load(Ordering::Relaxed);
    if height == 0 {
        screen_height()
    } else {
        height as f32
    }
}

pub fn layout_scale() -> f32 {
    if LAYOUT_WIDTH.load(Ordering::Relaxed) == 0 {
        macroquad::miniquad::window::dpi_scale()
    } else {
        1.0
    }
}

pub fn baseline(top: f32, line_height: f32, size: f32) -> f32 {
    top + (line_height - size * FONT_BOX) / 2.0 + size * ASCENT
}

struct SpritePages {
    pngs: &'static [&'static [u8]],
    loaded: Vec<OnceCell<Texture2D>>,
}

impl SpritePages {
    fn new(pngs: &'static [&'static [u8]]) -> Self {
        Self {
            pngs,
            loaded: (0..pngs.len()).map(|_| OnceCell::new()).collect(),
        }
    }

    fn draw(&self, index: usize, x: f32, y: f32, size: f32, tint: Color) -> f32 {
        let (page, sx, sy) = emoji_data::cell(index);
        let tex = self.loaded[page].get_or_init(|| {
            let t = Texture2D::from_file_with_format(self.pngs[page], Some(ImageFormat::Png));
            t.set_filter(FilterMode::Linear);
            t
        });
        let side = emoji_data::SIDE as f32;
        draw_texture_ex(
            tex,
            x,
            y - size * ASCENT,
            tint,
            DrawTextureParams {
                source: Some(Rect::new(sx as f32, sy as f32, side, side)),
                dest_size: Some(vec2(size, size)),
                ..Default::default()
            },
        );
        size
    }
}

pub struct Ui {
    selected_font: std::cell::Cell<usize>,
    family: RefCell<Option<(Font, Font)>>,
    pub regular: Font,
    pub semibold: Font,
    pub bold: Font,
    pub fontello: Font,
    code_font: OnceCell<Font>,
    emoji: OnceCell<Font>,

    symbols: OnceCell<Font>,

    fallbacks: super::font_family::Fallbacks,

    color_emoji: SpritePages,

    flag_emoji: SpritePages,
    pub settings_icons: [Texture2D; svg_icon::SETTINGS_COUNT],

    pub puzzle: Texture2D,
    pub discord: Texture2D,
    panda_face: OnceCell<Texture2D>,
    pub flags: Texture2D,
    shape_scratch: RefCell<Mesh>,
    gradient_rows: RefCell<Vec<f32>>,
    measurements: RefCell<MeasureCache>,
    pub(super) wallpapers: RefCell<super::wallpaper::Playback>,
}

pub(crate) fn rasterize_svg(svg: &str) -> Texture2D {
    try_rasterize_svg(svg).expect("built-in Panda SVG")
}

pub(crate) fn try_rasterize_svg(svg: &str) -> Option<Texture2D> {
    let options = resvg::usvg::Options::default();
    let tree = resvg::usvg::Tree::from_str(svg, &options).ok()?;
    let size = tree.size().to_int_size();
    let mut pixmap = resvg::tiny_skia::Pixmap::new(size.width(), size.height())?;
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::default(),
        &mut pixmap.as_mut(),
    );
    let mut rgba = Vec::with_capacity((size.width() * size.height() * 4) as usize);
    for pixel in pixmap.pixels() {
        let straight = pixel.demultiply();
        rgba.extend_from_slice(&[
            straight.red(),
            straight.green(),
            straight.blue(),
            straight.alpha(),
        ]);
    }
    let texture = Texture2D::from_rgba8(size.width() as u16, size.height() as u16, &rgba);
    texture.set_filter(FilterMode::Linear);
    Some(texture)
}

enum Run<'a> {
    Text(&'a str, &'a Font),
    ColorEmoji(usize),
    FlagEmoji(usize),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct MeasureKey {
    font: usize,
    size: u16,
    dpi: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Measure {
    width: f32,
    height: f32,
    offset_y: f32,
}

#[derive(Default)]
struct MeasureCache {
    entries: HashMap<String, Vec<(MeasureKey, Measure)>>,
    text_bytes: usize,
}

impl MeasureCache {
    const MAX_ENTRIES: usize = 1024;
    const MAX_TEXT_BYTES: usize = 128 * 1024;
    const MAX_VARIANTS: usize = 16;

    fn get(&self, text: &str, key: MeasureKey) -> Option<Measure> {
        self.entries
            .get(text)?
            .iter()
            .find_map(|&(cached_key, measure)| (cached_key == key).then_some(measure))
    }

    fn insert(&mut self, text: &str, key: MeasureKey, measure: Measure) {
        if text.len() > Self::MAX_TEXT_BYTES {
            return;
        }
        if !self.entries.contains_key(text) {
            if self.entries.len() >= Self::MAX_ENTRIES
                || self.text_bytes.saturating_add(text.len()) > Self::MAX_TEXT_BYTES
            {
                self.clear();
            }
            self.text_bytes += text.len();
        }
        let variants = self.entries.entry(text.to_owned()).or_default();
        if let Some(index) = variants
            .iter()
            .position(|(cached_key, _)| *cached_key == key)
        {
            variants[index].1 = measure;
        } else {
            if variants.len() == Self::MAX_VARIANTS {
                variants.remove(0);
            }
            variants.push((key, measure));
        }
    }

    fn clear(&mut self) {
        self.entries.clear();
        self.text_bytes = 0;
    }
}

impl Ui {

    pub fn load() -> Self {
        let regular = Font::load(REGULAR_FONT).expect("Open Sans Regular");
        let semibold = Font::load(SEMIBOLD_FONT).expect("Open Sans SemiBold");
        let bold = Font::load(BOLD_FONT).expect("Open Sans Bold");
        let fontello = Font::load(FONTELLO_FONT).expect("fontello");
        let settings_icons = std::array::from_fn(|index| rasterize_svg(svg_icon::SETTINGS[index]));
        let discord = rasterize_svg(svg_icon::DISCORD);
        let puzzle = rasterize_svg(svg_icon::PUZZLE);
        let flags = Texture2D::from_file_with_format(FLAGS_PNG, Some(ImageFormat::Png));
        flags.set_filter(FilterMode::Nearest);
        Self {
            selected_font: std::cell::Cell::new(usize::MAX),
            family: Default::default(),
            regular,
            semibold,
            bold,
            fontello,
            code_font: OnceCell::new(),
            emoji: OnceCell::new(),
            symbols: OnceCell::new(),
            fallbacks: Default::default(),
            color_emoji: SpritePages::new(EMOJI_PAGES),
            flag_emoji: SpritePages::new(FLAG_PAGES),
            settings_icons,
            discord,
            panda_face: OnceCell::new(),
            puzzle,
            flags,
            shape_scratch: RefCell::new(Mesh {
                vertices: Vec::new(),
                indices: Vec::new(),
                texture: None,
            }),
            gradient_rows: RefCell::new(Vec::with_capacity(40)),
            measurements: RefCell::new(MeasureCache::default()),
            wallpapers: Default::default(),
        }
    }

    fn shape_mesh(&self) -> std::cell::RefMut<'_, Mesh> {
        let mut m = self.shape_scratch.borrow_mut();
        m.vertices.clear();
        m.indices.clear();
        m.texture = None;
        m
    }

    fn emoji_font(&self) -> &Font {
        self.emoji
            .get_or_init(|| Font::load(EMOJI_FONT).expect("Noto Emoji"))
    }

    pub(super) fn code_font(&self) -> &Font {
        self.code_font
            .get_or_init(|| Font::load(SYMBOL_FONT).expect("Noto Sans Mono"))
    }

    fn symbol_font(&self) -> &Font {
        self.symbols.get_or_init(|| {
            let system_font: Option<Vec<u8>> = std::env::var_os("WINDIR")
                .map(|root| {
                    std::path::Path::new(&root)
                        .join("Fonts")
                        .join("seguisym.ttf")
                })
                .and_then(|path| std::fs::read(path).ok());
            match system_font {
                Some(bytes) => Font::load(&bytes)
                    .unwrap_or_else(|_| Font::load(SYMBOL_FONT).expect("Noto Sans Mono")),
                None => Font::load(SYMBOL_FONT).expect("Noto Sans Mono"),
            }
        })
    }

    fn fallback_font(&self, c: char) -> Option<&Font> {
        [&self.regular, self.symbol_font(), self.emoji_font()]
            .into_iter()
            .find(|font| font.has(c))
            .or_else(|| self.fallbacks.find(c))
    }

    pub(super) fn select_font(&self, index: usize) -> bool {
        if self.selected_font.replace(index) == index {
            return false;
        }
        *self.family.borrow_mut() = super::font_family::load(index);
        self.measurements.borrow_mut().clear();
        true
    }
    fn with_font<T>(&self, weight: u16, f: impl FnOnce(&Font) -> T) -> T {
        if let Some((regular, bold)) = &*self.family.borrow() {
            return f(if weight >= 600 { bold } else { regular });
        }
        f(match weight {
            700 => &self.bold,
            600 => &self.semibold,
            _ => &self.regular,
        })
    }

    fn measure_run(&self, text: &str, font: &Font, size: f32) -> Measure {
        let text = visible_emoji_text(text);
        if text.is_empty() {
            return Measure::default();
        }
        let px = size.round().max(1.0) as u16;
        let key = MeasureKey {
            font: font.cache_id(),
            size: px,
            dpi: screen_dpi_scale().to_bits(),
        };
        if let Some(measure) = self.measurements.borrow().get(&text, key) {
            return measure;
        }
        let dimensions = font.measure(&text, px);
        let measure = Measure {
            width: dimensions.width,
            height: dimensions.height,
            offset_y: dimensions.offset_y,
        };
        self.measurements
            .borrow_mut()
            .insert(&text, key, measure);
        measure
    }

    fn draw_run(&self, text: &str, x: f32, y: f32, font: &Font, size: f32, color: Color) -> f32 {
        let text = visible_emoji_text(text);
        font.draw(&text, x, y, size.round().max(1.) as u16, color)
    }

    fn visit_runs<'a>(&'a self, text: &'a str, base: &'a Font, mut visit: impl FnMut(Run<'a>)) {
        if text.is_ascii() {
            if !text.is_empty() {
                visit(Run::Text(text, base));
            }
            return;
        }
        let mut chars = text.char_indices().peekable();
        let mut start = 0;
        let mut face = base;
        while let Some((pos, ch)) = chars.next() {
            let flag = chars
                .peek()
                .and_then(|&(_, next)| flag_sprite(ch as u32, next as u32));
            let sprite = if let Some(i) = flag {
                chars.next();
                Some(Run::FlagEmoji(i))
            } else {
                color_emoji_index(ch).map(Run::ColorEmoji)
            };
            if sprite.is_some() || is_emoji_ignorable(ch) {
                if start < pos {
                    visit(Run::Text(&text[start..pos], face));
                }
                if let Some(run) = sprite {
                    visit(run);
                }
                start = chars.peek().map_or(text.len(), |&(i, _)| i);
                face = base;
            } else {
                let mut next = if is_symbol(ch) {
                    self.symbol_font()
                } else if is_emoji(ch) {
                    self.emoji_font()
                } else {
                    base
                };
                if !ch.is_whitespace() && !ch.is_control() && !next.has(ch) {
                    next = self.fallback_font(ch).unwrap_or(next);
                }
                if !std::ptr::eq(next, face) {
                    if start < pos {
                        visit(Run::Text(&text[start..pos], face));
                    }
                    start = pos;
                    face = next;
                }
            }
        }
        if start < text.len() {
            visit(Run::Text(&text[start..], face));
        }
    }

    fn measure_runs(&self, text: &str, size: f32, base: &Font) -> f32 {
        let mut total = 0.0;
        self.visit_runs(text, base, |run| {
            total += match run {
                Run::Text(run, font) => self.measure_run(run, font, size).width,
                Run::ColorEmoji(_) | Run::FlagEmoji(_) => size,
            }
        });
        total
    }

    pub fn width(&self, text: &str, size: f32, bold: bool) -> f32 {
        self.with_font(if bold { 700 } else { 400 }, |font| {
            self.measure_runs(text, size, font)
        })
    }

    pub fn width_semibold(&self, text: &str, size: f32) -> f32 {
        self.with_font(600, |font| self.measure_runs(text, size, font))
    }

    fn draw_runs(&self, text: &str, x: f32, y: f32, size: f32, color: Color, base: &Font) -> f32 {
        let mut cursor = x;
        let tint = Color::new(1.0, 1.0, 1.0, color.a);
        self.visit_runs(text, base, |run| {
            cursor += match run {
                Run::Text(run, font) => self.draw_run(run, cursor, y, font, size, color),
                Run::ColorEmoji(i) => self.color_emoji.draw(i, cursor, y, size, tint),
                Run::FlagEmoji(i) => self.flag_emoji.draw(i, cursor, y, size, tint),
            }
        });
        cursor - x
    }

    pub fn text_semibold(&self, text: &str, x: f32, y: f32, size: f32, color: Color) -> f32 {
        self.with_font(600, |font| self.draw_runs(text, x, y, size, color, font))
    }

    pub fn icon_width(&self, glyph: char, size: f32) -> f32 {
        let mut buffer = [0u8; 4];
        let text = glyph.encode_utf8(&mut buffer);
        self.fontello
            .measure(text, size.round().max(1.) as u16)
            .width
    }

    pub fn text(&self, text: &str, x: f32, y: f32, size: f32, color: Color, bold: bool) -> f32 {
        self.with_font(if bold { 700 } else { 400 }, |font| {
            self.draw_runs(text, x, y, size, color, font)
        })
    }

    fn chat_runs(
        &self,
        text: &str,
        size: f32,
        bold: bool,
        mut run: impl FnMut(&str, f32) -> f32,
    ) -> f32 {
        if !text.contains('\t') {
            return run(text, 0.);
        }
        let tab = (8. * self.width(" ", size, bold)).max(1.);
        let mut x = 0.;
        for (i, s) in text.split('\t').enumerate() {
            if i != 0 {
                x = ((x / tab).floor() + 1.) * tab;
            }
            if !s.is_empty() {
                x += run(s, x);
            }
        }
        x
    }
    pub(super) fn chat_width(&self, text: &str, size: f32, bold: bool) -> f32 {
        self.chat_runs(text, size, bold, |s, _| self.width(s, size, bold))
    }

    pub(super) fn chat_text(
        &self,
        text: &str,
        x: f32,
        y: f32,
        size: f32,
        color: Color,
        kind: super::chat::Kind,
    ) {
        if kind.italic() {
            let mut shear = Mat4::IDENTITY;
            shear.y_axis.x = -0.2;
            shear.w_axis.x = y * 0.2;
            unsafe {
                macroquad::window::get_internal_gl()
                    .quad_gl
                    .push_model_matrix(shear);
            }
        }
        self.chat_runs(text, size, kind.bold(), |s, dx| {
            self.text(s, x + dx, y, size, color, kind.bold())
        });
        if kind.italic() {
            unsafe {
                macroquad::window::get_internal_gl()
                    .quad_gl
                    .pop_model_matrix();
            }
        }
    }

    pub fn emoji(&self, text: &str, x: f32, y: f32, size: f32, color: Color) -> f32 {
        self.draw_runs(text, x, y, size, color, &self.regular)
    }

    pub fn svg_icon(&self, index: usize, center_x: f32, center_y: f32, size: f32, color: Color) {
        self.draw_texture_tinted(
            &self.settings_icons[index],
            center_x - size / 2.0,
            center_y - size / 2.0,
            size,
            size,
            color,
        );
    }

    pub(super) fn panda_face(&self, cx: f32, cy: f32, height: f32, opacity: f32) {
        let face = self.panda_face.get_or_init(|| {
            let t = Texture2D::from_file_with_format(
                include_bytes!("../../images/emoji-panda.png"),
                Some(ImageFormat::Png),
            );
            t.set_filter(FilterMode::Linear);
            t
        });
        let w = height * face.width() / face.height();
        self.draw_texture_tinted(
            face,
            cx - w / 2.,
            cy - height / 2.,
            w,
            height,
            Color::new(1., 1., 1., opacity),
        );
    }

    pub fn discord(&self, center_x: f32, center_y: f32, size: f32, color: Color) {
        self.draw_texture_tinted(
            &self.discord,
            center_x - size / 2.0,
            center_y - size / 2.0,
            size,
            size,
            color,
        );
    }

    pub fn puzzle(&self, center_x: f32, center_y: f32, size: f32, color: Color) {
        self.draw_texture_tinted(
            &self.puzzle,
            center_x - size / 2.0,
            center_y - size / 2.0,
            size,
            size,
            color,
        );
    }

    fn draw_texture_tinted(
        &self,
        texture: &Texture2D,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        color: Color,
    ) {
        draw_texture_ex(
            texture,
            x,
            y,
            color,
            DrawTextureParams {
                dest_size: Some(vec2(width, height)),
                ..Default::default()
            },
        );
    }

    pub fn draw_texture_round4(
        &self,
        texture: &Texture2D,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radii: [f32; 4],
        source: Option<Rect>,
        tint: Color,
    ) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let max = (w / 2.0).min(h / 2.0);
        let r = radii.map(|value| value.clamp(0.0, max));
        if r == [0.; 4] {
            draw_texture_ex(
                texture,
                x,
                y,
                tint,
                DrawTextureParams {
                    dest_size: Some(vec2(w, h)),
                    source,
                    ..Default::default()
                },
            );
            return;
        }
        let points = rounded_outline(x, y, w, h, r);
        let (tw, th) = (texture.width(), texture.height());
        let src = source.unwrap_or_else(|| Rect::new(0.0, 0.0, tw, th));
        let uv = |point: Vec2| {
            vec2(
                (src.x + ((point.x - x) / w).clamp(0.0, 1.0) * src.w) / tw,
                (src.y + ((point.y - y) / h).clamp(0.0, 1.0) * src.h) / th,
            )
        };
        let mut mesh = self.shape_mesh();
        mesh.texture = Some(texture.clone());
        let center = vec2(x + w / 2.0, y + h / 2.0);
        mesh.vertices.push(Vertex {
            position: vec3(center.x, center.y, 0.0),
            uv: uv(center),
            color: color_bytes(tint),
            normal: vec4(0.0, 0.0, 0.0, 0.0),
        });
        for point in &points {
            mesh.vertices.push(Vertex {
                position: vec3(point.x, point.y, 0.0),
                uv: uv(*point),
                color: color_bytes(tint),
                normal: vec4(0.0, 0.0, 0.0, 0.0),
            });
        }
        for index in 0..points.len() {
            let a = (index + 1) as u16;
            let b = ((index + 1) % points.len() + 1) as u16;
            mesh.indices.extend_from_slice(&[0, a, b]);
        }
        draw_mesh(&mesh);
        mesh.texture = None;
    }

    pub fn text_centered(
        &self,
        text: &str,
        center_x: f32,
        y: f32,
        size: f32,
        color: Color,
        bold: bool,
    ) -> f32 {
        let width = self.width(text, size, bold);
        self.text(text, center_x - width / 2.0, y, size, color, bold);
        width
    }

    pub(crate) fn disc_avatar(&self, text: &str, cx: f32, cy: f32, size: f32, color: Color) {
        self.with_font(700, |font| {
            let mut width = 0.;
            let (mut top, mut bottom) = (f32::INFINITY, f32::NEG_INFINITY);
            self.visit_runs(text, font, |run| {
                let (w, t, h) = match run {
                    Run::Text(s, font) => {
                        let s = visible_emoji_text(s);
                        if s.is_empty() {
                            return;
                        }
                        let d = self.measure_run(&s, font, size);
                        (d.width, -d.offset_y, d.height)
                    }
                    Run::ColorEmoji(_) | Run::FlagEmoji(_) => (size, -size * ASCENT, size),
                };
                width += w;
                if h > 0. {
                    top = top.min(t);
                    bottom = bottom.max(t + h);
                }
            });
            if top.is_finite() && bottom.is_finite() {
                self.draw_runs(
                    text,
                    cx - width * 0.5,
                    cy - (top + bottom) * 0.5,
                    size,
                    color,
                    font,
                );
            }
        });
    }

    pub fn icon(&self, glyph: char, x: f32, baseline_y: f32, size: f32, color: Color) -> f32 {
        let mut buffer = [0u8; 4];
        let text = glyph.encode_utf8(&mut buffer);
        let width = self.icon_width(glyph, size);
        self.fontello.draw(
            text,
            x + (size - width) / 2.0,
            baseline_y,
            size.round().max(1.) as u16,
            color,
        );
        size
    }

    pub fn icon_centered(
        &self,
        glyph: char,
        center_x: f32,
        baseline_y: f32,
        size: f32,
        color: Color,
    ) {
        let mut buffer = [0u8; 4];
        let text = glyph.encode_utf8(&mut buffer);
        let width = self.icon_width(glyph, size);
        self.fontello.draw(
            text,
            center_x - width / 2.0,
            baseline_y,
            size.round().max(1.) as u16,
            color,
        );
    }

    pub fn truncate(&self, text: &str, max_width: f32, size: f32, bold: bool) -> String {
        self.truncate_ref(text, max_width, size, bold).into_owned()
    }

    pub fn truncate_ref<'a>(
        &self,
        text: &'a str,
        max_width: f32,
        size: f32,
        bold: bool,
    ) -> std::borrow::Cow<'a, str> {
        if self.width(text, size, bold) <= max_width {
            return text.into();
        }
        let ellipsis = "\u{2026}";
        let ellipsis_width = self.width(ellipsis, size, bold);
        let mut out = String::new();
        let mut used = 0.0;
        for ch in text.chars() {
            let mut buf = [0u8; 4];
            let w = self.width(ch.encode_utf8(&mut buf), size, bold);
            if used + w + ellipsis_width > max_width {
                break;
            }
            out.push(ch);
            used += w;
        }
        out.push_str(ellipsis);
        out.into()
    }

    pub fn background(&self) {
        if super::wallpaper::draw(&mut self.wallpapers.borrow_mut(), get_time()) {
            return;
        }
        let p = super::theme::get();
        self.fill_vgrad3(
            0.0,
            0.0,
            layout_width(),
            layout_height(),
            p.BODY_A,
            p.BODY_B,
            p.BODY_C,
        );
    }

    pub fn header_gradient(&self, height: f32) {
        let p = super::theme::get();
        if super::glass::enabled() {
            // Bleeds past the window so only the bottom edge shows a rim.
            self.glass_round(
                -4.0,
                -4.0,
                layout_width() + 8.0,
                height + 4.0,
                0.0,
                p.HEAD_A,
                p.with_alpha(p.TEXT_HEAD, 0.10),
            );
        } else {
            self.fill_hgrad(
                0.0,
                0.0,
                layout_width(),
                height,
                p.HEAD_A,
                lerp_color(p.HEAD_A, p.HEAD_B, 0.30),
            );
        }
    }

    pub fn fill_vgrad(&self, x: f32, y: f32, w: f32, h: f32, top: Color, bottom: Color) {
        self.fill_vgrad3(x, y, w, h, top, lerp_color(top, bottom, 0.5), bottom);
    }

    pub fn fill_vgrad3(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        top: Color,
        mid: Color,
        bottom: Color,
    ) {
        self.fill_vgrad3_pos(x, y, w, h, top, mid, bottom, 0.55);
    }

    pub fn fill_vgrad3_pos(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        top: Color,
        mid: Color,
        bottom: Color,
        mid_pos: f32,
    ) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let mid_y = y + h * mid_pos.clamp(0.0, 1.0);
        let colors = [(y, top), (mid_y, mid), (y + h, bottom)];
        let mut mesh = self.shape_mesh();

        for (cx, cy) in [
            (x, y),
            (x + w, y),
            (x + w, mid_y),
            (x, mid_y),
            (x, mid_y),
            (x + w, mid_y),
            (x + w, y + h),
            (x, y + h),
        ] {
            mesh.vertices.push(Vertex {
                position: vec3(cx, cy, 0.0),
                uv: Vec2::ZERO,
                color: gradient_color(&colors, cy),
                normal: vec4(0.0, 0.0, 0.0, 0.0),
            });
        }
        mesh.indices
            .extend_from_slice(&[0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7]);
        draw_mesh(&mesh);
    }

    pub fn fill_hgrad(&self, x: f32, y: f32, w: f32, h: f32, left: Color, right: Color) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let mut mesh = self.shape_mesh();
        mesh.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
        for (cx, cy, color) in [
            (x, y, left),
            (x + w, y, right),
            (x + w, y + h, right),
            (x, y + h, left),
        ] {
            mesh.vertices.push(Vertex {
                position: vec3(cx, cy, 0.0),
                uv: Vec2::ZERO,
                color: color_bytes(color),
                normal: vec4(0.0, 0.0, 0.0, 0.0),
            });
        }
        draw_mesh(&mesh);
    }

    pub fn fill_linear_grad(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        angle_deg: f32,
        start: Color,
        end: Color,
    ) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let (dx, dy, half) = gradient_axis(w, h, angle_deg);
        let mut mesh = self.shape_mesh();
        mesh.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
        for (cx, cy) in [(x, y), (x + w, y), (x + w, y + h), (x, y + h)] {
            mesh.vertices.push(Vertex {
                position: vec3(cx, cy, 0.0),
                uv: Vec2::ZERO,
                color: color_bytes(lerp_color(
                    start,
                    end,
                    gradient_t(cx, cy, x, y, w, h, dx, dy, half),
                )),
                normal: vec4(0.0, 0.0, 0.0, 0.0),
            });
        }
        draw_mesh(&mesh);
    }

    pub fn fill_linear_grad_round(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        angle_deg: f32,
        start: Color,
        end: Color,
    ) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let max = (w / 2.0).min(h / 2.0);
        let r = radius.clamp(0.0, max);
        if r <= 0.5 {
            self.fill_linear_grad(x, y, w, h, angle_deg, start, end);
            return;
        }
        if self.frost_surface(x, y, w, h, r, start) {
            return;
        }
        let (start, end) = (Self::frost_color(w, h, start), Self::frost_color(w, h, end));
        let (dx, dy, half) = gradient_axis(w, h, angle_deg);
        let points = rounded_outline(x, y, w, h, [r; 4]);
        let mut mesh = self.shape_mesh();
        let cx = x + w / 2.0;
        let cy = y + h / 2.0;
        mesh.vertices.push(Vertex {
            position: vec3(cx, cy, 0.0),
            uv: Vec2::ZERO,
            color: color_bytes(lerp_color(
                start,
                end,
                gradient_t(cx, cy, x, y, w, h, dx, dy, half),
            )),
            normal: vec4(0.0, 0.0, 0.0, 0.0),
        });
        for point in &points {
            mesh.vertices.push(Vertex {
                position: vec3(point.x, point.y, 0.0),
                uv: Vec2::ZERO,
                color: color_bytes(lerp_color(
                    start,
                    end,
                    gradient_t(point.x, point.y, x, y, w, h, dx, dy, half),
                )),
                normal: vec4(0.0, 0.0, 0.0, 0.0),
            });
        }
        for index in 0..points.len() {
            let a = (index + 1) as u16;
            let b = ((index + 1) % points.len() + 1) as u16;
            mesh.indices.extend_from_slice(&[0, a, b]);
        }
        draw_mesh(&mesh);
        drop(mesh);
        self.glass_rim(x, y, w, h, r);
    }

    pub fn fill_vgrad_round(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        top: Color,
        bottom: Color,
    ) {
        self.fill_vgrad_round4(x, y, w, h, [radius; 4], top, bottom);
    }

    pub fn fill_vgrad_round4(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radii: [f32; 4],
        top: Color,
        bottom: Color,
    ) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let max = (w / 2.0).min(h / 2.0);
        let r = radii.map(|value| value.clamp(0.0, max));
        if r.iter().all(|value| *value <= 0.5) {
            self.fill_vgrad(x, y, w, h, top, bottom);
            return;
        }
        if self.frost_surface(x, y, w, h, r[0], top) {
            return;
        }
        let (top, bottom) = (Self::frost_color(w, h, top), Self::frost_color(w, h, bottom));
        let points = rounded_outline(x, y, w, h, r);
        let mut mesh = self.shape_mesh();
        let center_y = y + h / 2.0;
        mesh.vertices.push(Vertex {
            position: vec3(x + w / 2.0, center_y, 0.0),
            uv: Vec2::ZERO,
            color: color_bytes(lerp_color(
                top,
                bottom,
                ((center_y - y) / h).clamp(0.0, 1.0),
            )),
            normal: vec4(0.0, 0.0, 0.0, 0.0),
        });
        for point in &points {
            let t = ((point.y - y) / h).clamp(0.0, 1.0);
            mesh.vertices.push(Vertex {
                position: vec3(point.x, point.y, 0.0),
                uv: Vec2::ZERO,
                color: color_bytes(lerp_color(top, bottom, t)),
                normal: vec4(0.0, 0.0, 0.0, 0.0),
            });
        }
        for index in 0..points.len() {
            let a = (index + 1) as u16;
            let b = ((index + 1) % points.len() + 1) as u16;
            mesh.indices.extend_from_slice(&[0, a, b]);
        }
        draw_mesh(&mesh);
        drop(mesh);
        self.glass_rim(x, y, w, h, r[0]);
    }

    pub fn flag(&self, code: &str, x: f32, y: f32) {
        let (ox, oy) = super::flags::offset(code);
        draw_texture_ex(
            &self.flags,
            x,
            y,
            WHITE,
            DrawTextureParams {
                source: Some(Rect::new(-ox, -oy, 16.0, 11.0)),
                dest_size: Some(vec2(16.0, 11.0)),
                ..Default::default()
            },
        );
    }

    pub fn fill_rect(&self, x: f32, y: f32, w: f32, h: f32, color: Color) {
        draw_rectangle(x, y, w, h, color);
    }

    pub fn fill_round(&self, x: f32, y: f32, w: f32, h: f32, radius: f32, color: Color) {
        self.fill_round4(x, y, w, h, [radius; 4], color);
    }

    pub fn glass_round(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        tint: Color,
        border: Color,
    ) {
        if super::glass::draw(x, y, w, h, radius, tint) {
            self.fill_hgrad(
                x + radius,
                y + 1.0,
                (w - radius * 2.0).max(0.0),
                1.0,
                Color::new(1.0, 1.0, 1.0, 0.22),
                Color::new(1.0, 1.0, 1.0, 0.02),
            );
            self.stroke_round(x, y, w, h, radius, 1.0, border);
        } else {
            self.fill_round(x, y, w, h, radius, tint);
            self.stroke_round(x, y, w, h, radius, 1.0, border);
        }
    }

    pub fn glass_card(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        tint: Color,
        border: Color,
    ) {
        self.fill_round(x, y, w, h, radius, tint);
        self.stroke_round(x, y, w, h, radius, 1.0, border);
    }

    fn frosts(w: f32, h: f32) -> bool {
        super::glass::enabled() && w >= 44.0 && h >= 24.0
    }

    fn frost_surface(&self, x: f32, y: f32, w: f32, h: f32, radius: f32, color: Color) -> bool {
        if !Self::frosts(w, h) || w < 120.0 || h < 90.0 || color.a < 0.6 {
            return false;
        }
        if !super::glass::draw(x, y, w, h, radius, color) {
            return false;
        }
        self.glass_rim(x, y, w, h, radius);
        true
    }

    fn frost_color(w: f32, h: f32, color: Color) -> Color {
        if Self::frosts(w, h) && color.a >= 0.6 {
            Color::new(color.r, color.g, color.b, color.a * 0.62)
        } else {
            color
        }
    }

    fn glass_rim(&self, x: f32, y: f32, w: f32, h: f32, radius: f32) {
        if !Self::frosts(w, h) {
            return;
        }
        let light = |a: f32| Color::new(1.0, 1.0, 1.0, a);
        self.stroke_round(x, y, w, h, radius, 1.0, light(0.11));
        let inset = radius.min(w / 2.0);
        let half = (w / 2.0 - inset).max(0.0);
        self.fill_hgrad(x + inset, y + 1.0, half, 1.0, light(0.0), light(0.34));
        self.fill_hgrad(x + inset + half, y + 1.0, half, 1.0, light(0.34), light(0.0));
    }

    pub fn fill_round4(&self, x: f32, y: f32, w: f32, h: f32, radii: [f32; 4], color: Color) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let max = (w / 2.0).min(h / 2.0);
        let r = radii.map(|value| value.clamp(0.0, max));
        if r.iter().all(|value| *value <= 0.5) {
            draw_rectangle(x, y, w, h, color);
            return;
        }
        if self.frost_surface(x, y, w, h, r[0], color) {
            return;
        }
        let rim = color.a >= 0.02;
        let color = Self::frost_color(w, h, color);
        let f = (0.5 / layout_scale().max(0.5)).min(max);
        let inner = inset_outline(x, y, w, h, r, f);
        let center = vec2(x + w / 2.0, y + h / 2.0);
        let mut m = self.shape_mesh();
        let vertex = |p: Vec2| Vertex::new(p.x, p.y, 0., 0., 0., color);
        m.vertices.push(vertex(center));
        m.vertices.extend(inner.into_iter().map(vertex));
        for i in 0..inner.len() {
            m.indices
                .extend_from_slice(&[0, (1 + i) as u16, (1 + (i + 1) % inner.len()) as u16]);
        }
        let outer = inset_outline(x, y, w, h, r, -f);
        append_ring(&mut m, &inner, color, &outer, transparent(color));
        draw_mesh(&m);
        drop(m);
        if rim {
            self.glass_rim(x, y, w, h, r[0]);
        }
    }

    pub fn stroke_round(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        width: f32,
        color: Color,
    ) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let max = (w / 2.0).min(h / 2.0);
        let r = [radius.clamp(0.0, max); 4];
        let f = 0.5 / layout_scale().max(0.5);
        let width = width.min(max).max(f * 2.0);
        let clear = transparent(color);
        let a = inset_outline(x, y, w, h, r, -f);
        let b = inset_outline(x, y, w, h, r, f);
        let c = inset_outline(x, y, w, h, r, width - f);
        let d = inset_outline(x, y, w, h, r, width + f);
        let mut m = self.shape_mesh();
        append_ring(&mut m, &a, clear, &b, color);
        append_ring(&mut m, &b, color, &c, color);
        append_ring(&mut m, &c, color, &d, clear);
        draw_mesh(&m);
    }

    pub fn fill_round_stops(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        stops: &[(f32, Color)],
    ) {
        if w <= 0.0 || h <= 0.0 || stops.is_empty() {
            return;
        }
        let r = radius.clamp(0.0, (w / 2.0).min(h / 2.0));

        let mut rows = self.gradient_rows.borrow_mut();
        rows.clear();
        rows.extend([y, y + h]);
        for i in 0..=12 {
            let dy = r * (1.0 - (FRAC_PI_2 * i as f32 / 12.0).cos());
            rows.push(y + dy);
            rows.push(y + h - dy);
        }
        rows.extend(
            stops
                .iter()
                .map(|(stop, _)| (y + h * *stop).clamp(y, y + h)),
        );
        rows.sort_by(|a, b| a.total_cmp(b));
        let mut mesh = self.shape_mesh();
        for (index, row) in rows.iter().enumerate() {
            let edge = (row - y).min(y + h - row).max(0.0);
            let inset = if edge < r {
                r - (r * r - (r - edge) * (r - edge)).max(0.0).sqrt()
            } else {
                0.0
            };
            let color = gradient_color_relative(stops, *row, y, h);
            for cx in [x + inset, x + w - inset] {
                mesh.vertices.push(Vertex {
                    position: vec3(cx, *row, 0.0),
                    uv: Vec2::ZERO,
                    color,
                    normal: vec4(0.0, 0.0, 0.0, 0.0),
                });
            }
            if index > 0 {
                let base = (index as u16 - 1) * 2;
                mesh.indices.extend_from_slice(&[
                    base,
                    base + 1,
                    base + 3,
                    base,
                    base + 3,
                    base + 2,
                ]);
            }
        }
        draw_mesh(&mesh);
    }

    pub fn soft_shadow(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        blur: f32,
        offset_y: f32,
        color: Color,
    ) {
        if w <= 0.0 || h <= 0.0 || blur <= 0.0 {
            return;
        }
        let r = [radius.clamp(0.0, (w / 2.0).min(h / 2.0)); 4];
        let offset = offset_y.clamp(0.0, blur * 0.6);
        let inner = inset_outline(x, y, w, h, r, 0.0);
        let shifted = |d: f32| {
            inset_outline(x, y, w, h, r, -d).map(|point| point + vec2(0.0, offset * d / blur))
        };

        let middle = shifted(blur * 0.4);
        let outer = shifted(blur);
        let half = Color::new(color.r, color.g, color.b, color.a * 0.35);
        let mut m = self.shape_mesh();
        append_ring(&mut m, &inner, color, &middle, half);
        append_ring(&mut m, &middle, half, &outer, transparent(color));
        draw_mesh(&m);
    }

    pub fn shadow_rect(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        offset_y: f32,
        color: Color,
    ) {
        let blur = (h * 0.12).clamp(8.0, 32.0);
        let tone = Color::new(color.r, color.g, color.b, color.a * 0.30);
        self.soft_shadow(x, y, w, h, radius, blur, offset_y * 2.0, tone);
    }

    pub fn caret(&self, x: f32, y: f32, h: f32, color: Color) {
        if (get_time() * 2.0) as u64 % 2 == 0 {
            self.fill_rect(x, y, 1.5, h, color);
        }
    }

    pub fn line(&self, x0: f32, y0: f32, x1: f32, y1: f32, width: f32, color: Color) {
        draw_line(x0, y0, x1, y1, width, color);
    }

    pub fn fill_triangle(&self, a: (f32, f32), b: (f32, f32), c: (f32, f32), color: Color) {
        draw_triangle(vec2(a.0, a.1), vec2(b.0, b.1), vec2(c.0, c.1), color);
    }

    pub fn clip(&self, rect: Rect) {
        let scale = layout_scale();
        unsafe {
            let gl = macroquad::window::get_internal_gl();
            gl.quad_gl.scissor(Some((
                (rect.x * scale).round() as i32,
                (rect.y * scale).round() as i32,
                (rect.w * scale).round() as i32,
                (rect.h * scale).round() as i32,
            )));
        }
    }

    pub fn unclip(&self) {
        unsafe {
            macroquad::window::get_internal_gl().quad_gl.scissor(None);
        }
    }
}

fn gradient_axis(w: f32, h: f32, angle_deg: f32) -> (f32, f32, f32) {
    let angle = angle_deg.to_radians();
    let dx = angle.sin();
    let dy = -angle.cos();
    let half = (w * dx.abs() + h * dy.abs()) * 0.5;
    if half <= f32::EPSILON {
        (0.0, 1.0, (h * 0.5).max(f32::EPSILON))
    } else {
        (dx, dy, half)
    }
}

fn gradient_t(
    px: f32,
    py: f32,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    dx: f32,
    dy: f32,
    half: f32,
) -> f32 {
    let projection = (px - (x + w * 0.5)) * dx + (py - (y + h * 0.5)) * dy;
    ((projection / half + 1.0) * 0.5).clamp(0.0, 1.0)
}

fn lerp_color(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    Color::new(
        a.r + (b.r - a.r) * t,
        a.g + (b.g - a.g) * t,
        a.b + (b.b - a.b) * t,
        a.a + (b.a - a.a) * t,
    )
}

fn color_bytes(color: Color) -> [u8; 4] {
    [
        (color.r.clamp(0.0, 1.0) * 255.0) as u8,
        (color.g.clamp(0.0, 1.0) * 255.0) as u8,
        (color.b.clamp(0.0, 1.0) * 255.0) as u8,
        (color.a.clamp(0.0, 1.0) * 255.0) as u8,
    ]
}

fn gradient_color(stops: &[(f32, Color)], y: f32) -> [u8; 4] {
    let first = stops[0];
    if y <= first.0 {
        return color_bytes(first.1);
    }
    for pair in stops.windows(2) {
        let (y0, c0) = pair[0];
        let (y1, c1) = pair[1];
        if y <= y1 {
            let t = if y1 > y0 { (y - y0) / (y1 - y0) } else { 0.0 };
            return color_bytes(lerp_color(c0, c1, t));
        }
    }
    color_bytes(stops[stops.len() - 1].1)
}

fn gradient_color_relative(
    stops: &[(f32, Color)],
    y: f32,
    top: f32,
    height: f32,
) -> [u8; 4] {
    let first = stops[0];
    if y <= top + height * first.0 {
        return color_bytes(first.1);
    }
    for pair in stops.windows(2) {
        let (start, start_color) = pair[0];
        let (end, end_color) = pair[1];
        let (start_y, end_y) = (top + height * start, top + height * end);
        if y <= end_y {
            let t = if end_y > start_y {
                (y - start_y) / (end_y - start_y)
            } else {
                0.0
            };
            return color_bytes(lerp_color(start_color, end_color, t));
        }
    }
    color_bytes(stops[stops.len() - 1].1)
}

const CORNER_POINTS: usize = 13;
type Outline = [Vec2; 4 * CORNER_POINTS];
fn rounded_outline(x: f32, y: f32, w: f32, h: f32, r: [f32; 4]) -> Outline {
    static UNIT: std::sync::OnceLock<Outline> = std::sync::OnceLock::new();
    let unit = UNIT.get_or_init(|| {
        std::array::from_fn(|n| {
            let start = [PI, PI + FRAC_PI_2, 0., FRAC_PI_2][n / CORNER_POINTS];
            let angle = start + FRAC_PI_2 * (n % CORNER_POINTS) as f32 / (CORNER_POINTS - 1) as f32;
            vec2(angle.cos(), angle.sin())
        })
    });
    let [tl, tr, br, bl] = r;
    let centers = [
        vec2(x + tl, y + tl),
        vec2(x + w - tr, y + tr),
        vec2(x + w - br, y + h - br),
        vec2(x + bl, y + h - bl),
    ];
    std::array::from_fn(|n| {
        let i = n / CORNER_POINTS;
        centers[i] + unit[n] * r[i]
    })
}

fn transparent(color: Color) -> Color {
    Color::new(color.r, color.g, color.b, 0.0)
}

fn inset_outline(x: f32, y: f32, w: f32, h: f32, r: [f32; 4], d: f32) -> Outline {
    rounded_outline(
        x + d,
        y + d,
        (w - d * 2.0).max(0.0),
        (h - d * 2.0).max(0.0),
        r.map(|value| (value - d).max(0.0)),
    )
}

fn append_ring(mesh: &mut Mesh, a: &Outline, color_a: Color, b: &Outline, color_b: Color) {
    let count = a.len();
    let base = mesh.vertices.len() as u16;
    for index in 0..count {
        for (point, color) in [(a[index], color_a), (b[index], color_b)] {
            mesh.vertices.push(Vertex {
                position: vec3(point.x, point.y, 0.0),
                uv: Vec2::ZERO,
                color: color_bytes(color),
                normal: vec4(0.0, 0.0, 0.0, 0.0),
            });
        }
        let i = base + (index * 2) as u16;
        let j = base + (((index + 1) % count) * 2) as u16;
        mesh.indices
            .extend_from_slice(&[i, i + 1, j + 1, i, j + 1, j]);
    }
}
