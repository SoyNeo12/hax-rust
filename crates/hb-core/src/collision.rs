use std::ops::{BitAnd, BitOr, BitOrAssign};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct CollisionFlag(pub u32);

impl CollisionFlag {
    pub const NONE: Self = Self(0);
    pub const BALL: Self = Self(1 << 0);
    pub const RED: Self = Self(1 << 1);
    pub const BLUE: Self = Self(1 << 2);
    pub const RED_KO: Self = Self(1 << 3);
    pub const BLUE_KO: Self = Self(1 << 4);
    pub const WALL: Self = Self(1 << 5);
    pub const ALL: Self = Self((1 << 6) - 1);
    pub const KICK: Self = Self(1 << 6);
    pub const SCORE: Self = Self(1 << 7);
    pub const C0: Self = Self(1 << 28);
    pub const C1: Self = Self(1 << 29);
    pub const C2: Self = Self(1 << 30);
    pub const C3: Self = Self(1 << 31);

    pub const fn bits(self) -> u32 {
        self.0
    }

    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub fn intersects(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }

    pub fn allows(self, group: Self) -> bool {
        self.0 & group.0 != 0
    }

    pub fn from_names<I, S>(names: I) -> Result<Self, String>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut flags = Self::NONE;
        for name in names {
            let name = name.as_ref();
            if name.eq_ignore_ascii_case("none") || name.is_empty() {
                continue;
            }
            flags |= Self::from_name(name)?;
        }
        Ok(flags)
    }

    pub fn from_name(name: &str) -> Result<Self, String> {
        let flag = match name {
            "ball" => Self::BALL,
            "red" => Self::RED,
            "blue" => Self::BLUE,
            "redKO" => Self::RED_KO,
            "blueKO" => Self::BLUE_KO,
            "wall" => Self::WALL,
            "all" => Self::ALL,
            "kick" => Self::KICK,
            "score" => Self::SCORE,
            "c0" => Self::C0,
            "c1" => Self::C1,
            "c2" => Self::C2,
            "c3" => Self::C3,
            other => return Err(format!("unknown collision group {other:?}")),
        };
        Ok(flag)
    }
}

impl<'de> serde::Deserialize<'de> for CollisionFlag {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let entries: Vec<serde_json::Value> = serde::Deserialize::deserialize(d)?;
        Ok(entries
            .iter()
            .filter_map(|e| Self::from_name(e.as_str()?).ok())
            .fold(Self::NONE, |mask, bit| mask | bit))
    }
}

impl BitOr for CollisionFlag {
    type Output = Self;
    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}

impl BitOrAssign for CollisionFlag {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

impl BitAnd for CollisionFlag {
    type Output = Self;
    fn bitand(self, rhs: Self) -> Self {
        Self(self.0 & rhs.0)
    }
}

