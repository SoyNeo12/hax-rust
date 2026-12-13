mod hbs;
use std::f64::consts::PI;
use std::fmt;

use serde::Deserialize;
use serde_json::{json, Map, Value};

use crate::collision::CollisionFlag;
use crate::color::{parse_color, Rgba};
use crate::math::Vec2;

#[derive(Debug, Clone)]
pub struct StadiumError(pub String);

impl fmt::Display for StadiumError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for StadiumError {}

fn err<T>(msg: impl Into<String>) -> Result<T, StadiumError> {
    Err(StadiumError(msg.into()))
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct BackgroundRaw {
    #[serde(rename = "type")]
    kind: String,
    width: f64,
    height: f64,
    kick_off_radius: f64,
    corner_radius: f64,
    goal_line: f64,
    color: Option<Value>,
}

impl Default for BackgroundRaw {
    fn default() -> Self {
        Self {
            kind: "none".into(),
            width: 0.0,
            height: 0.0,
            kick_off_radius: 0.0,
            corner_radius: 0.0,
            goal_line: 0.0,
            color: Some(Value::String("718C5A".into())),
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct VertexRaw {
    x: f64,
    y: f64,
    b_coef: Option<f64>,
    c_group: Option<CollisionFlag>,
    c_mask: Option<CollisionFlag>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct SegmentRaw {
    v0: usize,
    v1: usize,
    b_coef: Option<f64>,
    curve: Option<f64>,
    curve_f: Option<f64>,
    bias: Option<f64>,
    c_group: Option<CollisionFlag>,
    c_mask: Option<CollisionFlag>,
    vis: Option<bool>,
    color: Option<Value>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct DiscRaw {
    pos: [f64; 2],
    speed: Option<[f64; 2]>,
    gravity: Option<[f64; 2]>,
    radius: Option<f64>,
    inv_mass: Option<f64>,
    damping: Option<f64>,
    b_coef: Option<f64>,
    color: Option<Value>,
    c_group: Option<CollisionFlag>,
    c_mask: Option<CollisionFlag>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct PlaneRaw {
    normal: [f64; 2],
    dist: f64,
    b_coef: Option<f64>,
    c_group: Option<CollisionFlag>,
    c_mask: Option<CollisionFlag>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct GoalRaw {
    p0: [f64; 2],
    p1: [f64; 2],
    team: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct JointRaw {
    d0: usize,
    d1: usize,
    length: Option<Value>,
    strength: Option<Value>,
    color: Option<Value>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct PlayerPhysicsRaw {
    gravity: Option<[f64; 2]>,
    radius: Option<f64>,
    inv_mass: Option<f64>,
    b_coef: Option<f64>,
    damping: Option<f64>,
    c_group: Option<CollisionFlag>,
    acceleration: Option<f64>,
    kicking_acceleration: Option<f64>,
    kicking_damping: Option<f64>,
    kick_strength: Option<f64>,
    kickback: Option<f64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct StadiumRaw {
    name: String,
    width: f64,
    height: f64,
    camera_width: Option<f64>,
    camera_height: Option<f64>,
    max_view_width: Option<f64>,
    camera_follow: Option<String>,
    spawn_distance: f64,
    can_be_stored: Option<bool>,
    kick_off_reset: Option<String>,
    bg: BackgroundRaw,
    vertexes: Vec<VertexRaw>,
    segments: Vec<SegmentRaw>,
    goals: Vec<GoalRaw>,
    discs: Vec<DiscRaw>,
    planes: Vec<PlaneRaw>,
    joints: Vec<JointRaw>,
    red_spawn_points: Vec<[f64; 2]>,
    blue_spawn_points: Vec<[f64; 2]>,
    player_physics: PlayerPhysicsRaw,
    ball_physics: Option<Value>,
}

impl Default for StadiumRaw {
    fn default() -> Self {
        Self {
            name: String::new(),
            width: 0.0,
            height: 0.0,
            camera_width: None,
            camera_height: None,
            max_view_width: None,
            camera_follow: None,
            spawn_distance: 200.0,
            can_be_stored: None,
            kick_off_reset: None,
            bg: BackgroundRaw::default(),
            vertexes: Vec::new(),
            segments: Vec::new(),
            goals: Vec::new(),
            discs: Vec::new(),
            planes: Vec::new(),
            joints: Vec::new(),
            red_spawn_points: Vec::new(),
            blue_spawn_points: Vec::new(),
            player_physics: PlayerPhysicsRaw::default(),
            ball_physics: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Team {
    Spectator,
    Red,
    Blue,
}

impl Team {
    pub fn default_color(self) -> Rgba {
        match self {
            Self::Red => Rgba::rgb(0xe5, 0x6e, 0x56),
            Self::Blue => Rgba::rgb(0x56, 0x89, 0xe5),
            Self::Spectator => Rgba::WHITE,
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "red" => Some(Self::Red),
            "blue" => Some(Self::Blue),
            "spectators" | "spectator" => Some(Self::Spectator),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CameraFollow {
    Ball,
    Player,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KickoffReset {
    Partial,
    Full,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackgroundKind {
    None,
    Grass,
    Hockey,
}

#[derive(Debug, Clone)]
pub struct Background {
    pub kind: BackgroundKind,
    pub width: f64,
    pub height: f64,
    pub kick_off_radius: f64,
    pub corner_radius: f64,
    pub goal_line: f64,
    pub color: Rgba,
}

#[derive(Debug, Clone, Copy)]
pub struct Vertex {
    pub position: Vec2,
    pub b_coef: f64,
    pub c_group: CollisionFlag,
    pub c_mask: CollisionFlag,
}

#[derive(Debug, Clone, Copy)]
pub enum SegmentShape {

    Line { v0: Vec2, v1: Vec2, normal: Vec2 },

    Arc {
        v0: Vec2,
        v1: Vec2,
        center: Vec2,
        radius: f64,
        normal0: Vec2,
        normal1: Vec2,
        vb: f64,
    },
}

#[derive(Debug, Clone, Copy)]
pub struct LineSeg {
    pub a: Vec2,
    pub b: Vec2,
    pub b_coef: f64,
    pub c_group: CollisionFlag,
    pub c_mask: CollisionFlag,
    pub vis: bool,
    pub color: Rgba,
    pub kickoff_barrier: bool,
}

#[derive(Debug, Clone)]
pub struct Segment {

    pub v0: usize,
    pub v1: usize,

    pub curve_f: f64,
    pub bias: f64,
    pub shape: SegmentShape,
    pub b_coef: f64,
    pub c_group: CollisionFlag,
    pub c_mask: CollisionFlag,
    pub vis: bool,
    pub color: Rgba,
    pub kickoff_barrier: bool,

    pub lines: Vec<LineSeg>,
}

#[derive(Debug, Clone, Copy)]
pub struct Goal {
    pub p0: Vec2,
    pub p1: Vec2,
    pub team: Team,
}

#[derive(Debug, Clone, Copy)]
pub struct Joint {

    pub disc0: usize,
    pub disc1: usize,
    pub min_length: f64,
    pub max_length: f64,

    pub strength: f64,
    pub color: Rgba,
}

impl Goal {

    pub fn contains_point(&self, p: Vec2, margin: f64) -> bool {
        let dx = self.p1.x - self.p0.x;
        let dy = self.p1.y - self.p0.y;
        let len = (dx * dx + dy * dy).sqrt();
        if len < f64::EPSILON {
            return false;
        }
        let normal = Vec2::new(-dy / len, dx / len);

        let to_center = Vec2::ZERO - self.p0;
        let outward = if normal.dot(to_center) > 0.0 {
            -normal
        } else {
            normal
        };
        let past_line = (p - self.p0).dot(outward) > margin;
        let t = ((p.x - self.p0.x) * dx + (p.y - self.p0.y) * dy) / (len * len);
        past_line && (0.0..=1.0).contains(&t)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct DiscDef {
    pub pos: Vec2,
    pub speed: Vec2,
    pub gravity: Vec2,
    pub radius: f64,
    pub inv_mass: f64,
    pub damping: f64,
    pub b_coef: f64,
    pub color: Rgba,
    pub c_group: CollisionFlag,
    pub c_mask: CollisionFlag,
}

#[derive(Debug, Clone, Copy)]
pub struct Plane {
    pub normal: Vec2,
    pub dist: f64,
    pub b_coef: f64,
    pub c_group: CollisionFlag,
    pub c_mask: CollisionFlag,
}

#[derive(Debug, Clone, Copy)]
pub struct PlayerPhysics {
    pub gravity: Vec2,
    pub radius: f64,
    pub inv_mass: f64,
    pub b_coef: f64,
    pub damping: f64,
    pub acceleration: f64,
    pub kicking_acceleration: f64,
    pub kicking_damping: f64,
    pub kick_strength: f64,
    pub kickback: f64,

    pub c_group: CollisionFlag,
}

impl Default for PlayerPhysics {
    fn default() -> Self {
        Self {
            gravity: Vec2::ZERO,
            radius: 15.0,
            inv_mass: 0.5,
            b_coef: 0.5,
            damping: 0.96,
            acceleration: 0.1,
            kicking_acceleration: 0.07,
            kicking_damping: 0.96,
            kick_strength: 5.0,
            kickback: 0.0,
            c_group: CollisionFlag::NONE,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Stadium {

    pub builtin_id: Option<u8>,
    pub name: String,
    pub width: f64,
    pub height: f64,
    pub camera_width: f64,
    pub camera_height: f64,
    pub max_view_width: f64,
    pub camera_follow: CameraFollow,
    pub spawn_distance: f64,

    pub can_be_stored: bool,
    pub kickoff_reset: KickoffReset,
    pub background: Background,
    pub vertexes: Vec<Vertex>,
    pub segments: Vec<Segment>,
    pub goals: Vec<Goal>,
    pub discs: Vec<DiscDef>,
    pub planes: Vec<Plane>,
    pub joints: Vec<Joint>,
    pub red_spawn_points: Vec<Vec2>,
    pub blue_spawn_points: Vec<Vec2>,
    pub player_physics: PlayerPhysics,
    pub ball_physics: DiscDef,

    pub visual_ball_disc: i32,
}

impl Stadium {
    pub const CLASSIC_JSON5: &'static str = include_str!("../assets/classic.json5");
    pub const FUTSAL_JSON5: &'static str = include_str!("../assets/futsal-classic.json5");

    pub fn classic() -> Result<Self, StadiumError> {
        Self::builtin(0)
    }

    pub fn futsal() -> Result<Self, StadiumError> {
        Self::from_json5(Self::FUTSAL_JSON5)
    }

    pub const BUILTINS: [(&'static str, &'static str); 10] = [
        ("Classic", Self::CLASSIC_JSON5),
        ("Easy", include_str!("../assets/default-easy.json5")),
        ("Small", include_str!("../assets/default-small.json5")),
        ("Big", include_str!("../assets/default-big.json5")),
        ("Rounded", include_str!("../assets/default-rounded.json5")),
        ("Hockey", include_str!("../assets/default-hockey.json5")),
        (
            "Big Hockey",
            include_str!("../assets/default-big-hockey.json5"),
        ),
        ("Big Easy", include_str!("../assets/default-big-easy.json5")),
        (
            "Big Rounded",
            include_str!("../assets/default-big-rounded.json5"),
        ),
        ("Huge", include_str!("../assets/default-huge.json5")),
    ];

    pub fn builtin(id: u8) -> Result<Self, StadiumError> {
        let (_, source) = Self::BUILTINS
            .get(id as usize)
            .ok_or_else(|| StadiumError(format!("unknown built-in stadium id: {id}")))?;
        let mut map = Self::from_json5(source)?;
        map.builtin_id = Some(id);
        Ok(map)
    }

    pub fn default_by_name(name: &str) -> Result<Self, StadiumError> {
        if name == "Futsal" {
            return Self::futsal();
        }
        let id = Self::BUILTINS
            .iter()
            .position(|(n, _)| *n == name)
            .ok_or_else(|| StadiumError(format!("unknown default stadium: {name}")))?;
        Self::builtin(id as u8)
    }

    pub fn from_json5(source: &str) -> Result<Self, StadiumError> {

        let value: Value = serde_json::from_str(source)
            .or_else(|_| json5::from_str(source))
            .map_err(|e| StadiumError(format!("invalid stadium JSON5: {e}")))?;
        hbs::resolve(value)
            .map_err(|e| StadiumError(format!("invalid stadium fields: {e}")))?
            .build()
    }

    pub fn to_json5(&self) -> String {
        json5::to_string(&self.to_export_value()).unwrap_or_else(|_| "{}".to_string())
    }

    fn to_export_value(&self) -> Value {
        let mut bg = Map::new();
        let kind = match self.background.kind {
            BackgroundKind::Grass => "grass",
            BackgroundKind::Hockey => "hockey",
            BackgroundKind::None => "none",
        };
        if kind != "none" {
            bg.insert("type".into(), Value::String(kind.into()));
        }
        set_num(&mut bg, "width", self.background.width, 0.0);
        set_num(&mut bg, "height", self.background.height, 0.0);
        set_num(
            &mut bg,
            "kickOffRadius",
            self.background.kick_off_radius,
            0.0,
        );
        set_num(&mut bg, "cornerRadius", self.background.corner_radius, 0.0);
        set_color(
            &mut bg,
            "color",
            self.background.color,
            Rgba::from_rgb_u32(0x718C5A),
        );
        set_num(&mut bg, "goalLine", self.background.goal_line, 0.0);

        let vertexes: Vec<Value> = self
            .vertexes
            .iter()
            .map(|v| {
                let mut out = Map::new();
                out.insert("x".into(), json!(v.position.x));
                out.insert("y".into(), json!(v.position.y));
                set_num(&mut out, "bCoef", v.b_coef, 1.0);
                set_flags(&mut out, "cMask", v.c_mask, CollisionFlag::ALL);
                set_flags(&mut out, "cGroup", v.c_group, CollisionFlag::WALL);
                Value::Object(out)
            })
            .collect();

        let segments: Vec<Value> = self
            .segments
            .iter()
            .map(|s| {
                let mut out = Map::new();
                out.insert("v0".into(), json!(s.v0));
                out.insert("v1".into(), json!(s.v1));
                set_num(&mut out, "bias", s.bias, 0.0);
                set_num(&mut out, "bCoef", s.b_coef, 1.0);
                if s.curve_f.is_finite() {
                    let degrees = 114.59155902616465 * libm::atan(1. / s.curve_f);
                    set_num(&mut out, "curve", degrees, 0.);
                    if degrees != 0. {
                        out.insert("curveF".into(), json!(s.curve_f));
                    }
                }
                set_bool(&mut out, "vis", s.vis, true);
                set_flags(&mut out, "cMask", s.c_mask, CollisionFlag::ALL);
                set_flags(&mut out, "cGroup", s.c_group, CollisionFlag::WALL);
                set_color(&mut out, "color", s.color, Rgba::BLACK);
                Value::Object(out)
            })
            .collect();

        let goals: Vec<Value> = self
            .goals
            .iter()
            .map(|g| {
                json!({
                    "p0": [g.p0.x, g.p0.y],
                    "p1": [g.p1.x, g.p1.y],
                    "team": match g.team { Team::Red => "red", Team::Blue => "blue", Team::Spectator => "spectator" },
                })
            })
            .collect();

        let default_disc = DiscDef {
            pos: Vec2::ZERO,
            speed: Vec2::ZERO,
            gravity: Vec2::ZERO,
            radius: 10.0,
            inv_mass: 1.0,
            damping: 0.99,
            b_coef: 0.5,
            color: Rgba::WHITE,

            c_group: CollisionFlag::ALL,
            c_mask: CollisionFlag::ALL,
        };
        let mut all_discs = Vec::with_capacity(1 + self.discs.len());
        all_discs.push(&self.ball_physics);
        all_discs.extend(self.discs.iter());
        let discs: Vec<Value> = all_discs
            .into_iter()
            .map(|d| disc_to_value(d, &default_disc))
            .collect();

        let planes: Vec<Value> = self
            .planes
            .iter()
            .map(|p| {
                let mut out = Map::new();
                out.insert("normal".into(), json!([p.normal.x, p.normal.y]));
                out.insert("dist".into(), json!(p.dist));
                set_num(&mut out, "bCoef", p.b_coef, 1.0);
                set_flags(&mut out, "cMask", p.c_mask, CollisionFlag::ALL);
                set_flags(&mut out, "cGroup", p.c_group, CollisionFlag::WALL);
                Value::Object(out)
            })
            .collect();

        let joints: Vec<Value> = self
            .joints
            .iter()
            .map(|j| {
                let mut out = Map::new();
                out.insert("d0".into(), json!(j.disc0));
                out.insert("d1".into(), json!(j.disc1));
                if j.min_length == j.max_length {
                    out.insert("length".into(), json!(j.min_length));
                } else {
                    out.insert("length".into(), json!([j.min_length, j.max_length]));
                }
                if j.strength.is_finite() {
                    out.insert("strength".into(), json!(j.strength));
                }
                set_color(&mut out, "color", j.color, Rgba::BLACK);
                Value::Object(out)
            })
            .collect();

        let mut physics = Map::new();
        let p = self.player_physics;
        let defaults = PlayerPhysics::default();
        set_num(&mut physics, "bCoef", p.b_coef, defaults.b_coef);
        set_num(&mut physics, "invMass", p.inv_mass, defaults.inv_mass);
        set_num(&mut physics, "damping", p.damping, defaults.damping);
        set_num(
            &mut physics,
            "acceleration",
            p.acceleration,
            defaults.acceleration,
        );
        set_num(
            &mut physics,
            "kickingAcceleration",
            p.kicking_acceleration,
            defaults.kicking_acceleration,
        );
        set_num(
            &mut physics,
            "kickingDamping",
            p.kicking_damping,
            defaults.kicking_damping,
        );
        set_num(
            &mut physics,
            "kickStrength",
            p.kick_strength,
            defaults.kick_strength,
        );
        set_flags(&mut physics, "cGroup", p.c_group, CollisionFlag::NONE);
        if p.gravity != Vec2::ZERO {
            physics.insert("gravity".into(), json!([p.gravity.x, p.gravity.y]));
        }
        set_num(&mut physics, "radius", p.radius, defaults.radius);
        set_num(&mut physics, "kickback", p.kickback, defaults.kickback);

        let mut out = Map::new();
        out.insert("name".into(), Value::String(self.name.clone()));
        out.insert("width".into(), json!(self.width));
        out.insert("height".into(), json!(self.height));
        out.insert("bg".into(), Value::Object(bg));
        out.insert("vertexes".into(), Value::Array(vertexes));
        out.insert("segments".into(), Value::Array(segments));
        out.insert("goals".into(), Value::Array(goals));
        out.insert("discs".into(), Value::Array(discs));
        out.insert("playerPhysics".into(), Value::Object(physics));
        out.insert("ballPhysics".into(), Value::String("disc0".into()));
        set_num(&mut out, "maxViewWidth", self.max_view_width, 0.0);
        if self.camera_follow == CameraFollow::Player {
            out.insert("cameraFollow".into(), Value::String("player".into()));
        }
        set_num(&mut out, "spawnDistance", self.spawn_distance, 200.0);
        if !self.joints.is_empty() {
            out.insert("joints".into(), Value::Array(joints));
        }
        out.insert("planes".into(), Value::Array(planes));
        if !self.red_spawn_points.is_empty() {
            out.insert(
                "redSpawnPoints".into(),
                json!(self
                    .red_spawn_points
                    .iter()
                    .map(|p| [p.x, p.y])
                    .collect::<Vec<_>>()),
            );
        }
        if !self.blue_spawn_points.is_empty() {
            out.insert(
                "blueSpawnPoints".into(),
                json!(self
                    .blue_spawn_points
                    .iter()
                    .map(|p| [p.x, p.y])
                    .collect::<Vec<_>>()),
            );
        }
        if self.kickoff_reset == KickoffReset::Full {
            out.insert("kickOffReset".into(), Value::String("full".into()));
        }
        Value::Object(out)
    }

    pub fn spawn_points(&self, team: Team) -> Vec<Vec2> {
        match team {
            Team::Red => self.red_spawn_points.clone(),
            Team::Blue => self.blue_spawn_points.clone(),
            Team::Spectator => Vec::new(),
        }
    }

    pub fn visible_lines(&self) -> impl Iterator<Item = &LineSeg> {
        self.segments
            .iter()
            .flat_map(|s| s.lines.iter())
            .filter(|l| l.vis)
    }

    pub fn collision_lines(&self) -> impl Iterator<Item = &LineSeg> {
        self.segments.iter().flat_map(|s| s.lines.iter())
    }

    pub fn goal_at(&self, from: Vec2, to: Vec2) -> Option<Team> {
        self.crossed_goal(from, to).map(|g| g.team)
    }
    pub(crate) fn crossed_goal(&self, from: Vec2, to: Vec2) -> Option<&Goal> {
        for goal in &self.goals {
            let a = goal.p0;
            let b = goal.p1;
            let d = to - from;
            let e1 = -(a.y - from.y) * d.x + (a.x - from.x) * d.y;
            let e2 = -(b.y - from.y) * d.x + (b.x - from.x) * d.y;
            if (e1 > 0.0) == (e2 > 0.0) {
                continue;
            }
            let edge = b - a;
            let f1 = -(from.y - a.y) * edge.x + (from.x - a.x) * edge.y;
            let f2 = -(to.y - a.y) * edge.x + (to.x - a.x) * edge.y;
            if (f1 > 0.0) != (f2 > 0.0) {
                return Some(goal);
            }
        }
        None
    }
}

impl StadiumRaw {
    fn build(self) -> Result<Stadium, StadiumError> {
        let camera_width = self.camera_width.unwrap_or(self.width);
        let camera_height = self.camera_height.unwrap_or(self.height);
        let camera_follow = match self.camera_follow.as_deref() {
            Some("player") => CameraFollow::Player,
            _ => CameraFollow::Ball,
        };
        let kickoff_reset = match self.kick_off_reset.as_deref() {
            Some("full") => KickoffReset::Full,
            _ => KickoffReset::Partial,
        };

        let implicit =
            usize::from(self.ball_physics.as_ref().and_then(Value::as_str) != Some("disc0"));
        if self.vertexes.len() > 255
            || self.segments.len() > 255
            || self.goals.len() > 255
            || self.planes.len() > 255
            || self.discs.len() + implicit > 255
        {
            return err("stadium exceeds HaxBall's 255 element limit");
        }
        if self.bg.corner_radius < 0.
            || self.bg.kick_off_radius < 0.
            || self.player_physics.radius.unwrap_or(15.) < 0.
        {
            return err("invalid stadium radius");
        }
        let background = self.build_background()?;

        let mut vertexes = Vec::with_capacity(self.vertexes.len());
        for v in &self.vertexes {
            let b_coef = v.b_coef.unwrap_or(1.0);
            let c_group = v.c_group.unwrap_or(CollisionFlag::WALL);
            let c_mask = v.c_mask.unwrap_or(CollisionFlag::ALL);
            vertexes.push(Vertex {
                position: Vec2::new(v.x, v.y),
                b_coef,
                c_group,
                c_mask,
            });
        }

        let mut segments = Vec::with_capacity(self.segments.len());
        for s in &self.segments {
            if s.v0 >= vertexes.len() || s.v1 >= vertexes.len() {
                return err(format!(
                    "segment references vertex {}..{} but only {} vertexes exist",
                    s.v0,
                    s.v1,
                    vertexes.len()
                ));
            }

            let b_coef = s.b_coef.unwrap_or(1.0);
            let c_group = s.c_group.unwrap_or(CollisionFlag::WALL);
            let c_mask = s.c_mask.unwrap_or(CollisionFlag::ALL);
            let vis = s.vis.unwrap_or(true);
            let color = match s.color.as_ref() {
                Some(value) => parse_color(value, true).map_err(StadiumError)?,
                None => Rgba::BLACK,
            };
            let ([v0, v1], curve_f, bias) = s.directed_curve();
            let kickoff_barrier = c_group.intersects(CollisionFlag::RED_KO)
                || c_group.intersects(CollisionFlag::BLUE_KO);
            let shape = segment_shape(vertexes[v0].position, vertexes[v1].position, curve_f);
            let lines =
                tessellate_segment(&shape, b_coef, c_group, c_mask, vis, color, kickoff_barrier);

            segments.push(Segment {
                v0,
                v1,
                curve_f,
                bias,
                shape,
                b_coef,
                c_group,
                c_mask,
                vis,
                color,
                kickoff_barrier,
                lines,
            });
        }

        let mut goals = Vec::new();
        for g in &self.goals {
            let team = Team::from_name(&g.team)
                .ok_or_else(|| StadiumError(format!("invalid goal team {:?}", g.team)))?;
            if team == Team::Spectator {
                return err("goal cannot belong to spectators");
            }
            goals.push(Goal {
                p0: Vec2::new(g.p0[0], g.p0[1]),
                p1: Vec2::new(g.p1[0], g.p1[1]),
                team,
            });
        }

        let mut discs = Vec::with_capacity(self.discs.len());
        for d in &self.discs {
            discs.push(self.build_disc(d)?);
        }

        let visual_ball_disc = self
            .ball_physics
            .as_ref()
            .and_then(Value::as_str)
            .map_or(0, hbs::visual_index);
        let ball_physics = match &self.ball_physics {
            Some(Value::String(s)) if s == "disc0" => {
                if discs.is_empty() {
                    return err("ballPhysics is \"disc0\" but the map has no discs");
                }
                let ball = discs.remove(0);
                ball
            }
            Some(value @ Value::Object(_)) => {
                let raw = DiscRaw::deserialize(value)
                    .map_err(|e| StadiumError(format!("invalid ballPhysics: {e}")))?;
                let mut ball = self.build_disc(&raw)?;
                ball.c_group = raw.c_group.unwrap_or(CollisionFlag::BALL)
                    | CollisionFlag::KICK
                    | CollisionFlag::SCORE;
                ball
            }
            _ => DiscDef {
                pos: Vec2::ZERO,
                speed: Vec2::ZERO,
                gravity: Vec2::ZERO,
                radius: 10.0,
                inv_mass: 1.0,
                damping: 0.99,
                b_coef: 0.5,
                color: Rgba::WHITE,

                c_group: CollisionFlag::BALL | CollisionFlag::KICK | CollisionFlag::SCORE,
                c_mask: CollisionFlag::ALL,
            },
        };

        let mut planes = Vec::with_capacity(self.planes.len());
        for p in &self.planes {
            let b_coef = p.b_coef.unwrap_or(1.0);
            let c_group = p.c_group.unwrap_or(CollisionFlag::WALL);
            let c_mask = p.c_mask.unwrap_or(CollisionFlag::ALL);
            let normal = Vec2::new(p.normal[0], p.normal[1]).normalized();
            planes.push(Plane {
                normal,
                dist: p.dist,
                b_coef,
                c_group,
                c_mask,
            });
        }

        let mut joints = Vec::with_capacity(self.joints.len());
        let disc_count = 1 + discs.len();
        for j in &self.joints {
            if j.d0 >= disc_count || j.d1 >= disc_count {
                return err(format!(
                    "joint references disc {}..{} but only {} discs exist",
                    j.d0, j.d1, disc_count
                ));
            }
            let disc_pos = |index: usize| {
                if index == 0 {
                    ball_physics.pos
                } else {
                    discs[index - 1].pos
                }
            };
            let (mut min_length, mut max_length) = match &j.length {
                Some(Value::Array(items)) if items.len() >= 2 => (
                    items[0].as_f64().unwrap_or(100.0),
                    items[1].as_f64().unwrap_or(100.0),
                ),
                Some(Value::Number(n)) => {
                    let length = n.as_f64().unwrap_or(100.0);
                    (length, length)
                }
                None => {
                    let length = disc_pos(j.d0).distance(disc_pos(j.d1));
                    (length, length)
                }
                Some(_) => return err("joint length must be a number or [min, max]"),
            };
            if !min_length.is_finite() || !max_length.is_finite() {
                return err("joint length must be finite");
            }
            if min_length > max_length {
                std::mem::swap(&mut min_length, &mut max_length);
            }
            let strength = match &j.strength {
                Some(Value::String(s)) if s == "rigid" => f64::INFINITY,
                Some(Value::Number(n)) => n.as_f64().unwrap_or(f64::INFINITY),
                None => f64::INFINITY,
                Some(_) => return err("joint strength must be a number or \"rigid\""),
            };
            let color = match &j.color {
                Some(value) => parse_color(value, true).map_err(StadiumError)?,
                None => Rgba::BLACK,
            };
            joints.push(Joint {
                disc0: j.d0,
                disc1: j.d1,
                min_length,
                max_length,
                strength,
                color,
            });
        }

        let red_spawn_points: Vec<Vec2> = self
            .red_spawn_points
            .iter()
            .map(|p| Vec2::new(p[0], p[1]))
            .collect();
        let blue_spawn_points: Vec<Vec2> = self
            .blue_spawn_points
            .iter()
            .map(|p| Vec2::new(p[0], p[1]))
            .collect();

        let player_physics = self.build_player_physics()?;

        Ok(Stadium {
            builtin_id: None,
            name: self.name,
            width: self.width,
            height: self.height,
            camera_width,
            camera_height,
            max_view_width: self.max_view_width.unwrap_or(0.0),
            camera_follow,
            spawn_distance: self.spawn_distance,
            can_be_stored: self.can_be_stored.unwrap_or(true),
            kickoff_reset,
            background,
            vertexes,
            segments,
            goals,
            discs,
            planes,
            joints,
            red_spawn_points,
            blue_spawn_points,
            player_physics,
            ball_physics,
            visual_ball_disc,
        })
    }

    fn build_background(&self) -> Result<Background, StadiumError> {
        let kind = match self.bg.kind.to_ascii_lowercase().as_str() {
            "grass" => BackgroundKind::Grass,
            "hockey" => BackgroundKind::Hockey,
            _ => BackgroundKind::None,
        };
        let color = match &self.bg.color {
            Some(value) => parse_color(value, true).map_err(StadiumError)?,
            None => Rgba::from_rgb_u32(0x718C5A),
        };
        Ok(Background {
            kind,
            width: self.bg.width,
            height: self.bg.height,
            kick_off_radius: self.bg.kick_off_radius,
            corner_radius: self.bg.corner_radius,
            goal_line: self.bg.goal_line,
            color,
        })
    }

    fn build_disc(&self, d: &DiscRaw) -> Result<DiscDef, StadiumError> {
        let radius = d.radius.unwrap_or(10.0);
        let inv_mass = d.inv_mass.unwrap_or(1.0);
        let damping = d.damping.unwrap_or(0.99);
        let b_coef = d.b_coef.unwrap_or(0.5);
        let speed = Vec2::from(d.speed.unwrap_or([0.0, 0.0]));
        let gravity = Vec2::from(d.gravity.unwrap_or([0.0, 0.0]));
        let color = match d.color.as_ref() {
            Some(value) => parse_color(value, true).map_err(StadiumError)?,
            None => Rgba::WHITE,
        };
        let c_group = d.c_group.unwrap_or(CollisionFlag::ALL);
        let c_mask = d.c_mask.unwrap_or(CollisionFlag::ALL);
        Ok(DiscDef {
            pos: Vec2::new(d.pos[0], d.pos[1]),
            speed,
            gravity,
            radius,
            inv_mass,
            damping,
            b_coef,
            color,
            c_group,
            c_mask,
        })
    }

    fn build_player_physics(&self) -> Result<PlayerPhysics, StadiumError> {
        let p = &self.player_physics;
        let def = PlayerPhysics::default();
        let gravity = p.gravity.map(Vec2::from).unwrap_or(def.gravity);
        Ok(PlayerPhysics {
            gravity,
            radius: p.radius.unwrap_or(def.radius),
            inv_mass: p.inv_mass.unwrap_or(def.inv_mass),
            b_coef: p.b_coef.unwrap_or(def.b_coef),
            damping: p.damping.unwrap_or(def.damping),
            acceleration: p.acceleration.unwrap_or(def.acceleration),
            kicking_acceleration: p.kicking_acceleration.unwrap_or(def.kicking_acceleration),
            kicking_damping: p.kicking_damping.unwrap_or(def.kicking_damping),
            kick_strength: p.kick_strength.unwrap_or(def.kick_strength),
            kickback: p.kickback.unwrap_or(def.kickback),
            c_group: p.c_group.unwrap_or(def.c_group),
        })
    }
}

impl From<[f64; 2]> for Vec2 {
    fn from(v: [f64; 2]) -> Self {
        Self::new(v[0], v[1])
    }
}

pub fn segment_shape(a: Vec2, b: Vec2, vb: f64) -> SegmentShape {
    if vb.is_finite() {
        let half = (b - a) * 0.5;
        let center = a + half + half.perp() * vb;
        let radius = (a - center).length();
        let mut normal0 = (a - center).perp();
        let mut normal1 = (center - b).perp();
        if vb <= 0.0 {
            normal0 = -normal0;
            normal1 = -normal1;
        }
        SegmentShape::Arc {
            v0: a,
            v1: b,
            center,
            radius,
            normal0,
            normal1,
            vb,
        }
    } else {
        let dir = a - b;
        let normal = Vec2::new(-dir.y, dir.x).normalized();
        SegmentShape::Line {
            v0: a,
            v1: b,
            normal,
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn tessellate_segment(
    shape: &SegmentShape,
    b_coef: f64,
    c_group: CollisionFlag,
    c_mask: CollisionFlag,
    vis: bool,
    color: Rgba,
    kickoff_barrier: bool,
) -> Vec<LineSeg> {
    let make_line = |a, b| LineSeg {
        a,
        b,
        b_coef,
        c_group,
        c_mask,
        vis,
        color,
        kickoff_barrier,
    };
    let (a, b, center, radius, vb) = match *shape {
        SegmentShape::Line { v0, v1, .. } => return vec![make_line(v0, v1)],
        SegmentShape::Arc {
            v0,
            v1,
            center,
            radius,
            vb,
            ..
        } if radius.is_finite() && radius > 0. => (v0, v1, center, radius, vb),
        SegmentShape::Arc { v0, v1, .. } => return vec![make_line(v0, v1)],
    };

    let sweep = 2. * 1_f64.atan2(vb);

    let max_angle = (4. * (0.12 / (2. * radius)).min(1.).sqrt().asin()).min(PI / 12.);
    let steps = ((sweep / max_angle).ceil() as usize).clamp(1, 96);
    let radial = a - center;
    let mut out = Vec::with_capacity(steps);
    let mut prev = a;
    for i in 1..=steps {
        let t = sweep * (i as f64 / steps as f64);
        let point = if i == steps {
            b
        } else {

            a + radial.perp() * t.sin() - radial * (2. * (t / 2.).sin().powi(2))
        };
        out.push(make_line(prev, point));
        prev = point;
    }
    out
}

fn set_num(map: &mut Map<String, Value>, key: &str, value: f64, default: f64) {
    if value != default {
        map.insert(key.to_string(), json!(value));
    }
}

fn set_bool(map: &mut Map<String, Value>, key: &str, value: bool, default: bool) {
    if value != default {
        map.insert(key.to_string(), json!(value));
    }
}

fn color_to_value(color: Rgba) -> Value {
    if color.a == 0 {
        Value::String("transparent".into())
    } else {
        Value::String(format!("{:06X}", color.to_rgb_u32()))
    }
}

fn set_color(map: &mut Map<String, Value>, key: &str, color: Rgba, default: Rgba) {
    if color != default {
        map.insert(key.to_string(), color_to_value(color));
    }
}

fn flags_to_value(flags: CollisionFlag) -> Value {
    if flags == CollisionFlag::ALL {
        return json!(["all"]);
    }
    const NAMED: &[(CollisionFlag, &str)] = &[
        (CollisionFlag::RED, "red"),
        (CollisionFlag::BLUE, "blue"),
        (CollisionFlag::BALL, "ball"),
        (CollisionFlag::RED_KO, "redKO"),
        (CollisionFlag::BLUE_KO, "blueKO"),
        (CollisionFlag::WALL, "wall"),
        (CollisionFlag::KICK, "kick"),
        (CollisionFlag::SCORE, "score"),
        (CollisionFlag::C0, "c0"),
        (CollisionFlag::C1, "c1"),
        (CollisionFlag::C2, "c2"),
        (CollisionFlag::C3, "c3"),
    ];
    Value::Array(
        NAMED
            .iter()
            .filter(|(flag, _)| flags.intersects(*flag))
            .map(|(_, name)| Value::String((*name).to_string()))
            .collect(),
    )
}

fn set_flags(
    map: &mut Map<String, Value>,
    key: &str,
    flags: CollisionFlag,
    default: CollisionFlag,
) {
    if flags != default {
        map.insert(key.to_string(), flags_to_value(flags));
    }
}

fn disc_to_value(disc: &DiscDef, default: &DiscDef) -> Value {
    let mut out = Map::new();
    if disc.pos != Vec2::ZERO {
        out.insert("pos".into(), json!([disc.pos.x, disc.pos.y]));
    }
    if disc.speed != Vec2::ZERO {
        out.insert("speed".into(), json!([disc.speed.x, disc.speed.y]));
    }
    if disc.gravity != Vec2::ZERO {
        out.insert("gravity".into(), json!([disc.gravity.x, disc.gravity.y]));
    }
    set_num(&mut out, "radius", disc.radius, default.radius);
    set_num(&mut out, "bCoef", disc.b_coef, default.b_coef);
    set_num(&mut out, "invMass", disc.inv_mass, default.inv_mass);
    set_num(&mut out, "damping", disc.damping, default.damping);
    set_color(&mut out, "color", disc.color, default.color);
    set_flags(&mut out, "cMask", disc.c_mask, default.c_mask);
    set_flags(&mut out, "cGroup", disc.c_group, default.c_group);
    Value::Object(out)
}

