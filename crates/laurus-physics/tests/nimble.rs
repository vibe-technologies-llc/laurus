use std::collections::BTreeSet;

use bevy_ecs::entity::Entity;
use glam::{DQuat, DVec3};
use laurus_physics::{Body, Doing, KEPT_FROM_WHAT_IS_MET, Solid, Walker, Walking};
use laurus_scene::{Between, Place};

use crate::yard::{Yard, at, slab};

const PACE: f32 = 6.5;
const HEAVIER: f32 = 1.7;
const LEAP: f32 = 1.25 * HEAVIER;
const FLOOR: ([f64; 3], [f64; 3]) = ([0.0, -0.5, 0.0], [400.0, 1.0, 400.0]);
const AHEAD: [f32; 3] = [PACE, 0.0, 0.0];
const STILL: [f32; 3] = [0.0; 3];
const LEAST_KEPT: f64 = KEPT_FROM_WHAT_IS_MET / 10.0;

fn runner() -> Walker {
    Walker {
        crouched: 0.95,
        step: 0.4,
        gravity: HEAVIER,
        keeps: 1.5,
        leaps_late: 0.12,
        leaps_early: 0.15,
        slides: 1.4,
        vaults: 1.2,
        reaches: 2.3,
        runs_on_walls: 1.2,
        kicks_off: 5.0,
        ..Walker::default()
    }
}

struct Course {
    yard: Yard,
    boxes: Vec<(DVec3, DVec3)>,
    walker: Entity,
}

impl Course {
    fn of(boxes: &[([f64; 3], [f64; 3])], stands: [f64; 3], walker: Walker) -> Self {
        let mut yard = Yard::empty();

        for (middle, size) in boxes {
            yard.put((at(*middle), slab(*size)));
        }

        let walker = yard.put((at(stands), walker));

        yard.steps(1);

        Self {
            yard,
            boxes: boxes
                .iter()
                .map(|(middle, size)| (DVec3::from(*middle), DVec3::from(*size) / 2.0))
                .collect(),
            walker,
        }
    }

    fn at(&self) -> DVec3 {
        self.yard.at(self.walker)
    }

    fn does(&self) -> Doing {
        self.yard.does(self.walker)
    }

    fn goes(&self) -> DVec3 {
        self.yard.goes(self.walker)
    }

    fn speed(&self) -> f64 {
        self.goes().with_y(0.0).length()
    }

    fn walker(&self) -> &Walker {
        self.yard
            .world
            .get::<Walker>(self.walker)
            .expect("it walks")
    }

    fn room(&self) -> f64 {
        let walker = self.walker();
        let height = f64::from(if walker.is_low {
            walker.crouched
        } else {
            walker.height
        });

        let round = (f64::from(walker.width) / 2.0).min(height / 2.0);
        let feet = self.at();

        self.boxes
            .iter()
            .map(|(middle, half)| {
                let (low, high) = (feet.y + round, feet.y + height - round);
                let aside = ((feet - *middle).abs() - *half).max(DVec3::ZERO);

                let over = (low - (middle.y + half.y))
                    .max((middle.y - half.y) - high)
                    .max(0.0);

                aside.with_y(over).length() - round
            })
            .fold(f64::INFINITY, f64::min)
    }

    fn step(&mut self, wanted: [f32; 3]) {
        self.yard.walks(self.walker, wanted, 1);

        let room = self.room();

        assert!(
            room >= LEAST_KEPT,
            "{:?} at {} is {room} from a solid",
            self.does(),
            self.at()
        );
    }

    fn goes_on(&mut self, wanted: [f32; 3], steps: usize) -> Vec<DVec3> {
        (0..steps)
            .map(|_| {
                self.step(wanted);
                self.at()
            })
            .collect()
    }

    fn leaps(&mut self) {
        self.yard.leaps(self.walker, LEAP);
    }

    fn crouches(&mut self, crouches: bool) {
        self.yard.crouches(self.walker, crouches);
    }

    fn until(&mut self, wanted: [f32; 3], holds: impl Fn(&Self) -> bool) -> usize {
        for step in 0..1000 {
            if holds(self) {
                return step;
            }

            self.step(wanted);
        }

        panic!("{:?} at {} never came to it", self.does(), self.at());
    }
}

fn turns_of(heights: &[DVec3]) -> usize {
    heights
        .windows(3)
        .filter(|three| {
            let [before, after] = [three[1].y - three[0].y, three[2].y - three[1].y];

            before.abs() > 1e-4 && after.abs() > 1e-4 && before.signum() != after.signum()
        })
        .count()
}

#[test]
fn a_low_thing_in_the_way_is_vaulted_without_a_leap_and_without_losing_speed() {
    for (deep, high) in [(0.3, 1.0), (0.3, 0.6), (1.0, 1.15), (4.0, 0.9)] {
        let middle = 6.0 + deep / 2.0;
        let mut course = Course::of(
            &[FLOOR, ([middle, high / 2.0, 0.0], [deep, high, 6.0])],
            [0.0; 3],
            runner(),
        );

        course.until(AHEAD, |course| course.does() == Doing::Vaulting);

        assert!(course.at().x < 6.0);

        let mut gone = Vec::new();

        while course.at().x < 6.0 + deep + 3.0 {
            course.step(AHEAD);
            gone.push(course.at());

            assert!(
                course.speed() > 6.3,
                "{} at {}",
                course.speed(),
                course.at()
            );
        }

        assert!(gone.iter().all(|at| at.y < high + 0.05));
        assert!(turns_of(&gone) <= 2, "{gone:.3?}");
    }
}

#[test]
fn only_what_is_low_open_above_and_run_at_is_vaulted() {
    let low = ([6.0, 0.5, 0.0], [0.3, 1.0, 6.0]);
    let cases: [(&[_], [f32; 3], Walker); 5] = [
        (
            &[FLOOR, ([6.0, 0.7, 0.0], [0.3, 1.4, 6.0])],
            AHEAD,
            runner(),
        ),
        (
            &[FLOOR, low, ([6.0, 2.8, 0.0], [0.3, 1.8, 6.0])],
            AHEAD,
            runner(),
        ),
        (&[FLOOR, low], [1.0, 0.0, 0.0], runner()),
        (
            &[FLOOR, low],
            AHEAD,
            Walker {
                crouches: true,
                slides: 0.0,
                ..runner()
            },
        ),
        (
            &[FLOOR, low],
            AHEAD,
            Walker {
                vaults: 0.0,
                ..runner()
            },
        ),
    ];

    for (boxes, wanted, walker) in cases {
        let mut course = Course::of(boxes, [0.0; 3], walker);

        course.goes_on(wanted, 400);

        assert!(course.at().x < 6.0, "it went to {}", course.at());
        assert_eq!(course.does(), Doing::OnFoot);
    }
}

#[test]
fn a_high_edge_is_taken_hold_of_and_climbed_over() {
    let mut course = Course::of(
        &[FLOOR, ([8.0, 1.5, 0.0], [4.0, 3.0, 6.0])],
        [0.0; 3],
        runner(),
    );

    course.until(AHEAD, |course| course.at().x > 4.0);
    course.leaps();
    course.until(AHEAD, |course| course.does() == Doing::Hanging);

    let climbed = course.until(AHEAD, |course| course.does() == Doing::OnFoot);

    course.goes_on(AHEAD, 20);

    assert!(climbed < 60, "it took {climbed} steps");
    assert!((course.at().y - 3.0).abs() < 0.02);
    assert!(course.speed() > 5.0);
}

#[test]
fn an_edge_beyond_their_reach_is_not_taken_hold_of() {
    let mut course = Course::of(
        &[FLOOR, ([8.0, 2.5, 0.0], [4.0, 5.0, 6.0])],
        [4.0, 0.0, 0.0],
        runner(),
    );

    course.goes_on(AHEAD, 30);
    course.leaps();

    for _ in 0..90 {
        course.step(AHEAD);

        assert_ne!(course.does(), Doing::Hanging);
    }

    assert_eq!(course.does(), Doing::OnFoot);
}

fn hanging() -> Course {
    let mut course = Course::of(
        &[FLOOR, ([8.0, 2.0, 0.0], [4.0, 4.0, 3.0])],
        [5.7, 2.2, 0.0],
        runner(),
    );

    course.until([2.0, 0.0, 0.0], |course| course.does() == Doing::Hanging);
    course.goes_on(STILL, 60);
    course
}

#[test]
fn who_hangs_is_still_until_they_are_led_elsewhere() {
    let mut course = hanging();

    let hung = course.at();
    let away = course
        .goes_on(STILL, 200)
        .into_iter()
        .map(|at| at.distance(hung))
        .fold(0.0, f64::max);

    assert_eq!(course.does(), Doing::Hanging);
    assert!(away < 1e-3, "they moved {away}");
    assert!((hung.y - (4.0 - 2.3)).abs() < 0.05, "they hang at {hung}");
}

#[test]
fn who_hangs_goes_along_the_edge_and_around_its_corner() {
    let mut course = hanging();

    let hung = course.at().y;

    course.goes_on([0.0, 0.0, PACE], 200);

    let corner = course.at();

    assert_eq!(course.does(), Doing::Hanging);
    assert!(corner.z > 1.7 && corner.z < 1.8, "they are at {corner}");

    course.goes_on([0.0, 0.0, PACE], 60);

    assert!(course.at().distance(corner) < 0.01);

    course.goes_on([PACE, 0.0, 0.0], 60);

    assert_eq!(course.does(), Doing::Hanging);
    assert!(course.at().x > corner.x + 1.0);
    assert!((course.at().y - hung).abs() < 1e-3);
}

#[test]
fn crouching_lets_an_edge_go_and_it_is_not_taken_again_on_the_way_down() {
    let mut course = hanging();

    course.crouches(true);
    course.step([1.0, 0.0, 0.0]);
    course.crouches(false);
    course.goes_on([1.0, 0.0, 0.0], 50);

    assert_eq!(course.does(), Doing::OnFoot);
    assert!(course.at().y < 0.02);
}

#[test]
fn a_leap_from_an_edge_goes_away_from_it() {
    let mut course = hanging();

    course.leaps();
    course.goes_on(STILL, 10);

    assert_eq!(course.does(), Doing::InTheAir);
    assert!(course.goes().x < -3.0);
    assert!(course.at().y > 1.9);
}

fn beside_a_wall(walls: &[([f64; 3], [f64; 3])]) -> Course {
    let boxes: Vec<_> = [FLOOR].into_iter().chain(walls.iter().copied()).collect();
    let mut course = Course::of(&boxes, [0.0; 3], runner());

    course.goes_on(AHEAD, 25);
    course.leaps();
    course
}

const ALONG: [f32; 3] = [PACE, 0.0, 0.6];

#[test]
fn a_wall_leapt_beside_is_run_along_farther_than_a_leap_goes() {
    let wall = ([20.0, 3.0, 0.8], [36.0, 6.0, 1.0]);
    let mut course = beside_a_wall(&[wall]);
    let mut open = beside_a_wall(&[]);

    course.until(ALONG, |course| course.does() == Doing::RunningOnAWall);

    let ran = course.until(ALONG, |course| course.does() != Doing::RunningOnAWall);

    course.until(ALONG, |course| course.does() == Doing::OnFoot);
    open.step(ALONG);
    open.until(ALONG, |course| course.does() == Doing::OnFoot);

    assert!((40..=73).contains(&ran), "it ran {ran} steps");
    assert!(course.at().x > open.at().x + 2.0);
}

#[test]
fn a_wall_is_run_along_only_when_leapt_beside_and_headed_along() {
    let wall = ([20.0, 3.0, 0.8], [36.0, 6.0, 1.0]);
    let mut course = Course::of(&[FLOOR, wall], [0.0; 3], runner());

    for _ in 0..120 {
        course.step(ALONG);

        assert_eq!(course.does(), Doing::OnFoot);
    }

    let mut course = beside_a_wall(&[wall]);
    let away = [PACE, 0.0, -PACE];

    for _ in 0..60 {
        course.step(away);

        assert_ne!(course.does(), Doing::RunningOnAWall);
    }

    let mut course = Course::of(
        &[FLOOR, ([6.0, 3.0, 0.0], [1.0, 6.0, 9.0])],
        [0.0; 3],
        runner(),
    );

    course.goes_on(AHEAD, 40);
    course.leaps();

    for _ in 0..60 {
        course.step(AHEAD);

        assert_ne!(course.does(), Doing::RunningOnAWall);
    }
}

#[test]
fn a_wall_taken_to_at_its_beginning_is_left_at_its_end_and_neither_turns_who_runs() {
    let wall = ([6.5, 3.0, 0.8], [4.0, 6.0, 1.0]);

    for before in 0_u8..12 {
        let start = [f64::from(before) * 0.04, 0.0, 0.0];
        let mut course = Course::of(&[FLOOR, wall], start, runner());
        let mut ran = 0;

        course.goes_on(AHEAD, 40);
        course.leaps();

        for _ in 0..60 {
            course.step(ALONG);

            if course.does() == Doing::RunningOnAWall {
                ran += 1;

                assert!(
                    course.goes().z.abs() < 0.05,
                    "from {before} it goes {} at {}",
                    course.goes(),
                    course.at()
                );
            }
        }

        assert!(ran > 20, "from {before} it ran {ran}");
    }
}

fn turned_from_the_wall(degrees: f32, side: f32) -> [f32; 3] {
    let (sine, cosine) = degrees.to_radians().sin_cos();

    [PACE * cosine, 0.0, PACE * sine * side]
}

#[test]
fn a_wall_is_taken_to_from_either_side_and_any_way_that_is_not_straight_at_it() {
    for side in [1.0_f32, -1.0] {
        for degrees in [5.0, 15.0, 30.0, 45.0, 55.0] {
            let wall = ([20.0, 3.0, 0.9 * f64::from(side)], [60.0, 6.0, 1.0]);
            let way = turned_from_the_wall(degrees, side);
            let mut course = beside_a_wall(&[wall]);
            let mut runs = 0;
            let mut before = None;

            for _ in 0..60 {
                course.step(way);

                if course.does() == Doing::RunningOnAWall {
                    let goes = course.goes();
                    let line = course.at().z.abs();

                    if runs > 6 && degrees < 50.0 {
                        assert!(goes.x > f64::from(PACE) * 0.95, "{goes} at {degrees}");
                    }

                    if runs > 12 {
                        assert!(
                            before.is_none_or(|was: f64| (line - was).abs() < 1e-3),
                            "it leaves its line at {degrees}"
                        );
                    }

                    before = Some(line);
                    runs += 1;
                }
            }

            assert!(runs > 30, "it ran for {runs} at {degrees} on {side}");
        }
    }
}

#[test]
fn taking_to_a_wall_and_leaving_it_is_no_jolt() {
    let wall = ([12.0, 3.0, 0.9], [20.0, 6.0, 1.0]);
    let way = [PACE, 0.0, PACE * 0.35];
    let mut rose_or_fell = [false; 2];

    for off in [0.0, -0.4, -0.6, -0.7, -0.8, -0.9] {
        let mut course = Course::of(&[FLOOR, wall], [0.0, 0.0, off], runner());

        course.goes_on(AHEAD, 25);
        course.leaps();
        course.step(way);

        let mut was = (course.goes(), course.does());

        assert!(
            was.0.y > 5.5,
            "a leap beside a wall lost its push: {}",
            was.0
        );

        while course.does() != Doing::OnFoot {
            course.step(way);

            let (goes, does) = (course.goes(), course.does());

            if does != Doing::OnFoot {
                assert!((goes.y - was.0.y).abs() < 1.0, "{was:?} to {goes}");
                assert!(goes.with_y(0.0).length() > f64::from(PACE) * 0.93, "{goes}");
            }

            if does == Doing::RunningOnAWall && was.1 == Doing::InTheAir {
                rose_or_fell[usize::from(was.0.y < -1.5)] = true;
            }

            was = (goes, does);
        }
    }

    assert_eq!(rose_or_fell, [true; 2]);
}

#[test]
fn a_seam_between_two_walls_run_along_is_not_felt() {
    let whole = beside_a_wall(&[([18.0, 3.0, 0.8], [32.0, 6.0, 1.0])]).goes_on(ALONG, 70);
    let parts: Vec<_> = (0..16)
        .map(|part| ([3.0 + 2.0 * f64::from(part), 3.0, 0.8], [2.0, 6.0, 1.0]))
        .collect();
    let pieced = beside_a_wall(&parts).goes_on(ALONG, 70);

    for (one, other) in whole.iter().zip(&pieced) {
        assert!(one.distance(*other) < 0.002, "{one} and {other}");
    }
}

#[test]
fn a_leap_off_a_wall_goes_away_from_it_and_keeps_the_way_along() {
    let wall = ([20.0, 3.0, 0.8], [36.0, 6.0, 1.0]);
    let mut course = beside_a_wall(&[wall]);

    course.until(ALONG, |course| course.does() == Doing::RunningOnAWall);
    course.goes_on(ALONG, 15);

    let before = course.at();

    course.leaps();
    course.goes_on(ALONG, 12);

    assert_eq!(course.does(), Doing::InTheAir);
    assert!(course.goes().x > 5.5);
    assert!(course.at().z < before.z - 0.6);
    assert!(course.at().y > before.y + 0.5);
}

#[test]
fn a_leap_is_not_lost_when_asked_for_just_after_a_wall_ran_out() {
    let mut course = beside_a_wall(&[([5.0, 3.0, 0.8], [5.0, 6.0, 1.0])]);

    course.until(ALONG, |course| course.does() == Doing::RunningOnAWall);
    course.until(ALONG, |course| course.does() == Doing::InTheAir);
    course.goes_on(ALONG, 4);
    course.leaps();
    course.goes_on(ALONG, 2);

    assert!(course.goes().y > 3.0);
}

#[test]
fn one_wall_is_never_climbed_by_leaping_off_it_but_two_that_face_are() {
    let high = |walls: &[([f64; 3], [f64; 3])]| {
        let boxes: Vec<_> = [FLOOR].into_iter().chain(walls.iter().copied()).collect();
        let mut course = Course::of(&boxes, [0.0; 3], runner());
        let mut into = 1.0;
        let mut highest: f64 = 0.0;

        course.leaps();

        for step in 0..400 {
            if step % 5 == 0 {
                course.leaps();
            }

            if walls.len() > 1 && course.goes().x.abs() > 1.0 {
                into = course.goes().x.signum() as f32;
            }

            course.step([into * PACE, 0.0, 0.0]);
            highest = highest.max(course.at().y);
        }

        highest
    };

    let one = ([1.5, 10.0, 0.0], [1.0, 20.0, 9.0]);
    let other = ([-1.5, 10.0, 0.0], [1.0, 20.0, 9.0]);

    let by_one = high(&[one]);
    let between_two = high(&[one, other]);

    assert!(by_one < 3.5, "it came to {by_one}");
    assert!(between_two > 5.0, "it came to {between_two}");
}

#[test]
fn a_slide_goes_under_what_stops_who_stands_and_stays_low_until_there_is_room() {
    let beam = ([8.0, 1.8, 0.0], [3.0, 1.6, 6.0]);
    let mut upright = Course::of(&[FLOOR, beam], [0.0; 3], runner());
    let mut course = Course::of(&[FLOOR, beam], [0.0; 3], runner());

    upright.goes_on(AHEAD, 200);

    assert!(upright.at().x < 6.5);

    course.until(AHEAD, |course| course.at().x > 5.0);
    course.crouches(true);
    course.step(AHEAD);

    assert_eq!(course.does(), Doing::Sliding);

    course.until(AHEAD, |course| course.at().x > 6.5);
    course.crouches(false);
    course.until(AHEAD, |course| course.at().x > 9.6);

    assert!(course.walker().is_low);

    course.until(AHEAD, |course| course.at().x > 9.8);
    course.goes_on(AHEAD, 5);

    assert!(!course.walker().is_low);
}

#[test]
fn a_slide_slows_on_the_level_and_ends() {
    let mut course = Course::of(&[FLOOR], [0.0; 3], runner());

    course.goes_on(AHEAD, 60);
    course.crouches(true);

    course.step(AHEAD);

    let mut speed = course.speed();
    let mut steps = 0;

    while course.does() == Doing::Sliding {
        assert!(course.speed() <= speed + 1e-9);

        speed = course.speed();
        steps += 1;
        course.step(AHEAD);
    }

    assert!((60..180).contains(&steps), "it slid for {steps} steps");
}

#[test]
fn a_slide_down_a_slope_gathers_speed_that_is_kept_a_while() {
    let mut yard = Yard::empty();

    yard.put((at([0.0, -0.5, 0.0]), slab([20.0, 1.0, 20.0])));

    let slope = DQuat::from_rotation_z(-25_f64.to_radians());
    let half = DVec3::new(10.0, -0.5, 0.0);

    let from = DVec3::new(10.0, 0.0, 0.0) + slope * half;

    yard.put((
        Place {
            at: from.into(),
            roll: 25.0,
            ..Place::default()
        },
        slab([20.0, 1.0, 20.0]),
    ));

    let below = DVec3::new(10.0, 0.0, 0.0) + slope * DVec3::new(20.0, 0.0, 0.0);

    yard.put((
        at([below.x + 30.0, below.y - 0.5, 0.0]),
        slab([60.0, 1.0, 20.0]),
    ));

    let walker = yard.put((at([4.0, 0.0, 0.0]), runner()));

    yard.walks(walker, AHEAD, 60);
    yard.crouches(walker, true);
    yard.walks(walker, AHEAD, 40);

    let before = yard.goes(walker).x;

    while yard.at(walker).x < below.x {
        yard.walks(walker, AHEAD, 1);
    }

    let fastest = yard.goes(walker).x;

    yard.crouches(walker, false);
    yard.walks(walker, AHEAD, 30);

    let kept = yard.goes(walker).x;

    yard.walks(walker, AHEAD, 300);

    assert!(
        fastest > before + 1.0 && fastest > 8.0,
        "{before} to {fastest}"
    );
    assert!(kept > f64::from(PACE) + 0.7, "{kept} was kept of {fastest}");
    assert!(
        (yard.goes(walker).x - f64::from(PACE)).abs() < 0.1,
        "{} at {}",
        yard.goes(walker),
        yard.at(walker)
    );
}

fn off_a_roof(walker: Walker, late: usize) -> bool {
    let mut course = Course::of(
        &[([0.0, 4.5, 0.0], [10.0, 1.0, 10.0]), FLOOR],
        [0.0, 5.0, 0.0],
        walker,
    );

    course.until(AHEAD, |course| course.does() == Doing::InTheAir);
    course.goes_on(AHEAD, late);
    course.leaps();
    course.step(AHEAD);
    course.goes().y > 0.0
}

#[test]
fn who_runs_off_an_edge_leaves_it_at_its_height_but_follows_stairs_down() {
    let roof = ([0.0, 4.5, 0.0], [10.0, 1.0, 10.0]);
    let stairs: Vec<_> = (0_u8..9)
        .map(|down| {
            let down = f64::from(down);

            (
                [5.25 + down * 0.5, 4.35 - down * 0.3, 0.0],
                [0.5, 1.0, 10.0],
            )
        })
        .chain([roof, FLOOR])
        .collect();

    let mut course = Course::of(&[roof, FLOOR], [0.0, 5.0, 0.0], runner());

    course.until(AHEAD, |course| course.does() == Doing::InTheAir);

    assert!(course.at().y > 4.98, "{}", course.at());

    let mut course = Course::of(&stairs, [0.0, 5.0, 0.0], runner());

    while course.at().y > 2.9 {
        course.step(AHEAD);

        assert_eq!(course.does(), Doing::OnFoot, "at {}", course.at());
    }
}

#[test]
fn a_leap_is_not_lost_when_asked_for_just_after_an_edge() {
    assert!(off_a_roof(runner(), 0));
    assert!(off_a_roof(runner(), 5));
    assert!(!off_a_roof(runner(), 12));
    assert!(!off_a_roof(
        Walker {
            leaps_late: 0.0,
            ..runner()
        },
        0
    ));
}

#[test]
fn who_leapt_does_not_leap_again_in_the_air() {
    let mut course = Course::of(&[FLOOR], [0.0; 3], runner());

    course.goes_on(AHEAD, 10);
    course.leaps();
    course.goes_on(AHEAD, 3);

    let rose = course.goes().y;

    course.leaps();
    course.step(AHEAD);

    assert!(course.goes().y < rose);
}

fn asked_before_landing(early: f32) -> bool {
    let mut course = Course::of(
        &[FLOOR],
        [0.0, 3.0, 0.0],
        Walker {
            leaps_early: early,
            ..runner()
        },
    );

    course.until(AHEAD, |course| course.at().y < 0.12 * course.goes().y.abs());
    course.leaps();
    course
        .goes_on(AHEAD, 14)
        .iter()
        .any(|_| course.goes().y > 0.0)
}

#[test]
fn a_leap_asked_for_just_before_landing_is_made_on_landing() {
    assert!(asked_before_landing(0.15));
    assert!(!asked_before_landing(0.0));
    assert!(!asked_before_landing(0.04));
}

#[test]
fn nobody_falls_through_a_gap_narrower_than_they_are() {
    let far = |gap: f64| {
        [
            ([-10.0, -0.5, 0.0], [20.0, 1.0, 8.0]),
            ([10.0 + gap, -0.5, 0.0], [20.0, 1.0, 8.0]),
        ]
    };

    for gap in [0.02, 0.2, 0.4] {
        for (wanted, crouches) in [
            ([0.6, 0.0, 0.0], false),
            (AHEAD, false),
            (AHEAD, true),
            ([14.0, 0.0, 0.0], true),
        ] {
            let mut course = Course::of(&far(gap), [-4.0, 0.0, 0.0], runner());

            course.crouches(crouches);

            for _ in 0..500 {
                course.step(wanted);

                assert!(course.at().y > -0.25, "it fell to {}", course.at());

                if course.at().x > 6.0 {
                    break;
                }
            }

            assert!(course.at().x > 0.5 || crouches, "{} at {gap}", course.at());
        }
    }
}

#[test]
fn a_seam_in_the_ground_is_not_felt_by_who_slides_or_vaults() {
    let low = ([18.0, 0.5, 0.0], [0.4, 1.0, 8.0]);
    let parts: Vec<_> = (0..40)
        .map(|part| ([f64::from(part) - 1.0, -0.5, 0.0], [1.0, 1.0, 8.0]))
        .chain([low])
        .collect();

    let ran = |boxes: &[([f64; 3], [f64; 3])]| {
        let mut course = Course::of(boxes, [0.0; 3], runner());

        let mut gone = course.goes_on(AHEAD, 50);

        course.crouches(true);
        gone.extend(course.goes_on(AHEAD, 30));
        course.crouches(false);
        gone.extend(course.goes_on(AHEAD, 140));
        gone
    };

    let whole = ran(&[FLOOR, low]);
    let pieced = ran(&parts);

    assert!(whole.last().is_some_and(|at| at.x > 20.0));

    for (one, other) in whole.iter().zip(&pieced) {
        assert!(one.distance(*other) < 0.005, "{one} and {other}");
    }
}

#[test]
fn who_runs_into_a_wall_stands_before_it_without_shaking() {
    for wanted in [AHEAD, [PACE, 0.0, 0.01], [1.0, 0.0, 0.0]] {
        let mut course = Course::of(
            &[FLOOR, ([6.0, 3.0, 0.0], [1.0, 6.0, 40.0])],
            [4.0, 0.0, 0.0],
            runner(),
        );

        course.goes_on(wanted, 120);

        let before = course.at();

        for _ in 0..200 {
            course.step(wanted);

            assert!((course.at() - before).with_z(0.0).length() < 1e-3);
            assert!(course.goes().x.abs() < 1e-3, "{}", course.goes());
            assert_eq!(course.does(), Doing::OnFoot);
        }
    }
}

#[test]
fn who_is_given_none_of_these_moves_makes_none() {
    let mut course = Course::of(
        &[
            FLOOR,
            ([20.0, 3.0, 0.8], [36.0, 6.0, 1.0]),
            ([12.0, 1.0, 0.0], [0.5, 2.0, 6.0]),
        ],
        [0.0; 3],
        Walker::default(),
    );

    for step in 0..300 {
        if step % 40 == 20 {
            course.yard.leaps(course.walker, 0.8);
        }

        course.crouches(step % 100 > 80);
        course.step(ALONG);

        assert!(matches!(course.does(), Doing::OnFoot | Doing::InTheAir));
        assert!(course.speed() < 6.6);
    }

    assert!(course.at().x < 12.0);
}

struct Chance(u64);

impl Chance {
    fn next(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);

        (self.0 >> 33) as f64 / f64::from(1_u32 << 31)
    }

    fn between(&mut self, least: f64, most: f64) -> f64 {
        least + (most - least) * self.next()
    }
}

fn a_mess(chance: &mut Chance) -> Vec<([f64; 3], [f64; 3])> {
    let within = 9.0;
    let walls = [
        ([within + 1.0, 4.0, 0.0], [1.0, 10.0, 24.0]),
        ([-within - 1.0, 4.0, 0.0], [1.0, 10.0, 24.0]),
        ([0.0, 4.0, within + 1.0], [24.0, 10.0, 1.0]),
        ([0.0, 4.0, -within - 1.0], [24.0, 10.0, 1.0]),
        ([0.0, 9.0, 0.0], [24.0, 1.0, 24.0]),
        FLOOR,
    ];

    (0..45)
        .map(|_| {
            let size = [0; 3].map(|_| chance.between(0.2, 3.5));
            let middle = [
                chance.between(-within, within),
                chance.between(0.0, 5.0),
                chance.between(-within, within),
            ];

            (middle, size)
        })
        .filter(|(middle, size)| {
            middle[0].abs() > size[0] / 2.0 + 1.0 || middle[2].abs() > size[2] / 2.0 + 1.0
        })
        .chain(walls)
        .collect()
}

fn led(chance: &mut Chance, wanted: &mut [f32; 3], fastest: f64) -> (bool, Option<bool>) {
    if chance.next() < 0.05 {
        let (speed, turned) = (chance.between(0.0, fastest), chance.between(0.0, 6.3));

        *wanted = [speed * turned.cos(), 0.0, speed * turned.sin()].map(|along| along as f32);
    }

    let crouches = (chance.next() < 0.03).then(|| chance.next() < 0.4);

    (chance.next() < 0.06, crouches)
}

#[test]
fn nothing_is_ever_entered_however_fast_and_whatever_is_asked() {
    let mut seen = BTreeSet::new();

    for seed in 0..20 {
        let mut chance = Chance(seed + 1);
        let fastest = if seed % 2 == 0 { 9.0 } else { 25.0 };
        let mut course = Course::of(&a_mess(&mut chance), [0.0; 3], runner());
        let mut wanted = AHEAD;
        let mut was = course.at();

        for _ in 0..1200 {
            let (leaps, crouches) = led(&mut chance, &mut wanted, fastest);

            if leaps {
                course.leaps();
            }

            if let Some(crouches) = crouches {
                course.crouches(crouches);
            }

            course.step(wanted);

            let now = course.at();
            let most = course.goes().length().max(fastest) / 60.0 + 0.45;

            assert!(
                now.distance(was) <= most,
                "{was} to {now} at {}",
                course.goes()
            );
            assert!(now.is_finite() && course.goes().is_finite());

            was = now;
            seen.insert(format!("{:?}", course.does()));
        }
    }

    assert_eq!(seen.len(), 6, "only {seen:?} was seen");
}

#[test]
fn a_step_taken_again_from_what_was_kept_ends_in_the_same_place() {
    let mut chance = Chance(5);

    let boxes = a_mess(&mut chance);
    let mut course = Course::of(&boxes, [0.0; 3], runner());
    let mut wanted = AHEAD;

    for _ in 0..300 {
        led(&mut chance, &mut wanted, 9.0);

        let entity = course.yard.world.entity(course.walker);
        let kept = (
            entity.get::<Place>().expect("it stands").clone(),
            entity.get::<Walker>().expect("it walks").clone(),
            *entity.get::<Walking>().expect("it walks"),
        );
        let leaps = chance.next() < 0.08;

        let ends = [(); 2].map(|()| {
            course
                .yard
                .world
                .entity_mut(course.walker)
                .insert(kept.clone());

            if leaps {
                course.leaps();
            }

            course.step(wanted);
            (course.at(), course.goes(), course.does())
        });

        assert_eq!(ends[0], ends[1]);
    }
}

#[test]
fn who_is_thrown_goes_as_they_were_thrown_and_comes_down() {
    let mut course = Course::of(&[FLOOR], [0.0; 3], runner());

    course.goes_on(AHEAD, 30);
    course
        .yard
        .world
        .get_mut::<Walking>(course.walker)
        .expect("it walks")
        .is_thrown([0.0, 12.0, 0.0].into());

    let rose = course
        .goes_on(STILL, 90)
        .into_iter()
        .map(|at| at.y)
        .fold(0.0, f64::max);

    assert!((3.8..4.6).contains(&rose), "they rose {rose}");
    assert!(course.at().y < 0.02);
}

#[test]
fn a_loose_thing_in_the_way_is_neither_vaulted_nor_hung_from() {
    let mut yard = Yard::with_ground();
    let loose = (
        at([5.0, 0.5, 0.0]),
        Solid {
            size: [1.0; 3],
            ..Solid::default()
        },
        Body::default(),
    );

    yard.put(loose);

    let walker = yard.put((at([0.0; 3]), runner()));

    yard.steps(1);

    for _ in 0..90 {
        yard.walks(walker, AHEAD, 1);

        assert!(matches!(yard.does(walker), Doing::OnFoot | Doing::InTheAir));
    }
}

#[test]
fn who_is_set_down_elsewhere_is_shown_there_and_not_on_the_way() {
    let mut course = Course::of(&[FLOOR], [0.0; 3], runner());

    course.goes_on(AHEAD, 10);

    let before = |course: &Course| {
        DVec3::from(
            course
                .yard
                .world
                .get::<Between>(course.walker)
                .expect("it is shown between")
                .before
                .at,
        )
    };

    assert!(before(&course).distance(course.at()) > 0.05);

    course
        .yard
        .world
        .get_mut::<Place>(course.walker)
        .expect("it is placed")
        .at = [30.0, 0.01, 30.0];
    course.step(STILL);

    assert!(before(&course).distance(DVec3::new(30.0, 0.01, 30.0)) < 1e-9);
}

#[test]
fn walls_vaulted_one_after_another_never_slow_who_vaults_them() {
    let ways = [
        ([0.0, -14.4, -49.75], [5.0, 30.0, 22.5]),
        ([0.0, 1.05, -45.2], [5.0, 0.9, 0.4]),
        ([0.0, 1.05, -50.7], [5.0, 0.9, 0.4]),
        ([0.0, 1.15, -56.4], [5.0, 1.1, 1.6]),
    ];

    for fast in [6.5_f32, 7.5, 8.45, 9.5] {
        for off in 0_u8..30 {
            let start = [0.0, 0.6, -40.0 - f64::from(off) * 0.05];
            let mut course = Course::of(&ways, start, runner());

            let mut was = course.at();
            let mut vaults = 0;

            for step in 0..140 {
                let before = course.does();

                course.step([0.0, 0.0, -fast]);

                let at = course.at();
                let gone = (was.z - at.z) * 60.0;

                vaults +=
                    usize::from(before != Doing::Vaulting && course.does() == Doing::Vaulting);
                was = at;

                if step > 15 && at.z > -58.0 {
                    assert!(
                        gone > f64::from(fast) * 0.9,
                        "{fast} from {off}, step {step}: {gone} at {at}, {:?}",
                        course.does()
                    );
                }
            }

            assert_eq!(vaults, 3, "{fast} from {off}");
        }
    }
}
