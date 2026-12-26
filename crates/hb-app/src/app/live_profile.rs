use super::*;
use hb_core::{Game, Stadium, Team};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Weak};

#[derive(Clone, Copy, PartialEq, Eq)]
struct Scene {
    role: &'static str,
    width: u32,
    height: u32,
    cap: u32,
    players: usize,
    spectators: usize,
    wall_segments: usize,
    wall_chords: usize,
    roster: u64,
    config: u64,
    settings: bool,
    dashboard: bool,
}

fn roster_signature(game: &Game) -> u64 {
    let mut hasher = DefaultHasher::new();
    for player in &game.players {
        player.id.hash(&mut hasher);
        (player.team as u8).hash(&mut hasher);
        player.name.hash(&mut hasher);
    }
    hasher.finish()
}

fn render_config_signature(
    settings: &crate::ui::SettingsState,
    local: Option<u32>,
    show_fps: bool,
) -> u64 {
    let mut hasher = DefaultHasher::new();
    settings.viewmode.hash(&mut hasher);
    settings.res_scale.hash(&mut hasher);
    settings.game_res.hash(&mut hasher);
    settings.opt_lines.hash(&mut hasher);
    settings.opt_avatars.hash(&mut hasher);
    settings.opt_disc.hash(&mut hasher);
    settings.opt_names.hash(&mut hasher);
    settings.opt_field.hash(&mut hasher);
    settings.opt_straight.hash(&mut hasher);
    settings.show_indicators.hash(&mut hasher);
    settings.show_avatars.hash(&mut hasher);
    settings.team_colors.hash(&mut hasher);
    settings.goal_net.hash(&mut hasher);
    settings.aura_style.hash(&mut hasher);
    crate::content::ball_style::BallMode::load().hash(&mut hasher);
    crate::content::ball_style::color_hex().hash(&mut hasher);
    settings.font.hash(&mut hasher);
    settings.density.hash(&mut hasher);
    settings.chat_size.hash(&mut hasher);
    settings.chat_opacity.hash(&mut hasher);
    settings.chat_compact.hash(&mut hasher);
    settings.chat_height.hash(&mut hasher);
    settings.chat_focus_height.hash(&mut hasher);
    local.hash(&mut hasher);
    show_fps.hash(&mut hasher);
    crate::ui::theme::revision().hash(&mut hasher);
    hasher.finish()
}

#[derive(Default)]
pub(super) struct LiveProfile {
    stadium: Weak<Stadium>,
    scene: Option<Scene>,
    started: Option<Instant>,
    intervals: Vec<Duration>,
    totals: [Duration; 4],
    finish_total: Duration,
    displayed_fps_min: Option<f32>,
}
impl LiveProfile {

    pub fn record(&mut self, shell: &Shell, msaa: i32, times: [Instant; 5]) {
        let [start, update, draw, swap, end] = times;
        let Some((role, game)) = shell.playing_room() else {
            self.scene = None;
            return;
        };
        let players = game
            .players
            .iter()
            .filter(|p| p.team != Team::Spectator)
            .count();
        let spectators = game.players.len() - players;
        let (wall_segments, wall_chords) = game
            .stadium
            .segments
            .iter()
            .filter(|segment| segment.vis)
            .fold((0_usize, 0_usize), |(segments, chords), segment| {
                (segments + 1, chords + segment.lines.len())
            });
        let scene = Scene {
            role,
            width: screen_width() as u32,
            height: screen_height() as u32,
            cap: shell.settings.fps_option().0,
            players,
            spectators,
            wall_segments,
            wall_chords,
            roster: roster_signature(game),
            config: render_config_signature(&shell.settings, shell.local, shell.show_fps),
            settings: shell.dialog == crate::ui::Dialog::Settings,
            dashboard: shell.screen == crate::ui::Screen::Room
                && shell.dialog == crate::ui::Dialog::None,
        };
        if self.scene != Some(scene) || self.stadium.as_ptr() != Arc::as_ptr(&game.stadium) {
            self.scene = Some(scene);
            self.stadium = Arc::downgrade(&game.stadium);
            self.started = Some(end + Duration::from_secs(1));
            self.intervals.clear();
            self.totals = [Duration::ZERO; 4];
            self.finish_total = Duration::ZERO;
            self.displayed_fps_min = None;
            return;
        }
        let begin = *self.started.get_or_insert(start);
        if start < begin {
            return;
        }
        if self.intervals.is_empty() {
            self.started = Some(start);
        }
        if shell.show_fps && shell.fps > 0. {
            self.displayed_fps_min = Some(
                self.displayed_fps_min
                    .map_or(shell.fps, |minimum| minimum.min(shell.fps)),
            );
        }
        self.intervals.push(end - start);
        self.finish_total += super::pacing::finish_wait();
        for (sum, dt) in
            self.totals
                .iter_mut()
                .zip([update - start, draw - update, swap - draw, end - swap])
        {
            *sum += dt;
        }
        let wall = end - self.started.unwrap();
        if wall < Duration::from_secs(5) && self.intervals.len() < 65_536 {
            return;
        }
        let n = self.intervals.len();
        let (_, p95, _) = self
            .intervals
            .select_nth_unstable((n * 95).div_ceil(100) - 1);
        let [input, update, draw, swap] = self.totals.map(|d| d.as_secs_f64() * 1e6 / n as f64);
        let Scene {
            role,
            width: w,
            height: h,
            cap,
            players,
            spectators,
            wall_segments,
            wall_chords,
            config,
            settings,
            dashboard,
            ..
        } = scene;
        let gl_finish = self.finish_total.as_secs_f64() * 1e6 / n as f64;
        let map = hb_proto::replay::stadium_checksum(&game.stadium);
        let fps = n as f64 / wall.as_secs_f64();
        let p95_ms = p95.as_secs_f64() * 1e3;
        let dpr = screen_dpi_scale();
        let displayed_fps_min = self.displayed_fps_min.map_or_else(
            || "na".to_owned(),
            |minimum| format!("{minimum:.0}"),
        );
        println!("room_profile role={role} map={map:08X} playing={players} spectators={spectators} wall_segments={wall_segments} wall_chords={wall_chords} settings={settings} dashboard={dashboard} config={config:016X} \
                  size={w}x{h} dpr={dpr:.2} msaa={msaa} cap={cap} n={n} fps={fps:.1} hud_min_fps={displayed_fps_min} frame_p95_ms={p95_ms:.3} \
                  input_us={input:.2} update_us={update:.2} draw_us={draw:.2} gpu_timing=unavailable swap_wait_us={swap:.2} gl_finish_us={gl_finish:.2}");
        super::process_memory::sample("live_match");
        self.started = None;
        self.intervals.clear();
        self.totals = [Duration::ZERO; 4];
        self.finish_total = Duration::ZERO;
        self.displayed_fps_min = None;
    }
}

