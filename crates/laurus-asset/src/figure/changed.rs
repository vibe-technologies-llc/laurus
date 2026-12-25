use std::collections::{BTreeMap, BTreeSet};

use glam::{DAffine2, DVec2};

use super::{Figure, Hinge, Hung, MOST_JOINTS, to_a_tenth_of_a_millimetre};

const IN_A_DEGREE: f64 = 1e3;
const A_NEW_JOINT: &str = "joint";

fn laid(at: [f64; 2], turned: f64) -> DAffine2 {
    DAffine2::from_angle_translation(turned.to_radians(), DVec2::from_array(at))
}

fn put_into_numbers(laid: DAffine2) -> ([f64; 2], f64) {
    let along = laid.matrix2.x_axis;
    let degrees = along.y.atan2(along.x).to_degrees();

    (
        laid.translation
            .to_array()
            .map(|part| to_a_tenth_of_a_millimetre(part) + 0.0),
        (degrees * IN_A_DEGREE).round() / IN_A_DEGREE + 0.0,
    )
}

fn keeps_what_changed<V: Clone + PartialEq>(
    [mine, before]: [&BTreeMap<String, V>; 2],
    theirs: &mut BTreeMap<String, V>,
) {
    let names: BTreeSet<&String> = mine.keys().chain(before.keys()).collect();

    for name in names {
        match mine.get(name) {
            now if now == before.get(name) => {}

            Some(now) => {
                theirs.insert(name.clone(), now.clone());
            }

            None => {
                theirs.remove(name);
            }
        }
    }
}

impl Hinge {
    fn laid(&self) -> DAffine2 {
        laid(self.at, self.turned)
    }

    fn lies(&mut self, as_laid: DAffine2) {
        (self.at, self.turned) = put_into_numbers(as_laid);
    }
}

impl Hung {
    fn laid(&self) -> DAffine2 {
        laid(self.at, self.turned)
    }

    fn lies(&mut self, as_laid: DAffine2) {
        (self.at, self.turned) = put_into_numbers(as_laid);
    }
}

impl Figure {
    fn frame_of(&self, joint: Option<&str>) -> DAffine2 {
        let mut stands = DAffine2::IDENTITY;
        let mut above = joint;

        for _ in 0..self.joints.len() {
            let Some(hinge) = above.and_then(|name| self.joints.get(name)) else {
                break;
            };

            stands = hinge.laid() * stands;
            above = hinge.under.as_deref();
        }

        stands
    }

    fn is_at_or_below(&self, joint: &str, other: &str) -> bool {
        let mut at = Some(joint);

        for _ in 0..=self.joints.len() {
            match at {
                Some(name) if name == other => return true,

                Some(name) => {
                    at = self
                        .joints
                        .get(name)
                        .and_then(|hinge| hinge.under.as_deref())
                }

                None => return false,
            }
        }

        true
    }

    pub fn joints_it_may_hang_from(&self, joint: &str) -> Vec<&str> {
        self.joints
            .keys()
            .map(String::as_str)
            .filter(|other| !self.is_at_or_below(other, joint))
            .collect()
    }

    pub fn hangs_a_joint_from(&mut self, joint: &str, under: Option<&str>) {
        if under.is_some_and(|under| self.is_at_or_below(under, joint)) {
            return;
        }

        let lies = self.frame_of(under).inverse() * self.frame_of(Some(joint));

        if let Some(hinge) = self.joints.get_mut(joint) {
            hinge.under = under.map(str::to_owned);
            hinge.lies(lies);
        }
    }

    pub fn hangs_a_piece_from(&mut self, piece: &str, joints: Vec<String>) {
        let Some(hung) = self.pieces.get(piece) else {
            return;
        };
        let [stood, stands] =
            [&hung.joints, &joints].map(|joints| self.frame_of(joints.first().map(String::as_str)));

        let lies =
            (hung.joints.first() != joints.first()).then(|| stands.inverse() * stood * hung.laid());

        if let Some(hung) = self.pieces.get_mut(piece) {
            hung.joints = joints;

            if let Some(lies) = lies {
                hung.lies(lies);
            }
        }
    }

    pub fn moves_a_joint_alone(&mut self, joint: &str, at: [f64; 2], turned: f64) {
        let Some(hinge) = self.joints.get_mut(joint) else {
            return;
        };
        let stood = hinge.laid();

        hinge.at = at;
        hinge.turned = turned;

        let back = hinge.laid().inverse() * stood;

        for below in self.joints.values_mut() {
            if below.under.as_deref() == Some(joint) {
                below.lies(back * below.laid());
            }
        }

        for piece in self.pieces.values_mut() {
            if piece.joints.first().is_some_and(|first| first == joint) {
                piece.lies(back * piece.laid());
            }
        }
    }

    pub fn adds_a_joint_under(&mut self, under: Option<&str>) -> Option<String> {
        if self.joints.len() >= MOST_JOINTS {
            return None;
        }

        let name = [A_NEW_JOINT.to_owned()]
            .into_iter()
            .chain((2..).map(|turn| format!("{A_NEW_JOINT} {turn}")))
            .find(|name| !self.joints.contains_key(name))?;

        self.joints.insert(
            name.clone(),
            Hinge {
                under: under.map(str::to_owned),
                ..Hinge::default()
            },
        );

        Some(name)
    }

    pub fn removes_a_joint(&mut self, joint: &str) {
        let Some(above) = self.joints.get(joint).map(|hinge| hinge.under.clone()) else {
            return;
        };
        let below: Vec<String> = self
            .joints
            .iter()
            .filter(|(_, hinge)| hinge.under.as_deref() == Some(joint))
            .map(|(name, _)| name.clone())
            .collect();
        let hung: Vec<(String, Vec<String>)> = self
            .pieces
            .iter()
            .filter(|(_, piece)| piece.joints.iter().any(|held| held == joint))
            .map(|(name, piece)| {
                let left: Vec<String> = piece
                    .joints
                    .iter()
                    .filter(|held| *held != joint)
                    .cloned()
                    .collect();
                let left = if left.is_empty() {
                    above.iter().cloned().collect()
                } else {
                    left
                };

                (name.clone(), left)
            })
            .collect();

        for below in below {
            self.hangs_a_joint_from(&below, above.as_deref());
        }

        for (piece, joints) in hung {
            self.hangs_a_piece_from(&piece, joints);
        }

        self.joints.remove(joint);
    }

    #[must_use]
    pub fn taking_what_changed(&self, before: &Self, theirs: &Self) -> Self {
        let mut taking = theirs.clone();

        if self
            .pixels_a_metre
            .total_cmp(&before.pixels_a_metre)
            .is_ne()
        {
            taking.pixels_a_metre = self.pixels_a_metre;
        }

        if self.nearest != before.nearest {
            taking.nearest = self.nearest;
        }

        if self.nits.total_cmp(&before.nits).is_ne() {
            taking.nits = self.nits;
        }

        keeps_what_changed([&self.pictures, &before.pictures], &mut taking.pictures);
        keeps_what_changed([&self.joints, &before.joints], &mut taking.joints);
        keeps_what_changed([&self.pieces, &before.pieces], &mut taking.pieces);

        if taking.is_sound().is_ok() {
            taking
        } else {
            self.clone()
        }
    }
}
