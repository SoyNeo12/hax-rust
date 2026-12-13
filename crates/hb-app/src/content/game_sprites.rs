use std::sync::OnceLock;

use image::{Rgba as ImageRgba, RgbaImage};
use macroquad::prelude::*;

pub const BALL_FRAME_SIZE: u32 = 96;
pub const BALL_FRAMES: u32 = 48;
pub const BALL_COLUMNS: u32 = 8;
const BALL_FRAME: u32 = BALL_FRAME_SIZE;
const COLS: u32 = BALL_COLUMNS;
static BALL: OnceLock<Texture2D> = OnceLock::new();
static AURAS: OnceLock<Vec<OnceLock<Option<Texture2D>>>> = OnceLock::new();

static AURA_DRAGON: &[u8] = include_bytes!("../../../../../assets/esfera-del-dragon.png");
static AURA_PISTOLA: &[u8] = include_bytes!("../../../../../assets/pistola-sm.png");
static AURA_ILLUMINATI: &[u8] = include_bytes!("../../../../../assets/illuminati-sm.png");
static AURA_POKEBOLA: &[u8] = include_bytes!("../../../../../assets/pokebola-sm.png");
static AURA_RINNE: &[u8] = include_bytes!("../../../../../assets/rinne-sharingan-xs.png");
static AURA_PACMAN: &[u8] = include_bytes!("../../../../../assets/pacman.png");
static AURA_ALIEN: &[u8] = include_bytes!("../../../../../assets/alien-monster.png");
static AURA_DISCO: &[u8] = include_bytes!("../../../../../assets/disco-optico.png");
static AURA_RADIACION: &[u8] = include_bytes!("../../../../../assets/simbolo-radiacion.png");

fn panel_planes() -> Vec<Vec3> {
    let mut axes = Vec::with_capacity(12);
    let phi = (1. + 5_f32.sqrt()) / 2.;
    for a in [-1., 1.] {
        for b in [-phi, phi] {
            for v in [vec3(0., a, b), vec3(b, 0., a), vec3(a, b, 0.)] {
                axes.push(v.normalize());
            }
        }
    }
    let mut planes: Vec<_> = axes
        .iter()
        .map(|&v| v / ((2. + 1. / 5_f32.sqrt()) / 3.))
        .collect();
    for (i, &a) in axes.iter().enumerate() {
        for (j, &b) in axes[..i].iter().enumerate() {
            for &c in &axes[..j] {
                if a.dot(b) > 0.44 && a.dot(c) > 0.44 && b.dot(c) > 0.44 {
                    let normal = (a + b + c).normalize();
                    planes.push(normal / normal.dot(a));
                }
            }
        }
    }
    planes
}
fn ball_pixels() -> RgbaImage {
    let mut atlas = RgbaImage::new(BALL_FRAME * COLS, BALL_FRAME * (BALL_FRAMES / COLS));
    let planes = panel_planes();
    let light = vec3(-0.42, -0.48, 0.77).normalize();
    let view = vec3(0., 0., 1.);
    let half = (light + view).normalize();
    for frame in 0..BALL_FRAMES {

        let (sy, cy) = (frame as f32 / BALL_FRAMES as f32 * std::f32::consts::TAU).sin_cos();
        for py in 0..BALL_FRAME {
            for px in 0..BALL_FRAME {
                let x = (px as f32 + 0.5) * 2. / BALL_FRAME as f32 - 1.;
                let y = (py as f32 + 0.5) * 2. / BALL_FRAME as f32 - 1.;
                let d = x * x + y * y;
                if d >= 1. {
                    continue;
                }
                let z = (1. - d).sqrt();
                let n = vec3(x * cy + z * sy, -y, z * cy - x * sy);
                let (mut best, mut second, mut face) = (-2., -2., 0);
                for (i, plane) in planes.iter().enumerate() {
                    let w = n.dot(*plane);
                    if w > best {
                        second = best;
                        best = w;
                        face = i;
                    } else if w > second {
                        second = w;
                    }
                }

                let is_pentagon = face < 12;
                let base = if is_pentagon { 19.0 } else { 246.0 };
                let edge = ((best - second) / 0.035).clamp(0., 1.);
                let seam = 0.34 + 0.66 * edge;
                let diffuse = 0.29 + 0.71 * n.dot(light).max(0.);
                let specular = 0.28 * n.dot(half).max(0.).powf(34.);
                let rim = 0.06 * (1. - z).powf(1.7);
                let shade = diffuse * seam * (1. - rim);
                let value = (base * shade + 255. * specular).clamp(0., 255.);
                let alpha = ((1. - d.sqrt()) * BALL_FRAME as f32 / 2.).clamp(0., 1.);
                let pixel = value as u8;
                atlas.put_pixel(
                    (frame % COLS) * BALL_FRAME + px,
                    (frame / COLS) * BALL_FRAME + py,
                    ImageRgba([pixel, pixel, pixel, (alpha * 255.) as u8]),
                );
            }
        }
    }
    atlas
}

pub(crate) fn ball_atlas_pixels() -> RgbaImage {
    ball_pixels()
}

pub(crate) fn typing_bytes() -> &'static [u8] {
    include_bytes!("../../assets/field/typing.png")
}

pub fn ball_texture() -> &'static Texture2D {
    BALL.get_or_init(|| {
        let image = ball_pixels();
        let tex = Texture2D::from_rgba8(image.width() as u16, image.height() as u16, &image);
        tex.set_filter(FilterMode::Linear);
        tex
    })
}

pub fn typing() -> &'static Texture2D {
    static T: OnceLock<Texture2D> = OnceLock::new();
    T.get_or_init(|| {
        Texture2D::from_file_with_format(
            include_bytes!("../../assets/field/typing.png"),
            Some(ImageFormat::Png),
        )
    })
}

pub fn ball_source(frame: u32) -> Rect {
    let frame = frame.min(BALL_FRAMES - 1);
    Rect::new(
        ((frame % COLS) * BALL_FRAME) as f32,
        ((frame / COLS) * BALL_FRAME) as f32,
        BALL_FRAME as f32,
        BALL_FRAME as f32,
    )
}

pub fn aura_style_id(style: usize) -> &'static str {
    crate::content::settings::aura::AURA_STYLES
        .get(style)
        .map(|(id, _)| *id)
        .unwrap_or("classic")
}

pub(crate) fn aura_image_bytes(id: &str) -> Option<&'static [u8]> {
    Some(match id {
        "dragon" => AURA_DRAGON,
        "pistola" => AURA_PISTOLA,
        "illuminati" => AURA_ILLUMINATI,
        "pokebola" => AURA_POKEBOLA,
        "rinne-sharingan" => AURA_RINNE,
        "pacman" => AURA_PACMAN,
        "alien" => AURA_ALIEN,
        "disco" => AURA_DISCO,
        "radiacion" => AURA_RADIACION,
        _ => return None,
    })
}

pub fn aura_texture(style: usize) -> Option<Texture2D> {
    let id = aura_style_id(style);
    if id == "custom" {
        let uri = crate::content::local_storage::get("pandaAuraCustom")?;
        return crate::content::image_data::texture(&uri);
    }
    let bytes = aura_image_bytes(id)?;
    let cells = AURAS.get_or_init(|| (0..9).map(|_| OnceLock::new()).collect());
    let index = match id {
        "dragon" => 0,
        "pistola" => 1,
        "illuminati" => 2,
        "pokebola" => 3,
        "rinne-sharingan" => 4,
        "pacman" => 5,
        "alien" => 6,
        "disco" => 7,
        "radiacion" => 8,
        _ => return None,
    };
    let cell = cells.get(index)?;
    cell.get_or_init(|| {
        let image = image::load_from_memory(bytes).ok()?.to_rgba8();
        let (width, height) = image.dimensions();
        let texture = Texture2D::from_rgba8(width as u16, height as u16, &image);
        texture.set_filter(FilterMode::Linear);
        Some(texture)
    })
    .clone()
}

