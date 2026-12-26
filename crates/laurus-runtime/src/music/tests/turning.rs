use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use bevy_ecs::{entity::Entity, hierarchy::ChildOf};
use laurus_scene::Id;
use tracing::{Event, Level, Subscriber, subscriber::with_default};
use tracing_subscriber::{
    Layer,
    layer::{Context, SubscriberExt as _},
    registry,
};

use super::{
    A_TWENTIETH, FIGHT, Hall, RATE,
    carried::{A_STEP_OF_THE_CLIMB, climbs},
    come_back, entity, kept, read, saved, with_the_band,
};
use crate::{
    game::Game,
    music::{HeardOfMusic, MeterChangePart, Music, meter_changes},
};

const ON_THE_SPOT: f64 = 0.06;

const ROUND: &str = r#"
laurus = "scene"
version = 1

[entities.calm]
music = { tempo = 120.0, loops_from = 1.0, loops_to = 3.0 }
script.file = "band.rhai"

[entities.calm-all]
parent = "calm"
layer = { file = "climbs.wav", over = 0.0 }

[entities.threat]
place.at = [0.0, 0.0, 0.0]

[entities.fight]
music = { tempo = 120.0, plays = false, comes = "beat" }

[entities.fight-all]
parent = "fight"
layer = { file = "fight.wav", over = 0.0 }
"#;

fn climbing(scene: &str) -> Hall {
    let mut hall = Hall::of(scene);

    hall.sounds.lends("climbs.wav", &climbs());
    hall
}

fn is_heard_at(sample: f32) -> f64 {
    f64::from(sample) / f64::from(A_STEP_OF_THE_CLIMB) / f64::from(RATE)
}

fn ranged(from: f64, to: f64) -> String {
    ROUND.replace(
        "loops_from = 1.0, loops_to = 3.0",
        &format!("loops_from = {from:?}, loops_to = {to:?}"),
    )
}

fn assert_at(hall: &mut Hall, wanted: f64, said: &str) {
    let heard = is_heard_at(hall.passes());
    let stands = hall.music_of("calm").seconds;

    assert!((heard - wanted).abs() < ON_THE_SPOT, "{said}: {heard}");
    assert!((stands - wanted).abs() < ON_THE_SPOT, "{said}: {stands}");
}

#[test]
fn a_game_nobody_hears_turns_its_music_where_it_says_and_tells_the_same_bars() {
    for scene in [ranged(0.5, 2.5), ranged(1.3, 2.8), ranged(0.0, 2.5)] {
        let mut hall = climbing(&scene);
        let mut unheard = with_the_band(Game::default());

        let read = read(&scene, &unheard);

        unheard.begin(&read).expect("it begins");

        let calm = entity(&unheard, "calm");

        for _ in 0..124 {
            hall.passes();
            unheard.advance(A_TWENTIETH);
        }

        let counted = unheard.world.get::<Music>(calm).expect("music").seconds;
        let stands = hall.music_of("calm").seconds;

        assert_eq!(kept(&unheard, "heard"), hall.is_kept("heard"));
        assert!((counted - stands).abs() < ON_THE_SPOT, "{counted} {stands}");
    }
}

#[test]
fn a_piece_that_goes_round_is_told_the_beats_the_mixer_goes_over_at() {
    let mut hall = climbing(&ranged(0.7, 2.7));

    hall.seconds(5.2);

    assert_eq!(
        hall.is_kept("heard"),
        "calm:1.1 calm:1.2 calm:1.3 calm:1.4 calm:2.1 calm:2.2 calm:1.3 calm:1.4 calm:2.1 \
         calm:2.2 calm:1.3 "
    );

    let mut hall = climbing(&ranged(0.7, 2.7));

    hall.seconds(2.6);
    hall.changes("fight", |music| music.plays = true);
    hall.seconds(0.8);

    let went = hall
        .heard
        .iter()
        .position(|sample| (sample - FIGHT).abs() < 2e-3)
        .expect("it went over");
    let went = went as f64 / f64::from(RATE);

    assert!((went - 3.0).abs() < 0.02, "{went}");
}

fn once_gone_round(seconds: f64) -> f64 {
    if seconds < 3.0 {
        seconds
    } else {
        1.0 + (seconds - 1.0) % 2.0
    }
}

#[test]
fn a_save_of_a_piece_that_goes_round_comes_back_to_where_in_it_it_was() {
    for saved_at in [0.5, 2.0, 6.5] {
        let mut hall = climbing(ROUND);

        hall.seconds(saved_at);

        let place = once_gone_round(saved_at + 0.05);

        assert_at(&mut hall, place, "before the save");

        let scene = read(ROUND, &hall.game);
        let section = saved(&mut hall.game, &scene);

        let mut back = Hall::around(come_back(&section, scene));

        back.sounds.lends("climbs.wav", &climbs());
        back.seconds(0.4);

        let came_to = back.music_of("calm").seconds;
        let gone_by = (came_to - place).rem_euclid(2.0);

        assert!((0.2..0.5).contains(&gone_by), "{place} {came_to}");

        assert_at(&mut back, once_gone_round(came_to + 0.05), "after it");
        back.seconds(2.45);
        assert_at(
            &mut back,
            once_gone_round(came_to + 2.55),
            "once it has gone round",
        );
    }
}

#[test]
fn a_place_a_script_writes_past_the_range_is_taken_as_gone_round() {
    let mut hall = climbing(ROUND);

    hall.seconds(0.5);
    hall.does(r#"let calm = find("calm"); calm.music.seconds = 3.5;"#);
    hall.seconds(0.2);

    assert_at(&mut hall, 1.75, "past the end of the range");

    hall.changes("calm", |music| music.seconds = 0.25);
    hall.seconds(0.2);

    assert_at(&mut hall, 0.5, "before the range");

    hall.changes("calm", |music| music.seconds = 2.5);
    hall.seconds(0.7);

    assert_at(&mut hall, 1.25, "within it");
}

#[test]
fn a_tape_tells_a_script_the_same_bars_past_a_change_of_tempo() {
    let scene = format!(
        "{ROUND}\n[entities.calm-waltz]\nparent = \"calm\"\n\
         meter = {{ bar = 2, tempo = 240.0, beats = 3 }}\n"
    );

    let mut hall = climbing(&scene);
    let mut again = with_the_band(Game::default());

    let read = read(&scene, &again);

    hall.game.record();
    hall.seconds(2.6);

    let asked = hall.is_kept("asked");

    hall.seconds(1.0);
    again.begin(&read).expect("it begins");

    let tape = hall.game.recorded();

    for (frame, taped) in tape.iter().enumerate() {
        again.replay(taped);

        if frame == 51 {
            assert_eq!(kept(&again, "asked"), asked);
        }
    }

    assert!(asked.starts_with("2.3 "), "{asked}");
    assert_eq!(kept(&again, "heard"), hall.is_kept("heard"));
    assert_eq!(kept(&again, "asked"), hall.is_kept("asked"));
}

#[derive(Clone, Default)]
struct Warned(Arc<AtomicUsize>);

impl<S: Subscriber> Layer<S> for Warned {
    fn on_event(&self, event: &Event<'_>, _: Context<'_, S>) {
        let metadata = event.metadata();

        if *metadata.level() == Level::WARN
            && metadata.target().starts_with("laurus_runtime::music")
        {
            self.0.fetch_add(1, Ordering::Relaxed);
        }
    }
}

fn warned(does: impl FnOnce()) -> usize {
    let warned = Warned::default();

    with_default(registry().with(warned.clone()), does);
    warned.0.load(Ordering::Relaxed)
}

#[test]
fn a_range_that_makes_no_sense_is_the_whole_piece_and_is_said_once() {
    for (from, to) in [(3.0, 1.0), (1.0, 1.05), (0.0, 9.0), (5.0, 0.0), (1.0, 4.5)] {
        let said = warned(|| {
            let mut hall = climbing(&ranged(from, to));

            hall.seconds(4.45);
            assert_at(&mut hall, 0.5, "it went round whole");

            hall.shares("calm-all", |layer| layer.decibels = -6.0);
            hall.does(
                r#"
                    let more = make("calm-more");

                    more.parent = find("calm");
                    more.layer = #{ file: "low.wav", share: 0.0, over: 0.0 };
                "#,
            );
            hall.seconds(0.5);
        });

        assert_eq!(said, 1, "{from} {to}");
    }
}

#[test]
fn a_range_written_for_a_piece_that_does_not_loop_is_heard_right_through_and_says_nothing() {
    for (from, to) in [(1.0, 2.0), (3.0, 1.0)] {
        let said = warned(|| {
            let mut hall = climbing(
                &ranged(from, to).replace("tempo = 120.0, loops_from", "loops = false, loops_from"),
            );

            hall.seconds(3.45);
            assert_at(&mut hall, 3.5, "past the range");
            hall.seconds(0.7);

            assert!(!hall.music_of("calm").plays);
        });

        assert_eq!(said, 0, "{from} {to}");
    }
}

fn hangs_a_change(hall: &mut Hall, id: Option<&str>, bar: u32, tempo: f32) -> Entity {
    let change = MeterChangePart {
        bar,
        tempo,
        beats: 4,
    };
    let of = hall.game.world.spawn(change).id();

    if let Some(id) = id {
        hall.game
            .world
            .entity_mut(of)
            .insert(Id::new(id).expect("an id"));
    }

    let calm = entity(&hall.game, "calm");

    hall.game.world.entity_mut(of).insert(ChildOf(calm));
    of
}

fn tempos(hall: &Hall) -> Vec<f64> {
    meter_changes(&hall.game.world, entity(&hall.game, "calm"))
        .iter()
        .map(|change| change.tempo)
        .collect()
}

#[test]
fn of_more_changes_of_tempo_than_are_taken_the_earliest_bars_hold() {
    let mut hall = climbing(ROUND);

    for bar in (2..=21).rev() {
        hangs_a_change(&mut hall, None, bar, 100.0 + bar as f32);
    }

    let wanted: Vec<f64> = (102..118).map(f64::from).collect();

    assert_eq!(tempos(&hall), wanted);
}

#[test]
fn two_changes_of_tempo_at_one_bar_are_taken_by_id_whichever_way_they_hang() {
    for hung in [["early", "late"], ["late", "early"]] {
        let mut hall = climbing(ROUND);

        for id in hung {
            hangs_a_change(
                &mut hall,
                Some(id),
                2,
                if id == "late" { 150.0 } else { 90.0 },
            );
        }

        assert_eq!(tempos(&hall), [90.0, 150.0], "{hung:?}");
    }
}

#[test]
fn a_change_of_tempo_with_no_id_is_taken_after_those_with_one_and_as_it_hangs() {
    for turned in [false, true] {
        let mut hall = climbing(ROUND);

        let calm = entity(&hall.game, "calm");
        let mut nameless = [90.0, 150.0].map(|tempo| {
            hall.game
                .world
                .spawn(MeterChangePart {
                    bar: 2,
                    tempo,
                    beats: 4,
                })
                .id()
        });

        if turned {
            nameless.reverse();
        }

        for of in nameless {
            hall.game.world.entity_mut(of).insert(ChildOf(calm));
        }

        hangs_a_change(&mut hall, Some("named"), 2, 60.0);

        let wanted = if turned {
            [60.0, 150.0, 90.0]
        } else {
            [60.0, 90.0, 150.0]
        };

        assert_eq!(tempos(&hall), wanted);
    }
}

#[test]
fn a_range_or_a_change_of_tempo_edited_while_the_piece_plays_is_taken_where_it_is() {
    let mut hall = climbing(ROUND);

    hall.seconds(5.45);
    assert_at(&mut hall, 1.5, "after turns");

    hall.changes("calm", |music| music.loops_to = 3.5);

    let told = hall.is_kept("heard").len();

    hall.seconds(0.5);
    assert_at(&mut hall, 2.05, "with a later end");

    assert!(
        hall.is_kept("heard").len() - told <= "calm:1.1 ".len() * 2,
        "{}",
        &hall.is_kept("heard")[told..]
    );

    hall.seconds(1.95);
    assert_at(&mut hall, 1.55, "and round by it");

    hangs_a_change(&mut hall, Some("waltz"), 2, 240.0);
    hall.seconds(0.5);
    assert_at(&mut hall, 2.1, "with another tempo");

    hall.changes("calm", |music| {
        music.loops_from = 0.0;
        music.loops_to = 0.0;
    });
    hall.seconds(1.5);
    assert_at(&mut hall, 3.65, "with no range");
    hall.seconds(0.5);
    assert_at(&mut hall, 0.2, "round the whole");

    assert_eq!(
        hall.game.world.resource::<HeardOfMusic>().leads,
        Some(entity(&hall.game, "calm"))
    );
}
