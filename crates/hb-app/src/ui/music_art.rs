use image::imageops::FilterType;
use macroquad::prelude::{FilterMode, Texture2D};
use std::{
    cell::RefCell,
    collections::HashMap,
    io::{Cursor, Read},
    sync::mpsc::{sync_channel, Receiver, SyncSender},
    time::{Duration, Instant},
};

const TARGET: u32 = 256;
const BACKDROP: u32 = 32;
const LIMIT: usize = 32;
const IN_FLIGHT: usize = 6;
const RETRY: Duration = Duration::from_secs(60);
const MAX_BYTES: u64 = 2_000_000;

type Pixels = [image::RgbaImage; 3];
struct Worker {
    request: SyncSender<String>,
    ready: Receiver<(String, Option<Pixels>)>,
}
impl Worker {
    fn start() -> Self {
        let (request, jobs) = sync_channel::<String>(IN_FLIGHT);
        let (done, ready) = sync_channel(IN_FLIGHT);
        std::thread::spawn(move || {
            for url in jobs {
                let result = fetch(&url);
                if done.send((url, result)).is_err() {
                    break;
                }
            }
        });
        Self { request, ready }
    }
}
fn fetch(url: &str) -> Option<Pixels> {
    let body = crate::content::music::http::artwork(url).ok()?;
    let mut bytes = Vec::new();
    body.take(MAX_BYTES + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 > MAX_BYTES {
        return None;
    }
    let mut reader = image::io::Reader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::io::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);

    limits.max_alloc = Some(16 * 1024 * 1024);
    reader.limits(limits);
    let cover = reader
        .decode()
        .ok()?
        .resize_to_fill(TARGET, TARGET, FilterType::Triangle)
        .into_rgba8();
    let small = image::imageops::resize(&cover, BACKDROP, BACKDROP, FilterType::Triangle);
    let panel = glow(&small, 2.4, 1.3, 0.6);
    let full = glow(&small, 1.2, 1.4, 0.65);
    Some([cover, panel, full])
}
fn glow(
    small: &image::RgbaImage,
    sigma: f32,
    saturation: f32,
    brightness: f32,
) -> image::RgbaImage {
    let mut bg = image::imageops::blur(small, sigma);
    for p in bg.pixels_mut() {
        let l = 0.2126 * f32::from(p[0]) + 0.7152 * f32::from(p[1]) + 0.0722 * f32::from(p[2]);
        for v in &mut p.0[..3] {
            *v = ((l + (f32::from(*v) - l) * saturation) * brightness).clamp(0., 255.) as u8;
        }
    }
    bg
}

enum State {
    Pending,
    Failed(Instant),
    Ready([Texture2D; 3]),
}
#[derive(Default)]
struct Cache {
    entries: HashMap<String, (u64, State)>,
    tick: u64,
    pending: usize,
    worker: Option<Worker>,
}
thread_local! { static CACHE: RefCell<Cache> = RefCell::new(Cache::default()); }

impl Cache {
    fn eligible(&self, url: &str, now: Instant) -> bool {
        if self.pending >= IN_FLIGHT || !(url.starts_with("https://") || url.starts_with("http://"))
        {
            return false;
        }
        match self.entries.get(url) {
            None => true,
            Some((_, State::Failed(at))) => now.duration_since(*at) >= RETRY,
            _ => false,
        }
    }
    fn request(&mut self, url: &str) {
        if !self.eligible(url, Instant::now()) {
            return;
        }
        if self.entries.len() >= LIMIT && !self.entries.contains_key(url) {
            let victim = self
                .entries
                .iter()
                .filter(|(_, (_, s))| !matches!(s, State::Pending))
                .min_by_key(|(_, (last, _))| *last)
                .map(|(k, _)| k.clone());
            if let Some(k) = victim {
                self.entries.remove(&k);
            } else {
                return;
            }
        }
        if self
            .worker
            .get_or_insert_with(Worker::start)
            .request
            .try_send(url.to_owned())
            .is_ok()
        {
            self.tick += 1;
            self.pending += 1;
            self.entries
                .insert(url.to_owned(), (self.tick, State::Pending));
        }
    }
    fn texture(&mut self, url: &str, layer: usize) -> Option<Texture2D> {
        let (last, State::Ready(textures)) = self.entries.get_mut(url)? else {
            return None;
        };
        self.tick += 1;
        *last = self.tick;
        Some(textures[layer].clone())
    }
}
pub fn request(url: &str) {
    CACHE.with(|c| c.borrow_mut().request(url));
}
fn upload(image: &image::RgbaImage) -> Texture2D {
    let tex = Texture2D::from_rgba8(image.width() as u16, image.height() as u16, image.as_raw());
    tex.set_filter(FilterMode::Linear);
    tex
}
pub fn poll() {
    CACHE.with(|cell| {
        let mut c = cell.borrow_mut();
        for _ in 0..8 {
            let Some((url, pixels)) = c.worker.as_ref().and_then(|w| w.ready.try_recv().ok())
            else {
                break;
            };
            c.pending = c.pending.saturating_sub(1);
            let state = pixels.map_or_else(
                || State::Failed(Instant::now()),
                |layers| State::Ready(layers.map(|image| upload(&image))),
            );
            if let Some((_, slot)) = c.entries.get_mut(&url) {
                *slot = state;
            }
        }
    });
}
pub fn texture(url: &str) -> Option<Texture2D> {
    CACHE.with(|c| c.borrow_mut().texture(url, 0))
}
pub fn blurred_texture(url: &str, full: bool) -> Option<Texture2D> {
    CACHE.with(|c| c.borrow_mut().texture(url, if full { 2 } else { 1 }))
}

pub(crate) fn clear() {
    CACHE.with(|cell| {
        let mut cache = cell.borrow_mut();
        cache.entries.clear();
        cache.pending = 0;
        drop(cache.worker.take());
    });
}

