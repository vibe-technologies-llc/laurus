use std::{
    fs, iter,
    num::NonZeroUsize,
    path::{Path, PathBuf},
    time::Duration,
};

use bevy_ecs::{component::Component, entity::Entity};
use glam::{DVec2, DVec3, Vec3, Vec3Swizzles};
use laurus_input::{Input, Now};
use laurus_physics::{Doing, Past, Physics, Walking};
use laurus_render::View;
use laurus_runtime::{Came, Folders, Game, Opened, Rehearsal, Rehearsed, Saves, Scenario, Taped};
use laurus_scene::{Clock, Id, Known, Place};
use laurus_script::{Faults, Said, Telling, Told, script_keeps_the};

use crate::staging::Scratch;

const STEPS_A_SECOND: u32 = 60;
const A_STEP: Duration = Duration::from_nanos(1_000_000_000 / STEPS_A_SECOND as u64 + 1);
const MOST_STEPS_OF_A_FRAME: usize = 8;
const LONGEST_RUN: usize = 120 * STEPS_A_SECOND as usize;
const STEPS_STOOD_AT_THE_END: usize = 2 * STEPS_A_SECOND as usize;
const LONGEST_LEG: usize = 6 * STEPS_A_SECOND as usize;
const DEGREES_BY_ONE_UNIT: f32 = 0.17;
const DEGREES_TURNED_A_SECOND: f32 = 200.0;
const CLEAR_OF_THE_NEAREST_SEEN: f64 = 0.06;
const THE_SAME_PLACE: f64 = 1e-6;
const NEAR_ENOUGH: f64 = 0.35;

#[derive(Clone, Copy, Debug, PartialEq)]
enum By {
    Running,
    Leaping,
    Sliding,
    Kicking,
}

type Leg = (By, [f64; 2]);

use By::{Kicking, Leaping, Running, Sliding};

const THE_WAY_TAUGHT: &[Leg] = &[
    (Running, [0.0, -5.5]),
    (Leaping, [0.0, -14.0]),
    (Leaping, [0.0, -24.5]),
    (Leaping, [0.0, -35.6]),
    (Leaping, [0.0, -40.0]),
    (Running, [0.0, -61.6]),
    (Leaping, [0.0, -67.2]),
    (Sliding, [0.0, -71.0]),
    (Running, [0.0, -72.6]),
    (Sliding, [0.0, -76.6]),
    (Running, [0.0, -80.0]),
    (Sliding, [0.0, -89.6]),
    (Leaping, [0.0, -101.0]),
    (Running, [4.0, -102.5]),
    (Leaping, [6.0, -102.5]),
    (Running, [10.0, -102.5]),
    (Leaping, [12.0, -102.5]),
    (Running, [16.0, -102.5]),
    (Leaping, [18.0, -102.5]),
    (Running, [22.6, -102.5]),
    (Leaping, [26.8, -102.5]),
    (Running, [26.7, -99.4]),
    (Leaping, [26.6, -90.4]),
    (Running, [30.3, -83.4]),
    (Leaping, [30.4, -74.6]),
    (Running, [24.6, -64.0]),
    (Leaping, [24.6, -62.0]),
    (Leaping, [24.6, -59.0]),
    (Running, [28.0, -49.4]),
    (Leaping, [28.0, -43.0]),
    (Running, [28.0, -36.4]),
    (Sliding, [28.0, -32.6]),
    (Running, [28.0, -27.0]),
    (Sliding, [28.0, -16.4]),
    (Leaping, [28.0, -6.0]),
    (Running, [28.0, 2.0]),
];

const THE_QUICK_WAY: &[Leg] = &[
    (Running, [0.0, -5.5]),
    (Leaping, [0.0, -14.0]),
    (Leaping, [0.0, -24.5]),
    (Leaping, [0.0, -35.6]),
    (Leaping, [0.0, -40.0]),
    (Running, [0.0, -61.6]),
    (Leaping, [0.0, -67.2]),
    (Sliding, [0.0, -71.0]),
    (Running, [0.0, -72.6]),
    (Sliding, [0.0, -76.0]),
    (Running, [2.2, -77.5]),
    (Leaping, [12.6, -77.4]),
    (Running, [15.6, -78.0]),
    (Leaping, [16.6, -83.4]),
    (Running, [17.6, -86.2]),
    (Leaping, [19.0, -92.0]),
    (Running, [19.6, -94.3]),
    (Leaping, [20.0, -100.0]),
    (Running, [22.6, -101.5]),
    (Leaping, [26.8, -101.0]),
    (Running, [26.7, -99.4]),
    (Leaping, [26.6, -90.4]),
    (Running, [30.3, -83.4]),
    (Leaping, [30.4, -74.6]),
    (Running, [28.2, -64.2]),
    (Kicking, [28.2, -59.0]),
    (Running, [28.0, -49.4]),
    (Leaping, [28.0, -43.0]),
    (Running, [28.0, -36.4]),
    (Sliding, [28.0, -32.6]),
    (Running, [28.0, -27.0]),
    (Sliding, [28.0, -16.4]),
    (Leaping, [28.0, -6.0]),
    (Running, [28.0, 2.0]),
];

const TAUGHT: (&[Leg], Pace) = (THE_WAY_TAUGHT, Pace::Runs);
const QUICK: (&[Leg], Pace) = (THE_QUICK_WAY, Pace::Hurries);

fn course() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenes/parkour/course.toml")
}

fn folders() -> Folders {
    let nowhere = Path::new(env!("CARGO_TARGET_TMPDIR")).join("parkour");

    Folders {
        sources: nowhere.join("sources"),
        library: nowhere.join("library"),
        saves: nowhere.join("saves"),
        packs: nowhere.join("packs"),
        settings: nowhere.join("settings"),
        upscalers: nowhere,
    }
}

struct Played {
    scenario: Scenario,
    runner: Entity,
    eyes: Entity,
}

impl Played {
    fn begun() -> Self {
        Self::begun_by(Game::default(), &folders())
    }

    fn begun_by(game: Game, folders: &Folders) -> Self {
        let mut scenario = Scenario::open(&course(), folders, game).expect("the course opens");

        scenario.advance(A_STEP, &[]);

        let known = scenario.game.world.resource::<Known>();
        let entity = |id| known.entity(&Id::new(id).expect("an id")).expect("known");
        let (runner, eyes) = (entity("runner/body"), entity("runner/eyes"));

        Self {
            scenario,
            runner,
            eyes,
        }
    }

    fn has<T: Component>(&self, entity: Entity) -> &T {
        self.scenario.game.world.get(entity).expect("what has one")
    }

    fn at(&self) -> DVec3 {
        DVec3::from(self.has::<Place>(self.runner).at)
    }

    fn does(&self) -> Doing {
        self.has::<Walking>(self.runner).does()
    }

    fn bearing(&self) -> f32 {
        self.has::<Place>(self.eyes).bearing
    }

    fn steps(&self) -> usize {
        self.scenario.game.world.resource::<Clock>().steps as usize
    }

    fn keeps(&self, what: &str) -> Said {
        script_keeps_the(&self.scenario.game.world, self.entity("game"), what).expect("a variable")
    }

    fn is_home(&self) -> bool {
        self.keeps("is_home") == Said::Flag(true)
    }

    fn entity(&self, id: &str) -> Entity {
        self.scenario
            .game
            .world
            .resource::<Known>()
            .entity(&Id::new(id).expect("an id"))
            .expect("known")
    }

    fn takes(&mut self, tape: &[Taped]) {
        self.scenario.replay(tape);
    }

    fn view(&self) -> View {
        self.scenario.seen_from().expect("someone sees")
    }

    fn nothing_is_amiss(&self) {
        let faults = &self.scenario.game.world.resource::<Faults>().0;

        assert!(faults.is_empty(), "{faults:?}");
    }

    fn sees_from_nothing_solid(&self) {
        let eyes = self.view().position;
        let within: Vec<_> = self
            .scenario
            .game
            .world
            .resource::<Physics>()
            .within(eyes, CLEAR_OF_THE_NEAREST_SEEN, Past::one(self.runner))
            .into_iter()
            .filter(|(entity, _)| *entity != self.runner)
            .collect();

        assert!(
            within.is_empty(),
            "the eyes at {eyes} are within {within:?}"
        );
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Pace {
    Runs,
    Hurries,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Eyes {
    KeepTheirBearing,
    TurnWithTheWay,
}

struct Pilot {
    legs: &'static [Leg],
    leg: usize,
    since: usize,
    from: DVec2,
    kicks_to: f64,
    eyes: Eyes,
    pace: Pace,
}

fn walking(way: DVec2, bearing: f32) -> Input {
    let (sine, cosine) = f64::from(bearing).to_radians().sin_cos();

    let ahead = DVec2::new(sine, -cosine);
    let right = DVec2::new(cosine, sine);

    Input::default().with(
        "walk",
        Now {
            held: true,
            by: [way.dot(right) as f32, way.dot(ahead) as f32],
            ..Now::default()
        },
    )
}

fn pressed() -> Now {
    Now {
        held: true,
        pressed: true,
        ..Now::default()
    }
}

fn held() -> Now {
    Now {
        held: true,
        ..Now::default()
    }
}

impl Pilot {
    fn on(legs: &'static [Leg], eyes: Eyes, pace: Pace) -> Self {
        Self {
            legs,
            leg: 0,
            since: 0,
            from: DVec2::new(0.0, 4.0),
            kicks_to: 1.0,
            eyes,
            pace,
        }
    }

    fn goes_on(&mut self, played: &Played) {
        let at = played.at().xz();

        while let Some((by, to)) = self.legs.get(self.leg) {
            let to = DVec2::from(*to);
            let along = (to - self.from).normalize_or_zero();

            let is_there = (at - to).dot(along) > -NEAR_ENOUGH;
            let has_ended = match by {
                Running | Sliding => is_there,

                Leaping | Kicking => {
                    is_there && matches!(played.does(), Doing::OnFoot | Doing::Sliding)
                }
            };

            if !has_ended {
                return;
            }

            self.leg += 1;
            self.since = 0;
            self.from = at;
        }
    }

    fn asks(&mut self, played: &Played) -> Taped {
        self.goes_on(played);

        let (by, to) = self
            .legs
            .get(self.leg)
            .copied()
            .unwrap_or((Running, [28.0, 2.0]));
        let at = played.at();

        let mut way = (DVec2::from(to) - at.xz()).normalize_or_zero();

        let toward = way;

        let leaps = match by {
            Leaping => self.since == 0,
            Kicking if self.since == 0 => true,

            Kicking => {
                let goes = played.has::<Walking>(played.runner).goes();
                let is_above = at.y > 8.4;

                if goes.x.abs() > 1.5 {
                    self.kicks_to = goes.x.signum();
                }

                way = if is_above {
                    way
                } else {
                    DVec2::new(self.kicks_to, 0.35).normalize()
                };

                !is_above && self.since.is_multiple_of(5)
            }

            Running | Sliding => false,
        };

        self.since += 1;

        let bearing = played.bearing();
        let mut input = walking(way, bearing);

        if leaps {
            input = input.with("leap", pressed());
        }

        if self.pace == Pace::Hurries {
            input = input.with("hurry", held());
        }

        if by == Sliding {
            input = input.with("crouch", held());
        }

        let wanted = toward.x.atan2(-toward.y).to_degrees() as f32;
        let apart = (wanted - bearing + 180.0).rem_euclid(360.0) - 180.0;
        let most = DEGREES_TURNED_A_SECOND / STEPS_A_SECOND as f32;

        let turns = match self.eyes {
            Eyes::TurnWithTheWay => (apart * 0.12).clamp(-most, most),
            Eyes::KeepTheirBearing => 0.0,
        };

        Taped {
            passed: A_STEP,
            steps: vec![input; 2],
            frame: Input::default().with(
                "look",
                Now {
                    by: [turns / DEGREES_BY_ONE_UNIT, 0.0],
                    ..Now::default()
                },
            ),
            ..Taped::default()
        }
    }
}

fn run(
    (legs, pace): (&'static [Leg], Pace),
    eyes: Eyes,
    mut seen: impl FnMut(&Played),
) -> (Played, Vec<Taped>) {
    let mut played = Played::begun();
    let mut pilot = Pilot::on(legs, eyes, pace);
    let mut tape = Vec::new();

    while !played.is_home() && tape.len() < LONGEST_RUN {
        let frame = pilot.asks(&played);

        assert!(
            pilot.since < LONGEST_LEG,
            "stuck at {} {:?} on the way {:?}",
            played.at(),
            played.does(),
            pilot.legs.get(pilot.leg)
        );

        played.takes(std::slice::from_ref(&frame));
        tape.push(frame);
        seen(&played);
    }

    played.nothing_is_amiss();

    (played, tape)
}

fn seconds(tape: &[Taped]) -> f64 {
    tape.len() as f64 / f64::from(STEPS_A_SECOND)
}

#[test]
fn the_course_is_finished_by_the_way_it_teaches_and_by_a_quicker_one() {
    let [taught, quick] = [TAUGHT, QUICK].map(|legs| {
        let (played, tape) = run(legs, Eyes::TurnWithTheWay, |_| {});

        assert!(played.is_home());
        assert_eq!(played.keeps("falls"), Said::Count(0));

        seconds(&tape)
    });

    assert!(quick < taught - 5.0, "{quick} s against {taught} s");
}

struct Player(Scratch);

impl Player {
    fn new() -> Self {
        Self(Scratch::with_a_scene())
    }

    fn saves(&self) -> Saves {
        let project = Opened::around(&course());

        Saves::of_the_game_of(&course(), project.as_ref(), &self.0.folders().saves)
    }

    fn begins(&self) -> Played {
        let folders = self.0.folders();
        let mut game = Game::default();

        game.world.insert_resource(self.saves());
        game.keeps_the_record_of_this_person(&course(), &folders);

        let played = Played::begun_by(game, &folders);

        played.nothing_is_amiss();

        played
    }
}

fn runs_home_in(played: &mut Played, seconds: f64) {
    let to = played.entity("game");

    for (what, at) in [("off", 10.0), ("home", 10.0 + seconds)] {
        played
            .scenario
            .game
            .world
            .resource_mut::<Told>()
            .0
            .push(Telling {
                to,
                what: what.to_owned(),
                with_it: Said::Number(at),
            });
        played.scenario.advance(A_STEP, &[]);
    }

    played.nothing_is_amiss();
}

#[test]
fn the_best_time_is_there_when_the_game_is_begun_again() {
    let player = Player::new();

    for (seconds, best) in [(45.5, 45.5), (41.25, 41.25), (60.0, 41.25)] {
        runs_home_in(&mut player.begins(), seconds);

        assert_eq!(player.begins().keeps("best"), Said::Number(best));
    }

    assert!(player.saves().all().is_empty());
}

#[test]
fn a_best_time_kept_as_the_name_of_a_save_is_taken_over_once_and_the_save_goes_after() {
    let player = Player::new();
    let folder = player.saves().folder().to_owned();

    fs::create_dir_all(&folder).expect("a folder");

    for older in ["best-6500", "best-6125", "checkpoint"] {
        fs::write(folder.join(older).with_extension("toml"), "").expect("a save");
    }

    let left = || {
        let mut names: Vec<String> = player
            .saves()
            .all()
            .into_iter()
            .map(|(name, _)| name)
            .collect();

        names.sort();
        names
    };

    assert_eq!(player.begins().keeps("best"), Said::Number(61.25));
    assert_eq!(left(), ["best-6125", "best-6500", "checkpoint"]);

    fs::write(folder.join("best-1.toml"), "").expect("a save");

    assert_eq!(player.begins().keeps("best"), Said::Number(61.25));
    assert_eq!(left(), ["checkpoint"]);
}

fn stands_still() -> Taped {
    Taped {
        passed: A_STEP,
        steps: vec![Input::default(); 2],
        ..Taped::default()
    }
}

fn replayed_at(frames_a_second: u32, tape: &[Taped]) -> Played {
    let mut played = Played::begun();

    let before = played.steps();

    while played.steps() - before < tape.len() {
        let taken = played.steps() - before;
        let steps = tape
            .iter()
            .skip(taken)
            .take(MOST_STEPS_OF_A_FRAME)
            .map(|frame| frame.steps[0].clone())
            .collect();

        played.takes(&[Taped {
            passed: Duration::from_nanos(1_000_000_000 / u64::from(frames_a_second)),
            steps,
            ..Taped::default()
        }]);
    }

    played
}

#[test]
fn a_tape_of_the_course_ends_at_the_same_place_at_any_number_of_frames_a_second() {
    let (_, mut tape) = run(TAUGHT, Eyes::KeepTheirBearing, |_| {});

    tape.extend(iter::repeat_n(stands_still(), STEPS_STOOD_AT_THE_END));

    let ends = [30, 144].map(|frames| {
        let played = replayed_at(frames, &tape);

        assert!(played.is_home(), "at {frames} frames a second");

        (played.at(), played.keeps("clock"))
    });

    let is_the_same = |(at, clock): &(DVec3, Said)| {
        at.distance(ends[0].0) < THE_SAME_PLACE && *clock == ends[0].1
    };

    assert!(ends.iter().all(is_the_same), "{ends:?}");
}

#[derive(Debug)]
struct Moment {
    stood: DVec3,
    sees: DVec3,
    up: Vec3,
    field: f32,
    does: Doing,
}

fn moments(way: (&'static [Leg], Pace)) -> Vec<Moment> {
    let mut moments = Vec::new();

    let (played, _) = run(way, Eyes::TurnWithTheWay, |played| {
        played.sees_from_nothing_solid();

        let view = played.view();
        let walking = played.has::<Walking>(played.runner);

        moments.push(Moment {
            stood: played.at(),
            sees: view.position,
            up: view.up,
            field: view.vertical_field.to_degrees(),
            does: walking.does(),
        });
    });

    assert!(played.is_home());

    moments
}

fn asked_once(named: &'static str) -> Taped {
    Taped {
        steps: vec![Input::default().with(named, pressed()); 2],
        ..stands_still()
    }
}

#[test]
fn who_falls_is_back_at_the_last_disc_at_once_and_a_key_begins_again() {
    let mut played = Played::begun();
    let mut pilot = Pilot::on(THE_WAY_TAUGHT, Eyes::TurnWithTheWay, Pace::Runs);

    let begun = played.at();

    while played.keeps("reached") != Said::Count(1) {
        let frame = pilot.asks(&played);

        played.takes(&[frame]);

        assert!(pilot.since < LONGEST_LEG, "stuck at {}", played.at());
    }

    let aside = Taped {
        steps: vec![walking(DVec2::X, played.bearing()); 2],
        ..stands_still()
    };
    let disc = played.at();
    let mut lowest = disc.y;

    while played.keeps("falls") == Said::Count(0) {
        lowest = lowest.min(played.at().y);
        played.takes(std::slice::from_ref(&aside));

        assert!(played.at().y > -20.0, "nothing catches who falls");
    }

    played.takes(&vec![stands_still(); 30]);

    assert!(lowest < disc.y - 8.0, "{lowest}");
    assert!(
        played.at().distance(disc) < 3.0,
        "{} not {disc}",
        played.at()
    );
    assert_eq!(played.keeps("reached"), Said::Count(1));

    played.takes(&[asked_once("again")]);
    played.takes(&vec![stands_still(); 30]);

    assert!(
        played.at().xz().distance(begun.xz()) < 0.5,
        "{}",
        played.at()
    );
    assert_eq!(played.keeps("reached"), Said::Count(0));
    assert_eq!(played.keeps("falls"), Said::Count(0));
    assert_eq!(played.keeps("is_timed"), Said::Flag(false));
}

const MOST_DEGREES_ROLLED_A_STEP: f32 = 1.0;
const MOST_DEGREES_WIDENED_A_STEP: f32 = 0.3;
const MOST_THE_EYES_JERK_BY_THEMSELVES: f64 = 3.2;
const STEPS_IT_TAKES_TO_BE_SEEN: usize = 3;

fn changed_at_once(three: &[DVec3]) -> DVec3 {
    (three[2] - three[1] * 2.0 + three[0]) * f64::from(STEPS_A_SECOND)
}

fn level(by: DVec3) -> f64 {
    by.with_y(0.0).length()
}

fn upward(by: DVec3) -> f64 {
    by.y.abs()
}

#[test]
fn the_eyes_are_never_in_a_wall_and_nothing_jerks_them_over_the_whole_course() {
    for way in [TAUGHT, QUICK] {
        let moments = moments(way);

        for two in moments.windows(2) {
            let rolled = two[1].up.angle_between(two[0].up).to_degrees();
            let widened = (two[1].field - two[0].field).abs();

            assert!(rolled < MOST_DEGREES_ROLLED_A_STEP, "{rolled}° at {two:?}");
            assert!(
                widened < MOST_DEGREES_WIDENED_A_STEP,
                "{widened}° at {two:?}"
            );
        }

        for some in moments.windows(STEPS_IT_TAKES_TO_BE_SEEN + 2) {
            let seen: Vec<_> = some.iter().map(|moment| moment.sees).collect();
            let stood: Vec<_> = some.iter().map(|moment| moment.stood).collect();
            let jerked = changed_at_once(&seen[STEPS_IT_TAKES_TO_BE_SEEN - 1..]);

            for of in [level, upward] {
                let pushed = stood
                    .windows(3)
                    .map(|three| of(changed_at_once(three)))
                    .fold(0.0, f64::max);
                let by_themselves = of(jerked) - pushed;

                assert!(
                    by_themselves < MOST_THE_EYES_JERK_BY_THEMSELVES,
                    "{by_themselves} m/s at {some:?}"
                );
            }
        }
    }
}

const MOST_SPEED_A_MOVE_CHANGES_AT_ONCE: f64 = 3.4;
const LEAST_RISE_OF_A_LEAP: f64 = 1.0;
const STEPS_TO_TAKE_HOLD: usize = 3;

#[test]
fn only_a_leap_or_an_edge_taken_hold_of_changes_how_fast_they_go_at_once() {
    for way in [TAUGHT, QUICK] {
        for some in moments(way).windows(3 + STEPS_TO_TAKE_HOLD) {
            let stood: Vec<_> = some[..3].iter().map(|moment| moment.stood).collect();
            let by = changed_at_once(&stood);

            let is_pushed = by.y > LEAST_RISE_OF_A_LEAP;
            let takes_hold = some.iter().any(|moment| moment.does == Doing::Hanging);

            assert!(
                is_pushed || takes_hold || level(by) < MOST_SPEED_A_MOVE_CHANGES_AT_ONCE,
                "{by} at {some:?}"
            );
        }
    }
}

fn claimed_by_the_sample(threads: usize) -> Vec<Rehearsed> {
    let scratch = Scratch::with_a_scene();
    let project = Opened::around(&course()).expect("the project the course is of");
    let threads = NonZeroUsize::new(threads).expect("some");

    Rehearsal::of(project, &scratch.folders(), || Ok(Game::default()))
        .expect("a rehearsal")
        .on_threads(threads)
        .plays(None, |_| {})
        .expect("tests")
}

fn told_of(all: &[Rehearsed]) -> Vec<String> {
    all.iter()
        .map(|rehearsed| {
            let Rehearsed {
                file,
                case,
                seconds,
                printed,
                came,
            } = rehearsed;
            let came = match came {
                Came::Held => None,
                Came::PassedOver(why) => Some(why.clone()),
                Came::Fell(fell) => Some(fell.to_string()),
            };

            format!("{file} {case:?} {seconds} {printed:?} {came:?}")
        })
        .collect()
}

#[test]
fn what_the_sample_claims_of_itself_holds_alike_alone_and_beside_one_another() {
    let beside = claimed_by_the_sample(6);
    let alone = claimed_by_the_sample(1);

    assert!(
        beside
            .iter()
            .all(|rehearsed| rehearsed.came.fell().is_none()),
        "{:#?}",
        told_of(&beside)
    );
    assert_eq!(told_of(&beside), told_of(&alone));
    assert!(beside.len() >= 6);
}
