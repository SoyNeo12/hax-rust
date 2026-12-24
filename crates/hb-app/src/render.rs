#[path = "render/circles.rs"]
mod circles;
use circles::Circles;
#[path = "render/marks.rs"]
mod marks;
#[path = "render/nets.rs"]
mod nets;
#[path = "render/pitch_image.rs"]
mod pitch_image;
#[path = "render/walls.rs"]
mod walls;
use crate::content::{
    field_bg, field_texture, game_sprites,
    image_fit::{ImageFit, ImageKind},
};
use crate::ui::{SettingsState, Ui};
use hb_core::view::{follow, Viewport};
use hb_core::{BackgroundKind, DiscKind, Game, Rgba, Stadium, Team, Vec2};
use macroquad::prelude::*;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;

pub(crate) const BATCH_VERTICES: usize = 768;
pub(crate) const BATCH_INDICES: usize = 1536;

struct Camera {
    center: Vec2,
    zoom: f64,
    offset_y: f32,
}
impl Camera {
    fn matrix(&self, w: f32, h: f32) -> Mat4 {
        let (x, y) = self.to_screen(Vec2::ZERO, w, h);
        let z = self.zoom as f32;
        Mat4::from_translation(vec3(x, y, 0.)) * Mat4::from_scale(vec3(z, z, 1.))
    }
    fn to_screen(&self, p: Vec2, width: f32, _height: f32) -> (f32, f32) {
        (
            (width as f64 * 0.5 + (p.x - self.center.x) * self.zoom) as f32,
            self.offset_y + ((p.y - self.center.y) * self.zoom) as f32,
        )
    }
}
fn rgba(c: Rgba) -> Color {
    Color::from_rgba(c.r, c.g, c.b, c.a)
}

fn canvas_rgb(c: Rgba) -> Color {
    rgb(c.to_wire() as u32)
}
fn rgb(n: u32) -> Color {
    rgba(Rgba::from_rgb_u32(n))
}

fn small_i32_text(value: i32, buf: &mut [u8; 12]) -> &str {
    use std::io::Write;
    let mut cursor = std::io::Cursor::new(&mut buf[..]);
    let _ = write!(cursor, "{value}");
    let n = cursor.position() as usize;
    std::str::from_utf8(&buf[..n]).unwrap_or("")
}

#[derive(Default)]
pub struct MatchView {
    center: Vec2,
    surface: Option<RenderTarget>,
    circles: Option<Circles>,
    images: MatchImages,
    pitch_image: pitch_image::PitchImage,
    marks: Option<marks::Marks>,
    nets: nets::Nets,
    walls: walls::Walls,
}
impl MatchView {
    pub fn draw(
        &mut self,
        ui: &Ui,
        game: &Game,
        confirmed: &Game,
        settings: &SettingsState,
        local: Option<u32>,
        chat: f64,
        dt: f64,
        frozen: bool,
    ) -> bool {
        let w = crate::ui::paint::layout_width();
        let h = crate::ui::paint::layout_height();
        if !game.is_running() {
            ui.background();
            *self = Self::default();
            return true;
        }
        let dpr = crate::ui::paint::layout_scale();
        let vp = Viewport::new(
            Vec2::new(w.into(), h.into()),
            dpr.into(),
            settings.viewmode,
            settings.res_scale,
            settings.game_res,
            game.stadium.max_view_width,
            chat,
        );
        let (rw, rh) = vp.raster;
        let current = self
            .surface
            .as_ref()
            .is_some_and(|t| t.texture.width() == rw as f32 && t.texture.height() == rh as f32);

        let repaint = !frozen || !current;
        let offscreen = frozen
            || dpr != 1.
            || rw as f32 != w
            || rh as f32 != h
            || vp.size.x != w as f64
            || vp.size.y != h as f64;
        if offscreen {
            if vp.size.x != w as f64 || vp.size.y != h as f64 {
                draw_rectangle(0., 0., w, h, rgb(0x2e343c));
            }
            if !current {
                self.surface = Some(render_target(rw, rh));
            }
            if !current {
                self.surface
                    .as_ref()
                    .unwrap()
                    .texture
                    .set_filter(FilterMode::Linear);
            }
        } else {
            self.surface = None;
        }
        if repaint {
            if let Some(target) = &self.surface {
                push_camera_state();
                set_camera(&Camera2D {
                    target: vec2(rw as f32 * 0.5, rh as f32 * 0.5),
                    zoom: vec2(2. / rw as f32, 2. / rh as f32),
                    render_target: Some(target.clone()),
                    ..Default::default()
                });
            }
            self.paint_canvas(ui, game, confirmed, settings, local, vp, dt);
            if self.surface.is_some() {
                pop_camera_state();
            }
        }
        if let Some(target) = &self.surface {
            draw_texture_ex(
                &target.texture,
                vp.origin.x as f32,
                vp.origin.y as f32,
                WHITE,
                DrawTextureParams {
                    dest_size: Some(vec2(vp.size.x as f32, vp.size.y as f32)),
                    ..Default::default()
                },
            );
        }
        repaint
    }
    pub(crate) fn snap_to_ball(&mut self, game: &Game) {
        *self = Self::default();
        if let Some(d) = game.discs.get(game.ball) {
            self.center = d.pos;
        }
    }
    pub(crate) fn paint_canvas(
        &mut self,
        ui: &Ui,
        game: &Game,
        confirmed: &Game,
        settings: &SettingsState,
        local: Option<u32>,
        vp: Viewport,
        dt: f64,
    ) {
        if !game.is_running() {
            ui.background();
            return;
        }
        let (rw, rh) = vp.raster;
        let (w, h) = (rw as f32, rh as f32);
        follow(
            &mut self.center,
            game,
            local,
            vp.world_size,
            dt,
            settings.camera_smoothing(),
        );
        let cam = Camera {
            center: self.center,
            zoom: vp.zoom,
            offset_y: vp.center_y as f32,
        };
        let circles = self.circles.get_or_insert_with(Circles::default);
        draw_background(
            ui,
            &game.stadium,
            &cam,
            w,
            h,
            settings,
            circles,
            &mut self.pitch_image,
        );
        self.nets.prepare(game, settings.goal_net, dt);
        self.walls
            .draw(&game.stadium, &cam, w, h, settings, &self.nets);
        if settings.opt_field {
            self.marks = None;
        } else {
            self.marks
                .get_or_insert_with(Default::default)
                .draw(&cam, w, h, game, local, dt);
        }
        self.nets.draw(&cam, w, h, false);
        for j in &game.stadium.joints {
            if let (Some(a), Some(b)) = (game.discs.get(j.disc0), game.discs.get(j.disc1)) {
                if j.color.a != 0 {
                    let pa = cam.to_screen(a.pos, w, h);
                    let pb = cam.to_screen(b.pos, w, h);
                    draw_line(pa.0, pa.1, pb.0, pb.1, cam.zoom as f32, rgba(j.color));
                }
            }
        }
        self.images.prepare(game, settings, local);
        if let Some(d) = game.discs.get(game.ball) {
            let ball = crate::content::ball_style::style();
            let ink = if ball.mode == crate::content::ball_style::BallMode::Color {
                ball.color
            } else {
                rgba(d.color)
            };
            arrow(&cam, vp.world_size, w, h, d.pos, ink);
        }
        for p in &game.players {
            if let Some(d) = game.discs.get(p.disc) {
                arrow(
                    &cam,
                    vp.world_size,
                    w,
                    h,
                    d.pos,
                    rgba(p.team.default_color()),
                );
            }
        }
        draw_discs(
            ui,
            game,
            &cam,
            w,
            h,
            settings,
            local,
            &self.images,
            circles,
        );
        self.nets.draw(&cam, w, h, true);

        let pause = confirmed.pause_ticks();
        let label = if pause > 0 {
            Some("Game Paused")
        } else if confirmed.show_goal_banner() {
            Some(if confirmed.kickoff_team == Team::Red {
                "Blue Scores!"
            } else {
                "Red Scores!"
            })
        } else if confirmed.match_state == hb_core::physics::MatchState::Ended {
            Some(if confirmed.score_red > confirmed.score_blue {
                "Red is Victorious!"
            } else {
                "Blue is Victorious!"
            })
        } else {
            None
        };
        if let Some(label) = label {
            let size = (32. * h / 610.).clamp(10., 54.);
            ui.text_centered(label, w / 2. + 1., cam.offset_y + 1., size, BLACK, true);
            ui.text_centered(label, w / 2., cam.offset_y, size, WHITE, true);
            if (1..120).contains(&pause) {
                let len = 200. * (pause as f32 / 120.);
                draw_rectangle((w - len) / 2., cam.offset_y + 100., len, 20., WHITE);
            }
        }
    }
}

fn arrow(camera: &Camera, world: Vec2, w: f32, h: f32, pos: Vec2, color: Color) {
    let half = world * 0.5 - Vec2::new(25., 25.);
    let dx = (pos.x - camera.center.x).clamp(-half.x.max(0.), half.x.max(0.));
    let dy = (pos.y - camera.center.y).clamp(-half.y.max(0.), half.y.max(0.));
    let p = camera.center + Vec2::new(dx, dy);
    let d = pos - p;
    if d.length_sq() <= 900. {
        return;
    }
    let n = d.normalized();
    for (offset, color) in [(2., Color::new(0., 0., 0., 0.5)), (-2., color)] {
        let v = p + Vec2::new(offset, offset);
        let point = |p| {
            let (x, y) = camera.to_screen(p, w, h);
            vec2(x, y)
        };
        draw_triangle(
            point(v + n * 15.),
            point(v + n.perp() * 7.),
            point(v - n.perp() * 7.),
            color,
        );
    }
}

fn outside_pitch(w: f32, h: f32, pitch: Rect, corner: f32, mut draw: impl FnMut(Rect)) {
    let inset = corner.clamp(0., pitch.w.min(pitch.h) / 2.) + 1.;
    let x0 = (pitch.x + inset).ceil().clamp(0., w);
    let x1 = (pitch.right() - inset).floor().clamp(0., w);
    let y0 = (pitch.y + 1.).ceil().clamp(0., h);
    let y1 = (pitch.bottom() - 1.).floor().clamp(0., h);
    if x1 <= x0 || y1 <= y0 {
        draw(Rect::new(0., 0., w, h));
        return;
    }
    for r in [
        Rect::new(0., 0., w, y0),
        Rect::new(0., y1, w, h - y1),
        Rect::new(0., y0, x0, y1 - y0),
        Rect::new(x1, y0, w - x1, y1 - y0),
    ] {
        if r.w > 0. && r.h > 0. {
            draw(r);
        }
    }
}

fn draw_background(
    ui: &Ui,
    stadium: &std::sync::Arc<Stadium>,
    camera: &Camera,
    width: f32,
    height: f32,
    settings: &SettingsState,
    circles: &mut Circles,
    clip: &mut pitch_image::PitchImage,
) {
    let bg = &stadium.background;
    let z = camera.zoom as f32;
    let (w, h) = (bg.width as f32, bg.height as f32);
    let (cx, cy) = camera.to_screen(Vec2::ZERO, width, height);
    let (left, top, rw, rh) = (cx - w * z, cy - h * z, 2. * w * z, 2. * h * z);
    let corner = if settings.opt_straight {
        0.
    } else {
        bg.corner_radius as f32 * z
    };

    let surround = |r: Rect| {
        if bg.kind == BackgroundKind::Hockey && !settings.opt_field {
            draw_texture_ex(
                field_texture::hockey_surround(),
                r.x,
                r.y,
                WHITE,
                DrawTextureParams {
                    dest_size: Some(vec2(r.w, r.h)),
                    source: Some(Rect::new(
                        (r.x - cx) / (2. * z),
                        (r.y - cy) / (2. * z),
                        r.w / (2. * z),
                        r.h / (2. * z),
                    )),
                    ..Default::default()
                },
            );
        } else {
            draw_rectangle(r.x, r.y, r.w, r.h, canvas_rgb(bg.color));
        }
    };
    if bg.kind == BackgroundKind::None || w <= 0. || h <= 0. {
        surround(Rect::new(0., 0., width, height));

        if let Some(image) = field_bg::active_texture()
            .filter(|image| !clip.draw(image, stadium, camera, width, height))
        {
            let hw = if w > 0. { w } else { stadium.width as f32 } * z;
            let hh = if h > 0. { h } else { stadium.height as f32 } * z;
            ui.draw_texture_round4(
                &image,
                cx - hw,
                cy - hh,
                2. * hw,
                2. * hh,
                [corner; 4],
                None,
                WHITE,
            );
        }
        return;
    }
    outside_pitch(
        width,
        height,
        Rect::new(left, top, rw, rh),
        corner,
        surround,
    );
    if settings.opt_field {
        ui.fill_round(
            left,
            top,
            rw,
            rh,
            corner,
            if bg.kind == BackgroundKind::Grass {
                rgb(0x718c5a)
            } else {
                rgb(0x555555)
            },
        );
    } else if let Some(tile) = field_texture::tile(bg.kind) {
        ui.draw_texture_round4(
            tile,
            left,
            top,
            rw,
            rh,
            [corner; 4],
            Some(Rect::new(-w / 2., -h / 2., w, h)),
            WHITE,
        );
    }
    if let Some(image) =
        field_bg::active_texture().filter(|image| !clip.draw(image, stadium, camera, width, height))
    {
        let (tw, th) = (image.width(), image.height());
        let source = Rect::new(
            tw * 125. / (w + 250.),
            th * 125. / (h + 250.),
            tw * w / (w + 250.),
            th * h / (h + 250.),
        );
        ui.draw_texture_round4(&image, left, top, rw, rh, [corner; 4], Some(source), WHITE);
    }
    let grass = bg.kind == BackgroundKind::Grass;
    let col = rgb(if grass { 0xc7e6bd } else { 0xe9cc6e });
    let pen = if settings.opt_lines { (z * 1.5).max(1.5) } else { z * 3. };

    if settings.opt_lines && corner == 0. {
        pixel_border(left, top, rw, rh, pen, col);
    } else {
        ui.stroke_round(
            left - pen / 2.,
            top - pen / 2.,
            rw + pen,
            rh + pen,
            corner,
            pen,
            col,
        );
    }
    let radius = bg.kick_off_radius as f32 * z;
    let mut arc = |x: f32, half: Option<bool>, color: Color| {
        if settings.opt_straight && radius > 0. {

            draw_line(cx, cy - radius, cx, cy + radius, pen, color);
        } else if radius > 0. {
            circles.midfield(cx, cy, radius, pen, half, color);
        }
        if x != 0. {
            draw_line(cx + x * z, top, cx + x * z, top + rh, pen, color);
        }
    };
    if grass {
        draw_line(cx, top, cx, top + rh, pen, col);
        arc(0., None, col);
    } else {

        let period = 30. * z;
        let mut y = top + ((-top / period).floor().max(0.)) * period;
        while y < (top + rh).min(height) {
            draw_line(cx, y, cx, (y + period / 2.).min(top + rh), pen, col);
            y += period;
        }
        let gl = if bg.goal_line >= bg.corner_radius {
            w - bg.goal_line as f32
        } else {
            0.
        };
        arc(gl, Some(false), rgb(0x5689e5));
        arc(-gl, Some(true), rgb(0xe56e56));
    }
}
/// Rectangular pitch outline made of four solid bars, centred on the pitch edge.
///
/// macroquad's `draw_rectangle_lines` only fills `thickness / 2` of the border and
/// without antialiasing, so with the simplified-lines pen (1.5 px) the bar was 0.75 px
/// wide and, depending on camera position and zoom, covered no pixel centre at all:
/// the walls vanished. Whole-pixel widths and edges snapped to the grid keep the
/// outline at least one pixel thick and stable while the camera moves.
fn pixel_border(left: f32, top: f32, width: f32, height: f32, pen: f32, color: Color) {
    let thickness = pen.round().max(1.);
    let before = (thickness / 2.).floor();
    let x0 = left.round() - before;
    let y0 = top.round() - before;
    let x1 = (left + width).round() - before;
    let y1 = (top + height).round() - before;
    let (outer_w, inner_h) = (x1 - x0 + thickness, y1 - y0 - thickness);
    draw_rectangle(x0, y0, outer_w, thickness, color);
    draw_rectangle(x0, y1, outer_w, thickness, color);
    if inner_h > 0. {
        draw_rectangle(x0, y0 + thickness, thickness, inner_h, color);
        draw_rectangle(x1, y0 + thickness, thickness, inner_h, color);
    }
}

fn draw_segments(
    stadium: &Stadium,
    camera: &Camera,
    width: f32,
    height: f32,
    settings: &SettingsState,
    nets: &nets::Nets,
) {
    let zoom = camera.zoom as f32;
    let pen = if settings.opt_lines {
        (zoom * 1.5).max(1.5)
    } else {
        zoom * 3.
    };

    let padding = pen * 0.5 + 1.0;
    for (i, s) in stadium.segments.iter().enumerate() {
        if nets.hidden(i) || !s.vis {
            continue;
        }
        let color = canvas_rgb(s.color);
        let mut line = |a, b| {
            let a = camera.to_screen(a, width, height);
            let b = camera.to_screen(b, width, height);
            if line_intersects_viewport(a, b, padding, width, height) {
                draw_line(a.0, a.1, b.0, b.1, pen, color);
            }
        };
        if settings.opt_straight {
            walls::straight_edges(stadium, s, &mut line);
        } else {
            for l in &s.lines {
                line(l.a, l.b);
            }
        }
    }
}

fn line_intersects_viewport(
    a: (f32, f32),
    b: (f32, f32),
    padding: f32,
    width: f32,
    height: f32,
) -> bool {
    intersects_viewport(
        (a.0 + b.0) * 0.5,
        (a.1 + b.1) * 0.5,
        (a.0 - b.0).abs() * 0.5 + padding.max(0.0),
        (a.1 - b.1).abs() * 0.5 + padding.max(0.0),
        width,
        height,
    )
}

fn draw_aura(
    circles: &mut Circles,
    cx: f32,
    cy: f32,
    radius: f32,
    team: Option<hb_core::Team>,
    style: usize,
    texture: Option<&Texture2D>,
    reduced: bool,
) {
    if let Some(texture) = texture {
        let id = game_sprites::aura_style_id(style);
        let factor = crate::content::settings::aura::panda_aura_img_factor(id, 1.0) as f32;
        let size = (radius * 3.0 * factor).max(1.0);
        draw_texture_ex(
            texture,
            cx - size / 2.0,
            cy - size / 2.0,
            WHITE,
            DrawTextureParams {
                dest_size: Some(vec2(size, size)),
                rotation: if reduced {
                    0.0
                } else {
                    get_time() as f32 * 2.6
                },
                ..Default::default()
            },
        );
        return;
    }
    let _ = team;
    circles.fill(cx, cy, radius * 0.96, Color::new(1., 1., 1., 0.07));
    if style == 0 {
        circles.outline(cx, cy, radius, 1., Color::new(1., 1., 1., 0.3));
    } else {
        let t = if reduced { 0. } else { get_time() as f32 };
        let pulse = 0.35 + 0.3 * (t * 6.).sin();
        circles.outline(
            cx,
            cy,
            radius * (1. - 0.25 * pulse),
            2.,
            Color::new(1., 1., 1., pulse),
        );
    }
}

struct PlayerImage {
    name: String,
    number: i32,
    number_text: String,
    texture: Option<Texture2D>,
}

impl PlayerImage {
    fn update_number(&mut self, number: i32) {
        if self.number != number {
            self.number = number;
            self.number_text = number.to_string();
        }
    }
}

struct PreparedPlayerImage {
    id: u32,
    name: String,
    pixels: Option<image::RgbaImage>,
}

#[derive(Default)]
pub(crate) struct MatchImages {
    revision: Option<(u64, usize, Option<u32>, bool, bool)>,
    aura: Option<Texture2D>,
    ball: Option<Texture2D>,
    kits: [Option<(hb_core::physics::TeamColors, Texture2D)>; 2],
    players: HashMap<u32, PlayerImage>,
    pending_players: HashMap<u32, String>,
    prepared_players: VecDeque<PreparedPlayerImage>,
    photo_worker: Option<Receiver<Vec<PreparedPlayerImage>>>,
    photo_cancel: Option<Arc<AtomicBool>>,
}

impl Drop for MatchImages {
    fn drop(&mut self) {
        if let Some(cancel) = &self.photo_cancel {
            cancel.store(true, Ordering::Relaxed);
        }
    }
}

impl MatchImages {
    fn prepare(&mut self, game: &Game, settings: &crate::ui::SettingsState, local: Option<u32>) {
        use crate::content::{image_data, local_storage};
        for (slot, kit) in self.kits.iter_mut().zip([&game.red_kit, &game.blue_kit]) {
            if settings.opt_avatars || !settings.team_colors || kit.colors.len() < 2 {
                *slot = None;
            } else if !slot.as_ref().is_some_and(|(old, _)| old == kit) {
                *slot = Some((kit.clone(), kit_sprite(kit)));
            }
        }

        let key = (
            local_storage::match_image_revision(),
            settings.aura_style,
            local,
            settings.opt_avatars,
            settings.opt_disc,
        );
        let changed = self.revision != Some(key);
        if changed {
            self.revision = Some(key);
            self.players.clear();
            self.pending_players.clear();
            self.prepared_players.clear();
            if let Some(cancel) = self.photo_cancel.take() {
                cancel.store(true, Ordering::Relaxed);
            }
            self.photo_worker = None;
            self.aura = if settings.opt_disc {
                None
            } else {
                game_sprites::aura_texture(settings.aura_style)
            };
            self.ball = if crate::content::ball_style::BallMode::load()
                == crate::content::ball_style::BallMode::Image
            {
                image_data::saved_ball()
            } else {
                None
            };
        }
        if settings.opt_avatars {
            return;
        }

        match self.photo_worker.as_ref().map(Receiver::try_recv) {
            Some(Ok(prepared)) => {
                self.photo_worker = None;
                self.photo_cancel = None;
                self.prepared_players.extend(prepared);
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.photo_worker = None;
                self.photo_cancel = None;
                self.pending_players.clear();
            }
            Some(Err(TryRecvError::Empty)) | None => {}
        }

        let visible_players = || game.players.iter().filter(|p| p.disc < game.discs.len());
        let all_cached = visible_players().count() == self.players.len()
            && visible_players().all(|p| {
                self.players
                    .get(&p.id)
                    .is_some_and(|cached| cached.name == p.name)
            });
        if !changed
            && all_cached
            && self.pending_players.is_empty()
            && self.prepared_players.is_empty()
            && self.photo_worker.is_none()
        {
            for p in visible_players() {
                if let Some(image) = self.players.get_mut(&p.id) {
                    image.update_number(p.number);
                }
            }
            return;
        }
        let visible: Vec<_> = visible_players().collect();
        let visible_by_id: HashMap<_, _> = visible
            .iter()
            .map(|player| (player.id, *player))
            .collect();
        if !changed {
            self.players.retain(|id, cached| {
                visible_by_id
                    .get(id)
                    .is_some_and(|player| player.name.as_str() == cached.name.as_str())
            });
            self.pending_players.retain(|id, name| {
                visible_by_id
                    .get(id)
                    .is_some_and(|player| player.name.as_str() == name.as_str())
            });
            self.prepared_players.retain(|prepared| {
                visible_by_id
                    .get(&prepared.id)
                    .is_some_and(|player| player.name.as_str() == prepared.name.as_str())
            });
        }
        for p in &visible {
            if let Some(image) = self.players.get_mut(&p.id) {
                image.update_number(p.number);
            }
        }

        // Texture uploads wait for a frame without a key press.
        let uploads = if crate::latency::input_frame() { 0 } else { 2 };
        for _ in 0..uploads {
            let Some(prepared) = self.prepared_players.pop_front() else {
                break;
            };
            self.pending_players.remove(&prepared.id);
            let Some(player) = visible_by_id
                .get(&prepared.id)
                .copied()
                .filter(|p| p.name.as_str() == prepared.name.as_str())
            else {
                continue;
            };
            let texture = prepared.pixels.map(|pixels| {
                let (width, height) = pixels.dimensions();
                Texture2D::from_rgba8(width as u16, height as u16, pixels.as_raw())
            });
            self.players.insert(
                player.id,
                PlayerImage {
                    name: player.name.clone(),
                    number: player.number,
                    number_text: player.number.to_string(),
                    texture,
                },
            );
        }

        let all_cached = visible.len() == self.players.len()
            && visible.iter().all(|p| {
                self.players
                    .get(&p.id)
                    .is_some_and(|cached| cached.name == p.name)
            });
        if all_cached || self.photo_worker.is_some() || !self.prepared_players.is_empty() {
            return;
        }

        let local_fit = ImageFit::load(ImageKind::Avatar);
        let mut jobs = Vec::new();
        for p in &visible {
            if self.players.contains_key(&p.id) || self.pending_players.contains_key(&p.id) {
                continue;
            }
            self.pending_players.insert(p.id, p.name.clone());
            jobs.push((p.id, p.name.clone(), Some(p.id) == local));
        }
        if jobs.is_empty() {
            return;
        }
        let (sender, receiver) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let worker_cancel = Arc::clone(&cancel);
        self.photo_worker = Some(receiver);
        self.photo_cancel = Some(cancel);
        let worker = std::thread::Builder::new()
            .name("match-avatar-prepare".into())
            .spawn(move || {
                if worker_cancel.load(Ordering::Relaxed) {
                    return;
                }

                let remote_names: HashSet<_> = jobs
                    .iter()
                    .filter(|job| !job.2)
                    .map(|job| job.1.to_lowercase())
                    .collect();
                let remote = if remote_names.is_empty() {
                    HashMap::new()
                } else {
                    let raw = local_storage::with_value("pandaRemoteCache", |raw| {
                        raw.map(str::to_owned)
                    });
                    raw.as_deref()
                        .and_then(|raw| roster_photos(raw, &remote_names).ok())
                        .unwrap_or_default()
                };
                if worker_cancel.load(Ordering::Relaxed) {
                    return;
                }
                let local_uri = jobs
                    .iter()
                    .any(|(_, _, is_local)| *is_local)
                    .then(|| local_storage::get("pandaAvatar"))
                    .flatten();
                let mut prepared = Vec::with_capacity(jobs.len());
                for (id, name, is_local) in jobs {
                    if worker_cancel.load(Ordering::Relaxed) {
                        return;
                    }
                    let uri = if is_local {
                        local_uri.as_ref()
                    } else {
                        remote.get(&name.to_lowercase())
                    };
                    let pixels = uri.and_then(|uri| {
                        image_data::fitted_rgba(
                            uri,
                            if is_local { local_fit } else { ImageFit::default() },
                            image_data::FitTextureMode::AvatarDisc,
                        )
                    });
                    prepared.push(PreparedPlayerImage { id, name, pixels });
                }
                if !worker_cancel.load(Ordering::Relaxed) {
                    let _ = sender.send(prepared);
                }
        });
        if worker.is_err() {
            if let Some(cancel) = self.photo_cancel.take() {
                cancel.store(true, Ordering::Relaxed);
            }
            self.photo_worker = None;
            self.pending_players.clear();
        }
    }
}

pub(crate) fn roster_photos(
    raw: &str,
    names: &HashSet<String>,
) -> serde_json::Result<HashMap<String, String>> {
    use serde::de::{Deserializer, IgnoredAny, MapAccess, Visitor};
    struct Photos<'a>(&'a HashSet<String>);
    impl<'de> Visitor<'de> for Photos<'_> {
        type Value = HashMap<String, String>;
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("profile dictionary")
        }
        fn visit_map<A: MapAccess<'de>>(self, mut a: A) -> Result<Self::Value, A::Error> {
            #[derive(serde::Deserialize)]
            struct Profile {
                ava: Option<serde_json::Value>,
            }
            let mut out = HashMap::new();
            while let Some(key) = a.next_key::<String>()? {
                let name = key.to_lowercase();
                if self.0.contains(&name) {
                    if let Some(serde_json::Value::String(uri)) = a.next_value::<Profile>()?.ava {
                        if uri.len() <= 24 * 1024 * 1024 {
                            out.insert(name, uri);
                        }
                    }
                } else {
                    a.next_value::<IgnoredAny>()?;
                }
            }
            Ok(out)
        }
    }
    serde_json::Deserializer::from_str(raw).deserialize_map(Photos(names))
}

fn sprite(tex: &Texture2D, cx: f32, cy: f32, r: f32) {
    draw_texture_ex(
        tex,
        cx - r,
        cy - r,
        WHITE,
        DrawTextureParams {
            dest_size: Some(vec2(r * 2., r * 2.)),
            ..Default::default()
        },
    );
}

fn kit_sprite(kit: &hb_core::physics::TeamColors) -> Texture2D {
    const N: usize = 64;
    let mut image = [0u8; N * N * 4];
    let (s, c) = (kit.angle as f32 * std::f32::consts::PI / 128.).sin_cos();
    let stripes = &kit.colors[..kit.colors.len().min(3)];
    for (i, pixel) in image.chunks_exact_mut(4).enumerate() {
        let x = (i % N) as f32 + 0.5 - 32.;
        let y = (i / N) as f32 + 0.5 - 32.;
        let alpha = (32. - x.hypot(y)).clamp(0., 1.);
        let stripe = (((x * c + y * s + 32.) / 64.) * stripes.len() as f32) as usize;
        let col = Rgba::from_rgb_u32(stripes[stripe.min(stripes.len() - 1)] as u32);
        pixel.copy_from_slice(&[col.r, col.g, col.b, (alpha * 255.) as u8]);
    }
    let tex = Texture2D::from_rgba8(64, 64, &image);
    tex.set_filter(FilterMode::Linear);
    tex
}

fn intersects_viewport(
    cx: f32,
    cy: f32,
    half_width: f32,
    half_height: f32,
    width: f32,
    height: f32,
) -> bool {
    cx + half_width >= 0.0
        && cx - half_width <= width
        && cy + half_height >= 0.0
        && cy - half_height <= height
}

fn draw_discs(
    ui: &Ui,
    game: &Game,
    camera: &Camera,
    width: f32,
    height: f32,
    settings: &SettingsState,
    local: Option<u32>,
    images: &MatchImages,
    circles: &mut Circles,
) {
    let z = camera.zoom as f32;
    let thick = if settings.opt_lines { z.max(1.0) } else { 2. * z };
    let ball_style = crate::content::ball_style::style();
    let (ball_mode, ball_color) = (ball_style.mode, ball_style.color);
    let screen = |p| camera.to_screen(p, width, height);
    for player in &game.players {
        let Some(d) = game.discs.get(player.disc) else {
            continue;
        };
        let (cx, cy) = screen(d.pos);
        if player.typing
            && settings.show_indicators
            && intersects_viewport(cx, cy - 27.5 * z, 9. * z, 7.5 * z, width, height)
        {
            let tex = game_sprites::typing();
            draw_texture_ex(
                tex,
                cx - 9. * z,
                cy - 35. * z,
                WHITE,
                DrawTextureParams {
                    dest_size: Some(vec2(18. * z, 15. * z)),
                    ..Default::default()
                },
            );
        }
        if Some(player.id) != local && !settings.opt_names {
            let size = 13. * z;
            let label_y = cy + 30.5 * z;
            let label_width = ui.width(&player.name, size, false);
            if intersects_viewport(
                cx,
                label_y,
                label_width * 0.5,
                size * 1.5,
                width,
                height,
            ) {
                ui.text(&player.name, cx - label_width * 0.5, label_y, size, WHITE, false);
            }
        }
    }
    if !settings.opt_disc {
        if let Some((p, d)) = local
            .and_then(|id| game.player(id))
            .and_then(|p| Some((p, game.discs.get(p.disc)?)))
        {
            let (cx, cy) = screen(d.pos);
            let radius = 28. * z;
            if intersects_viewport(cx, cy, radius, radius, width, height) {
                draw_aura(
                    circles,
                    cx,
                    cy,
                    radius,
                    Some(p.team),
                    settings.aura_style,
                    images.aura.as_ref(),
                    crate::ui::anim::reduced(),
                );
            }
        }
    }

    // Balls and other discs go first: players are painted on top of them, as in HaxBall.
    for (index, d) in game.discs.iter().enumerate() {
        if matches!(d.kind, DiscKind::Player(_)) {
            continue;
        }
        if d.radius < 0. {
            break;
        }
        let (cx, cy) = screen(d.pos);
        let r = d.radius as f32 * z;
        if r <= 0. {
            continue;
        }
        let selected = usize::try_from(game.stadium.visual_ball_disc) == Ok(index);
        if selected {
            use crate::content::ball_style::BallMode;
            match ball_mode {
                BallMode::Color => circles.fill(cx, cy, r, ball_color),
                BallMode::Image => {
                    if let Some(tex) = images.ball.as_ref() {
                        sprite(tex, cx, cy, r);
                    } else if d.color.a != 0 {
                        circles.fill(cx, cy, r, rgba(d.color));
                    }
                }
                BallMode::Normal => {
                    if d.color.a != 0 {
                        circles.fill(cx, cy, r, rgba(d.color));
                    }
                }
            }
        } else if d.color.a != 0 {
            circles.fill(cx, cy, r, rgba(d.color));
        }
        circles.outline(cx, cy, r, thick, BLACK);
    }
    for p in &game.players {
        let Some(d) = game.discs.get(p.disc) else {
            continue;
        };
        let r = d.radius as f32 * z;
        if r <= 0. {
            continue;
        }
        let (cx, cy) = screen(d.pos);
        if !intersects_viewport(cx, cy, r + thick, r + thick, width, height) {
            continue;
        }
        let base = p.team.default_color();
        let hide = settings.opt_avatars;
        let player_image = images.players.get(&p.id);
        if hide {
            let tint = |v: u8| v + ((255 - v) / 4);
            circles.fill(
                cx,
                cy,
                r,
                Color::from_rgba(tint(base.r), tint(base.g), tint(base.b), 255),
            );
        } else if let Some(tex) = player_image.and_then(|image| image.texture.as_ref()) {
            sprite(tex, cx, cy, r);
        } else {
            let kit = game
                .kit(p.team)
                .filter(|k| settings.team_colors && !k.colors.is_empty());
            if let Some((_, tex)) = &images.kits[usize::from(p.team == Team::Blue)] {
                sprite(tex, cx, cy, r);
            } else {
                circles.fill(
                    cx,
                    cy,
                    r,
                    kit.map_or(rgba(base), |k| rgb(k.colors[0] as u32)),
                );
            }
            let avatar = p
                .host_avatar
                .as_deref()
                .or(p.avatar.as_deref())
                .filter(|_| settings.show_avatars);
            let mut fallback_buf = [0u8; 12];
            let fallback_number = if avatar.is_none() && player_image.is_none() {
                Some(small_i32_text(p.number, &mut fallback_buf))
            } else {
                None
            };
            let text = match avatar {
                Some(s) => s,
                None => player_image
                    .map(|image| image.number_text.as_str())
                    .or(fallback_number)
                    .unwrap_or(""),
            };
            ui.disc_avatar(
                text,
                cx,
                cy,
                1.0625 * r,
                kit.map_or(WHITE, |k| rgb(k.text as u32)),
            );
        }
        let ready = game.pause_ticks() == 0
            && p.kick_triggered
            && p.kick_cooldown == 0
            && p.kick_burst >= 0;
        if ready || !hide {
            circles.outline(cx, cy, r, thick, if ready { WHITE } else { BLACK });
        }
    }
}
