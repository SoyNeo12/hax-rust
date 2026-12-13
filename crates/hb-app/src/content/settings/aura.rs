use std::borrow::Cow;

use image::imageops::{resize, FilterType};
use image::RgbaImage;

pub const AURA_STYLES: [(&str, &str); 12] = [
    ("classic", "Default"),
    ("dragon", "Esferas del dragón"),
    ("pulse", "Pulso"),
    ("pistola", "Pistola"),
    ("illuminati", "Illuminati"),
    ("pokebola", "Pokébola"),
    ("rinne-sharingan", "Rinne-Sharingan"),
    ("pacman", "Pac-Man"),
    ("alien", "Alien"),
    ("disco", "Disco óptico"),
    ("radiacion", "Radiación"),
    ("custom", "Imagen propia"),
];

pub const PANDA_AURA_CONTENT: [(&str, f64); 9] = [
    ("pistola", 0.961),
    ("illuminati", 0.828),
    ("pokebola", 0.5),
    ("rinne-sharingan", 0.905),
    ("dragon", 0.282),
    ("pacman", 0.376),
    ("alien", 0.484),
    ("disco", 0.954),
    ("radiacion", 0.451),
];

pub fn panda_aura_content(style: &str) -> Option<f64> {
    PANDA_AURA_CONTENT
        .iter()
        .find(|(id, _)| *id == style)
        .map(|(_, value)| *value)
}

pub fn panda_aura_img_factor(style: &str, custom_content: f64) -> f64 {
    let content = if style == "custom" {
        custom_content
    } else {
        match panda_aura_content(style) {
            Some(value) => value,
            None => return 1.0,
        }
    };

    if content == 0.0 || content.is_nan() {
        return 1.0;
    }
    (0.9 / content).clamp(0.8, 1.9)
}

pub fn panda_aura_measure_content(img: &RgbaImage) -> f64 {
    let iw = img.width().max(1);
    let ih = img.height().max(1);
    let w = iw.min(128);
    let h = ((w as f64 * ih as f64 / iw as f64).round() as u32).max(1);

    let scaled: Cow<'_, RgbaImage> = if (w, h) == img.dimensions() {
        Cow::Borrowed(img)
    } else {
        Cow::Owned(resize(img, w, h, FilterType::Triangle))
    };

    let mut n = 0u32;
    let mut min_x = w;
    let mut max_x = 0;
    let mut min_y = h;
    let mut max_y = 0;
    for (x, y, px) in scaled.enumerate_pixels() {
        if px[3] > 20 {
            n += 1;
            min_x = min_x.min(x);
            max_x = max_x.max(x);
            min_y = min_y.min(y);
            max_y = max_y.max(y);
        }
    }
    if n < 2 {
        return 1.0;
    }
    let bw = max_x - min_x + 1;
    let bh = max_y - min_y + 1;
    let ratio = (bw as f64 * bh as f64) / (w as f64 * h as f64);
    ratio.clamp(0.1, 1.0)
}

const MAX_SIZE: u32 = 640;

const EDGE_ALPHA: u8 = 40;

const TOLERANCE_SQ: f64 = 32.0 * 32.0;

#[derive(Clone, Copy, Default)]
struct EdgeBucket {
    r: u32,
    g: u32,
    b: u32,
    n: u32,
}

fn add_edge(work: &RgbaImage, buckets: &mut [EdgeBucket; 4096], x: u32, y: u32) {
    let px = work.get_pixel(x, y);
    if px[3] < EDGE_ALPHA {
        return;
    }
    let key = ((px[0] >> 4) as usize) << 8
        | ((px[1] >> 4) as usize) << 4
        | (px[2] >> 4) as usize;
    let bucket = &mut buckets[key];
    bucket.r += px[0] as u32;
    bucket.g += px[1] as u32;
    bucket.b += px[2] as u32;
    bucket.n += 1;
}

#[allow(clippy::too_many_arguments)]
fn try_push(
    work: &RgbaImage,
    visited: &mut [bool],
    stack: &mut Vec<usize>,
    w: u32,
    bg: (f64, f64, f64),
    x: u32,
    y: u32,
) {
    let idx = (y * w + x) as usize;
    let px = work.get_pixel(x, y);
    let dr = px[0] as f64 - bg.0;
    let dg = px[1] as f64 - bg.1;
    let db = px[2] as f64 - bg.2;
    if dr * dr + dg * dg + db * db <= TOLERANCE_SQ && !visited[idx] {
        visited[idx] = true;
        stack.push(idx);
    }
}

pub fn panda_aura_remove_background(img: &RgbaImage) -> Option<RgbaImage> {
    let iw = img.width().max(1);
    let ih = img.height().max(1);
    let scale = 1.0_f64.min(MAX_SIZE as f64 / iw.max(ih) as f64);
    let w = ((iw as f64 * scale).round() as u32).max(1);
    let h = ((ih as f64 * scale).round() as u32).max(1);

    let mut work: RgbaImage = if (w, h) == img.dimensions() {
        img.clone()
    } else {
        resize(img, w, h, FilterType::Triangle)
    };

    let mut buckets = [EdgeBucket::default(); 4096];
    for x in 0..w {
        add_edge(&work, &mut buckets, x, 0);
        add_edge(&work, &mut buckets, x, h - 1);
    }
    for y in 0..h {
        add_edge(&work, &mut buckets, 0, y);
        add_edge(&work, &mut buckets, w - 1, y);
    }

    let mut bg = (255.0_f64, 255.0_f64, 255.0_f64);
    let mut best_n = 0u32;

    for bucket in &buckets {
        if bucket.n > best_n {
            best_n = bucket.n;
            bg = (
                bucket.r as f64 / bucket.n as f64,
                bucket.g as f64 / bucket.n as f64,
                bucket.b as f64 / bucket.n as f64,
            );
        }
    }
    if best_n < 4 {
        return None;
    }

    let mut visited = vec![false; (w * h) as usize];
    let mut stack = Vec::new();
    for x in 0..w {
        try_push(&work, &mut visited, &mut stack, w, bg, x, 0);
        try_push(&work, &mut visited, &mut stack, w, bg, x, h - 1);
    }
    for y in 0..h {
        try_push(&work, &mut visited, &mut stack, w, bg, 0, y);
        try_push(&work, &mut visited, &mut stack, w, bg, w - 1, y);
    }
    while let Some(p) = stack.pop() {
        let x = (p % w as usize) as u32;
        let y = (p / w as usize) as u32;
        work.get_pixel_mut(x, y)[3] = 0;
        if x > 0 {
            try_push(&work, &mut visited, &mut stack, w, bg, x - 1, y);
        }
        if x + 1 < w {
            try_push(&work, &mut visited, &mut stack, w, bg, x + 1, y);
        }
        if y > 0 {
            try_push(&work, &mut visited, &mut stack, w, bg, x, y - 1);
        }
        if y + 1 < h {
            try_push(&work, &mut visited, &mut stack, w, bg, x, y + 1);
        }
    }
    Some(work)
}

