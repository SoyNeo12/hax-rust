pub mod collision;
pub mod color;
pub mod js_number;
pub mod math;
pub mod physics;
pub mod stadium;

pub use collision::CollisionFlag;
pub use color::Rgba;
pub use math::Vec2;
pub use physics::{Disc, DiscKind, Game, GameEvent, Input, Player};
pub use stadium::{
    segment_shape, tessellate_segment, Background, BackgroundKind, CameraFollow, DiscDef, Goal,
    Joint, KickoffReset, LineSeg, Plane, PlayerPhysics, Segment, SegmentShape, Stadium,
    StadiumError, Team, Vertex,
};

pub mod view;

pub mod goal_net;
