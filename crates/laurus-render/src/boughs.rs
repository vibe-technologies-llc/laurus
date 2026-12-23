use glam::Vec3;

use crate::shaders;

const ALL_WAYS: f32 = -1.0;
const ROOT: usize = 1;
const FEWEST_TO_SPLIT: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shines {
    pub least: Vec3,
    pub most: Vec3,
    pub power: f32,
    pub within: Within,
    pub has_a_pattern: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Within {
    AllWays,
    Cone { axis: Vec3, angle: f32 },
}

#[derive(Clone, Copy, Debug)]
struct Bough {
    least: Vec3,
    most: Vec3,
    power: f32,
    within: Option<Within>,
}

pub struct Boughs {
    levels: u32,
    slots: Vec<u32>,
}

impl Within {
    fn with(self, other: Self) -> Self {
        let (
            Self::Cone { axis, angle },
            Self::Cone {
                axis: other_axis,
                angle: other_angle,
            },
        ) = (self, other)
        else {
            return Self::AllWays;
        };

        let ((wide, widest), (narrow, narrowest)) = if angle >= other_angle {
            ((axis, angle), (other_axis, other_angle))
        } else {
            ((other_axis, other_angle), (axis, angle))
        };

        let apart = wide.dot(narrow).clamp(-1.0, 1.0).acos();

        if apart + narrowest <= widest {
            return Self::Cone {
                axis: wide,
                angle: widest,
            };
        }

        let together = (widest + apart + narrowest) * 0.5;
        let aside = (narrow - wide * wide.dot(narrow)).try_normalize();

        match aside {
            Some(aside) if together < std::f32::consts::PI => {
                let turned = together - widest;

                Self::Cone {
                    axis: wide * turned.cos() + aside * turned.sin(),
                    angle: together,
                }
            }

            _ => Self::AllWays,
        }
    }
}

impl Bough {
    const BARE: Self = Self {
        least: Vec3::INFINITY,
        most: Vec3::NEG_INFINITY,
        power: 0.0,
        within: None,
    };

    fn with(&self, other: &Self) -> Self {
        if self.power <= 0.0 {
            return *other;
        }

        if other.power <= 0.0 {
            return *self;
        }

        Self {
            least: self.least.min(other.least),
            most: self.most.max(other.most),
            power: self.power + other.power,
            within: self
                .within
                .zip(other.within)
                .map(|(one, other)| one.with(other)),
        }
    }

    fn written(&self, what: u32) -> shaders::Bough {
        if self.power <= 0.0 {
            return shaders::Bough {
                what,
                ..shaders::Bough::ZEROED
            };
        }

        let (axis, cosine) = match self.within {
            Some(Within::Cone { axis, angle }) => (axis, angle.cos()),
            _ => (Vec3::Y, ALL_WAYS),
        };

        shaders::Bough {
            centre: ((self.least + self.most) * 0.5).to_array(),
            radius: (self.most - self.least).length() * 0.5,
            power: self.power,
            toward: folded(axis),
            within: cosine,
            what,
        }
    }
}

impl From<&Shines> for Bough {
    fn from(shines: &Shines) -> Self {
        if shines.power > 0.0 && shines.power.is_finite() {
            Self {
                least: shines.least,
                most: shines.most,
                power: shines.power,
                within: Some(shines.within),
            }
        } else {
            Self::BARE
        }
    }
}

pub fn folded(direction: Vec3) -> u32 {
    let scaled = direction / direction.abs().element_sum();
    let (x, y) = if scaled.z >= 0.0 {
        (scaled.x, scaled.y)
    } else {
        (
            (1.0 - scaled.y.abs()).copysign(scaled.x),
            (1.0 - scaled.x.abs()).copysign(scaled.y),
        )
    };
    let half_word = |part: f32| u32::from((part * f32::from(i16::MAX)).round() as i16 as u16);

    half_word(x) | (half_word(y) << u16::BITS)
}

fn split(middles: &[Vec3], order: &mut [u32], slot: u32, level: u32, slots: &mut [u32]) {
    if level == 0 {
        for item in order {
            slots[*item as usize] = slot;
        }

        return;
    }

    let half = order.len().div_ceil(2);

    if order.len() >= FEWEST_TO_SPLIT {
        let (least, most) = order.iter().map(|item| middles[*item as usize]).fold(
            (Vec3::INFINITY, Vec3::NEG_INFINITY),
            |(least, most), middle| (least.min(middle), most.max(middle)),
        );

        let across = (most - least).max_position();

        order.select_nth_unstable_by(half, |one, other| {
            middles[*one as usize][across].total_cmp(&middles[*other as usize][across])
        });
    }

    let (near, far) = order.split_at_mut(half);

    split(middles, near, slot << 1, level - 1, slots);
    split(middles, far, (slot << 1) | 1, level - 1, slots);
}

impl Boughs {
    pub fn over(shining: &[Shines]) -> Self {
        let levels = shining.len().next_power_of_two().trailing_zeros();
        let middles: Vec<Vec3> = shining
            .iter()
            .map(|shines| (shines.least + shines.most) * 0.5)
            .collect();
        let mut order: Vec<u32> = (0..shining.len() as u32).collect();
        let mut slots = vec![0; shining.len()];

        split(&middles, &mut order, 0, levels, &mut slots);

        Self { levels, slots }
    }

    pub const fn levels(&self) -> u32 {
        self.levels
    }

    pub fn slots(&self) -> &[u32] {
        &self.slots
    }

    pub fn grown(&self, shining: &[Shines], what: impl Fn(u32) -> u32) -> Grown {
        let first = ROOT << self.levels;
        let mut boughs = vec![Bough::BARE; first * 2];
        let mut whats = vec![u32::MAX; first];

        for ((item, slot), shines) in (0..).zip(&self.slots).zip(shining) {
            boughs[first + *slot as usize] = Bough::from(shines);
            whats[*slot as usize] = what(item);
        }

        for parent in (ROOT..first).rev() {
            boughs[parent] = boughs[parent * 2].with(&boughs[parent * 2 + 1]);
        }

        let spans = boughs[ROOT..first]
            .iter()
            .filter(|bough| bough.power > 0.0)
            .map(|bough| f64::from((bough.most - bough.least).length()))
            .sum();
        let bytes = boughs
            .iter()
            .enumerate()
            .flat_map(|(index, bough)| {
                let what = index
                    .checked_sub(first)
                    .map_or(self.levels, |slot| whats[slot]);

                bough.written(what).bytes()
            })
            .collect();

        Grown {
            least: boughs[ROOT].least,
            most: boughs[ROOT].most,
            power: boughs[ROOT].power,
            spans,
            bytes,
        }
    }
}

pub struct Grown {
    pub least: Vec3,
    pub most: Vec3,
    pub power: f32,
    pub spans: f64,
    pub bytes: Vec<u8>,
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use glam::Vec3;

    use super::{Boughs, Shines, Within};

    fn at(place: Vec3, power: f32) -> Shines {
        Shines {
            least: place,
            most: place,
            power,
            within: Within::AllWays,
            has_a_pattern: false,
        }
    }

    #[test]
    fn every_light_has_a_slot_of_its_own_and_the_root_holds_them_all() {
        for count in [1_usize, 2, 3, 5, 8, 1000] {
            let shining: Vec<Shines> = (0..count)
                .map(|index| at(Vec3::new(index as f32, (index * 7 % 13) as f32, 0.0), 2.0))
                .collect();
            let boughs = Boughs::over(&shining);

            let grown = boughs.grown(&shining, |item| item);
            let slots: BTreeSet<u32> = boughs.slots().iter().copied().collect();

            assert_eq!(slots.len(), count);
            assert!(slots.iter().all(|slot| *slot < 1 << boughs.levels()));
            assert_eq!(grown.power, count as f32 * 2.0);
            assert_eq!(grown.most.x, (count - 1) as f32);
            assert_eq!(
                grown.bytes.len(),
                (2 << boughs.levels()) * crate::shaders::Bough::ZEROED.bytes().len()
            );
        }
    }

    #[test]
    fn lights_beside_each_other_share_a_bough() {
        let shining: Vec<Shines> = [0.0, 100.0, 1.0, 101.0]
            .map(|x| at(Vec3::X * x, 1.0))
            .to_vec();
        let boughs = Boughs::over(&shining);
        let [a, b, c, d] = *boughs.slots() else {
            panic!("{:?}", boughs.slots());
        };

        assert_eq!(a >> 1, c >> 1);
        assert_eq!(b >> 1, d >> 1);
        assert_ne!(a >> 1, b >> 1);
    }

    #[test]
    fn a_cone_around_two_holds_both_and_no_more_than_it_must() {
        let narrow = |axis: Vec3| Within::Cone { axis, angle: 0.2 };

        let Within::Cone { axis, angle } = narrow(Vec3::X).with(narrow(Vec3::Y)) else {
            panic!("a cone");
        };
        let diagonal = (Vec3::X + Vec3::Y).normalize();

        assert!(axis.dot(diagonal) > 0.9999, "{axis}");
        assert!((angle - (std::f32::consts::FRAC_PI_4 + 0.2)).abs() < 1e-4);
        assert_eq!(
            narrow(Vec3::X).with(Within::Cone {
                axis: Vec3::X,
                angle: 0.5
            }),
            Within::Cone {
                axis: Vec3::X,
                angle: 0.5
            }
        );
        assert_eq!(narrow(Vec3::X).with(Within::AllWays), Within::AllWays);
        assert_eq!(narrow(Vec3::X).with(narrow(Vec3::NEG_X)), Within::AllWays);
    }
}
