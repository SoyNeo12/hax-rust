use macroquad::prelude::*;
use std::{cell::RefCell, collections::HashMap, rc::Rc};

const SIDE: u16 = 256;
const PAD: u16 = 2;
struct Page {
    tex: Texture2D,
    size: (u16, u16),
    x: u32,
    y: u32,
    row: u32,
}
impl Page {
    fn new(w: u16, h: u16) -> Self {
        let size = (SIDE.max(w + 2 * PAD), SIDE.max(h + 2 * PAD));
        let tex = Texture2D::from_rgba8(
            size.0,
            size.1,
            &vec![0; usize::from(size.0) * usize::from(size.1) * 4],
        );
        Self {
            tex,
            size,
            x: PAD.into(),
            y: PAD.into(),
            row: 0,
        }
    }
    fn reserve(&mut self, w: u16, h: u16) -> Option<(u16, u16)> {
        let (w, h, pad) = (u32::from(w), u32::from(h), u32::from(PAD));
        let (width, height) = (u32::from(self.size.0), u32::from(self.size.1));
        let (mut x, mut y, mut row) = (self.x, self.y, self.row);
        if x + w + pad > width {
            x = pad;
            y += row + 2 * pad;
            row = 0;
        }
        if x + w + pad > width || y + h + pad > height {
            return None;
        }
        self.x = x + w + 2 * pad;
        self.y = y;
        self.row = row.max(h);
        Some((x as u16, y as u16))
    }
}

#[derive(Clone, Copy)]
struct Glyph {
    advance: f32,
    dx: f32,
    dy: f32,
    rect: Rect,
    page: Option<usize>,
}
#[derive(Default)]
struct Cache {
    entries: HashMap<(u16, u16), Glyph>,
    pages: Vec<Page>,
}
impl Cache {

    const MAX_PAGES: usize = 8;

    const MAX_ENTRIES: usize = 4_096;

    fn glyph(&mut self, face: &fontdue::Font, id: u16, px: u16) -> Glyph {
        let key = (id, px);
        if let Some(glyph) = self.entries.get(&key) {
            return *glyph;
        }
        let (m, coverage) = face.rasterize_indexed(id, f32::from(px));
        let mut glyph = Glyph {
            advance: m.advance_width,
            dx: m.xmin as f32,
            dy: m.ymin as f32,
            rect: Rect::new(0., 0., m.width as f32, m.height as f32),
            page: None,
        };
        if m.width == 0 || m.height == 0 {
            if self.entries.len() < Self::MAX_ENTRIES {
                self.entries.insert(key, glyph);
            }
            return glyph;
        }

        let max = usize::from(u16::MAX - 2 * PAD);
        if m.width > max || m.height > max {
            if self.entries.len() < Self::MAX_ENTRIES {
                self.entries.insert(key, glyph);
            }
            return glyph;
        }

        if self.entries.len() >= Self::MAX_ENTRIES {
            return glyph;
        }
        if self.pages.len() >= Self::MAX_PAGES {
            self.entries.insert(key, glyph);
            return glyph;
        }
        let (w, h) = (m.width as u16, m.height as u16);
        let pos = self
            .pages
            .last_mut()
            .and_then(|p| p.reserve(w, h))
            .unwrap_or_else(|| {
                let mut page = Page::new(w, h);
                let pos = page.reserve(w, h).expect("new page fits the glyph");
                self.pages.push(page);
                pos
            });
        let page = self.pages.len() - 1;
        let image = Image {
            width: w,
            height: h,
            bytes: coverage.iter().flat_map(|&a| [255, 255, 255, a]).collect(),
        };
        self.pages[page].tex.update_part(
            &image,
            i32::from(pos.0),
            i32::from(pos.1),
            i32::from(w),
            i32::from(h),
        );
        glyph.rect.x = f32::from(pos.0);
        glyph.rect.y = f32::from(pos.1);
        glyph.page = Some(page);
        self.entries.insert(key, glyph);
        glyph
    }
}

struct Face {
    font: fontdue::Font,
    cache: RefCell<Cache>,
}
#[derive(Clone)]
pub struct Font(Rc<Face>);
impl Font {
    pub(super) fn load(bytes: &[u8]) -> Result<Self, &'static str> {
        Ok(Self(Rc::new(Face {
            font: fontdue::Font::from_bytes(bytes, Default::default())?,
            cache: Default::default(),
        })))
    }
    pub(super) fn measure(&self, text: &str, size: u16) -> TextDimensions {
        self.run(text, size, None)
    }
    pub(super) fn has(&self, c: char) -> bool {
        self.0.font.lookup_glyph_index(c) != 0
    }
    pub(super) fn cache_id(&self) -> usize {
        Rc::as_ptr(&self.0) as usize
    }
    pub(super) fn draw(&self, text: &str, x: f32, y: f32, size: u16, color: Color) -> f32 {
        self.run(text, size, Some((x, y, color))).width
    }
    fn run(&self, text: &str, size: u16, draw: Option<(f32, f32, Color)>) -> TextDimensions {
        if text.is_empty() {
            return TextDimensions::default();
        }
        let dpi = screen_dpi_scale();
        let px = (f32::from(size) * dpi).ceil() as u16;
        let mut cache = self.0.cache.borrow_mut();
        let mut advance = 0.;
        let mut low = f32::MAX;
        let mut high = f32::MIN;
        let mut prev = None;
        for ch in text.chars() {
            let id = self.0.font.lookup_glyph_index(ch);
            let g = cache.glyph(&self.0.font, id, px);
            low = low.min(g.dy);
            high = high.max(g.dy + g.rect.h);
            if let Some((x, y, color)) = draw {

                let kern = prev
                    .and_then(|l| self.0.font.horizontal_kern_indexed(l, id, f32::from(px)))
                    .unwrap_or(0.);
                if let Some(page) = g.page {
                    let dest = vec2(
                        (g.dx + advance) / dpi + x + kern / dpi,
                        (-g.rect.h - g.dy) / dpi + y,
                    );
                    draw_texture_ex(
                        &cache.pages[page].tex,
                        dest.x,
                        dest.y,
                        color,
                        DrawTextureParams {
                            source: Some(g.rect),
                            dest_size: Some(vec2(g.rect.w / dpi, g.rect.h / dpi)),
                            pivot: Some(dest),
                            ..Default::default()
                        },
                    );
                }
                advance += g.advance + kern;
                prev = Some(id);
            } else {
                advance += g.advance;
            }
        }
        TextDimensions {
            width: advance / dpi,
            height: (high - low) / dpi,
            offset_y: high / dpi,
        }
    }
}
