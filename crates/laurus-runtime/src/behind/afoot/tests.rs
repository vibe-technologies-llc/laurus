use std::{f64::consts::TAU, time::Duration};

use glam::{DVec3, Vec3};
use laurus_input::{Input, Now};
use laurus_physics::{Doing, Past, Physics, Walking};
use laurus_render::View;
use laurus_scene::{Clock, Id, Known, Place, Scene, Standing};

use crate::{
    game::{Game, Taped},
    stage::watched,
};

const STEPS_A_SECOND: u64 = 60;
const MOST_STEPS_OF_A_FRAME: u64 = 8;
const CLEAR: f64 = 0.2;

const SOMEONE: &str = r#"
laurus = "scene"
version = 1

[entities.floor]
place.at = [0.0, -0.5, 0.0]
solid.size = [200.0, 1.0, 200.0]

[entities.someone]
walker = { step = 0.4, keeps = 1.0 }
person = { is_played = true, pace = 6.5 }

[entities.eyes]
parent = "someone"
place.at = [0.0, 1.55, 0.0]
view = {}
trails = {}

[entities.figure]
parent = "someone"
place = {}
heads = {}
"#;

struct Watched {
    game: Game,
    passed: Duration,
}

struct Frame {
    camera: DVec3,
    feet: DVec3,
}

impl Watched {
    fn begun(also: &str, frames_a_second: u64) -> Self {
        let mut game = Game::default();

        let scene = Scene::read(&format!("{SOMEONE}{also}"), game.registry()).expect("a scene");

        game.begin(&scene).expect("it begins");

        Self {
            game,
            passed: Duration::from_nanos(1_000_000_000 / frames_a_second),
        }
    }

    fn of<T: bevy_ecs::component::Component + Clone>(&self, of: &str) -> T {
        let entity = self
            .game
            .world
            .resource::<Known>()
            .entity(&Id::new(of).expect("an id"))
            .expect("it is known");

        self.game
            .world
            .get::<T>(entity)
            .expect("it has one")
            .clone()
    }

    fn sets(&mut self, of: &str, change: impl FnOnce(&mut Place)) {
        let entity = self
            .game
            .world
            .resource::<Known>()
            .entity(&Id::new(of).expect("an id"))
            .expect("it is known");

        change(
            &mut self
                .game
                .world
                .get_mut::<Place>(entity)
                .expect("it is placed"),
        );
    }

    fn camera(&self) -> View {
        watched(&self.game.world).expect("someone is watched")
    }

    fn steps(&self) -> u64 {
        self.game.world.resource::<Clock>().steps
    }

    fn frame(&mut self, way: impl Fn(u64) -> [f32; 2]) -> Frame {
        let taken = self.steps();

        self.game.replay(&Taped {
            passed: self.passed,
            steps: (taken..taken + MOST_STEPS_OF_A_FRAME)
                .map(|step| {
                    Input::default().with(
                        "walk",
                        Now {
                            held: true,
                            by: way(step),
                            ..Now::default()
                        },
                    )
                })
                .collect(),
            ..Taped::default()
        });

        let frame = Frame {
            camera: self.camera().position,
            feet: self.of::<Standing>("someone").at,
        };

        self.nothing_is_between(&frame);
        frame
    }

    fn nothing_is_between(&self, frame: &Frame) {
        let physics = self.game.world.resource::<Physics>();
        let from = frame.feet + DVec3::Y * 0.9;
        let to = frame.camera - from;
        let someone = self
            .game
            .world
            .resource::<Known>()
            .entity(&Id::new("someone").expect("an id"));

        let within = physics.within(frame.camera, CLEAR * 0.9, Past::default());
        let within: Vec<_> = within
            .into_iter()
            .filter(|(entity, _)| Some(*entity) != someone)
            .collect();

        assert!(within.is_empty(), "the view is within {within:?}");

        if to.length() > 0.3 {
            let met = physics.ray(
                from,
                to.as_vec3(),
                to.length(),
                Past::one(someone.expect("someone")),
            );

            assert!(met.is_none(), "{met:?} is before {}", frame.camera);
        }
    }

    fn goes_on(&mut self, steps: u64, way: impl Fn(u64) -> [f32; 2]) -> Vec<Frame> {
        let end = self.steps() + steps;
        let mut frames = Vec::new();

        while self.steps() < end {
            frames.push(self.frame(&way));
        }

        frames
    }
}

fn ahead(_: u64) -> [f32; 2] {
    [0.0, 1.0]
}

fn still(_: u64) -> [f32; 2] {
    [0.0; 2]
}

#[test]
fn a_view_stays_behind_who_carries_it_as_far_as_it_was_told() {
    let mut watched = Watched::begun("", 60);

    let frames = watched.goes_on(60, ahead);
    let last = frames.last().expect("a frame");
    let off = last.camera - last.feet;

    assert!((off.z - 3.5).abs() < 0.01, "{off}");
    assert!((off.y - 1.55).abs() < 0.01, "{off}");
    assert!(off.x.abs() < 1e-6, "{off}");
}

#[test]
fn a_view_never_goes_through_the_wall_behind_and_comes_back_softly() {
    let wall = r#"
        [entities.wall]
        place.at = [0.0, 2.0, 2.0]
        solid.size = [10.0, 4.0, 0.5]
    "#;
    let mut watched = Watched::begun(wall, 60);

    let held = watched.goes_on(30, still);
    let kept = held.last().expect("a frame").camera;

    assert!(kept.z < 1.75 - CLEAR + 1e-3 && kept.z > 1.4, "{kept}");

    let away = watched.goes_on(150, ahead);

    for two in away.windows(2) {
        let [before, after] = [&two[0], &two[1]].map(|frame| (frame.camera - frame.feet).z);

        assert!((after - before).abs() < 0.12, "{before} to {after}");
    }

    let last = away.last().expect("a frame");

    assert!((last.camera - last.feet).z > 3.3);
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
fn stairs_do_not_shake_a_view() {
    let mut watched = Watched::begun(&stairs(), 144);

    let frames = watched.goes_on(110, ahead);

    let rises = |of: fn(&Frame) -> f64| -> Vec<f64> {
        frames
            .windows(2)
            .map(|two| of(&two[1]) - of(&two[0]))
            .collect()
    };
    let sharpest = |rises: &[f64]| {
        rises
            .windows(2)
            .map(|two| (two[1] - two[0]).abs())
            .fold(0.0, f64::max)
    };

    let feet = rises(|frame| frame.feet.y);
    let camera = rises(|frame| frame.camera.y);

    assert!(frames.last().expect("a frame").feet.y > 2.0);
    assert!(sharpest(&feet) > 0.08, "{}", sharpest(&feet));
    assert!(sharpest(&camera) < 0.012, "{}", sharpest(&camera));
}

const PILLARS_AND_A_DOOR: &str = r#"
[entities.left]
place.at = [-3.0, 2.0, -8.0]
solid.size = [4.6, 4.0, 0.4]

[entities.right]
place.at = [3.0, 2.0, -8.0]
solid.size = [4.6, 4.0, 0.4]

[entities.over]
place.at = [0.0, 3.2, -8.0]
solid.size = [2.0, 1.6, 0.4]

[entities.pillar]
place.at = [1.2, 2.0, -14.0]
solid.size = [0.6, 4.0, 0.6]

[entities.other]
place.at = [-1.3, 2.0, -18.0]
solid.size = [0.6, 4.0, 0.6]
"#;

fn furthest_a_frame(frames: &[Frame]) -> f64 {
    frames
        .windows(2)
        .map(|two| {
            let [before, after] = [&two[0], &two[1]].map(|frame| frame.camera - frame.feet);

            before.distance(after)
        })
        .fold(0.0, f64::max)
}

#[test]
fn a_view_is_drawn_in_before_what_would_come_between_and_not_at_a_stroke() {
    let mut watched = Watched::begun(PILLARS_AND_A_DOOR, 60);

    watched.sets("eyes", |place| place.pitch = -14.0);
    watched.goes_on(20, still);

    let furthest = furthest_a_frame(&watched.goes_on(200, ahead));

    assert!(furthest < 0.45, "it went {furthest} in a frame");
}

#[test]
fn a_view_turned_all_the_way_around_beside_a_wall_never_enters_it() {
    let mut watched = Watched::begun(
        r#"
        [entities.wall]
        place.at = [1.0, 2.0, 0.0]
        solid.size = [1.0, 4.0, 9.0]

        [entities.post]
        place.at = [-2.0, 2.0, 1.0]
        solid.size = [0.3, 4.0, 0.3]
        "#,
        60,
    );
    let mut frames = Vec::new();

    for turned in 0..240_u16 {
        let around = f64::from(turned) / 120.0 * TAU;

        watched.sets("eyes", |place| {
            place.bearing = around.to_degrees() as f32;
            place.pitch = (around * 0.7).sin() as f32 * 30.0 - 15.0;
        });
        frames.push(watched.frame(still));
    }

    let furthest = furthest_a_frame(&frames);

    assert!(furthest < 1.2, "it went {furthest} in a frame");
}

#[test]
fn a_view_leans_away_from_a_wall_beside_who_carries_it_and_back() {
    let mut watched = Watched::begun(
        r#"
        [entities.wall]
        place.at = [0.86, 2.0, 0.0]
        solid.size = [1.0, 4.0, 20.0]
        "#,
        60,
    );
    let aside = |frame: &Frame| (frame.camera - frame.feet).x;

    let beside = watched.goes_on(80, ahead);
    let past = watched.goes_on(120, ahead);

    let leant = aside(beside.last().expect("a frame"));

    assert!(leant < -0.3 && leant > -0.5, "{leant}");
    assert!(aside(past.last().expect("a frame")).abs() < 0.01);
    assert!(
        beside
            .iter()
            .skip(40)
            .all(|frame| (frame.camera - frame.feet).z > 3.3)
    );
}

#[test]
fn a_view_ends_at_the_same_place_however_many_frames_a_second_there_are() {
    let turning = |step: u64| {
        let (right, on) = (step as f32 / 40.0).sin_cos();

        [right, on]
    };
    let ends = [30, 60, 144, 240].map(|frames_a_second| {
        let mut watched = Watched::begun(
            &format!("{PILLARS_AND_A_DOOR}{}", stairs()),
            frames_a_second,
        );

        watched.goes_on(3 * STEPS_A_SECOND, turning);
        watched.goes_on(2 * STEPS_A_SECOND, still);

        let last = watched.frame(still);

        (last.camera, watched.of::<Place>("someone"))
    });

    for end in &ends[1..] {
        assert!(DVec3::from(end.1.at).distance(ends[0].1.at.into()) < 1e-6);
        assert!(end.0.distance(ends[0].0) < 0.02, "{ends:?}");
    }
}

#[test]
fn who_is_set_down_elsewhere_is_seen_there_at_once() {
    let mut watched = Watched::begun("", 60);

    watched.goes_on(30, ahead);
    watched.sets("someone", |place| place.at = [40.0, 0.01, 40.0]);
    watched.frame(still);

    let frame = watched.frame(still);
    let off = frame.camera - frame.feet;

    assert!((off - DVec3::new(0.0, 1.55, 3.5)).length() < 0.05, "{off}");
}

#[test]
fn a_figure_turns_the_way_its_walker_goes_whichever_way_that_one_looks() {
    let mut watched = Watched::begun("", 60);
    let faces = |watched: &Watched| watched.of::<Standing>("figure").toward(Vec3::NEG_Z);

    watched.goes_on(40, |_| [1.0, 0.0]);

    assert!(faces(&watched).x > 0.99, "{}", faces(&watched));

    watched.goes_on(40, |_| [0.0, -1.0]);

    assert!(faces(&watched).z > 0.99, "{}", faces(&watched));

    watched.goes_on(40, still);

    assert!(faces(&watched).z > 0.99, "{}", faces(&watched));
    assert_eq!(watched.of::<Walking>("someone").does(), Doing::OnFoot);
}
