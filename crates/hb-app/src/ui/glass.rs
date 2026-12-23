use macroquad::miniquad::{graphics::raw_gl, PassAction};
use macroquad::prelude::*;
use std::cell::RefCell;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

static LEVEL: AtomicU32 = AtomicU32::new(0);
static FRAME: AtomicU64 = AtomicU64::new(1);
static CAPTURED_FRAME: AtomicU64 = AtomicU64::new(0);

const VERTEX: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
varying vec2 uv_screen;
uniform mat4 Model;
uniform mat4 Projection;
void main() {
    vec4 res = Projection * Model * vec4(position, 1.0);
    uv_screen = res.xy * 0.5 + 0.5;
    gl_Position = res;
}
"#;

const FRAGMENT: &str = r#"#version 100
precision mediump float;
varying vec2 uv_screen;
uniform sampler2D Backdrop;
uniform vec4 Rect;
uniform vec2 Resolution;
uniform vec4 Tint;
uniform float Radius;
uniform float Blur;
uniform float Sheen;

float sdf(vec2 p, vec4 r, float rad) {
    vec2 half_size = r.zw * 0.5 - vec2(rad);
    vec2 q = abs(p - (r.xy + r.zw * 0.5)) - half_size;
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - rad;
}

float hash(vec2 p) {
    return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
}

void main() {
    vec2 p = vec2(uv_screen.x * Resolution.x, (1.0 - uv_screen.y) * Resolution.y);
    float rad = min(Radius, min(Rect.z, Rect.w) * 0.5);
    float d = sdf(p, Rect, rad);
    float cov = clamp(0.5 - d, 0.0, 1.0);
    if (cov <= 0.001) discard;

    vec2 s = vec2(Blur) / max(Resolution, vec2(1.0));
    vec3 col = texture2D(Backdrop, uv_screen).rgb * 0.20;
    col += texture2D(Backdrop, uv_screen + vec2( 1.00,  0.00) * s).rgb * 0.075;
    col += texture2D(Backdrop, uv_screen + vec2( 0.71,  0.71) * s).rgb * 0.075;
    col += texture2D(Backdrop, uv_screen + vec2( 0.00,  1.00) * s).rgb * 0.075;
    col += texture2D(Backdrop, uv_screen + vec2(-0.71,  0.71) * s).rgb * 0.075;
    col += texture2D(Backdrop, uv_screen + vec2(-1.00,  0.00) * s).rgb * 0.075;
    col += texture2D(Backdrop, uv_screen + vec2(-0.71, -0.71) * s).rgb * 0.075;
    col += texture2D(Backdrop, uv_screen + vec2( 0.00, -1.00) * s).rgb * 0.075;
    col += texture2D(Backdrop, uv_screen + vec2( 0.71, -0.71) * s).rgb * 0.075;
    col += texture2D(Backdrop, uv_screen + vec2( 1.85,  0.65) * s).rgb * 0.025;
    col += texture2D(Backdrop, uv_screen + vec2( 0.65,  1.85) * s).rgb * 0.025;
    col += texture2D(Backdrop, uv_screen + vec2(-0.65,  1.85) * s).rgb * 0.025;
    col += texture2D(Backdrop, uv_screen + vec2(-1.85,  0.65) * s).rgb * 0.025;
    col += texture2D(Backdrop, uv_screen + vec2(-1.85, -0.65) * s).rgb * 0.025;
    col += texture2D(Backdrop, uv_screen + vec2(-0.65, -1.85) * s).rgb * 0.025;
    col += texture2D(Backdrop, uv_screen + vec2( 0.65, -1.85) * s).rgb * 0.025;
    col += texture2D(Backdrop, uv_screen + vec2( 1.85, -0.65) * s).rgb * 0.025;

    col = mix(col, Tint.rgb, Tint.a);
    float ty = clamp((p.y - Rect.y) / max(Rect.w, 1.0), 0.0, 1.0);
    float tx = clamp((p.x - Rect.x) / max(Rect.z, 1.0), 0.0, 1.0);
    float sheen = (1.0 - ty) * 0.62 + (1.0 - tx) * 0.38;
    col += vec3(0.10, 0.12, 0.16) * sheen * Sheen;
    col += vec3(0.38, 0.43, 0.52) * smoothstep(2.2, 0.0, abs(d + 1.0)) * Sheen * 0.22;
    col += (hash(gl_FragCoord.xy) - 0.5) / 255.0;
    gl_FragColor = vec4(col, cov);
}
"#;

struct Config {
    blur: f32,
    tint_alpha: f32,
    sheen: f32,
    cards: bool,
}

fn config(level: usize) -> Config {
    match level {
        1 => Config {
            blur: 7.0,
            tint_alpha: 0.72,
            sheen: 0.45,
            cards: false,
        },
        3 => Config {
            blur: 18.0,
            tint_alpha: 0.54,
            sheen: 0.90,
            cards: true,
        },
        _ => Config {
            blur: 12.0,
            tint_alpha: 0.62,
            sheen: 0.65,
            cards: true,
        },
    }
}

struct Resources {
    material: Option<Material>,
    tried: bool,
    low: Option<RenderTarget>,
    phys_w: u32,
    phys_h: u32,
}

thread_local! {
    static RES: RefCell<Resources> = RefCell::new(Resources {
        material: None,
        tried: false,
        low: None,
        phys_w: 0,
        phys_h: 0,
    });
}

pub(crate) fn set_level(level: usize) {
    LEVEL.store(level.min(3) as u32, Ordering::Relaxed);
}

pub(crate) fn level() -> usize {
    LEVEL.load(Ordering::Relaxed) as usize
}

pub(crate) fn cards_enabled() -> bool {
    level() > 0 && config(level()).cards
}

pub(crate) fn begin_frame() {
    FRAME.fetch_add(1, Ordering::Relaxed);
}

fn ensure_material(res: &mut Resources) {
    if res.tried {
        return;
    }
    res.tried = true;
    res.material = load_material(
        ShaderSource::Glsl {
            vertex: VERTEX,
            fragment: FRAGMENT,
        },
        MaterialParams {
            uniforms: vec![
                UniformDesc::new("Rect", UniformType::Float4),
                UniformDesc::new("Resolution", UniformType::Float2),
                UniformDesc::new("Tint", UniformType::Float4),
                UniformDesc::new("Radius", UniformType::Float1),
                UniformDesc::new("Blur", UniformType::Float1),
                UniformDesc::new("Sheen", UniformType::Float1),
            ],
            textures: vec!["Backdrop".into()],
            ..Default::default()
        },
    )
    .ok();
}

fn ensure_target(res: &mut Resources, phys_w: u32, phys_h: u32) {
    if res.low.is_some() && res.phys_w == phys_w && res.phys_h == phys_h {
        return;
    }
    res.low = Some(render_target((phys_w / 3).max(1), (phys_h / 3).max(1)));
    res.phys_w = phys_w;
    res.phys_h = phys_h;
}

fn capture(low: &RenderTarget, phys_w: u32, phys_h: u32) {
    let mut gl = unsafe { macroquad::window::get_internal_gl() };
    gl.flush();
    let ctx = gl.quad_context;
    let mut default_fb = 0;
    unsafe {
        raw_gl::glGetIntegerv(raw_gl::GL_FRAMEBUFFER_BINDING, &mut default_fb);
    }
    let low_w = low.texture.width() as i32;
    let low_h = low.texture.height() as i32;
    let miniquad_pass = low.render_pass.raw_miniquad_id();
    ctx.begin_pass(Some(miniquad_pass), PassAction::Nothing);
    unsafe {
        raw_gl::glBindFramebuffer(raw_gl::GL_READ_FRAMEBUFFER, default_fb as u32);
        raw_gl::glBlitFramebuffer(
            0,
            0,
            phys_w as i32,
            phys_h as i32,
            0,
            0,
            low_w,
            low_h,
            raw_gl::GL_COLOR_BUFFER_BIT,
            raw_gl::GL_LINEAR,
        );
    }
    ctx.end_render_pass();
}

pub(crate) fn available() -> bool {
    if level() == 0 || super::paint::layout_width() != screen_width() {
        return false;
    }
    let (phys_w, phys_h) = macroquad::miniquad::window::screen_size();
    if phys_w < 2. || phys_h < 2. {
        return false;
    }
    RES.with(|cell| {
        let mut res = cell.borrow_mut();
        ensure_material(&mut res);
        ensure_target(&mut res, phys_w as u32, phys_h as u32);
        res.material.is_some() && res.low.is_some()
    })
}

pub(crate) fn draw(x: f32, y: f32, w: f32, h: f32, radius: f32, tint: Color) -> bool {
    if !available() {
        return false;
    }
    let frame = FRAME.load(Ordering::Relaxed);
    if CAPTURED_FRAME.load(Ordering::Relaxed) != frame {
        RES.with(|cell| {
            let res = cell.borrow();
            if let Some(low) = &res.low {
                capture(low, res.phys_w, res.phys_h);
                CAPTURED_FRAME.store(frame, Ordering::Relaxed);
            }
        });
    }
    let cfg = config(level());
    let result = RES.with(|cell| {
        let res = cell.borrow();
        let (Some(material), Some(low)) = (&res.material, &res.low) else {
            return false;
        };
        let tint = Color::new(tint.r, tint.g, tint.b, cfg.tint_alpha);
        material.set_uniform("Rect", vec4(x, y, w, h));
        material.set_uniform("Resolution", vec2(screen_width(), screen_height()));
        material.set_uniform("Tint", tint);
        material.set_uniform("Radius", radius);
        material.set_uniform("Blur", cfg.blur);
        material.set_uniform("Sheen", cfg.sheen);
        material.set_texture("Backdrop", low.texture.clone());
        gl_use_material(material);
        draw_rectangle(x, y, w, h, WHITE);
        gl_use_default_material();
        true
    });
    result
}
