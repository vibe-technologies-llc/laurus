use std::collections::BTreeMap;

use glam::{Affine3A, Mat3, Quat, Vec3, Vec4};
use laurus_core::{BYTES_OF_A_CORNER, BYTES_OF_A_HOLD, Grid, Hold};

use crate::{
    bodies::{Reach, transform_of},
    morphed::Went,
    scene::Pose,
    shaders,
};

const FLATTEST: f32 = 1e-9;
const TIMES_MADE_SQUARER: usize = 24;
const SQUARE_ENOUGH: f32 = 1e-6;
const PULLS_BESIDE_THE_FIRST: f32 = 3.0;

#[derive(Clone, Copy, Debug)]
pub struct Rigid {
    turn: Quat,
    along: Vec3,
    stretch: Affine3A,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shared {
    joints: [usize; 2],
    over: Reach,
}

fn turn_of(moves: Mat3) -> Option<Mat3> {
    let whole = moves.determinant();
    let mut square = if whole < 0.0 { moves * -1.0 } else { moves };

    if whole.is_nan() || whole.abs() < FLATTEST {
        return None;
    }

    for _ in 0..TIMES_MADE_SQUARER {
        let squarer = (square + square.inverse().transpose()) * 0.5;
        let is_square = squarer.abs_diff_eq(square, SQUARE_ENOUGH);

        square = squarer;

        if is_square {
            break;
        }
    }

    square.is_finite().then_some(square)
}

impl Rigid {
    pub fn of(moves: &Affine3A, pivot: Vec3) -> Self {
        let whole = Mat3::from(moves.matrix3);
        let turned = turn_of(whole).unwrap_or(Mat3::IDENTITY);

        let stretch = turned.transpose() * whole;

        Self {
            turn: Quat::from_mat3(&turned).normalize(),
            along: moves.transform_point3(pivot) - turned * pivot,
            stretch: Affine3A::from_mat3_translation(stretch, pivot - stretch * pivot),
        }
    }

    fn moves(&self, place: Vec3) -> Vec3 {
        self.turn * self.stretch.transform_point3(place) + self.along
    }

    fn dual(&self) -> Vec4 {
        let half = Quat::from_xyzw(self.along.x, self.along.y, self.along.z, 0.0) * self.turn;

        Vec4::from(half) * 0.5
    }

    pub fn written(&self) -> shaders::Rigid {
        let rows = glam::Mat4::from(self.stretch);

        shaders::Rigid {
            turn: self.turn.to_array(),
            along: self.dual().to_array(),
            stretch: [0, 1, 2, 3].map(|column| {
                let [x, y, z, _] = rows.col(column).to_array();

                [x, y, z]
            }),
        }
    }
}

pub fn rigids_of(pose: &Pose, joints: usize) -> Vec<Rigid> {
    (0..joints)
        .map(|joint| Rigid::of(&transform_of(&pose.joint(joint)), pose.pivot(joint)))
        .collect()
}

pub fn shared_by_pairs(corners: &[u8], grid: &Grid, holds: &[u8]) -> Vec<Shared> {
    let mut spans: BTreeMap<[usize; 2], [Vec3; 2]> = BTreeMap::new();
    let holds = holds.as_chunks::<BYTES_OF_A_HOLD>().0;

    for (corner, hold) in corners.as_chunks::<BYTES_OF_A_CORNER>().0.iter().zip(holds) {
        let hold = Hold::unpacked(hold);
        let mut joints: Vec<usize> = hold.pulls().map(|(joint, _)| usize::from(joint)).collect();

        joints.sort_unstable();
        joints.dedup();

        if joints.len() < 2 {
            continue;
        }

        let place = Vec3::from(grid.unpacked(corner).position);

        for (index, one) in joints.iter().enumerate() {
            for other in &joints[index + 1..] {
                let span = spans.entry([*one, *other]).or_insert([place; 2]);

                *span = [span[0].min(place), span[1].max(place)];
            }
        }
    }

    spans
        .into_iter()
        .map(|(joints, [least, most])| Shared {
            joints,
            over: Reach {
                centre: (least + most) * 0.5,
                half: (most - least) * 0.5,
            },
        })
        .collect()
}

impl Shared {
    fn ends(&self, went: &[Went]) -> [Vec3; 8] {
        let [one, other] = self
            .joints
            .map(|joint| went.get(joint).copied().unwrap_or_default());

        let least = self.over.centre - self.over.half + one[0].min(other[0]);
        let most = self.over.centre + self.over.half + one[1].max(other[1]);

        [0, 1, 2, 3, 4, 5, 6, 7].map(|end: u32| {
            let is_far = |axis: u32| end & (1 << axis) != 0;

            Vec3::new(
                if is_far(0) { most.x } else { least.x },
                if is_far(1) { most.y } else { least.y },
                if is_far(2) { most.z } else { least.z },
            )
        })
    }
}

pub fn bulges_at_most(shared: &[Shared], rigids: &[Rigid], went: &[Went]) -> f32 {
    let mut apart = 0.0_f32;
    let mut stretched_apart = 0.0_f32;
    let mut least_alike = 1.0_f32;

    for pair in shared {
        let [Some(one), Some(other)] = pair.joints.map(|joint| rigids.get(joint)) else {
            continue;
        };

        for end in pair.ends(went) {
            let stretched = [one, other].map(|rigid| rigid.stretch.transform_point3(end));

            apart = apart.max(one.moves(end).distance(other.moves(end)));
            stretched_apart = stretched_apart.max(stretched[0].distance(stretched[1]));
        }

        least_alike = least_alike.min(one.turn.dot(other.turn).abs());
    }

    let turned = (1.0 - least_alike * least_alike).max(0.0).sqrt();
    let share = PULLS_BESIDE_THE_FIRST * turned / (1.0 + PULLS_BESIDE_THE_FIRST * least_alike);

    apart * 0.5 * share + stretched_apart * 2.0
}

#[cfg(test)]
mod tests {
    use glam::{Affine3A, Mat3, Quat, Vec3, Vec4};

    use super::{Reach, Rigid, Shared, bulges_at_most};

    struct Dice(u64);

    impl Dice {
        fn part(&mut self) -> f32 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;

            (self.0 % 20_001) as f32 / 10_000.0 - 1.0
        }

        fn place(&mut self) -> Vec3 {
            Vec3::new(self.part(), self.part(), self.part())
        }
    }

    fn blended(rigids: &[Rigid], shares: &[f32], place: Vec3) -> Vec3 {
        let first = rigids[0].turn;
        let mut turn = Vec4::ZERO;
        let mut dual = Vec4::ZERO;
        let mut stretched = Vec3::ZERO;

        for (rigid, share) in rigids.iter().zip(shares) {
            let share_and_side = share * first.dot(rigid.turn).signum();

            turn += Vec4::from(rigid.turn) * share_and_side;
            dual += rigid.dual() * share_and_side;
            stretched += rigid.stretch.transform_point3(place) * *share;
        }

        let long = turn.length();
        let turn = Quat::from_vec4(turn / long);

        let along = Quat::from_vec4(dual / long) * turn.conjugate();

        turn * stretched + along.xyz() * 2.0
    }

    #[test]
    fn one_joint_alone_moves_what_it_holds_as_its_transform_does() {
        let mut dice = Dice(0x9e37_79b9_7f4a_7c15);

        for _ in 0..200 {
            let turned = Quat::from_scaled_axis(dice.place() * 3.0);
            let leaning = Mat3::from_quat(Quat::from_scaled_axis(dice.place()));
            let grown = leaning
                * Mat3::from_diagonal(Vec3::splat(1.6) + dice.place())
                * leaning.transpose();
            let flipped = if dice.part() > 0.5 { -1.0 } else { 1.0 };

            let moves = Affine3A::from_mat3_translation(
                Mat3::from_quat(turned) * grown * flipped,
                dice.place() * 5.0,
            );
            let place = dice.place() * 2.0;
            let rigid = Rigid::of(&moves, dice.place());

            let found = blended(&[rigid], &[1.0], place);
            let wanted = moves.transform_point3(place);

            assert!(found.distance(wanted) < 2e-3, "{found} {wanted}");
        }
    }

    #[test]
    fn a_joint_that_is_flattened_still_moves_what_it_holds() {
        let flat = Affine3A::from_scale(Vec3::new(1.0, 0.0, 1.0));
        let rigid = Rigid::of(&flat, Vec3::Y);

        assert!(rigid.moves(Vec3::ONE).distance(Vec3::new(1.0, 0.0, 1.0)) < 1e-6);
    }

    #[test]
    fn what_joints_turn_between_them_bulges_no_farther_than_is_said() {
        let mut dice = Dice(0x2545_f491_4f6c_dd1d);
        let mut farthest_out = 0.0_f32;

        for round in 0..4000 {
            let many = 2 + round % 3;
            let rigids: Vec<Rigid> = (0..many)
                .map(|_| {
                    let moves = Affine3A::from_scale_rotation_translation(
                        Vec3::ONE + dice.place() * 0.2,
                        Quat::from_scaled_axis(dice.place() * 0.9),
                        dice.place() * 0.3,
                    );

                    Rigid::of(&moves, dice.place())
                })
                .collect();
            let over = Reach {
                centre: dice.place(),
                half: dice.place().abs(),
            };

            let shared: Vec<Shared> = (0..many)
                .flat_map(|one| (one + 1..many).map(move |other| [one, other]))
                .map(|joints| Shared { joints, over })
                .collect();
            let said = bulges_at_most(&shared, &rigids, &[]);

            for _ in 0..8 {
                let place = over.centre + dice.place() * over.half;
                let pulls: Vec<f32> = (0..many).map(|_| dice.part().abs() + 0.01).collect();
                let whole: f32 = pulls.iter().sum();

                let shares: Vec<f32> = pulls.iter().map(|pull| pull / whole).collect();

                let found = blended(&rigids, &shares, place);
                let moved = rigids.iter().map(|rigid| rigid.moves(place));
                let least = moved.clone().fold(Vec3::INFINITY, Vec3::min);
                let most = moved.fold(Vec3::NEG_INFINITY, Vec3::max);

                let out = (least - found).max(found - most).max_element();

                assert!(out <= said + 1e-4, "{out} past {said}");

                farthest_out = farthest_out.max(out);
            }
        }

        assert!(farthest_out > 0.02, "{farthest_out}");
    }

    #[test]
    fn joints_that_are_turned_alike_bulge_nowhere() {
        let rigid = Rigid::of(&Affine3A::from_rotation_y(1.0), Vec3::X);
        let shared = [Shared {
            joints: [0, 1],
            over: Reach {
                centre: Vec3::ZERO,
                half: Vec3::ONE,
            },
        }];

        assert!(bulges_at_most(&shared, &[rigid, rigid], &[]) < 1e-3);
    }
}
