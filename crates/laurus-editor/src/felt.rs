use std::{collections::BTreeMap, f64::consts::TAU};

use egui::{Pos2, Rect};
use glam::DVec3;
use laurus_runtime::{
    Felt, Lines, SIDES_OF_A_WHOLE_TURN, Segment, lines_of_a_bulk, lines_of_a_joint,
    lines_of_a_tread, turn_about,
};

use crate::camera::Camera;

const MOST_SIDES_OF_A_WHOLE_TURN: f64 = 1024.0;
const OFF_THE_ROUND: f64 = 0.5;
const LEAST_OF_THE_WAY_TO_IT: f64 = 1e-4;
const AS_GOOD_AS_THERE: f32 = 0.05;
const TO_THE_NEXT_SLICE: f64 = 1.04;

#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    pub inked: usize,
    pub through: Vec<Pos2>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Slice {
    pub ahead: f32,
    pub runs: Vec<Run>,
}

pub fn round_as_seen(
    camera: &Camera,
    (middle, axis): (DVec3, DVec3),
    round: f64,
    into: &mut Vec<Segment>,
) {
    let from = camera.about() - middle;
    let on_the_plane = from - axis * from.dot(axis);
    let nearest = middle + on_the_plane.normalize_or(axis.any_orthonormal_vector()) * round;
    let metres_a_point = f64::from(camera.metres_a_point_at(nearest))
        .max(nearest.distance(camera.about()) * LEAST_OF_THE_WAY_TO_IT);

    let sides = (TAU * (round / (8.0 * metres_a_point * OFF_THE_ROUND)).sqrt())
        .clamp(SIDES_OF_A_WHOLE_TURN, MOST_SIDES_OF_A_WHOLE_TURN)
        .ceil();
    let [one, other] = turn_about(axis);

    let at = |side: f64| {
        let turn = side / sides * TAU;

        middle + (one * turn.cos() + other * turn.sin()) * round
    };

    into.extend(
        (0..sides as usize)
            .map(|side| [at(side as f64), at((side + 1) as f64)])
            .filter(|[from, to]| camera.shows_line(*from, *to).is_some()),
    );
}

pub fn lines_of(felt: &Felt, camera: &Camera) -> Lines {
    let mut lines = Lines::default();

    lines
        .plain
        .extend(felt.bulks.iter().flat_map(lines_of_a_bulk));

    for joint in &felt.joints {
        let of_it = lines_of_a_joint(joint, f64::from(camera.metres_a_point_at(joint.at)));

        lines.plain.extend(of_it.plain);
        lines.faint.extend(of_it.faint);
    }

    for of_it in felt.treads.iter().map(lines_of_a_tread) {
        lines.plain.extend(of_it.plain);
        lines.faint.extend(of_it.faint);
    }

    lines
}

#[derive(Default)]
pub struct Sliced(BTreeMap<i32, Vec<Run>>);

fn goes_on(runs: &mut Vec<Run>, inked: usize, [from, to]: [Pos2; 2]) {
    let is_where_it_ended = |run: &&mut Run| {
        run.inked == inked
            && run
                .through
                .last()
                .is_some_and(|last| last.distance(from) < AS_GOOD_AS_THERE)
    };

    if let Some(run) = runs.last_mut().filter(is_where_it_ended) {
        run.through.push(to);

        return;
    }

    runs.push(Run {
        inked,
        through: vec![from, to],
    });
}

impl Sliced {
    pub fn add(&mut self, camera: &Camera, within: Rect, [from, to]: Segment, inked: usize) {
        let Some([from, to]) = camera.before_the_eye(from, to) else {
            return;
        };

        let [near, far] = [from, to].map(|at| camera.ahead(at));

        let slice_of = |ahead: f64| ahead.ln() / TO_THE_NEXT_SLICE.ln();
        let [first, last] =
            [near.min(far), near.max(far)].map(|ahead| slice_of(ahead).floor() as i32);

        let share_at = |slice: i32| {
            let ahead = TO_THE_NEXT_SLICE.powi(slice);

            ((ahead - near) / (far - near)).clamp(0.0, 1.0)
        };

        for slice in first..=last {
            let [mut one, mut other] = [0.0, 1.0];

            if first != last {
                let shares = [share_at(slice), share_at(slice + 1)];

                one = shares[0].min(shares[1]);
                other = shares[0].max(shares[1]);
            }

            let ends = [one, other].map(|share| camera.shows(from.lerp(to, share)));

            if let [Some(one), Some(other)] = ends
                && within.intersects(Rect::from_two_pos(one, other))
            {
                goes_on(self.0.entry(slice).or_default(), inked, [one, other]);
            }
        }
    }

    pub fn slices(self) -> impl Iterator<Item = Slice> {
        self.0.into_iter().rev().map(|(slice, runs)| Slice {
            ahead: TO_THE_NEXT_SLICE.powi(slice) as f32,
            runs,
        })
    }
}

#[cfg(test)]
mod tests {
    use egui::{Rect, pos2};
    use glam::{DVec3, Vec3};
    use laurus_render::{Exposure, Grading, Lens, Shutter, View};
    use laurus_runtime::ring;

    use super::{Sliced, TO_THE_NEXT_SLICE};
    use crate::camera::Camera;

    const A_HAIR: f64 = 1e-6;
    const VIEW: Rect = Rect {
        min: pos2(0.0, 0.0),
        max: pos2(1000.0, 700.0),
    };

    fn camera() -> Camera {
        Camera::of(
            &View {
                position: DVec3::new(1000.0, 2.0, 3.0),
                toward: Vec3::NEG_Z,
                up: Vec3::Y,
                vertical_field: 1.0,
                exposure: Exposure::Metered { brighter: 0.0 },
                white: None,
                flat: None,
                grade: Grading::NONE,
                lens: Lens::NONE,
                shutter: Shutter::NONE,
            },
            VIEW,
        )
    }

    #[test]
    fn a_line_is_parted_by_how_far_ahead_it_is_and_every_part_is_where_the_line_is() {
        let camera = camera();
        let [from, to] = [DVec3::new(998.0, 1.0, -1.0), DVec3::new(1003.0, 2.5, -30.0)];
        let mut sliced = Sliced::default();

        sliced.add(&camera, VIEW, [from, to], 7);

        let slices: Vec<_> = sliced.slices().collect();
        let [one, other] = [from, to].map(|at| camera.shows(at).expect("ahead"));
        let long: f32 = slices
            .iter()
            .flat_map(|slice| &slice.runs)
            .flat_map(|run| run.through.windows(2))
            .map(|ends| ends[0].distance(ends[1]))
            .sum();

        assert!(slices.len() > 40, "{}", slices.len());
        assert!(
            slices
                .iter()
                .is_sorted_by(|one, other| one.ahead > other.ahead)
        );
        assert!((long - one.distance(other)).abs() < 0.1, "{long}");

        let aside = (other - one).normalized().rot90();

        for run in slices.iter().flat_map(|slice| &slice.runs) {
            assert_eq!(run.inked, 7);
            assert!(
                run.through
                    .iter()
                    .all(|end| (*end - one).dot(aside).abs() < 0.1)
            );
        }
    }

    #[test]
    fn a_part_of_a_line_is_never_nearer_than_it_is_told_to_be_nor_much_farther() {
        let camera = camera();
        let toward = |ahead: f64| camera.at + DVec3::new(0.1, 0.2, -1.0) * ahead;

        let told = |ahead: f64| {
            let mut sliced = Sliced::default();

            sliced.add(&camera, VIEW, [toward(ahead), toward(ahead)], 0);

            f64::from(sliced.slices().next().expect("a slice").ahead)
        };

        for ahead in [0.03, 0.9, 1.0, 7.3, 99.0] {
            let told = told(ahead);

            assert!(told <= ahead * (1.0 + A_HAIR) && told * TO_THE_NEXT_SLICE * 1.001 >= ahead);
        }
    }

    #[test]
    fn what_is_behind_the_eye_or_beside_the_view_is_cut_away() {
        let camera = camera();
        let behind = camera.at + DVec3::new(0.5, 0.2, 9.0);
        let ahead = camera.at + DVec3::new(0.1, 0.2, -9.0);
        let aside = camera.at + DVec3::new(500.0, 0.0, -9.0);
        let drawn = |line| {
            let mut sliced = Sliced::default();

            sliced.add(&camera, VIEW, line, 0);

            sliced
                .slices()
                .flat_map(|slice| slice.runs)
                .collect::<Vec<_>>()
        };

        let through = drawn([ahead, behind]);

        assert!(!through.is_empty());
        assert!(
            through
                .iter()
                .all(|run| run.through.iter().all(|end| end.is_finite()))
        );
        assert_eq!(drawn([behind, behind + DVec3::X]), []);
        assert_eq!(drawn([aside, aside + DVec3::X]), []);
    }

    #[test]
    fn a_ring_at_one_depth_is_one_run_and_another_ink_begins_another() {
        let camera = camera();
        let middle = camera.at + DVec3::NEG_Z * 5.0;
        let mut lines = Vec::new();
        let mut sliced = Sliced::default();

        ring(middle, DVec3::Z, 1.0, &mut lines);

        for inked in [0, 1] {
            for line in &lines {
                sliced.add(&camera, VIEW, *line, inked);
            }
        }

        let runs: Vec<_> = sliced.slices().flat_map(|slice| slice.runs).collect();

        assert_eq!(runs.len(), 2);
        assert!(runs.iter().all(|run| run.through.len() == lines.len() + 1));
    }
}
