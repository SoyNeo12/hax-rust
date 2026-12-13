use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Rgba {
    pub const WHITE: Self = Self::rgb(255, 255, 255);
    pub const BLACK: Self = Self::rgb(0, 0, 0);
    pub const TRANSPARENT: Self = Self::rgba(0, 0, 0, 0);

    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub fn from_rgb_u32(value: u32) -> Self {
        Self::rgb(
            ((value >> 16) & 0xff) as u8,
            ((value >> 8) & 0xff) as u8,
            (value & 0xff) as u8,
        )
    }

    pub fn to_rgb_u32(self) -> u32 {
        ((self.r as u32) << 16) | ((self.g as u32) << 8) | self.b as u32
    }

    pub fn from_wire(word: i32) -> Self {
        if word == -1 {
            Self::TRANSPARENT
        } else {
            Self::from_rgb_u32(word as u32)
        }
    }
    pub fn to_wire(self) -> i32 {
        if self.a == 0 {
            -1
        } else {
            self.to_rgb_u32() as i32
        }
    }

    pub fn scale(self, factor: f64) -> Self {
        let f = factor.clamp(0.0, 1.0);
        Self::rgba(
            (self.r as f64 * f) as u8,
            (self.g as f64 * f) as u8,
            (self.b as f64 * f) as u8,
            self.a,
        )
    }

    pub fn with_alpha(self, a: u8) -> Self {
        Self::rgba(self.r, self.g, self.b, a)
    }
}

impl Default for Rgba {
    fn default() -> Self {
        Self::WHITE
    }
}

pub fn parse_color(value: &Value, transparent_supported: bool) -> Result<Rgba, String> {
    match value {
        Value::String(s) => {
            if s.eq_ignore_ascii_case("transparent") {
                if transparent_supported {
                    Ok(Rgba::TRANSPARENT)
                } else {
                    Err("transparent colour is not supported here".into())
                }
            } else {
                let hex = s.trim_start_matches('#');
                let parsed =
                    u32::from_str_radix(hex, 16).map_err(|_| format!("invalid colour {s:?}"))?;
                Ok(Rgba::from_rgb_u32(parsed))
            }
        }
        Value::Array(items) if items.len() >= 3 => {
            let channel = |v: &Value| {
                v.as_u64()
                    .map(|n| n.min(255) as u8)
                    .ok_or_else(|| "colour channel must be an integer".to_string())
            };
            Ok(Rgba::rgb(
                channel(&items[0])?,
                channel(&items[1])?,
                channel(&items[2])?,
            ))
        }
        Value::Number(n) => n
            .as_u64()
            .map(|v| Rgba::from_rgb_u32(v as u32))
            .ok_or_else(|| "invalid numeric colour".into()),
        _ => Err("invalid colour value".into()),
    }
}
