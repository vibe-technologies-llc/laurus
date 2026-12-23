use std::ops::{Add, Mul, Sub};

use glam::Vec3;
use laurus_core::steps::{Does, FARTHEST};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reach {
    pub least: Vec3,
    pub most: Vec3,
}

const WAYS: [(&str, Does); 8] = [
    ("add", Does::Add),
    ("subtract", Does::Subtract),
    ("multiply", Does::Multiply),
    ("divide", Does::Divide),
    ("power", Does::Power),
    ("least", Does::Least),
    ("greatest", Does::Greatest),
    ("remainder", Does::Remainder),
];
const SHAPES: [(&str, Does); 10] = [
    ("turned over", Does::TurnedOver),
    ("held", Does::Held),
    ("eased", Does::Eased),
    ("size", Does::Size),
    ("opposite", Does::Opposite),
    ("whole", Does::Whole),
    ("fraction", Does::Fraction),
    ("sine", Does::Sine),
    ("cosine", Does::Cosine),
    ("root", Does::Root),
];

pub fn reckons(way: &str) -> Option<Does> {
    WAYS.into_iter()
        .find(|(name, _)| *name == way)
        .map(|(_, does)| does)
}

pub fn shapes(way: &str) -> Option<Does> {
    SHAPES
        .into_iter()
        .find(|(name, _)| *name == way)
        .map(|(_, does)| does)
}

pub fn reach(does: Does, [a, b, c]: [Reach; 3]) -> Reach {
    let corners = |does: Does| {
        Reach::of([
            does.by_hand([a.least, b.least, Vec3::ZERO]),
            does.by_hand([a.least, b.most, Vec3::ZERO]),
            does.by_hand([a.most, b.least, Vec3::ZERO]),
            does.by_hand([a.most, b.most, Vec3::ZERO]),
        ])
    };
    let ends = |does: Does| {
        Reach::of([a.least, a.most].map(|a| does.by_hand([a, Vec3::ZERO, Vec3::ZERO])))
    };

    match does {
        Does::Add | Does::Subtract | Does::Multiply | Does::Least | Does::Greatest => corners(does),

        Does::Divide => b.where_it_is_nothing(Reach::ANYWHERE.with(Vec3::ZERO), corners(does)),

        Does::Power => {
            let above = a.above_nothing();
            let found = Reach::of([
                Does::Power.by_hand([above.least, b.least, Vec3::ZERO]),
                Does::Power.by_hand([above.least, b.most, Vec3::ZERO]),
                Does::Power.by_hand([above.most, b.least, Vec3::ZERO]),
                Does::Power.by_hand([above.most, b.most, Vec3::ZERO]),
            ])
            .with(Vec3::ZERO);

            a.where_it_is_nothing(Reach::ANYWHERE.above_nothing(), found)
        }

        Does::Remainder => Reach {
            least: b.least.min(Vec3::ZERO),
            most: b.most.max(Vec3::ZERO),
        }
        .with(a.least)
        .with(a.most),

        Does::Size => ends(does).and(a.where_it_is_nothing(Reach::NOTHING, ends(does))),
        Does::Fraction => Reach::A_SHARE,

        Does::Sine | Does::Cosine => Reach {
            least: Vec3::NEG_ONE,
            most: Vec3::ONE,
        },

        Does::Mix => {
            let apart = reach(Does::Subtract, [b, a, a]);

            reach(Does::Add, [a, reach(Does::Multiply, [apart, c, c]), a])
        }

        Does::Together => Reach {
            least: Vec3::new(a.least.x, b.least.x, c.least.x),
            most: Vec3::new(a.most.x, b.most.x, c.most.x),
        },

        Does::Along => a,
        Does::Chance => Reach::A_SHARE,
        _ => ends(does),
    }
}

impl Reach {
    pub const NOTHING: Self = Self {
        least: Vec3::ZERO,
        most: Vec3::ZERO,
    };
    pub const A_SHARE: Self = Self {
        least: Vec3::ZERO,
        most: Vec3::ONE,
    };
    pub const ANYWHERE: Self = Self {
        least: Vec3::splat(-FARTHEST),
        most: Vec3::splat(FARTHEST),
    };

    pub const fn at(three: Vec3) -> Self {
        Self {
            least: three,
            most: three,
        }
    }

    pub const fn up_to(most: f32) -> Self {
        Self {
            least: Vec3::ZERO,
            most: Vec3::splat(most),
        }
    }

    pub fn of(all: impl IntoIterator<Item = Vec3>) -> Self {
        let mut all = all.into_iter();

        let first = all.next().unwrap_or_default();

        all.fold(Self::at(first), Self::with)
    }

    #[must_use]
    pub fn with(self, three: Vec3) -> Self {
        Self {
            least: self.least.min(three),
            most: self.most.max(three),
        }
    }

    #[must_use]
    pub fn and(self, other: Self) -> Self {
        self.with(other.least).with(other.most)
    }

    #[must_use]
    pub fn within(self, [least, most]: [f32; 2]) -> Self {
        Self {
            least: self.least.clamp(Vec3::splat(least), Vec3::splat(most)),
            most: self.most.clamp(Vec3::splat(least), Vec3::splat(most)),
        }
    }

    fn above_nothing(self) -> Self {
        Self {
            least: self.least.max(Vec3::ZERO),
            most: self.most.max(Vec3::ZERO),
        }
    }

    fn where_it_is_nothing(self, then: Self, otherwise: Self) -> Self {
        let holds = self.least.cmple(Vec3::ZERO) & self.most.cmpge(Vec3::ZERO);

        Self {
            least: Vec3::select(holds, then.least, otherwise.least),
            most: Vec3::select(holds, then.most, otherwise.most),
        }
    }

    pub fn farthest(self) -> f32 {
        self.least.abs().max(self.most.abs()).max_element()
    }

    pub fn holds(self, three: Vec3) -> bool {
        let slack = (self.least.abs().max(self.most.abs()) + Vec3::ONE) * 1e-4;

        three.cmpge(self.least.sub(slack)).all() && three.cmple(self.most.add(slack)).all()
    }

    #[must_use]
    pub fn times(self, by: f32) -> Self {
        Self::of([self.least.mul(by), self.most.mul(by)])
    }
}
