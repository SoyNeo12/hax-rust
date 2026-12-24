//! Frosted glass: the backdrop is blurred once with a dual-Kawase chain on tiny
//! render targets, so each panel pixel costs a single texture read.

use macroquad::miniquad::{
    self, graphics::raw_gl, Bindings, BlendFactor, BlendState, BlendValue, BufferLayout,
    BufferSource, BufferType, BufferUsage, Equation, PassAction, Pipeline, PipelineParams,
    RenderingBackend, ShaderMeta, UniformBlockLayout, UniformsSource, VertexAttribute,
    VertexFormat,
};
use macroquad::prelude::*;
use std::cell::RefCell;
use std::time::{Duration, Instant};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

static ENABLED: AtomicBool = AtomicBool::new(false);
static SUPPRESSED: AtomicBool = AtomicBool::new(false);
static OFFSCREEN: AtomicBool = AtomicBool::new(false);
static FRAME: AtomicU64 = AtomicU64::new(1);
static CAPTURED_FRAME: AtomicU64 = AtomicU64::new(0);

const BLUR_VERTEX: &str = r#"#version 100
attribute vec2 position;
varying vec2 uv;
void main() {
    uv = position * 0.5 + 0.5;
    gl_Position = vec4(position, 0.0, 1.0);
}
"#;

const DOWN_FRAGMENT: &str = r#"#version 100
precision mediump float;
varying vec2 uv;
uniform sampler2D Source;
uniform vec2 Texel;
void main() {
    vec3 c = texture2D(Source, uv).rgb * 4.0;
    c += texture2D(Source, uv + Texel).rgb;
    c += texture2D(Source, uv - Texel).rgb;
    c += texture2D(Source, uv + vec2(Texel.x, -Texel.y)).rgb;
    c += texture2D(Source, uv - vec2(Texel.x, -Texel.y)).rgb;
    gl_FragColor = vec4(c / 8.0, 1.0);
}
"#;

const UP_FRAGMENT: &str = r#"#version 100
precision mediump float;
varying vec2 uv;
uniform sampler2D Source;
uniform vec2 Texel;
void main() {
    vec3 c = texture2D(Source, uv + vec2(-Texel.x * 2.0, 0.0)).rgb;
    c += texture2D(Source, uv + vec2(Texel.x * 2.0, 0.0)).rgb;
    c += texture2D(Source, uv + vec2(0.0, -Texel.y * 2.0)).rgb;
    c += texture2D(Source, uv + vec2(0.0, Texel.y * 2.0)).rgb;
    c += texture2D(Source, uv + Texel).rgb * 2.0;
    c += texture2D(Source, uv - Texel).rgb * 2.0;
    c += texture2D(Source, uv + vec2(Texel.x, -Texel.y)).rgb * 2.0;
    c += texture2D(Source, uv - vec2(Texel.x, -Texel.y)).rgb * 2.0;
    gl_FragColor = vec4(c / 12.0, 1.0);
}
"#;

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
#ifdef GL_FRAGMENT_PRECISION_HIGH
precision highp float;
#else
precision mediump float;
#endif
varying vec2 uv_screen;
uniform sampler2D Backdrop;
uniform vec4 Rect;
uniform vec2 Resolution;
uniform vec4 Tint;
uniform float Radius;
uniform float Shadow;

float sdf(vec2 p, vec4 r, float rad) {
    vec2 half_size = r.zw * 0.5 - vec2(rad);
    vec2 q = abs(p - (r.xy + r.zw * 0.5)) - half_size;
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - rad;
}

void main() {
    vec2 p = vec2(uv_screen.x * Resolution.x, (1.0 - uv_screen.y) * Resolution.y);
    float rad = min(Radius, min(Rect.z, Rect.w) * 0.5);
    float d = sdf(p, Rect, rad);
    float cov = clamp(0.5 - d, 0.0, 1.0);
    if (cov <= 0.0) {
        if (Shadow <= 0.0) discard;
        float sd = sdf(p - vec2(0.0, Shadow * 0.3), Rect, rad);
        float fall = 1.0 - clamp(sd / Shadow, 0.0, 1.0);
        gl_FragColor = vec4(0.0, 0.0, 0.0, 0.30 * fall * fall);
        return;
    }

    vec2 rel = p - (Rect.xy + Rect.zw * 0.5);
    vec2 q = abs(rel) - (Rect.zw * 0.5 - vec2(rad));
    vec2 n = (q.x > 0.0 && q.y > 0.0) ? normalize(q) : (q.x > q.y ? vec2(1.0, 0.0) : vec2(0.0, 1.0));
    n *= sign(rel);

    // Lens-like bend with a slight color split, only in the band next to the edge.
    float edge = clamp(1.0 + d / 22.0, 0.0, 1.0);
    vec3 col;
    if (edge > 0.0) {
        vec2 bend = vec2(-n.x, n.y) * edge * edge * 18.0 / max(Resolution, vec2(1.0));
        col.r = texture2D(Backdrop, uv_screen + bend * 1.12).r;
        col.g = texture2D(Backdrop, uv_screen + bend).g;
        col.b = texture2D(Backdrop, uv_screen + bend * 0.88).b;
    } else {
        col = texture2D(Backdrop, uv_screen).rgb;
    }

    float luma = dot(col, vec3(0.299, 0.587, 0.114));
    col = clamp(mix(vec3(luma), col, 1.55), 0.0, 1.0);
    // Compress highlights so text stays readable over bright backdrops.
    col *= 1.0 - 0.32 * luma;
    col = mix(col, Tint.rgb, Tint.a);
    col += 0.045;

    vec2 t = clamp((p - Rect.xy) / max(Rect.zw, vec2(1.0)), 0.0, 1.0);
    float top = 1.0 - t.y;
    col += vec3(0.075, 0.085, 0.11) * (top * top * 0.8 + (1.0 - t.x) * 0.2);

    // Light catches the rim facing the top-left, with a weaker bounce opposite.
    float facing = dot(n, vec2(-0.447, -0.894));
    float rim = 1.0 - smoothstep(0.0, 1.8, abs(d + 1.1));
    float light = max(facing, 0.0) * 0.9 + max(-facing, 0.0) * 0.4 + 0.12;
    col += vec3(0.60, 0.68, 0.82) * rim * light * 0.55;
    col += vec3(0.05, 0.06, 0.08) * edge * edge * edge;

    // Fine static grain hides banding.
    vec3 h = fract(vec3(gl_FragCoord.xyx) * 0.1031);
    h += dot(h, h.yzx + 33.33);
    col += (fract((h.x + h.y) * h.z) - 0.5) * 2.0 / 255.0;
    gl_FragColor = vec4(col, cov);
}
"#;

const TINT_ALPHA: f32 = 0.34;
const SHADOW: f32 = 22.0;
/// Render target sizes as divisors of the framebuffer; the panel samples `QUARTER`.
const DIVISORS: [u32; 4] = [2, 4, 8, 16];
const QUARTER: usize = 1;

#[repr(C)]
struct BlurUniforms {
    texel: [f32; 2],
}

struct Blur {
    down: Pipeline,
    up: Pipeline,
    bindings: Bindings,
}

impl Blur {
    fn new(ctx: &mut dyn RenderingBackend) -> Option<Self> {
        let vertices: [f32; 8] = [-1., -1., 1., -1., 1., 1., -1., 1.];
        let indices: [u16; 6] = [0, 1, 2, 0, 2, 3];
        let vertex_buffer = ctx.new_buffer(
            BufferType::VertexBuffer,
            BufferUsage::Immutable,
            BufferSource::slice(&vertices),
        );
        let index_buffer = ctx.new_buffer(
            BufferType::IndexBuffer,
            BufferUsage::Immutable,
            BufferSource::slice(&indices),
        );
        let mut pipeline = |fragment| {
            let shader = ctx
                .new_shader(
                    miniquad::ShaderSource::Glsl {
                        vertex: BLUR_VERTEX,
                        fragment,
                    },
                    ShaderMeta {
                        images: vec!["Source".into()],
                        uniforms: UniformBlockLayout {
                            uniforms: vec![miniquad::UniformDesc::new(
                                "Texel",
                                miniquad::UniformType::Float2,
                            )],
                        },
                    },
                )
                .ok()?;
            Some(ctx.new_pipeline(
                &[BufferLayout::default()],
                &[VertexAttribute::new("position", VertexFormat::Float2)],
                shader,
                PipelineParams::default(),
            ))
        };
        Some(Self {
            down: pipeline(DOWN_FRAGMENT)?,
            up: pipeline(UP_FRAGMENT)?,
            bindings: Bindings {
                vertex_buffers: vec![vertex_buffer],
                index_buffer,
                images: Vec::new(),
            },
        })
    }

    fn pass(
        &mut self,
        ctx: &mut dyn RenderingBackend,
        up: bool,
        from: &RenderTarget,
        to: &RenderTarget,
    ) {
        let uniforms = BlurUniforms {
            texel: [1. / from.texture.width(), 1. / from.texture.height()],
        };
        self.bindings.images.clear();
        self.bindings.images.push(from.texture.raw_miniquad_id());
        ctx.begin_pass(
            Some(to.render_pass.raw_miniquad_id()),
            PassAction::Nothing,
        );
        ctx.apply_pipeline(if up { &self.up } else { &self.down });
        ctx.apply_bindings(&self.bindings);
        ctx.apply_uniforms(UniformsSource::table(&uniforms));
        ctx.draw(0, 6, 1);
        ctx.end_render_pass();
    }
}

#[derive(Default)]
struct Resources {
    material: Option<Material>,
    blur: Option<Blur>,
    tried: bool,
    chain: Vec<RenderTarget>,
    size: (u32, u32),
    /// GL framebuffer ids of `chain`, learnt on the first capture. Asking the driver
    /// (`glGetIntegerv`) is a synchronous round trip, so it is done once, not per frame.
    target_fbs: Vec<i32>,
    default_fb: Option<i32>,
    last_capture: Option<Instant>,
}

thread_local! {
    static RES: RefCell<Resources> = RefCell::new(Resources::default());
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

pub(crate) fn set_offscreen(on: bool) {
    OFFSCREEN.store(on, Ordering::Relaxed);
}

pub(crate) fn begin_frame() {
    FRAME.fetch_add(1, Ordering::Relaxed);
}

fn ensure_shaders(res: &mut Resources) {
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
            pipeline_params: PipelineParams {
                color_blend: Some(BlendState::new(
                    Equation::Add,
                    BlendFactor::Value(BlendValue::SourceAlpha),
                    BlendFactor::OneMinusValue(BlendValue::SourceAlpha),
                )),
                ..Default::default()
            },
            uniforms: vec![
                UniformDesc::new("Rect", UniformType::Float4),
                UniformDesc::new("Resolution", UniformType::Float2),
                UniformDesc::new("Tint", UniformType::Float4),
                UniformDesc::new("Radius", UniformType::Float1),
                UniformDesc::new("Shadow", UniformType::Float1),
            ],
            textures: vec!["Backdrop".into()],
        },
    )
    .map_err(|error| eprintln!("PandaRust: shader de glassmorphism: {error}"))
    .ok();
    let gl = unsafe { macroquad::window::get_internal_gl() };
    res.blur = Blur::new(gl.quad_context);
}

fn ensure_targets(res: &mut Resources, phys_w: u32, phys_h: u32) {
    if !res.chain.is_empty() && res.size == (phys_w, phys_h) {
        return;
    }
    res.chain = DIVISORS
        .iter()
        .map(|divisor| {
            let t = render_target((phys_w / divisor).max(1), (phys_h / divisor).max(1));
            t.texture.set_filter(FilterMode::Linear);
            t
        })
        .collect();
    res.size = (phys_w, phys_h);
    res.target_fbs.clear();
    res.last_capture = None;
}

fn framebuffer_binding() -> i32 {
    let mut fb = 0;
    unsafe { raw_gl::glGetIntegerv(raw_gl::GL_FRAMEBUFFER_BINDING, &mut fb) };
    fb
}

/// Copies what has been drawn so far and blurs it.
fn capture(res: &mut Resources) {
    let mut gl = unsafe { macroquad::window::get_internal_gl() };
    gl.flush();
    // Off-screen targets are read back from the driver's framebuffer binding; only the
    // default framebuffer needs the remembered id (glGetIntegerv is a sync round trip).
    let on_screen = gl.quad_gl.get_active_render_pass().is_none();
    let ctx = gl.quad_context;
    let mut source_fb = if on_screen {
        *res.default_fb.get_or_insert_with(framebuffer_binding)
    } else {
        framebuffer_binding()
    };
    let (mut src_w, mut src_h) = (res.size.0 as i32, res.size.1 as i32);
    // Two linear blits: full size to half, half to quarter.
    for index in 0..=QUARTER {
        let target = &res.chain[index];
        let dst_w = target.texture.width() as i32;
        let dst_h = target.texture.height() as i32;
        ctx.begin_pass(
            Some(target.render_pass.raw_miniquad_id()),
            PassAction::Nothing,
        );
        let target_fb = match res.target_fbs.get(index) {
            Some(&id) => id,
            None => {
                let id = framebuffer_binding();
                if res.target_fbs.len() == index {
                    res.target_fbs.push(id);
                }
                id
            }
        };
        unsafe {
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
    let Some(blur) = &mut res.blur else {
        return;
    };
    for i in QUARTER..res.chain.len() - 1 {
        blur.pass(ctx, false, &res.chain[i], &res.chain[i + 1]);
    }
    for i in (QUARTER..res.chain.len() - 1).rev() {
        blur.pass(ctx, true, &res.chain[i + 1], &res.chain[i]);
    }
}

/// How stale the blurred backdrop may get. Menus refresh every frame; during a match
/// the field behind a panel changes slowly, so the capture (flush, two blits and six
/// blur passes) runs at ~30 Hz, and even less often on a frame carrying a key press.
fn capture_interval() -> Duration {
    if !crate::latency::in_match() {
        Duration::ZERO
    } else if crate::latency::input_frame() {
        Duration::from_millis(100)
    } else {
        Duration::from_millis(33)
    }
}

pub(crate) fn available() -> bool {
    if !enabled()
        || OFFSCREEN.load(Ordering::Relaxed)
        || super::paint::layout_width() != screen_width()
    {
        return false;
    }
    let (phys_w, phys_h) = miniquad::window::screen_size();
    if phys_w < 2. || phys_h < 2. {
        return false;
    }
    RES.with_borrow_mut(|res| {
        ensure_shaders(res);
        ensure_targets(res, phys_w as u32, phys_h as u32);
        res.material.is_some() && res.blur.is_some()
    })
}

pub(crate) fn draw(x: f32, y: f32, w: f32, h: f32, radius: f32, tint: Color) -> bool {
    if !available() {
        return false;
    }
    let frame = FRAME.load(Ordering::Relaxed);
    let large = w >= 300.0 && h >= 200.0;
    RES.with_borrow_mut(|res| {
        if CAPTURED_FRAME.load(Ordering::Relaxed) != frame {
            let due = res
                .last_capture
                .map_or(true, |at| at.elapsed() >= capture_interval());
            if due {
                capture(res);
                res.last_capture = Some(Instant::now());
            }
            CAPTURED_FRAME.store(frame, Ordering::Relaxed);
        }
        let Some(material) = &res.material else {
            return false;
        };
        let shadow = if large && radius > 0. { SHADOW } else { 0. };
        material.set_uniform("Rect", vec4(x, y, w, h));
        material.set_uniform("Resolution", vec2(screen_width(), screen_height()));
        material.set_uniform(
            "Tint",
            Color::new(tint.r, tint.g, tint.b, TINT_ALPHA * tint.a),
        );
        material.set_uniform("Radius", radius);
        material.set_uniform("Shadow", shadow);
        material.set_texture("Backdrop", res.chain[QUARTER].texture.clone());
        gl_use_material(material);
        // The quad grows to make room for the drop shadow.
        draw_rectangle(
            x - shadow,
            y - shadow * 0.7,
            w + shadow * 2.0,
            h + shadow * 2.0,
            WHITE,
        );
        gl_use_default_material();
        true
    })
}
