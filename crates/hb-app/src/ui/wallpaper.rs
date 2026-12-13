use image::codecs::gif::GifDecoder;
use image::AnimationDecoder;
use macroquad::prelude::*;
use std::io::Cursor;

use super::paint::{layout_height, layout_width};
use std::sync::{OnceLock, RwLock};

static DATA: [&[u8]; 7] = [
    include_bytes!("../../images/wallpapers/wallpaper-1.gif"),
    include_bytes!("../../images/wallpapers/wallpaper-2.gif"),
    include_bytes!("../../images/wallpapers/wallpaper-3.gif"),
    include_bytes!("../../images/wallpapers/wallpaper-4.gif"),
    include_bytes!("../../images/wallpapers/wallpaper-5.gif"),
    include_bytes!("../../images/wallpapers/wallpaper-6.gif"),
    include_bytes!("../../images/wallpapers/wallpaper-7.gif"),
];

pub const COUNT: usize = DATA.len();

const PREVIEWS: [&[u8]; COUNT] = [
    include_bytes!("../../images/wallpapers/previews/wallpaper-1.gif"),
    include_bytes!("../../images/wallpapers/previews/wallpaper-2.gif"),
    include_bytes!("../../images/wallpapers/previews/wallpaper-3.gif"),
    include_bytes!("../../images/wallpapers/previews/wallpaper-4.gif"),
    include_bytes!("../../images/wallpapers/previews/wallpaper-5.gif"),
    include_bytes!("../../images/wallpapers/previews/wallpaper-6.gif"),
    include_bytes!("../../images/wallpapers/previews/wallpaper-7.gif"),
];

fn frames(bytes: &'static [u8]) -> Option<image::Frames<'static>> {
    Some(GifDecoder::new(Cursor::new(bytes)).ok()?.into_frames())
}

fn delay(frame: &image::Frame) -> f64 {
    let (num, den) = frame.delay().numer_denom_ms();
    (num as f64 / den.max(1) as f64 / 1000.0).max(0.01)
}

struct Player {
    stream: image::Frames<'static>,
    texture: Texture2D,
    deadline: f64,
    used: bool,
}

impl Player {
    fn start(bytes: &'static [u8], now: f64) -> Option<Self> {
        let mut stream = frames(bytes)?;
        let first = stream.next()?.ok()?;
        let deadline = now + delay(&first);
        let pixels = first.into_buffer();
        let texture = Texture2D::from_rgba8(pixels.width() as u16, pixels.height() as u16, &pixels);
        texture.set_filter(FilterMode::Linear);
        Some(Self {
            stream,
            texture,
            deadline,
            used: true,
        })
    }

    fn sample(&mut self, bytes: &'static [u8], now: f64) -> Option<&Texture2D> {
        self.used = true;
        if !super::anim::reduced() && now >= self.deadline {
            let frame = match self.stream.next() {
                Some(frame) => frame.ok()?,
                None => {
                    self.stream = frames(bytes)?;
                    self.stream.next()?.ok()?
                }
            };

            let duration = delay(&frame);
            self.deadline = (self.deadline + duration).max(now + duration * 0.25);
            let pixels = frame.into_buffer();
            self.texture
                .update_from_bytes(pixels.width(), pixels.height(), &pixels);
        }
        Some(&self.texture)
    }
}

#[derive(Default)]
pub(super) struct Playback {
    main: Option<(usize, Player)>,
    previews: [Option<Player>; COUNT],
}

impl Playback {
    pub fn preview(&mut self, index: usize, now: f64) -> Option<Texture2D> {
        let bytes = *PREVIEWS.get(index)?;
        let slot = &mut self.previews[index];
        if slot.is_none() {
            *slot = Player::start(bytes, now);
        }
        slot.as_mut()?.sample(bytes, now).cloned()
    }

    fn current(&mut self, index: usize, now: f64) -> Option<&Texture2D> {
        let bytes = *DATA.get(index)?;
        if self.main.as_ref().map(|(i, _)| *i) != Some(index) {
            self.main = Player::start(bytes, now).map(|p| (index, p));
        }
        self.main.as_mut()?.1.sample(bytes, now)
    }

    pub fn finish_frame(&mut self) {
        for slot in &mut self.previews {
            if let Some(p) = slot {
                if p.used {
                    p.used = false;
                } else {
                    *slot = None;
                }
            }
        }
        if let Some((_, p)) = &mut self.main {
            if p.used {
                p.used = false;
            } else {
                self.main = None;
            }
        }
    }
}

static ACTIVE: OnceLock<RwLock<Option<usize>>> = OnceLock::new();
fn active_lock() -> &'static RwLock<Option<usize>> {
    ACTIVE.get_or_init(|| RwLock::new(None))
}

fn save(value: Option<usize>) {
    let text = match value {
        Some(index) => index.to_string(),
        None => "off".to_string(),
    };
    let _ = std::fs::write(super::theme::config_dir().join("wallpaper"), text);
}

pub fn active() -> Option<usize> {
    *active_lock()
        .read()
        .unwrap_or_else(|error| error.into_inner())
}

pub(crate) fn active_bytes() -> Option<&'static [u8]> {
    DATA.get(active()?).copied()
}

pub(crate) fn preview_bytes(index: usize) -> Option<&'static [u8]> {
    PREVIEWS.get(index).copied()
}

pub fn load_saved() {

    let text = std::fs::read_to_string(super::theme::config_dir().join("wallpaper"))
        .unwrap_or_else(|_| "0".into());
    let selected = match text.trim() {
        "off" | "" => None,
        value => value.parse::<usize>().ok().filter(|index| *index < COUNT),
    };
    *active_lock()
        .write()
        .unwrap_or_else(|error| error.into_inner()) = selected;
}

pub fn set_active(index: Option<usize>) {
    if let Some(index) = index {
        if index >= COUNT {
            return;
        }
    }
    *active_lock()
        .write()
        .unwrap_or_else(|error| error.into_inner()) = index;
    save(index);
}

pub(super) fn draw(playback: &mut Playback, now: f64) -> bool {
    let Some(texture) = active().and_then(|i| playback.current(i, now)) else {
        return false;
    };
    let (screen_w, screen_h) = (layout_width(), layout_height());
    let scale = (screen_w / texture.width()).max(screen_h / texture.height());
    let w = texture.width() * scale;
    let h = texture.height() * scale;
    draw_texture_ex(
        texture,
        (screen_w - w) / 2.0,
        (screen_h - h) / 2.0,
        WHITE,
        DrawTextureParams {
            dest_size: Some(vec2(w, h)),
            ..Default::default()
        },
    );

    draw_rectangle(0.0, 0.0, screen_w, screen_h, super::theme::get().COVER);
    true
}

