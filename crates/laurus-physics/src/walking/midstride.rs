use glam::{DVec3, Vec3};
use rapier3d_f64::prelude::ColliderHandle;

use super::{
    Doing, Walking,
    climbing::{Held, Hold},
    is_on_the_ground,
    nimble::Nimble,
    roped::{OffARope, OnARope},
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grip {
    pub held: Held,
    pub into: DVec3,
    pub facing: DVec3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Midstride {
    pub does: Doing,
    pub goes: DVec3,
    pub wanted: Vec3,
    pub holds: Option<Grip>,
    pub rope: Option<OnARope>,
    pub off_a_rope: Option<OffARope>,
    pub let_go_of: Option<DVec3>,
    pub drops: bool,
}

impl Grip {
    fn felt_for_again(self) -> Option<Hold> {
        Some(Hold {
            held: self.held,
            solid: ColliderHandle::invalid(),
            into: self.into.try_normalize()?,
            facing: self.facing.try_normalize()?,
        })
    }
}

impl Walking {
    pub fn midstride(&self) -> Option<Midstride> {
        (*self != Self::default()).then(|| Midstride {
            does: self.does(),
            goes: self.goes,
            wanted: self.wanted,
            holds: self.holds.map(|hold| Grip {
                held: hold.held,
                into: hold.into,
                facing: hold.facing,
            }),
            rope: self.rope,
            off_a_rope: self.off_a_rope,
            let_go_of: self.let_go_of,
            drops: self.drops,
        })
    }

    pub fn resumed(midstride: Midstride) -> Self {
        let Midstride {
            does,
            goes,
            wanted,
            holds,
            rope,
            off_a_rope,
            let_go_of,
            drops,
        } = midstride;

        Self {
            wanted,
            stands: is_on_the_ground(does),
            swims: does == Doing::Swimming,
            goes,
            holds: holds.and_then(Grip::felt_for_again),
            rope,
            off_a_rope,
            let_go_of: let_go_of.and_then(DVec3::try_normalize),
            drops,
            nimble: Nimble::default().put_right(does),
            ..Self::default()
        }
    }
}
