use crate::collision::CollisionFlag;
use crate::color::Rgba;
use crate::math::Vec2;
use crate::stadium::{DiscDef, SegmentShape, Stadium, Team};

pub const TICK_RATE: u32 = 60;

pub const DT: f64 = 1.0 / TICK_RATE as f64;

const KICK_REACH: f64 = 4.0;

const PLAYER_BASE_MASK: CollisionFlag = CollisionFlag(
    CollisionFlag::BALL.0 | CollisionFlag::RED.0 | CollisionFlag::BLUE.0 | CollisionFlag::WALL.0,
);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiscKind {
    Ball,
    Player(u32),
    Static,
}

#[derive(Clone, Debug)]
pub struct Disc {
    pub pos: Vec2,
    pub speed: Vec2,
    pub gravity: Vec2,
    pub radius: f64,
    pub inv_mass: f64,
    pub damping: f64,
    pub b_coef: f64,
    pub c_group: CollisionFlag,
    pub c_mask: CollisionFlag,
    pub color: Rgba,
    pub kind: DiscKind,

    pub kicking: bool,
}

impl Disc {
    pub fn is_static(&self) -> bool {

        self.inv_mass == 0.0
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Input {
    pub left: bool,
    pub right: bool,
    pub up: bool,
    pub down: bool,

    pub kick: bool,
}

impl Input {

    pub fn from_bits(bits: u32) -> Self {
        Self {
            up: bits & 1 != 0,
            down: bits & 2 != 0,
            left: bits & 4 != 0,
            right: bits & 8 != 0,
            kick: bits & 16 != 0,
        }
    }

    pub fn bits(self) -> u32 {
        self.up as u32
            | (self.down as u32) << 1
            | (self.left as u32) << 2
            | (self.right as u32) << 3
            | (self.kick as u32) << 4
    }

    pub fn direction(self) -> Vec2 {
        let mut x = (self.right as i32 - self.left as i32) as f64;
        let mut y = (self.down as i32 - self.up as i32) as f64;
        if x != 0.0 && y != 0.0 {
            let len = (x * x + y * y).sqrt();
            x /= len;
            y /= len;
        }
        Vec2::new(x, y)
    }
}

#[derive(Debug)]
pub struct Player {
    pub id: u32,
    pub name: String,
    pub team: Team,
    pub disc: usize,
    pub input: Input,
    pub is_admin: bool,

    pub number: i32,
    pub avatar: Option<String>,
    pub host_avatar: Option<String>,
    pub typing: bool,
    pub country: Option<String>,
    pub desynced: bool,
    pub ping: u32,
    pub metadata: i32,

    pub kick_triggered: bool,

    pub kick_cooldown: u32,

    pub kick_burst: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MatchState {

    Kickoff,
    Playing,

    GoalPause,
    Ended,
}

#[derive(Clone, Debug, PartialEq)]
pub enum GameEvent {
    Goal { team: Team },
    Kick { player: u32, velocity: Vec2 },
    BallOut,
    Reset,
    MatchEnd { team: Team },
}

#[derive(Debug, Default, PartialEq)]
pub struct TeamColors {
    pub angle: u8,
    pub text: i32,
    pub colors: Vec<i32>,
}
impl TeamColors {
    pub fn plain(team: Team) -> Self {
        Self {
            angle: 0,
            text: 0xffffff,
            colors: vec![team.default_color().to_rgb_u32() as i32],
        }
    }
}

pub struct Game {
    pub stadium: std::sync::Arc<Stadium>,
    pub discs: Vec<Disc>,
    pub players: Vec<Player>,
    pub ball: usize,
    pub score_red: u32,
    pub score_blue: u32,

    pub time: f64,

    pub goal_pause_ticks: u32,
    pub match_state: MatchState,

    pub score_limit: u32,

    pub time_limit_minutes: u32,

    pub kickoff_team: Team,

    pub paused: bool,
    pause_ticks: u32,

    pub teams_locked: bool,

    pub red_kit: TeamColors,
    pub blue_kit: TeamColors,

    pub kick_rate_min: u32,

    pub kick_rate_rate: u32,

    pub kick_rate_max: u32,
    events: Vec<GameEvent>,
    prev_score_positions: Vec<(usize, Vec2)>,

    goal_contact: Option<(usize, Vec2, Vec2)>,

    joint_discs: Vec<(usize, usize)>,
}

macro_rules! clone_reusing_buffers {
    ($ty:ident { $($field:ident),+ $(,)? }) => {
        impl Clone for $ty {
            fn clone(&self) -> Self { Self { $($field:self.$field.clone()),+ } }
            fn clone_from(&mut self, source:&Self) { $(self.$field.clone_from(&source.$field);)+ }
        }
    };
}
clone_reusing_buffers!(Player {
    id,
    name,
    team,
    disc,
    input,
    is_admin,
    number,
    avatar,
    host_avatar,
    typing,
    country,
    desynced,
    ping,
    metadata,
    kick_triggered,
    kick_cooldown,
    kick_burst
});
clone_reusing_buffers!(TeamColors {
    angle,
    text,
    colors
});
clone_reusing_buffers!(Game {
    stadium,
    discs,
    players,
    ball,
    score_red,
    score_blue,
    time,
    goal_pause_ticks,
    match_state,
    score_limit,
    time_limit_minutes,
    kickoff_team,
    paused,
    pause_ticks,
    teams_locked,
    red_kit,
    blue_kit,
    kick_rate_min,
    kick_rate_rate,
    kick_rate_max,
    events,
    prev_score_positions,
    goal_contact,
    joint_discs
});

impl Game {

    pub fn copy_for_view<'a>(&self, slot: &'a mut Option<Self>) -> &'a mut Self {
        match slot {
            Some(g) => {
                g.clone_from(self);
                g
            }
            None => slot.insert(self.clone()),
        }
    }

    pub fn new(stadium: Stadium) -> Self {

        let ball = 0;
        let mut discs = Vec::with_capacity(stadium.discs.len() + 1);
        discs.push(disc_from_def(&stadium.ball_physics, DiscKind::Ball));
        for def in &stadium.discs {
            discs.push(disc_from_def(def, DiscKind::Static));
        }

        let joint_discs = stadium
            .joints
            .iter()
            .map(|joint| (joint.disc0, joint.disc1))
            .collect();

        Self {
            stadium: stadium.into(),
            discs,
            players: Vec::new(),
            ball,
            score_red: 0,
            score_blue: 0,
            time: 0.0,
            goal_pause_ticks: 0,
            match_state: MatchState::Kickoff,
            score_limit: 0,
            time_limit_minutes: 0,
            kickoff_team: Team::Red,
            paused: false,
            pause_ticks: 0,
            teams_locked: false,
            red_kit: TeamColors::plain(Team::Red),
            blue_kit: TeamColors::plain(Team::Blue),
            kick_rate_min: 2,
            kick_rate_rate: 0,
            kick_rate_max: 1,
            events: Vec::new(),
            prev_score_positions: Vec::new(),
            goal_contact: None,
            joint_discs,
        }
    }

    pub fn classic() -> Result<Self, crate::stadium::StadiumError> {
        Ok(Self::new(Stadium::classic()?))
    }

    pub fn futsal() -> Result<Self, crate::stadium::StadiumError> {
        Ok(Self::new(Stadium::futsal()?))
    }

    pub fn add_player(&mut self, name: impl Into<String>, team: Team) -> Option<u32> {
        if team == Team::Spectator {
            return None;
        }
        let id = self.next_player_id();
        self.insert_player(id, name, team, false);
        Some(id)
    }

    fn next_player_id(&self) -> u32 {
        self.players.iter().map(|p| p.id + 1).max().unwrap_or(0)
    }

    pub fn add_player_with_id(&mut self, id: u32, name: impl Into<String>, team: Team) -> bool {
        if self.players.iter().any(|p| p.id == id) {
            return false;
        }
        self.insert_player(id, name, team, true);
        true
    }

    fn insert_player(&mut self, id: u32, name: impl Into<String>, team: Team, last_spawn: bool) {
        let number = if team == Team::Spectator {
            0
        } else {
            self.free_number(team)
        };
        let disc = if team == Team::Spectator || !self.is_running() {
            usize::MAX
        } else {
            self.push_player_disc(id, team, last_spawn)
        };
        self.players.push(Player {
            id,
            name: name.into(),
            team,
            disc,
            input: Input::default(),
            is_admin: id == 0,
            number,
            avatar: None,
            host_avatar: None,
            typing: false,
            ping: 0,
            country: None,
            desynced: false,
            metadata: 0,
            kick_triggered: false,
            kick_cooldown: 0,
            kick_burst: 0,
        });
    }

    fn free_number(&self, team: Team) -> i32 {
        if !self.is_running() {
            return 0;
        }
        (1..)
            .find(|n| {
                !self
                    .players
                    .iter()
                    .any(|p| p.team == team && p.number == *n)
            })
            .unwrap()
    }

    pub fn is_running(&self) -> bool {
        self.match_state != MatchState::Ended || self.goal_pause_ticks != 0
    }

    fn push_player_disc(&mut self, player_id: u32, team: Team, last_spawn: bool) -> usize {
        let pos = if last_spawn {
            self.last_spawn_position(team)
        } else {
            let count = self.players.iter().filter(|p| p.team == team).count();
            self.spawn_position(team, count)
        };
        let mut disc = self.player_disc(team);
        disc.pos = pos;
        disc.kind = DiscKind::Player(player_id);
        let index = self.discs.len();
        self.discs.push(disc);
        index
    }

    fn last_spawn_position(&self, team: Team) -> Vec2 {
        let spawns = match team {
            Team::Red => &self.stadium.red_spawn_points,
            Team::Blue => &self.stadium.blue_spawn_points,
            Team::Spectator => return Vec2::ZERO,
        };
        spawns.last().copied().unwrap_or_else(|| {

            let side = match team {
                Team::Red => -1.0,
                Team::Blue => 1.0,
                Team::Spectator => 0.0,
            };
            Vec2::new(side * self.stadium.width, 0.0)
        })
    }

    pub fn player(&self, id: u32) -> Option<&Player> {
        self.players.iter().find(|p| p.id == id)
    }

    pub fn player_mut(&mut self, id: u32) -> Option<&mut Player> {
        self.players.iter_mut().find(|p| p.id == id)
    }

    pub fn remove_player(&mut self, id: u32) -> bool {
        let Some(index) = self.players.iter().position(|p| p.id == id) else {
            return false;
        };
        let disc = self.players[index].disc;
        self.players.remove(index);
        if disc < self.discs.len() {
            self.remove_disc_at(disc);
        }
        true
    }

    fn remove_disc_at(&mut self, index: usize) {
        if index >= self.discs.len() {
            return;
        }
        self.discs.remove(index);
        if let Some((disc, point, normal)) = self.goal_contact {
            self.goal_contact =
                (disc != index).then(|| (disc - usize::from(disc > index), point, normal));
        }
        for player in &mut self.players {
            if player.disc != usize::MAX && player.disc > index {
                player.disc -= 1;
            }
        }
    }

    pub fn set_player_team(&mut self, id: u32, team: Team) -> bool {
        let Some(index) = self.players.iter().position(|p| p.id == id) else {
            return false;
        };
        if self.players[index].team == team {
            return true;
        }

        let mut player = self.players.remove(index);
        let old_disc = player.disc;
        if old_disc < self.discs.len() {
            self.remove_disc_at(old_disc);
        }
        player.team = team;
        player.number = self.free_number(team);
        if team == Team::Spectator || !self.is_running() {
            player.disc = usize::MAX;
        } else {
            player.input = Input::default();
            let disc = self.push_player_disc(id, team, true);
            player.disc = disc;
        }
        self.players.push(player);
        true
    }

    pub fn reorder_players(&mut self, append: bool, ids: &[i32]) {
        let mut remaining = std::mem::take(&mut self.players);
        let mut listed = Vec::with_capacity(ids.len());
        for id in ids {
            let id = (*id).max(0) as u32;
            if let Some(position) = remaining.iter().position(|p| p.id == id) {
                listed.push(remaining.remove(position));
            }
        }
        if append {
            remaining = listed.into_iter().chain(remaining).collect();
        } else {
            remaining.extend(listed);
        }
        self.players = remaining;
    }

    pub fn set_team_kit(&mut self, team: Team, colors: &TeamColors) {
        match team {
            Team::Red => self.red_kit.clone_from(colors),
            Team::Blue => self.blue_kit.clone_from(colors),
            Team::Spectator => {}
        }
    }

    pub fn kit(&self, team: Team) -> Option<&TeamColors> {
        match team {
            Team::Red => Some(&self.red_kit),
            Team::Blue => Some(&self.blue_kit),
            Team::Spectator => None,
        }
    }

    pub fn set_kick_rate(&mut self, min: i32, rate: i32, multiplier: i32) {
        self.kick_rate_min = min.clamp(0, 255) as u32;
        self.kick_rate_rate = rate.clamp(0, 255) as u32;
        let multiplier = multiplier.clamp(0, 100) as u32;
        self.kick_rate_max = self.kick_rate_rate * multiplier;
    }

    pub fn apply_disc_properties(
        &mut self,
        index: usize,
        floats: &[Option<f32>; 10],
        ints: &[Option<i32>; 3],
    ) {
        if index >= self.discs.len() {
            return;
        }
        let disc = &mut self.discs[index];
        if let Some(value) = floats[0] {
            disc.pos.x = value as f64;
        }
        if let Some(value) = floats[1] {
            disc.pos.y = value as f64;
        }
        if let Some(value) = floats[2] {
            disc.speed.x = value as f64;
        }
        if let Some(value) = floats[3] {
            disc.speed.y = value as f64;
        }
        if let Some(value) = floats[4] {
            disc.gravity.x = value as f64;
        }
        if let Some(value) = floats[5] {
            disc.gravity.y = value as f64;
        }
        if let Some(value) = floats[6] {
            disc.radius = value as f64;
        }
        if let Some(value) = floats[7] {
            disc.b_coef = value as f64;
        }
        if let Some(value) = floats[8] {
            disc.inv_mass = value as f64;
        }
        if let Some(value) = floats[9] {
            disc.damping = value as f64;
        }
        if let Some(value) = ints[0] {
            disc.color = Rgba::from_wire(value);
        }
        if let Some(value) = ints[1] {
            disc.c_mask = CollisionFlag(value as u32);
        }
        if let Some(value) = ints[2] {
            disc.c_group = CollisionFlag(value as u32);
        }
    }

    pub fn start_match(&mut self) {
        self.score_red = 0;
        self.score_blue = 0;
        self.time = 0.0;
        self.kickoff_team = Team::Red;
        self.paused = false;
        self.pause_ticks = 0;
        self.goal_pause_ticks = 0;
        self.goal_contact = None;
        self.events.clear();
        self.prev_score_positions.clear();
        for player in &mut self.players {
            player.number = 0;
        }
        self.rebuild_player_discs();
        self.reset_positions();
    }

    pub fn stop_match(&mut self) {
        self.match_state = MatchState::Ended;
        self.goal_pause_ticks = 0;
        self.goal_contact = None;
        self.paused = false;
        self.pause_ticks = 0;
        let static_end = 1 + self.stadium.discs.len();
        self.discs.truncate(static_end);
        for player in &mut self.players {
            player.disc = usize::MAX;
            player.number = 0;
        }
    }

    pub fn set_stadium(&mut self, stadium: Stadium) -> bool {
        if self.is_running() {
            return false;
        }
        self.stadium = stadium.into();
        self.ball = 0;
        self.discs.clear();
        self.discs
            .push(disc_from_def(&self.stadium.ball_physics, DiscKind::Ball));
        for def in &self.stadium.discs {
            self.discs.push(disc_from_def(def, DiscKind::Static));
        }
        self.joint_discs = self
            .stadium
            .joints
            .iter()
            .map(|joint| (joint.disc0, joint.disc1))
            .collect();
        self.prev_score_positions.clear();
        for player in &mut self.players {
            player.disc = usize::MAX;
        }
        true
    }

    fn rebuild_player_discs(&mut self) {

        self.discs.clear();
        self.discs
            .push(disc_from_def(&self.stadium.ball_physics, DiscKind::Ball));
        self.discs.extend(
            self.stadium
                .discs
                .iter()
                .map(|def| disc_from_def(def, DiscKind::Static)),
        );
        for i in 0..self.players.len() {
            let player = &self.players[i];
            let disc = if player.team == Team::Spectator {
                usize::MAX
            } else {
                let mut disc = self.player_disc(player.team);
                disc.kind = DiscKind::Player(player.id);
                self.discs.push(disc);
                self.discs.len() - 1
            };
            self.players[i].disc = disc;
        }
    }

    pub fn set_input(&mut self, id: u32, input: Input) {
        if let Some(player) = self.players.iter_mut().find(|p| p.id == id) {

            if !player.input.kick && input.kick {
                player.kick_triggered = true;
            }
            player.input = input;
        }
    }

    pub fn pause_ticks(&self) -> u32 {
        self.pause_ticks
    }

    pub fn restore_pause_ticks(&mut self, ticks: u32) {
        self.pause_ticks = ticks.min(120);
        self.paused = self.pause_ticks == 120;
    }

    pub fn set_paused(&mut self, paused: bool) {
        if !self.is_running() {
            return;
        }
        self.paused = paused;
        if paused {
            self.pause_ticks = 120;
        } else if self.pause_ticks == 120 {

            self.pause_ticks = 119;
        }
    }

    pub fn tick(&mut self) {
        self.step(1.);
    }

    pub fn step(&mut self, fraction: f64) {
        self.events.clear();

        if !self.is_running() {
            return;
        }

        if self.pause_ticks > 0 {
            if self.pause_ticks < 120 {
                self.pause_ticks -= 1;
            }
            return;
        }

        self.apply_player_inputs();

        self.prev_score_positions.clear();
        for (index, disc) in self.discs.iter().enumerate() {
            if disc.c_group.intersects(CollisionFlag::SCORE) {
                self.prev_score_positions.push((index, disc.pos));
            }
        }

        self.world_step(fraction);
        self.update_match_state();
    }

    pub fn show_goal_banner(&self) -> bool {
        self.match_state == MatchState::GoalPause && self.goal_contact.is_none()
    }

    pub fn drain_events(&mut self) -> Vec<GameEvent> {
        std::mem::take(&mut self.events)
    }

    fn world_step(&mut self, fraction: f64) {
        for disc in &mut self.discs {
            disc.pos += disc.speed * fraction;
            disc.speed = (disc.speed + disc.gravity) * disc.damping;
        }

        let count = self.discs.len();
        for i in 0..count {
            for j in (i + 1)..count {
                let (left, right) = self.discs.split_at_mut(j);
                collide_discs(&mut left[i], &mut right[0]);
            }
            if self.discs[i].is_static() {
                continue;
            }
            for plane in &self.stadium.planes {
                collide_plane(&mut self.discs[i], plane);
            }
            for segment in &self.stadium.segments {
                collide_segment(
                    &mut self.discs[i],
                    segment.shape,
                    segment.bias,
                    segment.b_coef,
                    segment.c_group,
                    segment.c_mask,
                );
            }
            for vertex in &self.stadium.vertexes {
                collide_vertex(
                    &mut self.discs[i],
                    vertex.position,
                    vertex.b_coef,
                    vertex.c_group,
                    vertex.c_mask,
                );
            }
        }

        for _ in 0..2 {
            self.solve_joints();
        }
    }

    fn apply_player_inputs(&mut self) {
        let physics = self.stadium.player_physics;
        for player_index in 0..self.players.len() {
            let disc_index = self.players[player_index].disc;
            if disc_index >= self.discs.len() {
                continue;
            }
            let input = self.players[player_index].input;

            if !input.kick {
                self.players[player_index].kick_triggered = false;
            }
            if self.players[player_index].kick_cooldown > 0 {
                self.players[player_index].kick_cooldown -= 1;
            }
            if self.players[player_index].kick_burst < self.kick_rate_max as i32 {
                self.players[player_index].kick_burst += 1;
            }

            let mut kicked = None;
            if self.players[player_index].kick_triggered
                && self.players[player_index].kick_cooldown == 0
                && self.players[player_index].kick_burst >= 0
            {
                let player_pos = self.discs[disc_index].pos;
                let player_radius = self.discs[disc_index].radius;
                let player_inv_mass = self.discs[disc_index].inv_mass;
                for target_index in 0..self.discs.len() {
                    if target_index == disc_index {
                        continue;
                    }
                    let target = &self.discs[target_index];
                    if !target.c_group.intersects(CollisionFlag::KICK) {
                        continue;
                    }
                    let delta = target.pos - player_pos;
                    let target_radius = target.radius;
                    let target_inv_mass = target.inv_mass;
                    let distance = delta.length();
                    if distance == 0.0 {
                        continue;
                    }
                    if distance - target_radius - player_radius >= KICK_REACH {
                        continue;
                    }
                    let normal = delta / distance;

                    self.discs[target_index].speed +=
                        (normal * physics.kick_strength) * target_inv_mass;
                    self.discs[disc_index].speed -= (normal * physics.kickback) * player_inv_mass;
                    kicked = Some(self.discs[target_index].speed);
                }
            }

            if let Some(velocity) = kicked {
                self.players[player_index].kick_triggered = false;
                self.players[player_index].kick_cooldown = self.kick_rate_min;
                self.players[player_index].kick_burst -= self.kick_rate_rate as i32;
                self.events.push(GameEvent::Kick {
                    player: self.players[player_index].id,
                    velocity,
                });
            }

            let kicking = self.players[player_index].kick_triggered;
            let direction = input.direction();
            let disc = &mut self.discs[disc_index];

            let acceleration = if kicking {
                physics.kicking_acceleration
            } else {
                physics.acceleration
            };
            disc.speed += direction * acceleration;
            disc.damping = if kicking {
                physics.kicking_damping
            } else {
                physics.damping
            };
            disc.kicking = kicking;
        }
    }

    fn update_match_state(&mut self) {
        match self.match_state {
            MatchState::Kickoff => {

                let kickoff_bit = match self.kickoff_team {
                    Team::Red => CollisionFlag::RED_KO,
                    Team::Blue => CollisionFlag::BLUE_KO,
                    Team::Spectator => CollisionFlag::NONE,
                };
                for player in &self.players {
                    if player.disc >= self.discs.len() {
                        continue;
                    }
                    let disc = &mut self.discs[player.disc];
                    disc.c_mask = PLAYER_BASE_MASK | kickoff_bit;
                }
                let ball = &self.discs[self.ball];
                if ball.speed.length_sq() > 0.0 {
                    self.match_state = MatchState::Playing;
                }
            }
            MatchState::Playing => {
                self.time += DT;
                for player in &self.players {
                    if player.disc >= self.discs.len() {
                        continue;
                    }
                    let disc = &mut self.discs[player.disc];
                    disc.c_mask = PLAYER_BASE_MASK;
                }

                let mut scored = None;
                for &(index, previous) in &self.prev_score_positions {
                    let to = self.discs[index].pos;
                    if let Some(goal) = self.stadium.crossed_goal(previous, to) {
                        scored = Some(goal.team);
                        let n = (goal.p1 - goal.p0).perp();
                        self.goal_contact = (n.dot(to - goal.p0) == 0.)
                            .then(|| (index, goal.p0, n * n.dot(previous - goal.p0).signum()));
                        break;
                    }
                }

                if let Some(goal_team) = scored {
                    let scoring_team = opposite(goal_team);
                    match scoring_team {
                        Team::Red => self.score_red += 1,
                        Team::Blue => self.score_blue += 1,
                        Team::Spectator => {}
                    }
                    self.events.push(GameEvent::Goal { team: scoring_team });
                    self.kickoff_team = goal_team;
                    self.match_state = MatchState::GoalPause;
                    self.goal_pause_ticks = 150;
                } else if self.time_limit_minutes > 0
                    && self.time >= self.time_limit_minutes as f64 * 60.0
                    && self.score_red != self.score_blue
                {
                    self.end_match();
                }
            }
            MatchState::GoalPause => {
                if let Some((i, p, normal)) = self.goal_contact {
                    if self
                        .discs
                        .get(i)
                        .map_or(true, |d| (d.pos - p).dot(normal) < 0.)
                    {
                        self.goal_contact = None;
                    }
                }

                self.goal_pause_ticks = self.goal_pause_ticks.saturating_sub(1);
                if self.goal_pause_ticks == 0 {
                    let score_reached = self.score_limit > 0
                        && (self.score_red >= self.score_limit
                            || self.score_blue >= self.score_limit);
                    let time_reached = self.time_limit_minutes > 0
                        && self.time >= self.time_limit_minutes as f64 * 60.0
                        && self.score_red != self.score_blue;
                    if score_reached || time_reached {
                        self.end_match();
                    } else {
                        self.reset_positions();
                        self.events.push(GameEvent::Reset);
                    }
                }
            }
            MatchState::Ended => {
                self.goal_pause_ticks -= 1;
                if self.goal_pause_ticks == 0 {
                    self.stop_match();
                }
            }
        }
    }

    fn end_match(&mut self) {
        self.match_state = MatchState::Ended;
        self.goal_pause_ticks = 300;
        let winner = if self.score_red == self.score_blue {
            Team::Spectator
        } else if self.score_red > self.score_blue {
            Team::Red
        } else {
            Team::Blue
        };
        self.events.push(GameEvent::MatchEnd { team: winner });
    }

    fn solve_joints(&mut self) {
        for joint_index in 0..self.stadium.joints.len() {
            let joint = self.stadium.joints[joint_index];
            let (disc0, disc1) = self.joint_discs[joint_index];
            if disc0 >= self.discs.len() || disc1 >= self.discs.len() {
                continue;
            }
            let p0 = self.discs[disc0].pos;
            let p1 = self.discs[disc1].pos;
            let delta = p0 - p1;
            let distance = delta.length();
            if distance <= 0.0 {
                continue;
            }
            let normal = delta / distance;
            let inv0 = self.discs[disc0].inv_mass;
            let inv1 = self.discs[disc1].inv_mass;
            let total = inv0 + inv1;
            let fraction = if total == 0.0 || !total.is_finite() {
                0.5
            } else {
                inv0 / total
            };

            let (target, direction) = if joint.min_length >= joint.max_length {
                (joint.min_length, 0.0)
            } else if distance <= joint.min_length {
                (joint.min_length, 1.0)
            } else if distance >= joint.max_length {
                (joint.max_length, -1.0)
            } else {
                continue;
            };
            let push = target - distance;

            if joint.strength.is_finite() {

                let impulse = joint.strength * push * 0.5;
                self.discs[disc0].speed += normal * (impulse * inv0);
                self.discs[disc1].speed -= normal * (impulse * inv1);
            } else {

                self.discs[disc0].pos += normal * (push * fraction * 0.5);
                self.discs[disc1].pos -= normal * (push * (1.0 - fraction) * 0.5);

                let relative = normal.dot(self.discs[disc0].speed - self.discs[disc1].speed);
                if relative * direction <= 0.0 {
                    let impulse = relative * fraction;
                    self.discs[disc0].speed -= normal * impulse;
                    self.discs[disc1].speed += normal * (relative - impulse);
                }
            }
        }
    }

    fn spawn_position(&self, team: Team, index: usize) -> Vec2 {
        let spawns = match team {
            Team::Red => &self.stadium.red_spawn_points,
            Team::Blue => &self.stadium.blue_spawn_points,
            Team::Spectator => return Vec2::ZERO,
        };
        if spawns.is_empty() {
            let mut k = ((index + 1) >> 1) as f64;
            if index % 2 == 0 {
                k = -k;
            }
            let x = match team {
                Team::Red => -self.stadium.spawn_distance,
                Team::Blue => self.stadium.spawn_distance,
                Team::Spectator => 0.0,
            };
            return Vec2::new(x, 55.0 * k);
        }
        spawns[index.min(spawns.len() - 1)]
    }

    fn player_disc(&self, team: Team) -> Disc {
        let physics = self.stadium.player_physics;
        let team_flag = match team {
            Team::Red => CollisionFlag::RED,
            Team::Blue => CollisionFlag::BLUE,
            Team::Spectator => CollisionFlag::NONE,
        };
        Disc {
            pos: Vec2::ZERO,
            speed: Vec2::ZERO,
            gravity: physics.gravity,
            radius: physics.radius,
            inv_mass: physics.inv_mass,
            damping: physics.damping,
            b_coef: physics.b_coef,
            c_group: team_flag | physics.c_group,
            c_mask: PLAYER_BASE_MASK,
            color: Rgba::BLACK,
            kind: DiscKind::Player(0),
            kicking: false,
        }
    }

    pub fn team_color(&self, team: Team) -> Rgba {
        self.kit(team)
            .and_then(|kit| kit.colors.first())
            .map_or_else(|| team.default_color(), |&c| Rgba::from_rgb_u32(c as u32))
    }

    pub fn reset_positions(&mut self) {
        self.goal_pause_ticks = 0;
        self.goal_contact = None;
        self.match_state = MatchState::Kickoff;

        if self.stadium.kickoff_reset == crate::stadium::KickoffReset::Full {
            for (index, def) in self.stadium.discs.iter().enumerate() {
                let disc = &mut self.discs[index + 1];
                disc.pos = def.pos;
                disc.speed = def.speed;
                disc.gravity = def.gravity;
                disc.radius = def.radius;
                disc.inv_mass = def.inv_mass;
                disc.damping = def.damping;
                disc.b_coef = def.b_coef;
                disc.c_group = def.c_group;
                disc.c_mask = def.c_mask;
                disc.color = def.color;
            }
        }
        let ball_def = self.stadium.ball_physics;
        {
            let ball = &mut self.discs[self.ball];
            ball.pos = ball_def.pos;
            ball.speed = ball_def.speed;
            ball.gravity = ball_def.gravity;
            ball.radius = ball_def.radius;
            ball.inv_mass = ball_def.inv_mass;
            ball.damping = ball_def.damping;
            ball.b_coef = ball_def.b_coef;
            ball.c_group = ball_def.c_group;
            ball.c_mask = ball_def.c_mask;
            ball.color = ball_def.color;
        }

        let mut counts: [usize; 3] = [0, 0, 0];
        for index in 0..self.players.len() {
            let team = self.players[index].team;
            let disc_index = self.players[index].disc;
            if disc_index >= self.discs.len() {
                continue;
            }
            let team_index = team_index(team);
            let spawn = self.spawn_position(team, counts[team_index]);
            counts[team_index] += 1;
            self.players[index].number = counts[team_index] as i32;

            self.players[index].input = Input::default();

            let mut fresh = self.player_disc(team);
            fresh.pos = spawn;
            let disc = &mut self.discs[disc_index];
            disc.pos = fresh.pos;
            disc.speed = Vec2::ZERO;
            disc.gravity = fresh.gravity;
            disc.radius = fresh.radius;
            disc.inv_mass = fresh.inv_mass;
            disc.damping = fresh.damping;
            disc.b_coef = fresh.b_coef;
            disc.c_group = fresh.c_group;
            disc.c_mask = fresh.c_mask;
            disc.color = fresh.color;
            disc.kicking = self.players[index].kick_triggered;
        }
    }

    pub fn camera_target(&self, local: Option<u32>) -> Vec2 {
        if let Some(id) = local {
            if let Some(player) = self.player(id) {
                if player.disc < self.discs.len() {
                    return self.discs[player.disc].pos;
                }
            }
        }
        self.discs[self.ball].pos
    }
}

fn team_index(team: Team) -> usize {
    match team {
        Team::Spectator => 0,
        Team::Red => 1,
        Team::Blue => 2,
    }
}

fn opposite(team: Team) -> Team {
    match team {
        Team::Red => Team::Blue,
        Team::Blue => Team::Red,
        Team::Spectator => Team::Spectator,
    }
}

fn disc_from_def(def: &DiscDef, kind: DiscKind) -> Disc {
    Disc {
        pos: def.pos,
        speed: def.speed,
        gravity: def.gravity,
        radius: def.radius,
        inv_mass: def.inv_mass,
        damping: def.damping,
        b_coef: def.b_coef,
        c_group: def.c_group,
        c_mask: def.c_mask,
        color: def.color,
        kind,
        kicking: false,
    }
}

fn can_collide(
    a_group: CollisionFlag,
    a_mask: CollisionFlag,
    b_group: CollisionFlag,
    b_mask: CollisionFlag,
) -> bool {
    b_mask.allows(a_group) && a_mask.allows(b_group)
}

fn collide_discs(a: &mut Disc, b: &mut Disc) {
    if !can_collide(a.c_group, a.c_mask, b.c_group, b.c_mask) {
        return;
    }
    let total_inv_mass = a.inv_mass + b.inv_mass;
    let delta = a.pos - b.pos;
    let min_dist = a.radius + b.radius;
    let dist_sq = delta.length_sq();
    if dist_sq <= 0.0 || dist_sq > min_dist * min_dist {
        return;
    }
    let dist = dist_sq.sqrt();
    let normal = delta / dist;
    let fraction = a.inv_mass / total_inv_mass;
    let overlap = min_dist - dist;

    let push = overlap * fraction;
    a.pos += normal * push;
    b.pos -= normal * (overlap - push);

    let mut relative = normal.dot(a.speed - b.speed);
    if relative < 0.0 {
        relative *= a.b_coef * b.b_coef + 1.0;
        let impulse = relative * fraction;
        a.speed -= normal * impulse;
        b.speed += normal * (relative - impulse);
    }
}

fn collide_plane(disc: &mut Disc, plane: &crate::stadium::Plane) {
    if !can_collide(disc.c_group, disc.c_mask, plane.c_group, plane.c_mask) {
        return;
    }
    let penetration = plane.dist - plane.normal.dot(disc.pos) + disc.radius;
    if penetration <= 0.0 {
        return;
    }
    disc.pos += plane.normal * penetration;
    let along = plane.normal.dot(disc.speed);
    if along < 0.0 {
        let impulse = along * (disc.b_coef * plane.b_coef + 1.0);
        disc.speed -= plane.normal * impulse;
    }
}

fn collide_segment(
    disc: &mut Disc,
    shape: SegmentShape,
    bias: f64,
    b_coef: f64,
    c_group: CollisionFlag,
    c_mask: CollisionFlag,
) {
    if !can_collide(disc.c_group, disc.c_mask, c_group, c_mask) {
        return;
    }

    let (mut normal, mut distance) = match shape {
        SegmentShape::Line { v0, v1, normal } => {
            let edge = v1 - v0;
            if (disc.pos - v0).dot(edge) <= 0.0 || (disc.pos - v1).dot(edge) >= 0.0 {
                return;
            }
            (normal, normal.dot(disc.pos - v1))
        }
        SegmentShape::Arc {
            center,
            radius,
            normal0,
            normal1,
            vb,
            ..
        } => {

            let to_center = disc.pos - center;

            let inside_both = normal0.dot(to_center) > 0.0 && normal1.dot(to_center) > 0.0;
            if inside_both == (vb <= 0.0) {
                return;
            }
            let radius_to_point = to_center.length();
            if radius_to_point <= 0.0 {
                return;
            }
            (to_center / radius_to_point, radius_to_point - radius)
        }
    };

    if bias == 0.0 {
        if distance < 0.0 {
            distance = -distance;
            normal = -normal;
        }
    } else {
        let mut limit = bias;
        if limit < 0.0 {
            limit = -limit;
            distance = -distance;
            normal = -normal;
        }
        if distance < -limit {
            return;
        }
    }
    if distance >= disc.radius {
        return;
    }

    let penetration = disc.radius - distance;
    disc.pos += normal * penetration;
    let along = normal.dot(disc.speed);
    if along < 0.0 {
        let impulse = along * (disc.b_coef * b_coef + 1.0);
        disc.speed -= normal * impulse;
    }
}

fn collide_vertex(
    disc: &mut Disc,
    vertex: Vec2,
    b_coef: f64,
    c_group: CollisionFlag,
    c_mask: CollisionFlag,
) {
    if !can_collide(disc.c_group, disc.c_mask, c_group, c_mask) {
        return;
    }
    let delta = disc.pos - vertex;
    let dist_sq = delta.length_sq();
    if dist_sq <= 0.0 || dist_sq > disc.radius * disc.radius {
        return;
    }
    let distance = dist_sq.sqrt();
    let normal = delta / distance;
    let penetration = disc.radius - distance;
    disc.pos += normal * penetration;
    let along = normal.dot(disc.speed);
    if along < 0.0 {
        let impulse = along * (disc.b_coef * b_coef + 1.0);
        disc.speed -= normal * impulse;
    }
}

