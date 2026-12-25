use std::f64::consts::TAU;

use glam::{DQuat, DVec3};
use laurus_physics::{Allows, Bulk, Contour, Hold, Joint, Sliding, Swinging, Tread, Turning};

pub const SIDES_OF_A_WHOLE_TURN: f64 = 48.0;
const POINTS_OF_A_MARK: f64 = 6.0;
const POINTS_OF_AN_AXIS: f64 = 40.0;
const POINTS_OF_A_TWIST: f64 = 40.0;
const METRES_WHERE_NOTHING_IS_HELD: f64 = 0.5;
const METRES_OF_A_RAIL_WITHOUT_END: f64 = 4.0;
const BENDS_OF_A_SPRING: usize = 12;
const SIDES_OF_A_CONE_DOWN: usize = 4;
const NO_LENGTH: f64 = 1e-6;

pub type Segment = [DVec3; 2];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lines {
    pub plain: Vec<Segment>,
    pub faint: Vec<Segment>,
}

pub fn turn_about(axis: DVec3) -> [DVec3; 2] {
    let one = axis.any_orthonormal_vector();

    [one, axis.cross(one)]
}

pub fn arc(of: impl Fn(f64) -> DVec3, [from, to]: [f64; 2], into: &mut Vec<Segment>) {
    let sides = ((to - from).abs() / TAU * SIDES_OF_A_WHOLE_TURN)
        .ceil()
        .clamp(1.0, SIDES_OF_A_WHOLE_TURN);
    let at = |side: usize| of(from + (to - from) * side as f64 / sides);

    into.extend((0..sides as usize).map(|side| [at(side), at(side + 1)]));
}

pub fn ring(middle: DVec3, axis: DVec3, round: f64, into: &mut Vec<Segment>) {
    let [one, other] = turn_about(axis);

    arc(
        |turn| middle + (one * turn.cos() + other * turn.sin()) * round,
        [0.0, TAU],
        into,
    );
}

fn sides_of_a_box(half: DVec3, into: &mut Vec<Segment>) {
    let corner = |corner: usize| {
        let side = |axis: usize| if corner >> axis & 1 == 0 { -1.0 } else { 1.0 };

        DVec3::new(side(0), side(1), side(2)) * half
    };

    into.extend((0..8).flat_map(|from| {
        (0..3)
            .filter(move |axis| from >> axis & 1 == 0)
            .map(move |axis| [corner(from), corner(from | 1 << axis)])
    }));
}

fn upright(half: f64, round: f64, into: &mut Vec<Segment>) {
    for end in [-half, half] {
        ring(DVec3::Y * end, DVec3::Y, round, into);
    }

    into.extend(
        [DVec3::X, DVec3::Z, DVec3::NEG_X, DVec3::NEG_Z]
            .map(|side| [-half, half].map(|end| side * round + DVec3::Y * end)),
    );
}

pub fn lines_of_a_bulk(bulk: &Bulk) -> Vec<Segment> {
    let mut lines = Vec::new();

    match &bulk.contour {
        Contour::Box { half } => sides_of_a_box(*half, &mut lines),

        Contour::Ball { round } => {
            for axis in DVec3::AXES {
                ring(DVec3::ZERO, axis, *round, &mut lines);
            }
        }

        Contour::Cylinder { half, round } => upright(*half, *round, &mut lines),

        Contour::Capsule { half, round } => {
            upright(*half, *round, &mut lines);

            for (end, up) in [(*half, 1.0), (-*half, -1.0)] {
                for side in [DVec3::X, DVec3::Z] {
                    arc(
                        |turn| {
                            DVec3::Y * (end + up * round * turn.sin()) + side * round * turn.cos()
                        },
                        [0.0, TAU / 2.0],
                        &mut lines,
                    );
                }
            }
        }

        Contour::Edges(edges) => lines.extend(edges),
    }

    for point in lines.iter_mut().flatten() {
        *point = bulk.at + bulk.turned * *point;
    }

    lines
}

struct Drawing<'a> {
    joint: &'a Joint,
    metres_a_point: f64,
    lines: Lines,
}

impl Drawing<'_> {
    fn mark(&self) -> f64 {
        self.metres_a_point * POINTS_OF_A_MARK
    }

    fn its_own(&self, at: DVec3) -> DVec3 {
        self.joint.turned.inverse() * (at - self.joint.at)
    }

    fn plain(&mut self, lines: impl IntoIterator<Item = Segment>) {
        let joint = self.joint;

        self.lines
            .plain
            .extend(lines.into_iter().map(|line| line.map(|at| joint.point(at))));
    }

    fn faint(&mut self, from: DVec3, to: DVec3) {
        let joint = self.joint;

        if from.distance(to) > NO_LENGTH {
            self.lines.faint.push([from, to].map(|at| joint.point(at)));
        }
    }

    fn tick(&mut self, at: DVec3, along: DVec3) {
        let reach = self.mark();

        self.plain(turn_about(along).map(|aside| [at - aside * reach, at + aside * reach]));
    }

    fn turning(&mut self, turning: &Turning) {
        let long = turning.arm.length();
        let axis = turning.about * (self.metres_a_point * POINTS_OF_AN_AXIS).max(long);
        let mut lines = vec![[-axis, axis]];

        arc(
            |bearing| turning.arm_at(bearing),
            turning.limits.unwrap_or([0.0, TAU]),
            &mut lines,
        );

        if let Some(limits) = turning.limits {
            lines.extend(limits.map(|bearing| [DVec3::ZERO, turning.arm_at(bearing)]));
        }

        if let Some(rests_at) = turning.rests_at {
            let there = turning.arm_at(rests_at);
            let across = there.normalize_or_zero() * self.mark();

            lines.push([there - across, there + across]);
        }

        self.plain(lines);
    }

    fn sliding(&mut self, sliding: &Sliding) {
        let open = METRES_OF_A_RAIL_WITHOUT_END;
        let limits = sliding.limits.unwrap_or([f64::NEG_INFINITY, f64::INFINITY]);
        let far = f64::from(f32::MAX);

        let ends = limits.map(|end| end.abs() < far);
        let [least, most] = limits;

        let from = if ends[0] {
            least
        } else {
            sliding
                .stands
                .min(if ends[1] { most } else { sliding.stands })
                - open
        };
        let to = if ends[1] {
            most
        } else {
            sliding.stands.max(from) + open
        };
        let at = |along: f64| sliding.beside + DVec3::Y * along;

        self.plain([[at(from), at(to)]]);

        for (end, is_an_end) in [from, to].into_iter().zip(ends) {
            if is_an_end {
                self.tick(at(end), DVec3::Y);
            }
        }

        if let Some(rests_at) = sliding.rests_at {
            self.tick(at(rests_at), DVec3::Y);
        }
    }

    fn swinging(&mut self, swinging: &Swinging) {
        let hangs_by = swinging.hangs.length();
        let long = if hangs_by > NO_LENGTH {
            hangs_by
        } else {
            METRES_WHERE_NOTHING_IS_HELD
        };
        let toward = if swinging.hangs.dot(swinging.up) < 0.0 {
            DVec3::NEG_Y
        } else {
            DVec3::Y
        };
        let mut lines = Vec::new();

        if let Some(leans) = swinging.leans {
            let round = long * leans.sin();
            let middle = toward * long * leans.cos();
            let [one, other] = turn_about(toward);

            ring(middle, toward, round, &mut lines);
            lines.extend((0..SIDES_OF_A_CONE_DOWN).map(|side| {
                let turn = side as f64 / SIDES_OF_A_CONE_DOWN as f64 * TAU;

                [
                    DVec3::ZERO,
                    middle + (one * turn.cos() + other * turn.sin()) * round,
                ]
            }));
        } else {
            let round = self.mark();

            for axis in DVec3::AXES {
                ring(DVec3::ZERO, axis, round, &mut lines);
            }
        }

        if let Some(twists) = swinging.twists {
            let round = (self.metres_a_point * POINTS_OF_A_TWIST).min(long);
            let at = |turn: f64| DQuat::from_rotation_y(turn) * DVec3::Z * round;

            arc(at, [-twists, twists], &mut lines);
            lines.extend([-twists, twists].map(|end| [DVec3::ZERO, at(end)]));
        }

        self.plain(lines);
    }

    fn held_at(&self, hold: &Hold) -> Option<DVec3> {
        hold.other
            .map(|end| self.its_own(end.at))
            .filter(|at| at.length() > NO_LENGTH)
    }

    fn along_what_it_holds(&self, hold: &Hold) -> (DVec3, f64) {
        self.held_at(hold).map_or_else(
            || (self.joint.turned.inverse() * DVec3::NEG_Y, 0.0),
            |at| (at.normalize(), at.length()),
        )
    }

    fn straying(&mut self, hold: &Hold, as_far_as: f64) {
        let (along, held) = self.along_what_it_holds(hold);

        self.plain([[DVec3::ZERO, along * held.min(as_far_as)]]);
        self.faint(along * held, along * as_far_as);
        self.tick(along * as_far_as, along);
    }

    fn springing(&mut self, hold: &Hold, rests_at: f64) {
        let (along, held) = self.along_what_it_holds(hold);
        let long = if held > 0.0 { held } else { rests_at };
        let [aside, _] = turn_about(along);
        let wide = self.mark();

        let bend = |bend: usize| {
            let share = bend as f64 / BENDS_OF_A_SPRING as f64;
            let off = if bend == 0 || bend == BENDS_OF_A_SPRING {
                0.0
            } else if bend.is_multiple_of(2) {
                wide
            } else {
                -wide
            };

            along * long * share + aside * off
        };

        self.plain((0..BENDS_OF_A_SPRING).map(|at| [bend(at), bend(at + 1)]));
        self.tick(along * rests_at, along);
        self.faint(along * long, along * rests_at);
    }

    fn hold(&mut self, hold: &Hold) {
        match &hold.allows {
            Allows::Turning(turning) => self.turning(turning),
            Allows::Sliding(sliding) => self.sliding(sliding),
            Allows::Swinging(swinging) => self.swinging(swinging),
            Allows::Straying { as_far_as } => self.straying(hold, *as_far_as),
            Allows::Springing { rests_at } => self.springing(hold, *rests_at),

            Allows::Nothing => {
                let mut lines = Vec::new();

                sides_of_a_box(DVec3::splat(self.mark()), &mut lines);
                self.plain(lines);
            }
        }

        let is_drawn_to_already = matches!(
            hold.allows,
            Allows::Straying { .. } | Allows::Springing { .. }
        );

        for end in [hold.one, hold.other.filter(|_| !is_drawn_to_already)]
            .into_iter()
            .flatten()
        {
            let at = self.its_own(end.at);

            self.faint(DVec3::ZERO, at);
        }
    }
}

pub fn lines_of_a_joint(joint: &Joint, metres_a_point: f64) -> Lines {
    let mut drawing = Drawing {
        joint,
        metres_a_point,
        lines: Lines::default(),
    };

    for hold in &joint.holds {
        drawing.hold(hold);
    }

    let mut lines = drawing.lines;

    if joint.is_broken {
        let broken = std::mem::take(&mut lines.plain);

        lines.faint.extend(broken);
    }

    lines
}

pub fn lines_of_a_tread(tread: &Tread) -> Lines {
    let mut lines = Lines::default();
    let stands = tread.stands();
    let full = tread.hub + tread.up * tread.travel;
    let across = tread.axle * (tread.width / 2.0);
    let mut circle = Vec::new();

    ring(stands, tread.axle, tread.radius, &mut circle);

    lines.plain.push([tread.hub, full]);
    lines
        .plain
        .extend([tread.hub, full].map(|end| [end - across, end + across]));

    if tread.sunk.is_some() {
        let bottom = stands - tread.up * tread.radius;

        lines.plain.extend(circle);
        lines.plain.push([bottom - across, bottom + across]);
    } else {
        lines.faint.extend(circle);
    }

    lines
}

#[cfg(test)]
mod tests {
    use std::f64::consts::FRAC_PI_2;

    use glam::{DQuat, DVec3};
    use laurus_physics::{Allows, Bulk, Contour, Hold, Joint, Sliding, Swinging, Tread, Turning};

    use super::{Segment, lines_of_a_bulk, lines_of_a_joint, lines_of_a_tread};

    const A_HAIR: f64 = 1e-6;
    const METRES_A_POINT: f64 = 0.01;

    fn standing(contour: Contour) -> Bulk {
        Bulk {
            at: DVec3::new(5.0, -1.0, 2.0),
            turned: DQuat::from_rotation_y(0.7) * DQuat::from_rotation_x(0.3),
            contour,
        }
    }

    fn its_own_points(bulk: &Bulk) -> Vec<DVec3> {
        lines_of_a_bulk(bulk)
            .into_iter()
            .flatten()
            .map(|at| bulk.turned.inverse() * (at - bulk.at))
            .collect()
    }

    fn tread(sunk: Option<f64>) -> Tread {
        Tread {
            hub: DVec3::new(2.0, 1.0, 3.0),
            up: DVec3::Y,
            axle: DVec3::X,
            radius: 0.4,
            width: 0.2,
            travel: 0.3,
            sunk,
        }
    }

    #[test]
    fn a_wheel_is_drawn_as_its_circle_and_its_travel_where_it_would_touch() {
        let touching = lines_of_a_tread(&tread(Some(0.1)));
        let hanging = lines_of_a_tread(&tread(None));
        let stands = DVec3::new(2.0, 1.1, 3.0);
        let of_the_circle = |lines: &[Segment], about: DVec3| {
            lines
                .iter()
                .flatten()
                .filter(|at| {
                    (at.x - about.x).abs() < 1e-9 && (at.distance(about) - 0.4).abs() < 1e-9
                })
                .count()
        };

        assert!(of_the_circle(&touching.plain, stands) >= 48);
        assert!(touching.faint.is_empty());
        assert!(touching.plain.contains(&[
            DVec3::new(1.9, 1.1 - 0.4, 3.0),
            DVec3::new(2.1, 1.1 - 0.4, 3.0)
        ]));

        assert!(of_the_circle(&hanging.faint, DVec3::new(2.0, 1.0, 3.0)) >= 48);
        assert_eq!(of_the_circle(&hanging.plain, DVec3::new(2.0, 1.0, 3.0)), 0);

        for lines in [touching, hanging] {
            assert!(
                lines
                    .plain
                    .contains(&[DVec3::new(2.0, 1.0, 3.0), DVec3::new(2.0, 1.3, 3.0)])
            );
        }
    }

    fn joint(allows: Allows) -> Joint {
        Joint {
            at: DVec3::new(1.0, 2.0, 3.0),
            turned: DQuat::from_rotation_z(FRAC_PI_2),
            holds: vec![Hold {
                one: None,
                other: None,
                allows,
            }],
            is_broken: false,
        }
    }

    fn plain_of(joint: &Joint) -> Vec<Segment> {
        lines_of_a_joint(joint, METRES_A_POINT)
            .plain
            .into_iter()
            .map(|line| line.map(|at| joint.turned.inverse() * (at - joint.at)))
            .collect()
    }

    fn passes(lines: &[Segment], at: DVec3) -> bool {
        lines
            .iter()
            .flatten()
            .any(|point| point.distance(at) < A_HAIR)
    }

    #[test]
    fn a_solid_is_drawn_on_its_own_surface_and_as_far_as_it_goes() {
        let half = DVec3::new(0.5, 1.0, 1.5);
        let ball = its_own_points(&standing(Contour::Ball { round: 2.0 }));
        let corners = its_own_points(&standing(Contour::Box { half }));
        let cylinder = its_own_points(&standing(Contour::Cylinder {
            half: 1.0,
            round: 0.5,
        }));
        let capsule = its_own_points(&standing(Contour::Capsule {
            half: 1.0,
            round: 0.5,
        }));

        assert!(ball.iter().all(|at| (at.length() - 2.0).abs() < A_HAIR));

        assert_eq!(corners.len(), 24);
        assert!(corners.iter().all(|at| (at.abs() - half).length() < A_HAIR));

        assert!(
            cylinder
                .iter()
                .all(|at| (at.y.abs() - 1.0).abs() < A_HAIR
                    && (at.x.hypot(at.z) - 0.5).abs() < A_HAIR)
        );

        assert!(capsule.iter().all(|at| {
            let from_the_spine = at - DVec3::Y * at.y.clamp(-1.0, 1.0);

            (from_the_spine.length() - 0.5).abs() < A_HAIR
        }));
        assert!(capsule.iter().any(|at| (at.y - 1.5).abs() < A_HAIR));
        assert!(capsule.iter().any(|at| (at.y + 1.5).abs() < A_HAIR));
    }

    #[test]
    fn the_arc_of_a_hinge_goes_from_its_least_to_its_most_and_all_round_without_them() {
        let mut turning = Turning {
            about: DVec3::NEG_Y,
            arm: DVec3::X * 2.0,
            stands: 0.0,
            limits: Some([-FRAC_PI_2, 0.5]),
            rests_at: None,
        };

        let held = plain_of(&joint(Allows::Turning(turning)));

        turning.limits = None;

        let free = plain_of(&joint(Allows::Turning(turning)));

        assert!(passes(&held, turning.arm_at(-FRAC_PI_2)));
        assert!(passes(&held, turning.arm_at(0.5)));
        assert!(passes(&held, DVec3::Y * 2.0) && passes(&held, DVec3::NEG_Y * 2.0));

        let is_past = |at: &DVec3| at.dot(turning.arm_at(2.5)) > 3.0;

        assert!(!held.iter().flatten().any(is_past));
        assert!(free.iter().flatten().any(is_past));
    }

    #[test]
    fn a_rail_ends_in_a_tick_where_it_is_said_to_and_runs_on_where_it_is_not() {
        let sliding = |limits| {
            plain_of(&joint(Allows::Sliding(Sliding {
                beside: DVec3::X,
                stands: 0.5,
                limits,
                rests_at: None,
            })))
        };
        let far = f64::from(f32::MAX);

        let both = sliding(Some([-1.0, 2.0]));
        let one = sliding(Some([-1.0, far]));
        let none = sliding(None);

        assert!(passes(&both[..1], DVec3::new(1.0, -1.0, 0.0)));
        assert!(passes(&both[..1], DVec3::new(1.0, 2.0, 0.0)));
        assert_eq!([both.len(), one.len(), none.len()], [5, 3, 1]);
        assert!(one[0][1].y > 4.0 && one[0][1].y < 10.0, "{one:?}");
        assert!(none[0][0].y < -3.0 && none[0][1].y > 4.0, "{none:?}");
    }

    #[test]
    fn what_hangs_from_a_socket_stays_within_the_cone_that_is_drawn() {
        let hangs = DVec3::NEG_Y * 2.0;
        let leans = 0.6;

        let lines = plain_of(&joint(Allows::Swinging(Swinging {
            hangs,
            up: DVec3::Y,
            leans: Some(leans),
            twists: Some(0.3),
        })));

        let leant = DQuat::from_axis_angle(DVec3::X, leans) * hangs;
        let on_the_rim = |at: &DVec3| at.length() > 1.9;

        assert!(lines.iter().flatten().any(on_the_rim));
        assert!(
            lines
                .iter()
                .flatten()
                .filter(|at| on_the_rim(at))
                .all(|at| (at.y - leant.y).abs() < A_HAIR)
        );
    }

    #[test]
    fn a_rope_is_ticked_where_it_is_taut_and_a_spring_where_it_rests() {
        let down = DQuat::from_rotation_z(FRAC_PI_2).inverse() * DVec3::NEG_Y;
        let rope = plain_of(&joint(Allows::Straying { as_far_as: 3.0 }));
        let spring = plain_of(&joint(Allows::Springing { rests_at: 1.5 }));

        let middles = |lines: &[Segment]| -> Vec<DVec3> {
            lines.iter().map(|[from, to]| from.midpoint(*to)).collect()
        };
        let is_ticked = |lines: &[Segment], at: DVec3| {
            middles(lines)
                .iter()
                .filter(|middle| middle.distance(at) < A_HAIR)
                .count()
                == 2
        };

        assert!(is_ticked(&rope, down * 3.0), "{rope:?}");
        assert!(is_ticked(&spring, down * 1.5), "{spring:?}");
    }

    #[test]
    fn a_broken_joint_is_drawn_faintly_alone() {
        let whole = joint(Allows::Nothing);
        let broken = Joint {
            is_broken: true,
            ..whole.clone()
        };

        let whole = lines_of_a_joint(&whole, METRES_A_POINT);
        let broken = lines_of_a_joint(&broken, METRES_A_POINT);

        assert!(broken.plain.is_empty());
        assert_eq!(broken.faint, whole.plain);
    }
}
