use super::local_storage;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ImageKind {
    Avatar,
    Ball,
}

impl ImageKind {

    pub fn keys(self) -> (&'static str, &'static str, &'static str, &'static str) {
        match self {
            Self::Avatar => (
                "pandaAvatar",
                "pandaAvatarZoom",
                "pandaAvatarOx",
                "pandaAvatarOy",
            ),
            Self::Ball => (
                "pandaBallTexture",
                "pandaBallZoom",
                "pandaBallOx",
                "pandaBallOy",
            ),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SourceRect {
    pub x: f64,
    pub y: f64,
    pub size: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ImageFit {
    pub zoom: f64,
    pub offset_x: f64,
    pub offset_y: f64,
}

impl Default for ImageFit {
    fn default() -> Self {
        Self {
            zoom: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
        }
    }
}

impl ImageFit {

    pub fn load(kind: ImageKind) -> Self {
        let (_, zoom_key, x_key, y_key) = kind.keys();
        Self {
            zoom: parse_panda_float(local_storage::get(zoom_key).as_deref(), 1.0).clamp(1.0, 4.0),
            offset_x: parse_panda_float(local_storage::get(x_key).as_deref(), 0.0).clamp(-1.0, 1.0),
            offset_y: parse_panda_float(local_storage::get(y_key).as_deref(), 0.0).clamp(-1.0, 1.0),
        }
    }

    pub fn clamped(self) -> Self {
        Self {
            zoom: self.zoom.clamp(1.0, 4.0),
            offset_x: self.offset_x.clamp(-1.0, 1.0),
            offset_y: self.offset_y.clamp(-1.0, 1.0),
        }
    }

    pub fn from_drag(self, dx: f64, dy: f64, radius: f64) -> Self {
        if radius <= 0.0 {
            return self.clamped();
        }
        Self {
            zoom: self.zoom,
            offset_x: self.offset_x + dx / radius,
            offset_y: self.offset_y + dy / radius,
        }
        .clamped()
    }

    pub fn reset() -> Self {
        Self::default()
    }

    pub fn save(self, kind: ImageKind) {
        let (_, zoom_key, x_key, y_key) = kind.keys();
        local_storage::edit(|edit| {
            for (key, value) in [
                (zoom_key, self.zoom),
                (x_key, self.offset_x),
                (y_key, self.offset_y),
            ] {
                edit.set(key, js_number_string(round_two_decimals(value)));
            }
        });
    }

    pub fn center_crop(self, image_width: u32, image_height: u32) -> SourceRect {
        center_crop_source_rect(image_width, image_height)
    }

    pub fn ball_bake(self, image_width: u32, image_height: u32) -> SourceRect {
        ball_bake_source_rect(image_width, image_height, &self)
    }
}

pub fn round_two_decimals(value: f64) -> f64 {
    if !value.is_finite() {
        return 0.0;
    }
    let rounded = (value * 100.0 + 0.5).floor() / 100.0;
    if rounded == 0.0 {
        0.0
    } else {
        rounded
    }
}

pub fn js_number_string(value: f64) -> String {
    if value == 0.0 {
        "0".to_string()
    } else {
        value.to_string()
    }
}

pub fn parse_panda_float(value: Option<&str>, default: f64) -> f64 {
    value
        .and_then(parse_float_prefix)
        .filter(|number| number.is_finite())
        .unwrap_or(default)
}

fn parse_float_prefix(text: &str) -> Option<f64> {
    let text = text.trim_start();
    if text.is_empty() {
        return None;
    }
    let bytes = text.as_bytes();
    let mut index = 0;
    let negative = match bytes[0] {
        b'+' => {
            index = 1;
            false
        }
        b'-' => {
            index = 1;
            true
        }
        _ => false,
    };
    if bytes[index..].starts_with(b"Infinity") {
        let infinity = if negative {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        };
        return Some(infinity);
    }

    let mut digits = 0;
    while index < bytes.len() && bytes[index].is_ascii_digit() {
        index += 1;
        digits += 1;
    }
    if index < bytes.len() && bytes[index] == b'.' {
        index += 1;
        while index < bytes.len() && bytes[index].is_ascii_digit() {
            index += 1;
            digits += 1;
        }
    }
    if digits == 0 {
        return None;
    }

    if index < bytes.len() && matches!(bytes[index], b'e' | b'E') {
        let exponent_start = index;
        index += 1;
        if index < bytes.len() && matches!(bytes[index], b'+' | b'-') {
            index += 1;
        }
        let mut exponent_digits = 0;
        while index < bytes.len() && bytes[index].is_ascii_digit() {
            index += 1;
            exponent_digits += 1;
        }

        if exponent_digits == 0 {
            index = exponent_start;
        }
    }
    text[..index].parse::<f64>().ok()
}

pub fn center_crop_source_rect(image_width: u32, image_height: u32) -> SourceRect {
    let size = image_width.min(image_height) as f64;
    SourceRect {
        x: (image_width as f64 - size) / 2.0,
        y: (image_height as f64 - size) / 2.0,
        size,
    }
}

pub fn ball_bake_source_rect(image_width: u32, image_height: u32, fit: &ImageFit) -> SourceRect {
    let base = image_width.min(image_height) as f64;
    let zoom = fit.zoom.max(1.0);
    let size = base / zoom;
    SourceRect {
        x: (image_width as f64 - size) / 2.0 - fit.offset_x * size / 2.0,
        y: (image_height as f64 - size) / 2.0 - fit.offset_y * size / 2.0,
        size,
    }
}

