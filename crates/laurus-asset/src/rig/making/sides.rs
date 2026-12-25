use std::collections::BTreeMap;

use glam::{Quat, Vec3};

use super::super::Rig;

const LEFT_AND_RIGHT: [[&str; 2]; 3] = [["left", "right"], ["Left", "Right"], ["LEFT", "RIGHT"]];
const LEAST_APART_WHEN_SEEN_FROM_THE_FRONT: f32 = 0.25;
const L_AND_R: [[char; 2]; 2] = [['l', 'r'], ['L', 'R']];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Across {
    #[default]
    X,
    Y,
    Z,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BothSides {
    pub(super) across: Across,
    joints: Vec<usize>,
    morphs: Vec<usize>,
    pieces: Vec<usize>,
}

impl Across {
    fn the_way_they_lie(apart: Vec3) -> Self {
        let Vec3 { x, y, z } = apart;

        if x >= y && x >= z {
            Self::X
        } else if z >= y {
            Self::Z
        } else {
            Self::Y
        }
    }

    pub fn along(self, along: Vec3) -> Vec3 {
        let Vec3 { x, y, z } = along;

        match self {
            Self::X => Vec3::new(-x, y, z),
            Self::Y => Vec3::new(x, -y, z),
            Self::Z => Vec3::new(x, y, -z),
        }
    }

    pub fn turn(self, turned: Quat) -> Quat {
        let axis = -self.along(Vec3::new(turned.x, turned.y, turned.z));

        Quat::from_xyzw(axis.x, axis.y, axis.z, turned.w)
    }
}

fn swapped_words(name: &str) -> Vec<String> {
    LEFT_AND_RIGHT
        .into_iter()
        .flat_map(|[left, right]| [(left, right), (right, left)])
        .filter(|(this, _)| name.contains(this))
        .map(|(this, other)| name.replace(this, other))
        .collect()
}

fn swapped_letters(name: &str) -> Vec<String> {
    let letters: Vec<(usize, char)> = name.char_indices().collect();

    let is_alone = |at: usize| {
        let letter = letters[at].1;
        let before = at.checked_sub(1).map(|before| letters[before].1);
        let after = letters.get(at + 1).map(|(_, after)| *after);

        let ends_a_word = after.is_none_or(|after| !after.is_alphabetic());
        let begins_a_word = before.is_none_or(|before| !before.is_alphanumeric());
        let is_a_capital = letter.is_uppercase();

        (begins_a_word && ends_a_word)
            || (is_a_capital && begins_a_word && after.is_some_and(char::is_uppercase))
            || (is_a_capital && ends_a_word && before.is_some_and(char::is_lowercase))
    };

    (0..letters.len())
        .filter(|at| is_alone(*at))
        .filter_map(|at| {
            let (from, letter) = letters[at];
            let other = L_AND_R.into_iter().find_map(|[l, r]| match letter {
                _ if letter == l => Some(r),
                _ if letter == r => Some(l),
                _ => None,
            })?;

            Some(format!("{}{other}{}", &name[..from], &name[from + 1..]))
        })
        .collect()
}

fn without_its_number(name: &str) -> &str {
    name.rsplit_once('_')
        .filter(|(stem, number)| {
            !stem.is_empty() && !number.is_empty() && number.bytes().all(|it| it.is_ascii_digit())
        })
        .map_or(name, |(stem, _)| stem)
}

fn other_side(names: &[&str], of: usize, may_be: impl Fn(usize) -> bool) -> Option<usize> {
    let name = names[of];
    let called = |wanted: &str| (0..names.len()).find(|at| may_be(*at) && names[*at] == wanted);

    let alike = |wanted: &str| {
        let mut found =
            (0..names.len()).filter(|at| may_be(*at) && without_its_number(names[*at]) == wanted);

        found.next().filter(|_| found.next().is_none())
    };
    let whole = [swapped_words(name), swapped_letters(name)].concat();
    let stem = without_its_number(name);
    let stems = [swapped_words(stem), swapped_letters(stem)].concat();

    whole
        .iter()
        .find_map(|wanted| called(wanted))
        .or_else(|| stems.iter().find_map(|wanted| alike(wanted)))
        .filter(|other| *other != of)
}

fn paired(names: &[&str], may_be: impl Fn(usize, usize) -> bool) -> Vec<usize> {
    let mut sides: Vec<usize> = (0..names.len()).collect();

    for one in 0..names.len() {
        if sides[one] != one {
            continue;
        }

        let other = other_side(names, one, |other| may_be(one, other));

        if let Some(other) = other.filter(|other| sides[*other] == *other) {
            sides[one] = other;
            sides[other] = one;
        }
    }

    sides
}

impl Rig {
    fn is_drawn_from_its_side(&self, apart: Vec3) -> bool {
        let heights = self
            .stands(&[])
            .into_iter()
            .map(|stand| stand.translation.y);
        let [lowest, highest] = heights.fold([f32::MAX, f32::MIN], |[lowest, highest], height| {
            [lowest.min(height), highest.max(height)]
        });

        !self.pieces.is_empty()
            && apart.x < (highest - lowest) * LEAST_APART_WHEN_SEEN_FROM_THE_FRONT
    }
}

impl BothSides {
    pub(super) fn of(rig: &Rig, said: &BTreeMap<String, String>) -> Self {
        let names: Vec<&str> = rig.joints.iter().map(|joint| joint.name.as_str()).collect();
        let morphs: Vec<&str> = rig.morphs.iter().map(|morph| morph.name.as_str()).collect();

        let mut joints = paired(&names, |_, _| true);
        let stands = rig.stands(&[]);

        for (one, other) in said {
            let (Some(one), Some(other)) = (rig.joint_named(one), rig.joint_named(other)) else {
                continue;
            };

            for held in [one, other] {
                let left = joints[held];

                joints[left] = left;
            }

            joints[one] = other;
            joints[other] = one;
        }

        let apart = joints
            .iter()
            .enumerate()
            .map(|(one, other)| (stands[one].translation - stands[*other].translation).abs())
            .fold(Vec3::ZERO, |all, apart| all + Vec3::from(apart));

        let pieces: Vec<&str> = rig.pieces.iter().map(|piece| piece.name.as_str()).collect();

        Self {
            across: if rig.is_drawn_from_its_side(apart) {
                Across::Z
            } else {
                Across::the_way_they_lie(apart)
            },
            pieces: paired(&pieces, |_, _| true),
            morphs: paired(&morphs, |one, other| {
                rig.morphs[one].joint == rig.morphs[other].joint
            }),
            joints,
        }
    }

    pub fn joint(&self, of: usize) -> usize {
        self.joints.get(of).copied().unwrap_or(of)
    }

    pub(super) fn morph(&self, of: usize) -> usize {
        self.morphs.get(of).copied().unwrap_or(of)
    }

    pub(in crate::rig) fn piece(&self, of: usize) -> usize {
        self.pieces.get(of).copied().unwrap_or(of)
    }

    pub fn pairs(&self) -> impl Iterator<Item = [usize; 2]> {
        self.joints
            .iter()
            .enumerate()
            .filter(|(one, other)| one < *other)
            .map(|(one, other)| [one, *other])
    }
}
