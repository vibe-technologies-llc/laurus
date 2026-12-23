use glam::{Vec3, Vec4};

pub const MOST_STEPS: usize = 64;
pub const MOST_KEPT: usize = 16;
pub const FARTHEST: f32 = 1e9;
pub const LIGHT: Vec3 = Vec3::new(0.2126, 0.7152, 0.0722);

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Does {
    Add,
    Subtract,
    Multiply,
    Divide,
    Power,
    Least,
    Greatest,
    Remainder,
    TurnedOver,
    Held,
    Eased,
    Size,
    Opposite,
    Whole,
    Fraction,
    Sine,
    Cosine,
    Root,
    Mix,
    Along,
    First,
    Second,
    Third,
    Light,
    Together,
    Flat,
    Chance,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Own {
    Share,
    Age,
    Lasts,
    Place,
    Turn,
    HandedColour,
    HandedSize,
    HandedOpacity,
    HandedNits,
    HandedSpeed,
    HandedShare,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operand {
    Kept(u8),
    Held(u16),
    Own(Own),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    pub does: Does,
    pub into: u8,
    pub from: [Operand; 3],
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Steps {
    pub each: Vec<Step>,
    pub at_its_birth: usize,
    pub held: Vec<[f32; 4]>,
}

pub fn divided(one: f32, other: f32) -> f32 {
    if other == 0.0 { 0.0 } else { one / other }
}

fn eased(share: f32) -> f32 {
    let share = share.clamp(0.0, 1.0);

    share * share * (3.0 - 2.0 * share)
}

pub fn along(at: f32, is_eased: bool, stops: impl IntoIterator<Item = [f32; 4]>) -> Vec3 {
    let mut stops = stops.into_iter();

    let Some([mut from, red, green, blue]) = stops.next() else {
        return Vec3::ZERO;
    };

    let mut found = Vec3::new(red, green, blue);

    for [to, red, green, blue] in stops {
        let share = if to > from {
            divided(at - from, to - from).clamp(0.0, 1.0)
        } else {
            f32::from(u8::from(at >= to))
        };
        let share = if is_eased { eased(share) } else { share };

        found = found.lerp(Vec3::new(red, green, blue), share);
        from = to;
    }

    found
}

fn finite(three: Vec3) -> Vec3 {
    each(three, |part| {
        if part.is_nan() {
            0.0
        } else {
            part.clamp(-FARTHEST, FARTHEST)
        }
    })
}

fn each(one: Vec3, does: impl Fn(f32) -> f32) -> Vec3 {
    Vec3::from_array(one.to_array().map(does))
}

impl Own {
    pub const fn is_handed(self) -> bool {
        matches!(
            self,
            Self::HandedColour
                | Self::HandedSize
                | Self::HandedOpacity
                | Self::HandedNits
                | Self::HandedSpeed
                | Self::HandedShare
        )
    }
}

impl Operand {
    pub const fn is_handed(self) -> bool {
        matches!(self, Self::Own(own) if own.is_handed())
    }
}

impl Does {
    pub fn of_two(self, one: f32, other: f32) -> f32 {
        match self {
            Self::Add => one + other,
            Self::Subtract => one - other,
            Self::Multiply => one * other,
            Self::Divide => divided(one, other),
            Self::Power if one > 0.0 => one.powf(other),
            Self::Power => 0.0,
            Self::Least => one.min(other),
            Self::Greatest => one.max(other),
            Self::Remainder => one - other * divided(one, other).floor(),
            _ => self.of_one(one),
        }
    }

    pub fn of_one(self, one: f32) -> f32 {
        match self {
            Self::TurnedOver => 1.0 - one,
            Self::Held => one.clamp(0.0, 1.0),
            Self::Eased => eased(one),
            Self::Size => one.abs(),
            Self::Opposite => -one,
            Self::Whole => one.floor(),
            Self::Fraction => one - one.floor(),
            Self::Sine => one.sin(),
            Self::Cosine => one.cos(),
            Self::Root => one.max(0.0).sqrt(),
            _ => one,
        }
    }

    pub fn by_hand(self, [a, b, c]: [Vec3; 3]) -> Vec3 {
        finite(match self {
            Self::Mix => a + (b - a) * c,
            Self::First => Vec3::splat(a.x),
            Self::Second => Vec3::splat(a.y),
            Self::Third => Vec3::splat(a.z),
            Self::Light => Vec3::splat(a.dot(LIGHT)),
            Self::Together => Vec3::new(a.x, b.x, c.x),
            Self::Flat => a.with_z(0.0),
            Self::Along | Self::Chance => a,

            _ => Vec3::new(
                self.of_two(a.x, b.x),
                self.of_two(a.y, b.y),
                self.of_two(a.z, b.z),
            ),
        })
    }
}

impl Steps {
    pub fn run<const MANY: usize>(
        &self,
        (gives, settled_at_its_birth): (&[Operand; MANY], usize),
        own: &dyn Fn(Own) -> Vec3,
        chance: &dyn Fn(u32) -> f32,
    ) -> [Vec3; MANY] {
        let mut kept = [Vec3::ZERO; MOST_KEPT];
        let held = |at: u16| self.held.get(usize::from(at)).copied().unwrap_or_default();
        let read = |kept: &[Vec3; MOST_KEPT], operand: Operand| match operand {
            Operand::Kept(at) => kept[usize::from(at) % MOST_KEPT],
            Operand::Held(at) => Vec4::from_array(held(at)).truncate(),
            Operand::Own(which) => own(which),
        };

        let mut runs = |steps: &[Step]| {
            for step in steps {
                kept[usize::from(step.into) % MOST_KEPT] = match (step.does, step.from[1]) {
                    (Does::Chance, _) => Vec3::splat(chance(read(&kept, step.from[0]).x as u32)),

                    (Does::Along, Operand::Held(first)) => {
                        let [many, is_eased, ..] = held(first);
                        let stops = (1..=many as u16).map(|stop| held(first + stop));

                        along(read(&kept, step.from[0]).x, is_eased > 0.5, stops)
                    }

                    _ => step.does.by_hand(step.from.map(|from| read(&kept, from))),
                };
            }

            gives.map(|operand| read(&kept, operand))
        };
        let (at_its_birth, all_along) = self.each.split_at(self.at_its_birth.min(self.each.len()));

        let mut given = runs(at_its_birth);

        given[settled_at_its_birth..].copy_from_slice(&runs(all_along)[settled_at_its_birth..]);
        given
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_goes_along_stops_is_held_before_the_first_and_past_the_last() {
        let stops = [[0.25, 1.0, 2.0, 3.0], [0.75, 3.0, 2.0, 1.0]];
        let at = |at: f32| along(at, false, stops);

        assert_eq!(at(0.0), Vec3::new(1.0, 2.0, 3.0));
        assert_eq!(at(0.5), Vec3::splat(2.0));
        assert_eq!(at(1.0), Vec3::new(3.0, 2.0, 1.0));
    }

    #[test]
    fn no_step_gives_what_is_no_number() {
        let nothing = Vec3::ZERO;

        assert_eq!(Does::Divide.by_hand([Vec3::ONE, nothing, nothing]), nothing);
        assert_eq!(
            Does::Power.by_hand([Vec3::NEG_ONE, Vec3::splat(0.5), nothing]),
            nothing
        );
        assert_eq!(
            Does::Multiply.by_hand([Vec3::splat(f32::MAX), Vec3::splat(2.0), nothing]),
            Vec3::splat(FARTHEST)
        );
    }
}
