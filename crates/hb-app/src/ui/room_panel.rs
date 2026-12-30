use super::{paint, screens::Canvas, theme, Action, Hit, HitButton, Shell, WheelArea};
use hb_core::Team;
use macroquad::miniquad::{BlendFactor, BlendState, BlendValue, Equation, PipelineParams};
use macroquad::prelude::*;
use std::cell::OnceCell;
use std::hash::{DefaultHasher, Hash, Hasher};

pub(super) fn row_step(density: usize) -> f32 {
    match density {
        0 => 20.,
        2 => 36.,
        _ => 28.,
    }
}
#[derive(Clone, Copy)]
enum Button {
    Normal,
    Start,
    Stop,
}
const TEAMS: [Team; 3] = [Team::Red, Team::Spectator, Team::Blue];
pub(super) const LIMITS: [&str; 15] = [
    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
];

const BLEND_VERTEX: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
varying mediump vec2 uv;
varying lowp vec4 color;
uniform mat4 Model;
uniform mat4 Projection;
void main() {
    gl_Position = Projection * Model * vec4(position, 1.0);
    color = color0 / 255.0;
    uv = texcoord;
}
"#;

const BLEND_FRAGMENT: &str = r#"#version 100
precision mediump float;
varying mediump vec2 uv;
varying lowp vec4 color;
uniform sampler2D Texture;
void main() {
    gl_FragColor = color * texture2D(Texture, uv);
}
"#;

struct Blend {
    paint: Material,
    show: Material,
}
impl Blend {
    fn new() -> Option<Self> {
        let over = |source| {
            BlendState::new(
                Equation::Add,
                source,
                BlendFactor::OneMinusValue(BlendValue::SourceAlpha),
            )
        };
        let material = |color| {
            load_material(
                ShaderSource::Glsl {
                    vertex: BLEND_VERTEX,
                    fragment: BLEND_FRAGMENT,
                },
                MaterialParams {
                    pipeline_params: PipelineParams {
                        color_blend: Some(over(color)),
                        alpha_blend: Some(over(BlendFactor::One)),
                        ..Default::default()
                    },
                    ..Default::default()
                },
            )
            .map_err(|error| eprintln!("PandaRust: shader del panel de sala: {error}"))
            .ok()
        };
        Some(Self {
            paint: material(BlendFactor::Value(BlendValue::SourceAlpha))?,
            show: material(BlendFactor::One)?,
        })
    }
}

thread_local! {
    static BLEND: OnceCell<Option<&'static Blend>> = const { OnceCell::new() };
}

#[derive(Default)]
pub(super) struct RoomPanel {
    surface: Option<RenderTarget>,
    size: (u32, u32),
    key: Option<u64>,
    hovered: Option<usize>,
    hits: Vec<Hit>,
    pub first: [usize; 3],
}
impl RoomPanel {
    pub(super) fn invalidate(&mut self) {
        self.key = None;
    }
    fn hover(&self, mouse: Vec2) -> Option<usize> {
        self.hits
            .iter()
            .rposition(|h| !h.blocker && h.button == HitButton::Left && h.rect.contains(mouse))
    }
}

pub(super) fn chat_reserve(height: f32, chat: f32) -> f32 {
    chat.min((height - 298.).max(48.).min(height / 4.))
}
fn frame(width: f32, height: f32, chat: f32) -> Rect {
    let w = width.min(900.).max(1.);
    let available = (height - 45. - chat).max(1.);
    let h = available.min(550.);
    Rect::new(
        ((width - w) / 2.).round(),
        (40. + (available - h) / 2.).round(),
        w,
        h,
    )
}
fn stamp(s: &Shell, r: Rect, first: [usize; 3]) -> u64 {
    let mut key = DefaultHasher::new();
    (
        r.w.to_bits(),
        r.h.to_bits(),
        (
            s.settings.font,
            s.settings.density,
            theme::revision(),
        ),
        first,
        s.local,
        s.fake_ping,
        &s.country,
        s.match_started,
        s.replay.is_some(),
    )
        .hash(&mut key);
    (
        &s.name_tag.t,
        &s.name_tag.a,
        &s.name_tag.b,
        s.name_tag.d.to_bits(),
    )
        .hash(&mut key);
    let room = &s.room;
    (
        &room.name,
        room.locked,
        room.admin,
        room.recording,
        room.time_limit,
        room.score_limit,
    )
        .hash(&mut key);
    if let Some(g) = &s.game {
        (g.paused, &g.stadium.name, g.stadium.builtin_id).hash(&mut key);
        for p in &g.players {
            (p.id, &p.name, p.team as u8, p.is_admin, &p.country, p.ping).hash(&mut key);
        }
    } else {
        s.stadium_name().hash(&mut key);
    }
    key.finish()
}
pub(super) fn draw(s: &Shell, c: &mut Canvas) {
    let mut cache = s.room_panel.borrow_mut();
    let mut r = frame(
        c.width(),
        c.height(),
        chat_reserve(c.height(), s.match_chat_height()),
    );

    let reveal = s.screen_alpha();
    r.y += ((1. - reveal) * 18.).round();
    let scale = paint::layout_scale().clamp(0.5, 2.);
    let size = (
        (r.w * scale).round().max(1.) as u32,
        (r.h * scale).round().max(1.) as u32,
    );
    let mouse = vec2(c.mouse.0 - r.x, c.mouse.1 - r.y);
    let blend = BLEND.with(|blend| {
        *blend.get_or_init(|| Blend::new().map(|blend| &*Box::leak(Box::new(blend))))
    });
    let frosted = blend.is_some() && super::glass::available();
    let mut hasher = DefaultHasher::new();
    (stamp(s, r, cache.first), super::glass::enabled(), frosted).hash(&mut hasher);
    let key = hasher.finish();
    if cache.size != size {
        let surface = render_target(size.0, size.1);
        surface.texture.set_filter(FilterMode::Linear);
        cache.surface = Some(surface);
        cache.size = size;
        cache.key = None;
    }
    if cache.key != Some(key) || cache.hovered != cache.hover(mouse) {
        push_camera_state();
        set_camera(&Camera2D {
            target: vec2(r.w / 2., r.h / 2.),
            zoom: vec2(2. / r.w, 2. / r.h),
            render_target: cache.surface.clone(),
            ..Default::default()
        });
        clear_background(BLANK);
        cache.hits.clear();
        super::glass::set_offscreen(true);
        if let Some(blend) = &blend {
            gl_use_material(&blend.paint);
        }
        let first = cache.first;
        paint_sheet(
            s,
            &mut Canvas {
                ui: c.ui,
                hits: &mut cache.hits,
                mouse: (mouse.x, mouse.y),
                now: c.now,
            },
            r.w,
            r.h,
            first,
            frosted,
        );
        gl_use_default_material();
        super::glass::set_offscreen(false);
        pop_camera_state();
        cache.key = Some(key);
        cache.hovered = cache.hover(mouse);
    }
    if frosted {
        super::glass::draw(r.x, r.y, r.w, r.h, 18., theme::get().PANEL_A);
    }
    let tint = match &blend {
        Some(blend) => {
            gl_use_material(&blend.show);
            Color::new(reveal, reveal, reveal, reveal)
        }
        None => Color::new(1., 1., 1., reveal),
    };
    draw_texture_ex(
        &cache.surface.as_ref().unwrap().texture,
        r.x,
        r.y,
        tint,
        DrawTextureParams {
            dest_size: Some(vec2(r.w, r.h)),
            ..Default::default()
        },
    );
    gl_use_default_material();
    c.hits.extend(cache.hits.iter().cloned().map(|mut hit| {
        hit.rect.x += r.x;
        hit.rect.y += r.y;
        hit
    }));
}
fn label(c: &Canvas, r: Rect, text: &str, size: f32, ink: Color, bold: bool) {
    let text = c.ui.truncate_ref(text, r.w.max(0.), size, bold);
    c.ui.text(&text, r.x, paint::baseline(r.y, r.h, size), size, ink, bold);
}
fn button(c: &mut Canvas, r: Rect, text: &str, ink: Color, style: Button, action: Option<Action>) {
    let enabled = action.is_some();
    let over = enabled && c.hovered(r.x, r.y, r.w, r.h);
    let p = theme::get();
    let (a, b) = match style {
        _ if !enabled => (p.INPUT_SOFT, p.INPUT),
        Button::Stop => (p.RED_A, p.RED_B),
        Button::Start => (p.BTN_HOVER_A, p.BTN_HOVER_B),
        _ if over => (p.BTN_HOVER_A, p.BTN_HOVER_B),
        _ => (p.BTN_A, p.BTN_B),
    };
    c.ui.fill_vgrad_round(r.x, r.y, r.w, r.h, 9., a, b);
    c.ui.stroke_round(
        r.x,
        r.y,
        r.w,
        r.h,
        9.,
        1.,
        p.accent(if over { 0.55 } else { 0.35 }),
    );
    use paint::icon;
    let glyph = match action {
        Some(Action::RoomRec) => Some(icon::CIRCLE),
        Some(Action::RoomLink) => Some(icon::LINK),
        Some(Action::RoomLeave) => Some(icon::LOGOUT),
        Some(Action::RoomStart) => Some(icon::PLAY),
        Some(Action::RoomStop) => Some(icon::STOP),
        Some(Action::RoomPause) => Some(if text == "Pause" {
            icon::PAUSE
        } else {
            icon::PLAY
        }),
        Some(Action::RoomLock) => Some(if text == "Lock" {
            icon::LOCK_OPEN
        } else {
            icon::LOCK
        }),
        _ => None,
    };
    let size = if r.h < 22. || r.w < 55. { 12. } else { 15. };
    let cy = r.y + r.h / 2.;
    let cx = r.x + r.w / 2.;
    let base = paint::baseline(r.y, r.h, size);
    if text == "▶" || text == "◀" {

        let d = if text == "▶" { 1. } else { -1. };
        c.ui.fill_triangle(
            (cx - 4. * d, cy - 5.),
            (cx + 5. * d, cy),
            (cx - 4. * d, cy + 5.),
            ink,
        );
    } else if let Some(icon) = glyph {
        let iw = if icon == icon::CIRCLE { 11. } else { size };
        let label = c.ui.truncate_ref(text, r.w - iw - 7., size, true);
        let lw = c.ui.width(&label, size, true);
        let left = cx - (iw + 3. + lw) / 2.;
        c.ui.icon(
            icon,
            left,
            base,
            iw,
            if icon == icon::CIRCLE {
                ink
            } else {
                p.TEXT_HEAD
            },
        );
        c.ui.text(&label, left + iw + 3., base, size, p.TEXT_HEAD, true);
    } else {
        let shown = c.ui.truncate_ref(text, r.w - 4., size, true);
        c.ui.text_centered(&shown, cx, base, size, ink, true);
    }
    if let Some(action) = action {
        c.hit(r.x, r.y, r.w, r.h, action);
    }
}
fn side_tool_action(match_started: bool, action: Action) -> Option<Action> {
    (!match_started).then_some(action)
}
fn paint_sheet(
    s: &Shell,
    c: &mut Canvas,
    w: f32,
    h: f32,
    first: [usize; 3],
    frosted: bool,
) {
    let p = theme::get();
    let compact = h < 350.;
    let pad = if w < 430. || compact {
        7.
    } else {
        [12., 16., 24.][s.settings.density.min(2)]
    };
    let inner = w - 2. * pad;
    if !frosted {
        c.ui.fill_linear_grad_round(0., 0., w, h, 18., 165., p.PANEL_A, p.PANEL_B);
    }
    c.ui.stroke_round(0.5, 0.5, w - 1., h - 1., 18., 1., p.accent(0.28));
    c.hit_blocker(0., 0., w, h);
    let admin = s.room.admin && s.replay.is_none();
    let mut right = w - pad;
    if s.replay.is_none() {
        for (label, width, action) in [
            ("Leave", 80., Action::RoomLeave),
            ("Link", 66., Action::RoomLink),
            ("Rec", 58., Action::RoomRec),
        ] {
            let bw = if w < 480. { width - 12. } else { width };
            right -= bw;
            button(
                c,
                Rect::new(right, pad, bw, 25.),
                label,
                if label == "Rec" && s.room.recording {
                    p.RED_A
                } else {
                    p.GOLD
                },
                Button::Normal,
                Some(action),
            );
            right -= 6.;
        }
    }
    let name = if s.room.name.is_empty() {
        "Room"
    } else {
        &s.room.name
    };
    let size = if w < 520. { 16. } else { 20. };
    let name = c.ui.truncate_ref(name, right - pad, size, true);
    c.ui.text_semibold(
        &name,
        pad,
        paint::baseline(pad + 2., 27., size),
        size,
        p.TEXT_HEAD,
    );
    c.ui.fill_rect(pad, pad + 31., inner, 3., p.BTN_A);
    let teams_y = pad + 34. + if compact { 7. } else { 20. };
    let bottom = h - if compact { 6. } else { 30. };
    let gap = if compact { 5. } else { 15. };
    let short = h < 240.;
    let settings_h = if short {
        52.
    } else if admin {
        84.
    } else {
        81.
    };
    let sy = bottom - if admin { 25. + gap } else { 0. } - settings_h;
    teams(
        s,
        c,
        Rect::new(pad, teams_y, inner, (sy - gap - teams_y).max(0.)),
        first,
        admin,
    );
    c.ui.fill_rect(pad, sy - 3., inner, 1., p.accent(0.15));
    let sw = inner.min(300.);
    let sx = (w - sw) / 2.;
    let editable = admin && !s.match_started;
    for (i, (name, n, time)) in [
        ("Time limit", s.room.time_limit, true),
        ("Score limit", s.room.score_limit, false),
    ]
    .into_iter()
    .enumerate()
    {
        let (x, y, lw, bw) = if short {
            (sx + i as f32 * sw / 2., sy, (sw / 2. - 47.).min(82.), 42.)
        } else {
            (sx, sy + i as f32 * 27., 90., 100.)
        };
        label(c, Rect::new(x, y, lw, 22.), name, 15., p.TEXT_SOFT, true);
        let bx = x + lw;
        c.ui.fill_round(bx, y, bw, 22., 7., p.INPUT);
        c.ui.text(
            LIMITS[n.min(14)],
            bx + 5.,
            paint::baseline(y, 22., 15.),
            15.,
            if editable { p.TEXT_MID } else { p.TEXT_DIM },
            false,
        );
        c.ui.fill_triangle(
            (bx + bw - 15., y + 9.),
            (bx + bw - 7., y + 9.),
            (bx + bw - 11., y + 14.),
            p.TEXT_DIM,
        );
        if editable {
            c.hit(bx, y, bw, 22., Action::RoomLimitMenu { time });
        }
    }
    let y = sy + if short { 27. } else { 54. };
    let stadium = s
        .game
        .as_ref()
        .map_or_else(|| s.stadium_name(), |g| g.stadium.name.as_str());
    label(
        c,
        Rect::new(sx, y, 90., 25.),
        "Stadium",
        15.,
        p.TEXT_SOFT,
        true,
    );
    label(
        c,
        Rect::new(sx + 90., y, sw - 90. - if admin { 64. } else { 0. }, 25.),
        stadium,
        15.,
        if s.game
            .as_ref()
            .is_some_and(|g| g.stadium.builtin_id.is_none())
        {
            p.GOLD
        } else {
            p.TEXT_MID
        },
        false,
    );
    if admin {
        button(
            c,
            Rect::new(sx + sw - 58., y, 58., 25.),
            "Pick",
            p.TEXT_HEAD,
            Button::Normal,
            editable.then_some(Action::RoomPickStadium),
        );
        if s.match_started {
            let paused = s.game.as_ref().is_some_and(|g| g.paused);
            button(
                c,
                Rect::new(w / 2. - 104., bottom - 25., 106., 25.),
                "Stop game",
                p.TEXT_HEAD,
                Button::Stop,
                Some(Action::RoomStop),
            );
            button(
                c,
                Rect::new(w / 2. + 8., bottom - 25., 96., 25.),
                if paused { "Resume" } else { "Pause" },
                p.TEXT_HEAD,
                Button::Normal,
                Some(Action::RoomPause),
            );
        } else {
            button(
                c,
                Rect::new(w / 2. - 56., bottom - 25., 112., 25.),
                "Start game",
                p.TEXT_HEAD,
                Button::Start,
                Some(Action::RoomStart),
            );
        }
    }
}
fn teams(s: &Shell, c: &mut Canvas, r: Rect, first: [usize; 3], admin: bool) {
    let palette = theme::get();
    let step = row_step(s.settings.density);
    let font = [12., 14., 14.5][s.settings.density.min(2)];
    let gap = 6.;
    let tool = if admin {
        (r.w / 10.).clamp(if r.w < 480. { 47. } else { 69. }, 80.)
    } else {
        0.
    };
    let lead = if admin { tool + gap } else { 0. };
    let col = ((r.w - lead - 2. * gap) / 3.).clamp(1., 220.);
    let used = lead + 3. * col + 2. * gap;
    let free = (r.w - used).max(0.);
    let spacer = if admin { free.min(83.) } else { 0. };
    let x = r.x + (free - spacer) / 2.;
    if admin {
        let bh = ((r.h - 9.) / 4.).clamp(12., 25.);
        let g = ((r.h - bh * 4.) / 3.).clamp(1., 6.);
        let y = r.y + (r.h - 4. * bh - 3. * g) / 2.;
        let ink = if s.match_started {
            palette.TEXT_DIM
        } else {
            palette.TEXT_HEAD
        };
        for (i, (name, action)) in [
            ("Auto", Action::RoomAuto),
            ("Rand", Action::RoomRand),
            (
                if s.room.locked { "Unlock" } else { "Lock" },
                Action::RoomLock,
            ),
            ("Reset", Action::RoomResetAll),
        ]
        .into_iter()
        .enumerate()
        {
            button(
                c,
                Rect::new(x, y + i as f32 * (bh + g), tool, bh),
                name,
                ink,
                Button::Normal,
                side_tool_action(s.match_started, action),
            );
        }
    }
    for (i, team) in TEAMS.into_iter().enumerate() {
        let lx = x + lead + i as f32 * (col + gap);
        let reset = admin && team != Team::Spectator;
        let rw = if reset {
            if col < 120. {
                20.
            } else {
                36.
            }
        } else {
            0.
        };
        let span = if reset { rw + gap } else { 0. };
        let jw = (col - span).clamp(1., if i == 1 { 122. } else { 100. });
        let start = lx + (col - span - jw) / 2.;
        let jx = start + if i == 2 { span } else { 0. };
        button(
            c,
            Rect::new(jx, r.y, jw, 25.),
            [
                "Red",
                if col < 100. { "Specs" } else { "Spectators" },
                "Blue",
            ][i],
            [
                palette.TEAM_RED_TEXT,
                palette.TEXT_HEAD,
                palette.TEAM_BLUE_TEXT,
            ][i],
            Button::Normal,
            (!s.room.locked && !s.match_started && s.replay.is_none())
                .then_some(Action::RoomJoinTeam(team)),
        );
        if reset {
            button(
                c,
                Rect::new(if i == 2 { start } else { start + jw + gap }, r.y, rw, 25.),
                if i == 2 { "◀" } else { "▶" },
                palette.TEXT_HEAD,
                Button::Normal,
                (!s.match_started).then_some(Action::RoomResetTeam(team)),
            );
        }
        let list = Rect::new(lx, r.y + 31., col, (r.h - 31.).max(0.));
        c.ui.fill_round(list.x, list.y, list.w, list.h, 12., palette.INPUT);
        c.ui.stroke_round(
            list.x,
            list.y,
            list.w,
            list.h,
            12.,
            1.,
            palette.accent(0.18),
        );
        if admin {
            c.hit_drop(lx, r.y, col, r.h, Action::RoomDrop(team));
        }
        let Some(game) = &s.game else { continue };
        let members = game.players.iter().filter(|p| p.team == team);
        let count = members.clone().count();
        let n = ((list.h - 4.).max(0.) / step) as usize;
        let max = count.saturating_sub(n);
        let begin = first[i].min(max);
        if max > 0 {
            c.wheel_area(list, WheelArea::Team(i), max);
        }
        let scroll = if max > 0 { 6. } else { 0. };
        for (row, p) in members.skip(begin).take(n).enumerate() {
            let y = list.y + 2. + step * row as f32;
            let x = lx + 2.;
            let w = col - 4. - scroll;
            let rh = step - 1.;
            let tag = if Some(p.id) == s.local {
                Some(&s.name_tag)
            } else {
                s.profiles.room_tag(&p.name)
            };
            if row % 2 == 1 {
                c.ui.fill_round(x, y, w, rh, 7., palette.accent(0.035));
            }
            if let Some(tag) = tag {
                super::settings_view::paint_name_tag(c.ui, Rect::new(x, y, w, rh), tag);
            }
            if c.hovered(x, y, w, rh) {
                c.ui.fill_round(x, y, w, rh, 7., palette.accent(0.12));
                c.ui.stroke_round(x, y, w, rh, 7., 1., palette.accent(0.28));
            }
            let flag = p
                .country
                .as_deref()
                .or_else(|| (Some(p.id) == s.local).then_some(s.country.as_str()));
            c.ui.flag(flag.unwrap_or(""), x + 4., y + (rh - 11.) / 2.);
            let ping = if Some(p.id) == s.local {
                s.fake_ping.map(i64::from)
            } else {
                None
            }
            .unwrap_or_else(|| i64::from(p.ping))
            .to_string();
            let pw = c.ui.width(&ping, font, false);
            let bold = p.is_admin || Some(p.id) == s.local;
            let name_x = x + 23.;
            let show_actions = admin && Some(p.id) != s.local && !p.is_admin;
            let (bw, gap) = (16., 3.);
            let actions_w = if show_actions { bw * 2. + gap + 4. } else { 0. };
            let ping_x = x + w - 4. - pw.max(30.);
            let name_w = (ping_x - actions_w - name_x - 2.).max(0.);
            label(
                c,
                Rect::new(name_x, y, name_w, rh),
                &p.name,
                font,
                if p.is_admin {
                    palette.GOLD
                } else {
                    palette.TEXT
                },
                bold,
            );
            if show_actions {
                let by = y + ((rh - 14.) / 2.).floor();
                let kx = (name_x + c.ui.width(&p.name, font, false) + 4.).min(ping_x - actions_w);
                for (i, (label_text, action, color)) in [
                    ("K", Action::RoomQuickKick(p.id), palette.RED_A),
                    ("B", Action::RoomQuickBan(p.id), palette.RED_B),
                ]
                .into_iter()
                .enumerate()
                {
                    let bx = kx + i as f32 * (bw + gap);
                    let hover = c.hovered(bx, by, bw, 14.);
                    c.ui.fill_round(
                        bx,
                        by,
                        bw,
                        14.,
                        4.,
                        if hover { palette.with_alpha(color, 0.34) } else { palette.with_alpha(color, 0.16) },
                    );
                    c.ui.stroke_round(bx, by, bw, 14., 4., 1., palette.with_alpha(color, if hover { 0.85 } else { 0.45 }));
                    c.ui.text_centered(label_text, bx + bw / 2., paint::baseline(by, 14., 10.), 10., color, true);
                    c.hit(bx, by, bw, 14., action);
                }
            }
            c.ui.text(
                &ping,
                x + w - 4. - pw,
                paint::baseline(y, rh, font),
                font,
                palette.TEXT_DIM,
                false,
            );
            c.hit(x, y, w, rh, Action::RoomRow(p.id));
            c.hit_right(x, y, w, rh, Action::RoomPlayerMenu(p.id));
        }
        if max > 0 && n > 0 {
            super::scrollbar::paint(
                c,
                super::scrollbar::Surface::Team(i),
                Rect::new(lx + col - 7., list.y, 7., list.h),
                begin as f32 * step,
                max as f32 * step,
                palette.accent(0.40),
            );
        }
    }
}

