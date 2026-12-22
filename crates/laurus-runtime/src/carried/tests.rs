use std::time::Duration;

use glam::{DVec3, Vec3};
use laurus_input::{Input, Now};
use laurus_physics::{Doing, Past, Physics, Walking};
use laurus_render::View;
use laurus_scene::{Clock, Id, Known, Place, Scene, Standing};

use super::ViewMoves;
use crate::{
    game::{Game, Taped},
    stage::watched,
};

const MOST_STEPS_OF_A_FRAME: u64 = 8;
const EYES: f64 = 1.55;
const CLEAR_OF_THE_NEAREST_SEEN: f64 = 0.06;

const SOMEONE: &str = r#"
laurus = "scene"
version = 1

[entities.floor]
place.at = [0.0, -0.5, 0.0]
solid.size = [200.0, 1.0, 200.0]

[entities.someone]
walker = { step = 0.4, crouched = 0.95, gravity = 1.7, keeps = 1.5, slides = 1.4, vaults = 1.2, reaches = 2.3, runs_on_walls = 1.2, kicks_off = 5.0 }
person = { is_played = true, pace = 6.5, leap = 1.25 }

[entities.eyes]
parent = "someone"
place.at = [0.0, 1.55, 0.0]
view.field = 66.0
carried = {}
"#;

#[derive(Clone, Copy, Debug, Default)]
struct Asks {
    walks: [f32; 2],
    leaps: bool,
    crouches: bool,
}

#[derive(Clone, Copy, Debug)]
struct Frame {
    view: View,
    feet: DVec3,
    does: Doing,
}

impl Frame {
    fn over_the_feet(&self) -> f64 {
        self.view.position.y - self.feet.y
    }
}

struct Seen {
    game: Game,
    passed: Duration,
    looks: f32,
}

fn known(game: &Game, id: &str) -> bevy_ecs::entity::Entity {
    game.world
        .resource::<Known>()
        .entity(&Id::new(id).expect("an id"))
        .expect("it is known")
}

impl Seen {
    fn begun(also: &str, frames_a_second: u64) -> Self {
        let mut game = Game::default();

        let scene = Scene::read(&format!("{SOMEONE}{also}"), game.registry()).expect("a scene");

        game.begin(&scene).expect("it begins");

        Self {
            game,
            passed: Duration::from_nanos(1_000_000_000 / frames_a_second),
            looks: 0.0,
        }
    }

    fn steps(&self) -> u64 {
        self.game.world.resource::<Clock>().steps
    }

    fn frame(&mut self, asks: impl Fn(u64) -> Asks) -> Frame {
        let taken = self.steps();
        let eyes = known(&self.game, "eyes");
        let someone = known(&self.game, "someone");

        let steps = (taken..taken + MOST_STEPS_OF_A_FRAME)
            .map(|step| {
                let asks = asks(step);
                let pressed = |held| Now {
                    held,
                    pressed: held,
                    ..Now::default()
                };

                Input::default()
                    .with(
                        "walk",
                        Now {
                            held: true,
                            by: asks.walks,
                            ..Now::default()
                        },
                    )
                    .with("leap", pressed(asks.leaps))
                    .with("crouch", pressed(asks.crouches))
            })
            .collect();

        if let Some(mut place) = self.game.world.get_mut::<Place>(eyes) {
            place.bearing = self.looks;
        }

        self.game.replay(&Taped {
            passed: self.passed,
            steps,
            ..Taped::default()
        });

        let frame = Frame {
            view: watched(&self.game.world).expect("someone is watched"),
            feet: self.game.world.get::<Standing>(someone).expect("stands").at,
            does: self
                .game
                .world
                .get::<Walking>(someone)
                .map_or(Doing::OnFoot, Walking::does),
        };

        let within = self.game.world.resource::<Physics>().within(
            frame.view.position,
            CLEAR_OF_THE_NEAREST_SEEN,
            Past::one(someone),
        );

        assert!(
            within.iter().all(|(entity, _)| *entity == someone),
            "{:?} at {} is within {within:?}",
            frame.does,
            frame.view.position
        );

        frame
    }

    fn goes_on(&mut self, steps: u64, asks: impl Fn(u64) -> Asks) -> Vec<Frame> {
        let end = self.steps() + steps;
        let mut frames = Vec::new();

        while self.steps() < end {
            frames.push(self.frame(&asks));
        }

        frames
    }
}

fn ahead(_: u64) -> Asks {
    Asks {
        walks: [0.0, 1.0],
        ..Asks::default()
    }
}

fn still(_: u64) -> Asks {
    Asks::default()
}

fn sharpest(heights: &[f64]) -> f64 {
    heights
        .windows(3)
        .map(|three| (three[2] - 2.0 * three[1] + three[0]).abs())
        .fold(0.0, f64::max)
}

#[test]
fn a_view_is_where_the_eyes_are_while_nothing_moves_it() {
    let mut seen = Seen::begun("", 60);

    let last = *seen.goes_on(60, still).last().expect("a frame");

    assert!((last.over_the_feet() - EYES).abs() < 1e-3, "{last:?}");
    assert!((last.view.up - Vec3::Y).length() < 1e-5);
    assert!((last.view.vertical_field.to_degrees() - 66.0).abs() < 1e-3);
}

#[test]
fn looking_is_never_a_frame_late() {
    let mut seen = Seen::begun("", 144);

    seen.goes_on(30, ahead);

    for turned in 0..60_u16 {
        seen.looks = f32::from(turned) * 6.0;

        let toward = seen.frame(ahead).view.toward;
        let (sine, cosine) = seen.looks.to_radians().sin_cos();

        assert!(
            (toward - Vec3::new(sine, 0.0, -cosine)).length() < 1e-4,
            "{toward} at {}",
            seen.looks
        );
    }
}

fn stairs() -> String {
    (0..14)
        .map(|stair| {
            format!(
                "\n[entities.stair-{stair}]\nplace.at = [0.0, {}, {}]\nsolid.size = [6.0, {}, 0.5]\n",
                f64::from(stair + 1) * 0.125,
                f64::from(stair).mul_add(-0.5, -6.0),
                f64::from(stair + 1) * 0.25,
            )
        })
        .collect()
}

#[test]
fn stairs_do_not_shake_the_eyes() {
    let mut seen = Seen::begun(&stairs(), 144);

    let frames = seen.goes_on(110, ahead);
    let heights = |of: fn(&Frame) -> f64| frames.iter().map(of).collect::<Vec<_>>();

    let feet = sharpest(&heights(|frame| frame.feet.y));
    let eyes = sharpest(&heights(|frame| frame.view.position.y));

    assert!(frames.last().expect("a frame").feet.y > 2.0);
    assert!(feet > 0.08 && eyes < 0.02, "{feet} and {eyes}");
}

const A_WALL_AT_THE_RIGHT: &str = r#"
[entities.gone]
place.at = [0.86, 5.0, -14.0]
solid.size = [1.0, 10.0, 14.0]
"#;

fn leaping_after(steps: u64) -> impl Fn(u64) -> Asks {
    move |step| Asks {
        leaps: step == steps,
        ..ahead(step)
    }
}

#[test]
fn the_view_rolls_away_from_a_wall_that_is_run_along_and_back() {
    let mut seen = Seen::begun(A_WALL_AT_THE_RIGHT, 60);

    let frames = seen.goes_on(240, leaping_after(66));

    let farthest = frames
        .iter()
        .map(|frame| frame.view.up.x)
        .fold(0.0, f32::min);
    let runs = frames
        .iter()
        .filter(|frame| frame.does == Doing::RunningOnAWall)
        .count();
    let swiftest = frames
        .windows(2)
        .map(|two| two[0].view.up.angle_between(two[1].view.up).to_degrees())
        .fold(0.0, f32::max);

    assert!(runs > 30, "it ran for {runs}");
    assert!((-farthest).asin().to_degrees() > 5.0, "{farthest}");
    assert!(swiftest < 1.5, "it rolled {swiftest} degrees in a frame");
    assert!(frames.last().expect("a frame").view.up.x.abs() < 1e-3);
}

fn dip_after_a_fall_of(metres: f64) -> f64 {
    let mut seen = Seen::begun("", 60);

    let someone = known(&seen.game, "someone");

    seen.goes_on(2, still);
    seen.game
        .world
        .get_mut::<Place>(someone)
        .expect("placed")
        .at[1] = metres;

    seen.goes_on(120, still)
        .iter()
        .filter(|frame| frame.does == Doing::OnFoot)
        .map(|frame| EYES - frame.over_the_feet())
        .fold(0.0, f64::max)
}

#[test]
fn a_landing_dips_the_eyes_by_how_hard_it_was() {
    let [low, high] = [0.5, 3.0].map(dip_after_a_fall_of);

    assert!(low > 0.02 && low < 0.08, "{low}");
    assert!(high > low + 0.04 && high < 0.2, "{high}");
}

const SOMETHING_LOW: &str = r#"
[entities.beam]
place.at = [0.0, 2.12, -8.0]
solid.size = [6.0, 2.0, 1.5]
"#;

#[test]
fn eyes_go_under_what_is_low_and_never_through_it() {
    for late in [50, 58, 62] {
        let mut seen = Seen::begun(SOMETHING_LOW, 60);

        let frames = seen.goes_on(200, |step| Asks {
            crouches: step > late,
            ..ahead(step)
        });

        let fastest = frames
            .windows(2)
            .map(|two| (two[1].view.position.y - two[0].view.position.y).abs())
            .fold(0.0, f64::max);

        assert!(frames.last().expect("a frame").feet.z < -10.0);
        assert!(
            fastest < 0.2,
            "crouched at {late} they went {fastest} in a frame"
        );
    }
}

#[test]
fn a_person_can_have_the_view_moved_by_nothing_but_the_way_they_go() {
    let mut seen = Seen::begun(A_WALL_AT_THE_RIGHT, 60);

    seen.game.world.insert_resource(ViewMoves(0.0));

    let frames = seen.goes_on(240, leaping_after(66));

    assert!(
        frames
            .iter()
            .any(|frame| frame.does == Doing::RunningOnAWall)
    );

    for frame in frames {
        assert!(frame.view.up.x.abs() < 1e-6);
        assert!((frame.view.vertical_field.to_degrees() - 66.0).abs() < 1e-3);
        assert!((frame.over_the_feet() - EYES).abs() < 0.03, "{frame:?}");
    }
}

#[test]
fn the_view_ends_at_the_same_place_however_many_frames_a_second_there_are() {
    let also = format!(
        "{}{A_WALL_AT_THE_RIGHT}",
        stairs().replace("[0.0, ", "[-9.0, ")
    );
    let ends = [30, 60, 144, 240].map(|frames_a_second| {
        let mut seen = Seen::begun(&also, frames_a_second);

        let last = *seen
            .goes_on(150, leaping_after(66))
            .last()
            .expect("a frame");

        last.view.position - last.feet
    });

    assert!(
        ends.iter().all(|end| end.distance(ends[1]) < 1e-3),
        "{ends:?}"
    );
}
