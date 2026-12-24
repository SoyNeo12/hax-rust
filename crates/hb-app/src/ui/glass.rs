use macroquad::miniquad::{graphics::raw_gl, PassAction};
use macroquad::prelude::*;
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

static ENABLED: AtomicBool = AtomicBool::new(false);
static SUPPRESSED: AtomicBool = AtomicBool::new(false);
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

    vec2 rel = p - (Rect.xy + Rect.zw * 0.5);
    vec2 q = abs(rel) - (Rect.zw * 0.5 - vec2(rad));
    vec2 n = (q.x > 0.0 && q.y > 0.0) ? normalize(q) : (q.x > q.y ? vec2(1.0, 0.0) : vec2(0.0, 1.0));
    n *= sign(rel);
    float edge = clamp(1.0 + d / 18.0, 0.0, 1.0);
    vec2 base = uv_screen + vec2(-n.x, n.y) * edge * edge * 14.0 / max(Resolution, vec2(1.0));

    vec2 s = vec2(Blur * 1.8) / max(Resolution, vec2(1.0));
    vec3 col = vec3(0.0);
    float total = 0.0;
    for (int i = 0; i < 32; i++) {
        float k = (float(i) + 0.5) / 32.0;
        float a = float(i) * 2.399963;
        float weight = exp(-2.5 * k);
        col += texture2D(Backdrop, base + vec2(cos(a), sin(a)) * sqrt(k) * s).rgb * weight;
        total += weight;
    }
    col /= total;

    float luma = dot(col, vec3(0.299, 0.587, 0.114));
    col = clamp(mix(vec3(luma), col, 1.35), 0.0, 1.0);

    col *= 1.0 - 0.35 * dot(col, vec3(0.299, 0.587, 0.114));
    col = mix(col, Tint.rgb, Tint.a);
    col = mix(col, vec3(1.0), 0.06);
    float ty = clamp((p.y - Rect.y) / max(Rect.w, 1.0), 0.0, 1.0);
    float tx = clamp((p.x - Rect.x) / max(Rect.z, 1.0), 0.0, 1.0);
    float sheen = (1.0 - ty) * 0.62 + (1.0 - tx) * 0.38;
    col += vec3(0.10, 0.12, 0.16) * sheen * Sheen;
    float facing = dot(n, normalize(vec2(-0.5, -1.0)));
    float rim = smoothstep(2.2, 0.0, abs(d + 1.0));
    col += vec3(0.55, 0.62, 0.75) * rim * (max(facing, 0.0) + max(-facing, 0.0) * 0.45 + 0.12) * Sheen * 0.45;
    col += (hash(gl_FragCoord.xy) - 0.5) * 3.0 / 255.0;
    gl_FragColor = vec4(col, cov);
}
"#;

const BLUR: f32 = 20.0;
const TINT_ALPHA: f32 = 0.30;
const SHEEN: f32 = 0.9;

struct Resources {
    material: Option<Material>,
    tried: bool,
    half: Option<RenderTarget>,
    low: Option<RenderTarget>,
    phys_w: u32,
    phys_h: u32,
}

thread_local! {
    static RES: RefCell<Resources> = RefCell::new(Resources {
        material: None,
        tried: false,
        half: None,
        low: None,
        phys_w: 0,
        phys_h: 0,
    });
}

pub(crate) fn set_enabled(on: bool) {
    ENABLED.store(on, Ordering::Relaxed);
}

pub(crate) fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed) && !SUPPRESSED.load(Ordering::Relaxed)
}

pub(crate) fn suppress(on: bool) {
    SUPPRESSED.store(on, Ordering::Relaxed);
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
    let target = |divisor: u32| {
        let t = render_target((phys_w / divisor).max(1), (phys_h / divisor).max(1));
        t.texture.set_filter(FilterMode::Linear);
        t
    };
    res.half = Some(target(2));
    res.low = Some(target(4));
    res.phys_w = phys_w;
    res.phys_h = phys_h;
}

fn capture(half: &RenderTarget, low: &RenderTarget, phys_w: u32, phys_h: u32) {
    let mut gl = unsafe { macroquad::window::get_internal_gl() };
    gl.flush();
    let ctx = gl.quad_context;
    let mut source_fb = 0;
    unsafe {
        raw_gl::glGetIntegerv(raw_gl::GL_FRAMEBUFFER_BINDING, &mut source_fb);
    }
    let (mut src_w, mut src_h) = (phys_w as i32, phys_h as i32);
    for target in [half, low] {
        let dst_w = target.texture.width() as i32;
        let dst_h = target.texture.height() as i32;
        ctx.begin_pass(Some(target.render_pass.raw_miniquad_id()), PassAction::Nothing);
        let mut target_fb = 0;
        unsafe {
            raw_gl::glGetIntegerv(raw_gl::GL_FRAMEBUFFER_BINDING, &mut target_fb);
            raw_gl::glBindFramebuffer(raw_gl::GL_READ_FRAMEBUFFER, source_fb as u32);
            raw_gl::glBlitFramebuffer(
                0,
                0,
                src_w,
                src_h,
                0,
                0,
                dst_w,
                dst_h,
                raw_gl::GL_COLOR_BUFFER_BIT,
                raw_gl::GL_LINEAR,
            );
        }
        ctx.end_render_pass();
        source_fb = target_fb;
        (src_w, src_h) = (dst_w, dst_h);
    }
}

pub(crate) fn available() -> bool {
    if !enabled() || super::paint::layout_width() != screen_width() {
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
    let large = w >= 300.0 && h >= 200.0;
    if large || CAPTURED_FRAME.load(Ordering::Relaxed) != frame {
        RES.with(|cell| {
            let res = cell.borrow();
            if let (Some(half), Some(low)) = (&res.half, &res.low) {
                capture(half, low, res.phys_w, res.phys_h);
                CAPTURED_FRAME.store(frame, Ordering::Relaxed);
            }
        });
    }
    let result = RES.with(|cell| {
        let res = cell.borrow();
        let (Some(material), Some(low)) = (&res.material, &res.low) else {
            return false;
        };
        let tint = Color::new(tint.r, tint.g, tint.b, TINT_ALPHA * tint.a);
        material.set_uniform("Rect", vec4(x, y, w, h));
        material.set_uniform("Resolution", vec2(screen_width(), screen_height()));
        material.set_uniform("Tint", tint);
        material.set_uniform("Radius", radius);
        material.set_uniform("Blur", BLUR);
        material.set_uniform("Sheen", SHEEN);
        material.set_texture("Backdrop", low.texture.clone());
        gl_use_material(material);
        draw_rectangle(x, y, w, h, WHITE);
        gl_use_default_material();
        true
    });
    result
}
