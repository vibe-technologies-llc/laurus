use glam::{Affine3A, Vec3};

use super::{
    BothSides, Rig,
    bending::{arc, place},
    posing::turn,
};

const LEAST_ALIKE_THE_BONES_OF_A_LIMB: f32 = 0.6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Led {
    Moves,
    Swings { above: usize },
    Bends { top: usize, middle: usize },
}

impl Rig {
    pub(super) fn above(&self, joint: usize) -> Option<usize> {
        self.joints.get(joint)?.under.map(|under| under as usize)
    }

    fn is_in_a_skin(&self, joint: usize) -> bool {
        self.skins
            .iter()
            .any(|skin| skin.joints.contains(&(joint as u32)))
    }

    fn carries_the_whole(&self, joint: usize) -> bool {
        let mut above = self.above(joint);

        while let Some(under) = above {
            if self.skins.is_empty() || self.is_in_a_skin(under) {
                return false;
            }

            above = self.above(under);
        }

        true
    }

    fn bends_as_a_limb(&self, [top, middle, end]: [usize; 3], sides: &BothSides) -> bool {
        let rest = self.hung_together(self.rest());
        let [top_at, middle_at, end_at] = [top, middle, end].map(|joint| place(&rest[joint]));

        let (upper, lower) = (top_at.distance(middle_at), middle_at.distance(end_at));

        let is_of_a_side = if sides.pairs().next().is_some() {
            sides.joint(top) != top
        } else {
            self.joints
                .iter()
                .filter(|joint| joint.under == Some(top as u32))
                .count()
                == 1
        };

        is_of_a_side
            && !self.carries_the_whole(top)
            && upper.min(lower) >= upper.max(lower) * LEAST_ALIKE_THE_BONES_OF_A_LIMB
    }

    pub fn led(&self, joint: usize, sides: &BothSides) -> Led {
        if self.carries_the_whole(joint) {
            return Led::Moves;
        }

        let Some(middle) = self.above(joint) else {
            return Led::Moves;
        };

        self.above(middle)
            .filter(|top| self.bends_as_a_limb([*top, middle, joint], sides))
            .map_or(Led::Swings { above: middle }, |top| Led::Bends {
                top,
                middle,
            })
    }

    pub fn leads(&self, stands: &mut [Affine3A], (joint, led): (usize, Led), to: Vec3) {
        let Some(at) = stands.get(joint).map(place) else {
            return;
        };

        match led {
            Led::Moves => self.moves_along(stands, joint, to - at),

            Led::Swings { above } => {
                let from = place(&stands[above]);

                self.turns(stands, above, arc(at - from, to - from));
            }

            Led::Bends { .. } => {
                let as_it_was = turn(&stands[joint]);

                self.reaches(stands, joint, to, Some(as_it_was), 1.0, None);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use glam::{Affine3A, Vec3};

    use super::Led;
    use crate::rig::{Joint, Rig, Skin, rows_of};

    const NEARLY: f32 = 2e-3;
    const HIPS: usize = 1;
    const CHEST: usize = 2;
    const ARM: usize = 3;
    const FOREARM: usize = 4;
    const HAND: usize = 5;
    const THIGH: usize = 9;
    const SHIN: usize = 10;
    const FOOT: usize = 11;
    const TOES: usize = 12;

    fn somebody() -> Rig {
        let joints = [
            ("model", None, Vec3::ZERO),
            ("hips", Some(0), Vec3::new(0.0, 0.95, 0.0)),
            ("chest", Some(1), Vec3::new(0.0, 0.3, 0.0)),
            ("left arm", Some(2), Vec3::new(0.18, 0.18, 0.0)),
            ("left forearm", Some(3), Vec3::new(0.27, 0.0, 0.0)),
            ("left hand", Some(4), Vec3::new(0.25, 0.0, 0.01)),
            ("right arm", Some(2), Vec3::new(-0.18, 0.18, 0.0)),
            ("right forearm", Some(6), Vec3::new(-0.27, 0.0, 0.0)),
            ("right hand", Some(7), Vec3::new(-0.25, 0.0, 0.01)),
            ("left thigh", Some(1), Vec3::new(0.09, -0.05, 0.0)),
            ("left shin", Some(9), Vec3::new(0.0, -0.41, 0.015)),
            ("left foot", Some(10), Vec3::new(0.0, -0.41, -0.015)),
            ("left toes", Some(11), Vec3::new(0.0, -0.05, 0.12)),
            ("right thigh", Some(1), Vec3::new(-0.09, -0.05, 0.0)),
        ];

        Rig {
            joints: joints
                .map(|(name, under, at)| Joint {
                    name: name.to_owned(),
                    under,
                    rows: rows_of(&Affine3A::from_translation(at)),
                })
                .to_vec(),
            skins: vec![Skin {
                joints: (1..14).collect(),
                into_the_joints: Vec::new(),
            }],
            ..Rig::default()
        }
    }

    fn at(stands: &[Affine3A], joint: usize) -> Vec3 {
        stands[joint].translation.into()
    }

    #[test]
    fn a_hand_and_a_foot_take_their_limb_along_and_what_ends_none_swings_the_bone_above_it() {
        let rig = somebody();
        let sides = rig.sides(&BTreeMap::new());

        let led = |joint| rig.led(joint, &sides);

        assert_eq!(led(0), Led::Moves);
        assert_eq!(led(HIPS), Led::Moves);
        assert_eq!(led(CHEST), Led::Swings { above: HIPS });
        assert_eq!(led(ARM), Led::Swings { above: CHEST });
        assert_eq!(led(FOREARM), Led::Swings { above: ARM });
        assert_eq!(led(SHIN), Led::Swings { above: THIGH });
        assert_eq!(led(TOES), Led::Swings { above: FOOT });
        assert_eq!(
            led(HAND),
            Led::Bends {
                top: ARM,
                middle: FOREARM
            }
        );
        assert_eq!(
            led(FOOT),
            Led::Bends {
                top: THIGH,
                middle: SHIN
            }
        );
    }

    #[test]
    fn a_hand_led_somewhere_is_there_turned_as_it_was_and_nothing_but_its_limb_has_moved() {
        let rig = somebody();
        let sides = rig.sides(&BTreeMap::new());
        let rest = rig.stands(&[]);
        let to = Vec3::new(0.4, 1.7, 0.2);
        let mut stands = rest.clone();

        rig.leads(&mut stands, (HAND, rig.led(HAND, &sides)), to);

        let (now, was) = (stands[HAND], rest[HAND]);

        assert!(at(&stands, HAND).distance(to) < NEARLY);
        assert!(now.matrix3.abs_diff_eq(was.matrix3, NEARLY));
        assert!(at(&stands, ARM).distance(at(&rest, ARM)) < NEARLY);

        for joint in [HIPS, CHEST, FOOT, 8] {
            assert!(stands[joint].abs_diff_eq(rest[joint], NEARLY), "{joint}");
        }
    }

    #[test]
    fn a_joint_swung_keeps_its_bone_as_long_and_hips_led_carry_all_below_them() {
        let rig = somebody();
        let sides = rig.sides(&BTreeMap::new());
        let rest = rig.stands(&[]);
        let mut swung = rest.clone();
        let mut led = rest.clone();
        let by = Vec3::new(0.1, -0.2, 0.05);

        rig.leads(
            &mut swung,
            (FOREARM, rig.led(FOREARM, &sides)),
            at(&rest, ARM) + Vec3::Y,
        );
        rig.leads(&mut led, (HIPS, Led::Moves), at(&rest, HIPS) + by);

        let raised = at(&swung, FOREARM) - at(&swung, ARM);

        assert!((raised - Vec3::Y * 0.27).length() < NEARLY, "{raised}");
        assert!(at(&led, HAND).distance(at(&rest, HAND) + by) < NEARLY);
        assert_eq!(at(&led, 0), at(&rest, 0));
    }
}
