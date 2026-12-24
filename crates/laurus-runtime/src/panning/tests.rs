use std::{collections::BTreeMap, fs, sync::Arc, time::Duration};

use bevy_ecs::{
    entity::Entity,
    resource::Resource,
    system::{Query, Res},
};
use glam::DVec2;
use laurus_fuzz::Scratch;
use laurus_input::Player;
use laurus_platform::{Event, PadButton, PadId, Press};
use laurus_render::View;
use laurus_scene::{Between, Clock, Id, Known, Place, Standing, Unfolded};
use laurus_script::{Faults, Script, Scripts};

use super::{Panned, Pans, stands::Eased, times_it_cut};
use crate::{
    companions::who_is_played_here,
    course::Kept,
    cutscenes::filmed_at,
    error::Result,
    game::{Bound, Fixed, Game, Plugin, STEP, Seat},
    interface::Pointing,
    prefabs::PrefabFiles,
    regions::with_the_regions,
    roots::Roots,
    saves::{Saved, taken},
    stage::{begun_or_come_back, watched},
};

const SCENE: &str = "scene.toml";
const WIDE: [u32; 2] = [1920, 1080];
const NEARLY_SQUARE: [u32; 2] = [1024, 768];
const RATES: [u32; 3] = [30, 60, 144];
const HIGH: f64 = 10.0;

type Way = fn(f64) -> [f64; 2];

#[derive(Clone, Default, Resource)]
struct Ways(BTreeMap<&'static str, Way>);

struct Led(Ways);

struct Shown {
    game: Game,
    began: Arc<Unfolded>,
    passed: Duration,
}

#[derive(Clone, Copy, Debug)]
struct Frame {
    seconds: f64,
    middle: DVec2,
    high: f64,
}

fn goes(clock: Res<'_, Clock>, ways: Res<'_, Ways>, mut all: Query<'_, '_, (&Id, &mut Place)>) {
    let seconds = (clock.steps + 1) as f64 * STEP.as_secs_f64();

    for (id, mut place) in &mut all {
        if let Some(way) = ways.0.get(id.as_str()) {
            let [across, up] = way(seconds);

            place.at = [across, up, place.at[2]];
        }
    }
}

impl Plugin for Led {
    fn plugged(&self, into: &mut Game) -> Result<()> {
        into.world.insert_resource(self.0.clone());
        into.every_step(Fixed::Step, goes);

        Ok(())
    }
}

fn id(text: &str) -> Id {
    Id::new(text).expect("an id")
}

fn scene(pans: &str, also: &str) -> String {
    format!(
        "laurus = \"scene\"\nversion = 1\n\n[flat]\nhigh = {HIGH:?}\n\n[entities.hero]\nplace.at = \
         [0, 0, 0]\n\n[entities.friend]\nplace.at = [2, 0, 0]\n\n[entities.eyes]\nplace.at = [0, 0, \
         5]\nview = {{}}\npans = {{ {pans} }}\n{also}"
    )
}

impl Shown {
    fn begun_as(text: &str, ways: &[(&'static str, Way)], save: Option<&str>) -> Self {
        let scratch = Scratch::made();

        scratch.write(SCENE, text.as_bytes());

        let mut game = Game::with(&[&Led(Ways(ways.iter().copied().collect()))]).expect("a game");
        let mut files =
            PrefabFiles::within(Roots::of(&scratch.path(SCENE), None, scratch.folder()))
                .leaving_regions_folded();

        let began = files
            .opened_with_regions(&scratch.path(SCENE), game.registry())
            .expect("a scene");
        let save = save.map(|save| Saved::understood(save, game.registry()).expect("a save"));

        begun_or_come_back(&mut game, &began, files, save).expect("it begins");
        game.world.resource_mut::<Pointing>().screen = WIDE;

        let mut shown = Self {
            game,
            began: Arc::new(began),
            passed: Duration::ZERO,
        };

        for (moves, _) in ways {
            shown.is_shown_between_steps(moves);
        }

        shown.watches("eyes");
        shown.frame();
        shown.at_a_rate_of(60)
    }

    fn begun(pans: &str, ways: &[(&'static str, Way)]) -> Self {
        Self::begun_as(&scene(pans, ""), ways, None)
    }

    fn at_a_rate_of(mut self, frames_a_second: u32) -> Self {
        self.passed = Duration::from_secs(1) / frames_a_second + Duration::from_nanos(1);
        self
    }

    fn on(mut self, screen: [u32; 2]) -> Self {
        self.game.world.resource_mut::<Pointing>().screen = screen;
        self
    }

    fn entity(&self, of: &str) -> Entity {
        self.game
            .world
            .resource::<Known>()
            .entity(&id(of))
            .expect("known")
    }

    fn watches(&mut self, eyes: &str) {
        let eyes = self.entity(eyes);

        self.game.world.resource_mut::<Seat>().watches = Some(eyes);
    }

    fn is_shown_between_steps(&mut self, of: &str) {
        let moves = self.entity(of);
        let before = self
            .game
            .world
            .get::<Place>(moves)
            .expect("a place")
            .clone();

        self.game.world.entity_mut(moves).insert(Between { before });
    }

    fn pans(&mut self) -> bevy_ecs::world::Mut<'_, Pans> {
        let eyes = self.entity("eyes");

        self.game.world.get_mut::<Pans>(eyes).expect("it pans")
    }

    fn places(&mut self, of: &str, at: [f64; 2]) {
        let entity = self.entity(of);
        let mut place = self.game.world.get_mut::<Place>(entity).expect("a place");

        place.at = [at[0], at[1], place.at[2]];
    }

    fn stands(&self, of: &str) -> DVec2 {
        self.game
            .world
            .get::<Standing>(self.entity(of))
            .expect("it stands")
            .at
            .truncate()
    }

    fn times_it_cut(&self) -> u32 {
        times_it_cut(&self.game.world, self.entity("eyes"))
    }

    fn stood(&self) -> Eased {
        let panned = self
            .game
            .world
            .get::<Panned>(self.entity("eyes"))
            .expect("it pans");
        let (middle, ahead) = (panned.now.middle, panned.now.ahead);

        Eased {
            at: middle.at + ahead.at,
            goes: middle.goes + ahead.goes,
            to: middle.to + ahead.to,
        }
    }

    fn view(&self) -> View {
        watched(&self.game.world).expect("it is watched")
    }

    fn seen(&self) -> Frame {
        let clock = self.game.world.resource::<Clock>();
        let view = self.view();

        assert_eq!(view.position.z, 5.0);

        Frame {
            seconds: (clock.steps as f64 - 1.0 + f64::from(clock.share_of_a_step))
                * STEP.as_secs_f64(),
            middle: view.position.truncate(),
            high: f64::from(view.flat.expect("it is flat").high),
        }
    }

    fn frame(&mut self) -> Frame {
        self.game.advance(self.passed);

        let faults = &self.game.world.resource::<Faults>().0;

        assert!(faults.is_empty(), "{faults:?}");

        self.seen()
    }

    fn goes_on(&mut self, seconds: f64) -> Vec<Frame> {
        let frames = (seconds / self.passed.as_secs_f64()).round() as usize;

        (0..frames).map(|_| self.frame()).collect()
    }

    fn saves(&mut self) -> String {
        let scratch = Scratch::made();
        let path = scratch.path("save.toml");
        let began = &self.began;

        let taken = with_the_regions(&mut self.game.world, |regions, world| {
            taken(world, regions, SCENE, began, &Kept::default())
        });

        taken.written_to(&path).expect("a save");

        fs::read_to_string(path).expect("a save")
    }
}

fn at_rest(_: f64) -> [f64; 2] {
    [0.0; 2]
}

fn runs(seconds: f64) -> [f64; 2] {
    [6.0 * seconds, 0.0]
}

fn runs_and_turns(seconds: f64) -> [f64; 2] {
    let across = if seconds < 2.0 {
        5.0 * seconds
    } else {
        (20.0 - 5.0 * seconds).max(-4.0)
    };

    [across, 2.0 * (seconds * 3.0).sin()]
}

fn runs_far(seconds: f64) -> [f64; 2] {
    let across = 9.0 * seconds;

    [
        if across < 40.0 {
            across
        } else {
            (80.0 - across).max(-20.0)
        },
        0.0,
    ]
}

#[test]
fn whom_a_view_follows_has_room_to_move_before_it_goes_along() {
    let mut shown = Shown::begun("follows = \"hero\", room_across = 2, room_up = 1", &[]);

    shown.places("hero", [1.9, -0.9]);

    let still = shown.goes_on(1.0);

    assert!(
        still.iter().all(|frame| frame.middle == DVec2::ZERO),
        "{still:?}"
    );

    shown.places("hero", [4.5, 2.0]);

    let gone = shown.goes_on(4.0);
    let last = gone.last().expect("a frame").middle;

    assert!(last.distance(DVec2::new(2.5, 1.0)) < 1e-6, "{last}");
    assert_eq!(shown.times_it_cut(), 0);
}

#[test]
fn a_view_comes_after_by_the_seconds_it_was_told_and_trembles_at_no_rate() {
    for rate in RATES {
        let pans = "follows = \"hero\", room_across = 1, after = 0.25";
        let mut shown = Shown::begun(pans, &[("hero", runs)]).at_a_rate_of(rate);

        shown.goes_on(4.0);

        for _ in 0..rate {
            let behind = shown.frame().middle.x - shown.stands("hero").x;

            assert!((behind + 1.0 + 6.0 * 0.25).abs() < 1e-5, "{rate}: {behind}");
        }
    }
}

#[test]
fn a_view_goes_the_same_way_at_any_rate() {
    let pans = "follows = \"hero\", room_across = 0.7, room_up = 0.5, after = 0.3, ahead = 2, \
                ahead_up = 0.5";
    let gone = |rate| {
        Shown::begun(pans, &[("hero", runs_and_turns)])
            .at_a_rate_of(rate)
            .goes_on(6.0)
    };

    let [slow, even, fast] = RATES.map(gone);

    for frame in slow.iter().chain(&fast) {
        let Some(next) = even.iter().position(|even| even.seconds > frame.seconds) else {
            continue;
        };
        let Some(before) = next.checked_sub(1) else {
            continue;
        };

        let [before, next] = [even[before], even[next]];

        let share = (frame.seconds - before.seconds) / (next.seconds - before.seconds);
        let expected = before.middle.lerp(next.middle, share);

        assert!(
            frame.middle.distance(expected) < 1e-3,
            "{frame:?} is not at {expected}"
        );
    }
}

#[test]
fn a_view_looks_ahead_the_way_whom_it_follows_goes_and_swings_over_as_they_turn() {
    let pans = "follows = \"hero\", room_across = 0, after = 0, ahead = 3, turns = 0.4";
    let mut shown = Shown::begun(pans, &[("hero", runs_and_turns)]);

    let mut ahead = || {
        let seen = shown.frame().middle.x;

        seen - shown.stands("hero").x
    };

    let going: Vec<f64> = (0..114).map(|_| ahead()).collect();
    let turning: Vec<f64> = (0..120).map(|_| ahead()).collect();

    let most_in_a_frame = going
        .iter()
        .chain(&turning)
        .zip(going.iter().chain(&turning).skip(1))
        .map(|(before, now)| (now - before).abs())
        .fold(0.0, f64::max);

    assert!((going[113] - 3.0).abs() < 0.02, "{}", going[113]);
    assert!((turning[119] + 3.0).abs() < 0.02, "{}", turning[119]);
    assert!(most_in_a_frame < 0.25, "{most_in_a_frame}");
}

#[test]
fn a_view_shows_nothing_past_the_edges_on_screens_of_any_shape() {
    for (screen, rate) in [WIDE, NEARLY_SQUARE]
        .into_iter()
        .flat_map(|screen| RATES.map(|rate| (screen, rate)))
    {
        let pans = "follows = \"hero\", ahead = 3, left = -12, right = 30, bottom = -3";
        let mut shown = Shown::begun(pans, &[("hero", runs_far)])
            .on(screen)
            .at_a_rate_of(rate);
        let half = HIGH * 0.5 * f64::from(screen[0]) / f64::from(screen[1]);

        let frames = shown.goes_on(12.0);
        let farthest = |side: fn(f64, f64) -> f64, from: f64| {
            frames.iter().map(|frame| frame.middle.x).fold(from, side)
        };

        assert!((farthest(f64::max, -1e9) + half - 30.0).abs() < 1e-9);
        assert!((farthest(f64::min, 1e9) - half + 12.0).abs() < 1e-9);
        assert!(frames.iter().all(|frame| frame.middle.y == 2.0));
    }
}

#[test]
fn a_level_narrower_than_the_picture_is_shown_in_its_middle() {
    let mut shown = Shown::begun(
        "follows = \"hero\", left = -3, right = 5",
        &[("hero", runs_and_turns)],
    );

    assert!(shown.goes_on(3.0).iter().all(|frame| frame.middle.x == 1.0));
}

#[test]
fn a_level_is_as_wide_and_high_as_the_tilemap_shape_or_solid_it_is_said_to_be() {
    let level = r#"
[entities.map]
place.at = [-20, 6, 0]
tilemap = { tileset = "a.png", metres = 2, tiles = """
1 . . . . . . . . . . . . . . . . . . . . . . . 1
. . . . . . . . . . . . . . . . . . . . . . . . .
. . . . . . . . . . . . . . . . . . . . . . . . .
. . . . . . . . . . . . . . . . . . . . . . . . .
. . . . . . . . . . . . . . . . . . . . . . . . .
. . . . . . . . . . . . . . . . . . . . . . . . 1
""" }

[entities.field]
place.at = [5, 0, 0]
shape = { wide = 50, high = 12 }

[entities.hall]
place.at = [5, 0, 0]
solid.size = [50, 12, 1]
"#;

    for within in ["map", "field", "hall"] {
        let pans = format!("follows = \"hero\", within = \"{within}\"");
        let mut shown = Shown::begun_as(&scene(&pans, level), &[("hero", runs_far)], None);
        let half = HIGH * 0.5 * 16.0 / 9.0;

        let last = shown.goes_on(4.0).last().expect("a frame").middle;

        assert!((last.x + half - 30.0).abs() < 1e-6, "{within}: {last}");

        shown.places("hero", [0.0, 0.0]);
        shown.goes_on(4.0);

        let up = Shown::begun_as(
            &scene(&pans, level),
            &[("hero", |seconds| [0.0, 5.0 * seconds])],
            None,
        )
        .goes_on(3.0)
        .last()
        .expect("a frame")
        .middle;

        assert!((up.y + HIGH * 0.5 - 6.0).abs() < 1e-6, "{within}: {up}");
    }
}

fn walks_away_and_back(seconds: f64) -> [f64; 2] {
    [
        2.0 + (6.0 * seconds).min(24.0 - 6.0 * seconds).max(0.0) * 3.0,
        0.0,
    ]
}

#[test]
fn two_who_walk_apart_are_kept_in_one_picture_which_draws_back_and_comes_near_again() {
    for rate in RATES {
        let pans = "follows = \"hero\\nfriend\", draws_back = 30, margin = 2";
        let mut shown = Shown::begun(pans, &[("friend", walks_away_and_back), ("hero", at_rest)])
            .at_a_rate_of(rate);
        let mut heights = Vec::new();

        for _ in 0..7 * rate {
            let frame = shown.frame();
            let half = DVec2::new(frame.high * 16.0 / 9.0, frame.high) * 0.5;

            for who in ["hero", "friend"] {
                let off = (shown.stands(who) - frame.middle).abs();

                assert!(
                    off.x <= half.x - 0.99 && off.y <= half.y - 0.99,
                    "{off} {frame:?}"
                );
            }

            heights.push(frame.high);
        }

        let highest = heights.iter().copied().fold(0.0, f64::max);
        let most_a_second = heights
            .windows(2)
            .map(|two| (two[1] - two[0]).abs() * f64::from(rate))
            .fold(0.0, f64::max);

        assert!((20.0..=30.0).contains(&highest), "{highest}");
        assert!((heights.last().expect("a frame") - HIGH).abs() < 1e-3);
        assert!(most_a_second < 15.0, "{most_a_second}");
        assert_eq!(shown.times_it_cut(), 0);
    }
}

#[test]
fn a_view_that_may_draw_back_no_further_stays_in_the_middle_of_all() {
    let mut shown = Shown::begun(
        "follows = \"hero\\nfriend\", draws_back = 12",
        &[("friend", |seconds| [2.0 + 20.0 * seconds.min(2.0), 0.0])],
    );

    let last = shown.goes_on(5.0).last().copied().expect("a frame");

    assert_eq!(last.high, 12.0);
    assert!((last.middle.x - 21.0).abs() < 1e-6, "{last:?}");
}

#[test]
fn whom_a_view_follows_is_in_the_picture_however_fast_they_go() {
    let mut shown = Shown::begun(
        "follows = \"hero\", after_up = 1, margin = 1",
        &[("hero", |seconds| [0.0, -40.0 * seconds])],
    );

    for _ in 0..120 {
        let seen = shown.frame().middle;
        let off = (shown.stands("hero") - seen).y.abs();

        assert!(off <= 4.5 + 1e-6, "{off}");
    }
}

#[test]
fn someone_placed_elsewhere_is_cut_to_and_who_took_a_step_is_not() {
    let mut shown = Shown::begun("follows = \"hero\", ahead = 2", &[]);

    shown.places("hero", [2.0, 0.0]);

    let first = shown.frame();

    assert_eq!(shown.times_it_cut(), 0);
    assert!(first.middle.x < 0.5, "{first:?}");

    shown.places("hero", [80.0, -7.0]);

    let there = shown.frame();
    let after = shown.goes_on(1.0);

    assert_eq!(shown.times_it_cut(), 1);
    assert_eq!(there.middle, DVec2::new(80.0, -7.0));
    assert!(after.iter().all(|frame| frame.middle == there.middle));
}

#[test]
fn a_view_told_to_follow_another_goes_over_to_them_and_cuts_where_a_script_asks() {
    let begun = || {
        Shown::begun_as(
            &scene(
                "follows = \"hero\"",
                "\n[entities.boss]\nplace.at = [9, 0, 0]\n",
            ),
            &[],
            None,
        )
    };
    let mut goes_over = begun();
    let mut cuts = begun();

    goes_over.pans().follows = "boss".to_owned();

    let frames = goes_over.goes_on(3.0);
    let most_in_a_frame = frames
        .windows(2)
        .map(|two| two[0].middle.distance(two[1].middle))
        .fold(frames[0].middle.x, f64::max);

    assert_eq!(goes_over.times_it_cut(), 0);
    assert!(most_in_a_frame < 0.5, "{most_in_a_frame}");
    assert!((frames.last().expect("a frame").middle.x - 8.0).abs() < 1e-6);

    cuts.game
        .world
        .resource_mut::<Scripts>()
        .read(
            "cuts.rhai",
            "fn begins() { let eyes = find(\"eyes\"); eyes.pans.follows = \"boss\"; cut_to(eyes); }",
        )
        .expect("a script");

    let hero = cuts.entity("hero");

    cuts.game.world.entity_mut(hero).insert(Script {
        file: "cuts.rhai".to_owned(),
        ..Script::default()
    });

    assert_eq!(cuts.frame().middle.x, 9.0);
    assert_eq!(cuts.times_it_cut(), 1);
}

#[test]
fn another_level_is_gone_over_to_without_a_jump() {
    let mut shown = Shown::begun("follows = \"hero\", left = -9, right = 9", &[]);

    shown.places("hero", [3.0, 0.0]);

    let before = shown.goes_on(2.0).last().expect("a frame").middle.x;

    {
        let mut pans = shown.pans();

        pans.left = Some(-6.0);
        pans.right = Some(60.0);
    }

    let frames = shown.goes_on(2.0);
    let most_in_a_frame = frames
        .windows(2)
        .map(|two| two[0].middle.distance(two[1].middle))
        .fold((frames[0].middle.x - before).abs(), f64::max);

    assert!(most_in_a_frame < 0.3, "{most_in_a_frame}");
    assert!((frames.last().expect("a frame").middle.x - (HIGH * 8.0 / 9.0 - 6.0)).abs() < 1e-9);
}

#[test]
fn a_game_come_back_to_shows_what_it_did_as_it_was_kept_and_goes_on_the_same() {
    let text = scene(
        "follows = \"hero\", ahead = 2, room_across = 1.5, after = 0.6",
        "",
    );
    let mut played = Shown::begun_as(&text, &[("hero", runs)], None);

    played.goes_on(1.0);

    let save = played.saves();
    let kept = played.stood();
    let mut again = Shown::begun_as(&text, &[], Some(&save));

    let shown = again.seen().middle;

    assert!(shown.distance(kept.at) < 1e-9, "{shown}");
    assert_eq!(again.times_it_cut(), 0);

    played.game.world.insert_resource(Ways::default());

    let [on, also_on] = [&mut played, &mut again].map(|shown| {
        shown.goes_on(0.5);
        shown.stood()
    });

    assert!(on.goes.x > 0.01, "{on:?}");
    assert!(on.at.distance(also_on.at) < 1e-9, "{on:?} {also_on:?}");
    assert!(on.goes.distance(also_on.goes) < 1e-9);
}

#[test]
fn a_save_from_before_a_view_panned_is_come_back_to_with_whom_it_follows_in_the_middle() {
    let text = scene("follows = \"hero\", room_across = 1.5", "");
    let mut played = Shown::begun_as(&text, &[("hero", runs)], None);

    played.goes_on(1.0);

    let mut save: toml::Table = played.saves().parse().expect("a save");

    assert!(save.remove("pans").is_some());

    let again = Shown::begun_as(&text, &[], Some(&save.to_string()));

    assert_eq!(again.seen().middle, again.stands("hero"));
}

#[test]
fn a_view_kept_far_from_whom_it_follows_now_begins_with_them() {
    let text = scene("follows = \"hero\"", "");
    let save = Shown::begun_as(&text, &[], None).saves();

    let mut table: toml::Table = save.parse().expect("a save");

    table["pans"]["eyes"]["held"] = vec![900.0, 0.0].into();
    table["pans"]["eyes"]["middle"] = vec![900.0, 0.0, 0.0, 0.0, 900.0, 0.0].into();

    let again = Shown::begun_as(&text, &[], Some(&table.to_string()));

    assert_eq!(again.seen().middle, DVec2::ZERO);
}

#[test]
fn a_view_is_seen_as_it_begins_before_anything_is_played() {
    let mut shown = Shown::begun("follows = \"hero\", left = -5", &[]);

    let eyes = shown.entity("eyes");

    shown.game.world.entity_mut(eyes).remove::<Panned>();

    assert_eq!(shown.seen().middle.x, HIGH * 8.0 / 9.0 - 5.0);
    assert_eq!(shown.frame().middle.x, HIGH * 8.0 / 9.0 - 5.0);
}

#[test]
fn a_view_without_the_part_stands_where_it_stood() {
    let text = scene("", "").replace("pans = {  }", "");
    let mut shown = Shown::begun_as(&text, &[("hero", runs)], None);

    assert!(
        shown
            .goes_on(1.0)
            .iter()
            .all(|frame| frame.middle == DVec2::ZERO)
    );
}

#[test]
fn a_cutscene_filmed_through_a_view_that_pans_shows_what_it_does() {
    let film = "\n[entities.film]\ncutscene = { lasts = 4 }\n\n[entities.shot]\nparent = \
                \"film\"\nshot = { from = \"eyes\" }\n";
    let mut shown = Shown::begun_as(&scene("follows = \"hero\"", film), &[("hero", runs)], None);

    shown.goes_on(1.0);

    let filmed =
        filmed_at(&shown.game.world, shown.entity("film"), 1.0, None).expect("it is filmed");

    assert_eq!(filmed.view.position, shown.view().position);
}

#[test]
fn whoever_plays_at_this_screen_is_followed_from_where_their_view_hangs_and_so_is_who_comes() {
    let played = r#"
[entities.floor]
place.at = [0, -0.5, 0]
solid.size = [40, 1, 4]

[entities.first]
place.at = [-3, 0, 0]
walker = { width = 0.6, height = 1.8 }
person = { is_played = true }

[entities.its-eyes]
parent = "first"
place.at = [0, 1, 6]
view = {}
pans = { draws_back = 20 }

[entities.second]
place.at = [4, 0, 0]
walker = { width = 0.6, height = 1.8 }
person = { player = 2 }
"#;
    let mut shown = Shown::begun_as(&scene("", played), &[], None);

    shown.watches("its-eyes");

    let place = |shown: &Shown| shown.view().position.truncate();

    assert_eq!(place(&shown), DVec2::new(-3.0, 1.0));

    let both = [1, 2].map(PadId);
    let taps = both
        .into_iter()
        .flat_map(|pad| [Press::Pressed, Press::Released].map(|press| (pad, press)));

    for (pad, press) in taps {
        shown
            .game
            .world
            .resource_mut::<Bound>()
            .0
            .hear(&Event::PadButton {
                pad,
                button: PadButton::Back,
                press,
            });
        shown.game.advance(STEP);
    }

    let two = who_is_played_here(&shown.game.world);

    assert_eq!(two.len(), 2, "{two:?}");
    assert_eq!(two[0].0, Player::FIRST);

    for _ in 0..240 {
        shown.game.advance(STEP);
    }

    let place = place(&shown);

    assert!((place.x + 0.5).abs() < 1e-3, "{place}");
    assert!((place.y - 1.0).abs() < 0.3, "{place}");
}
