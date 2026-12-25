use std::{
    f32::consts::TAU,
    fs,
    path::Path,
    time::{Duration, Instant},
};

use glam::{DVec3, Mat3};
use laurus_audio::{Clip, Ears, Piece, RATE, desk_and_mixer};
use laurus_physics::{Body, Fluid, Solid, Walker};
use laurus_scene::{Id, Place, Scene, Standing, Water, Weather, Written};
use laurus_script::{Faults, Scripts};

use super::{
    A_SIXTIETH_OF_A_SECOND, A_TWENTIETH, EARS, Held, Room, at, in_a_storm, ringing_on, steepest,
};
use crate::{
    game::Game,
    roots::Roots,
    sound::{
        Sound, Sounds,
        engine::Engine,
        storm::{Storm, THUNDER},
    },
    watch::Watcher,
};

const LOW: f32 = 250.0;
const HIGH: f32 = 4000.0;
const ACROSS: f32 = 29.5;
const SETTLES_FOR: usize = 24;
const LISTENS_FOR: usize = 6;
const DRY_FROM_TEN_METRES: f32 = -20.0;
const A_GALE: &str = r#"
laurus = "scene"
version = 1

[wind]
speed = 14.0

[entities.sea]
place = {}
water = { wide = 200.0, long = 200.0 }

[entities.bell]
place.at = [0.0, 4.0, -8.0]
sound = { file = "bell.wav", loops = true }
"#;
const A_SEA: &str = "water = { wide = 200.0, long = 200.0, ripples = 0.0 }";

fn hums(room: &mut Room, hertz: f32) {
    let samples = (0..RATE)
        .map(|frame| (TAU * (hertz * frame as f32 / RATE as f32).fract()).sin())
        .collect();
    let tone = Clip::of(RATE, 1, samples).expect("a clip");

    room.sounds
        .pieces
        .insert("bell.wav".to_owned(), Held::Here(Piece::Clip(tone.into())));
}

fn ears_at(at: DVec3) -> Ears {
    Ears { at, ..EARS }
}

fn passes_to(room: &mut Room, ears: &Ears, passed: Duration) -> Vec<f32> {
    let frames = (passed.as_secs_f64() * f64::from(RATE)).round() as usize;
    let mut samples = vec![0.0; frames * 2];

    room.game.advance(passed);
    room.sounds.hear(
        &mut room.game.world,
        Some(&mut room.desk),
        (ears, 1.0),
        &[],
        passed,
    );
    room.mixer.fill(&mut samples);

    samples
}

fn decibels_to(room: &mut Room, ears: DVec3, hertz: f32) -> f32 {
    hums(room, hertz);

    let ears = ears_at(ears);

    for _ in 0..SETTLES_FOR {
        passes_to(room, &ears, A_TWENTIETH);
    }

    let heard: Vec<f32> = (0..LISTENS_FOR)
        .flat_map(|_| passes_to(room, &ears, A_TWENTIETH))
        .collect();
    let strength = heard.iter().map(|sample| sample * sample).sum::<f32>() / heard.len() as f32;

    10.0 * (strength * 4.0).max(1e-14).log10()
}

pub(super) fn lies_in_a_sea(entities: impl IntoIterator<Item = (&'static str, Written)>) -> Room {
    let sea = written(A_SEA);

    Room::with(entities.into_iter().chain([("sea", sea)]))
}

fn written(part: &str) -> Written {
    let scene =
        format!("laurus = \"scene\"\nversion = 1\n\n[entities.one]\nplace = {{}}\n{part}\n");
    let game = Game::default();

    Scene::read(&scene, game.registry())
        .expect("a scene")
        .entities
        .into_values()
        .next()
        .expect("an entity")
}

fn is_near(found: f32, wanted: f32) -> bool {
    (found - wanted).abs() < 0.6
}

#[test]
fn each_of_the_four_ways_over_the_face_of_a_sea_is_told_by_where_the_sound_and_the_ears_are() {
    let farther = 20.0 * (11.662_f32 / 10.0).log10();
    let wet = [-0.6, -26.3];
    let heard = |sound: f64, ears: f64| {
        [LOW, HIGH].map(|hertz| {
            let mut room = lies_in_a_sea([("bell", at([0.0, sound, -10.0]).with(&ringing_on()))]);

            decibels_to(&mut room, DVec3::Y * ears, hertz) - DRY_FROM_TEN_METRES
        })
    };

    let [both_dry, both_wet, from_above, from_below] =
        [(3.0, 3.0), (-3.0, -3.0), (3.0, -3.0), (-3.0, 3.0)]
            .map(|(sound, ears)| heard(sound, ears));

    for band in 0..2 {
        let across = ACROSS + farther;

        assert!(is_near(both_dry[band], 0.0), "{both_dry:?}");
        assert!(is_near(both_wet[band], wet[band]), "{both_wet:?}");
        assert!(
            is_near(from_above[band], wet[band] - across),
            "{from_above:?}"
        );
        assert!(is_near(from_below[band], -across), "{from_below:?}");
    }
}

#[test]
fn a_sound_at_the_face_is_heard_on_both_sides_and_comes_through_as_it_nears_it() {
    let to_wet_ears = |height: f64| {
        let mut room = lies_in_a_sea([("bell", at([0.0, height, -10.0]).with(&ringing_on()))]);

        decibels_to(&mut room, DVec3::Y * -3.0, LOW)
    };

    let [at_it, halfway, clear_of_it] = [0.0, 0.25, 0.5].map(to_wet_ears);

    assert!(
        is_near(at_it - clear_of_it, ACROSS),
        "{at_it} {clear_of_it}"
    );
    assert!(
        is_near(halfway - clear_of_it, ACROSS / 2.0),
        "{halfway} {clear_of_it}"
    );
}

#[test]
fn who_wades_and_speaks_is_heard_in_the_air_until_all_of_them_is_under() {
    let to_dry_ears = |feet: f64| {
        let speaker = at([0.0, feet, -10.0])
            .with(&Walker::default())
            .with(&ringing_on());
        let bed = at([0.0, feet - 0.5, -10.0]).with(&Solid {
            size: [4.0, 1.0, 4.0],
            ..Solid::default()
        });

        let mut room = lies_in_a_sea([("speaker", speaker), ("bed", bed)]);

        decibels_to(&mut room, DVec3::Y * 2.0, LOW)
    };

    let [wades, is_under] = [-1.0, -4.0].map(to_dry_ears);

    assert!(wades > DRY_FROM_TEN_METRES - 2.0, "{wades}");
    assert!(is_under < DRY_FROM_TEN_METRES - ACROSS, "{is_under}");
}

#[test]
fn the_engine_of_a_hull_that_floats_is_heard_above_and_below_and_another_sound_on_it_above() {
    let heard = |is_an_engine: bool, ears: f64| {
        let hull = at([0.0, 0.0, -10.0])
            .with(&Solid {
                size: [2.0, 1.0, 4.0],
                density: 500.0,
                ..Solid::default()
            })
            .with(&Body::default());
        let motor = Written {
            parent: Some(Id::new("hull").expect("an id")),
            ..at([0.0, 0.8, 0.0]).with(&ringing_on())
        };
        let motor = if is_an_engine {
            motor.with(&Engine::default())
        } else {
            motor
        };

        let floats_it = Written {
            parent: Some(Id::new("sea").expect("an id")),
            ..at([0.0, -10.0, 0.0])
                .with(&Solid {
                    size: [200.0, 20.0, 200.0],
                    ..Solid::default()
                })
                .with(&Fluid::default())
        };
        let mut room = lies_in_a_sea([("hull", hull), ("motor", motor), ("floats", floats_it)]);

        decibels_to(&mut room, DVec3::Y * ears, LOW)
    };

    let [above, below] = [2.0, -2.0].map(|ears| heard(true, ears));
    let [sung_above, sung_below] = [2.0, -2.0].map(|ears| heard(false, ears));

    assert!((above - below).abs() < 8.0, "{above} {below}");
    assert!(sung_above - sung_below > 25.0, "{sung_above} {sung_below}");
}

#[test]
fn what_is_heard_everywhere_is_as_before_unless_it_says_which_side_it_is_on() {
    let heard = |everywhere_in: &str, ears: f64| {
        let all_around = Sound {
            everywhere: true,
            everywhere_in: everywhere_in.to_owned(),
            ..ringing_on()
        };
        let mut room = lies_in_a_sea([("bell", at([0.0; 3]).with(&all_around))]);

        decibels_to(&mut room, DVec3::Y * ears, LOW)
    };

    let [either_above, either_below] = [2.0, -2.0].map(|ears| heard("either", ears));
    let [air_above, air_below] = [2.0, -2.0].map(|ears| heard("air", ears));
    let [water_above, water_below] = [2.0, -2.0].map(|ears| heard("water", ears));

    assert_eq!(either_above, either_below);
    assert_eq!(either_above, air_above);
    assert!(is_near(air_above - air_below, ACROSS + 0.6), "{air_below}");
    assert!(water_above < -100.0, "{water_above}");
    assert!(is_near(either_above - water_below, 0.6), "{water_below}");
}

#[test]
fn rain_is_dull_from_below_and_thunder_a_murmur() {
    let stormy = Weather {
        rain: 1.0,
        flashes: 4.0,
        ..Weather::default()
    };
    let thunder = Storm {
        of: THUNDER.to_owned(),
        ..Storm::default()
    };
    let loudest = |storm: &Storm, height: f64| {
        let mut room = in_a_storm(&stormy, storm, &[]);

        room.game.world.spawn((
            Water {
                ripples: 0.0,
                ..Water::default()
            },
            Place {
                at: [0.0, height, 0.0],
                ..Place::default()
            },
            Standing {
                at: DVec3::Y * height,
                turned: Mat3::IDENTITY,
            },
        ));

        (0..600)
            .map(|_| room.passes(true))
            .skip(10)
            .fold(0.0, f32::max)
    };

    let [rain_above, rain_below] = [-2.0, 2.0].map(|height| loudest(&Storm::default(), height));
    let [thunder_above, thunder_below] = [-2.0, 2.0].map(|height| loudest(&thunder, height));

    assert!(
        rain_below > 0.1 * rain_above && rain_below < 0.7 * rain_above,
        "{rain_above} {rain_below}"
    );
    assert!(thunder_above > 0.02, "{thunder_above}");
    assert!(
        thunder_below < 0.05 * thunder_above,
        "{thunder_above} {thunder_below}"
    );
}

#[test]
fn water_that_neither_is_in_leaves_every_sample_as_it_was() {
    let heard = |entities: Vec<(&'static str, Written)>| {
        let mut room = Room::with(
            entities
                .into_iter()
                .chain([("bell", at([1.0, 0.5, -3.0]).with(&ringing_on()))]),
        );

        (0..20)
            .flat_map(|_| passes_to(&mut room, &EARS, A_TWENTIETH))
            .collect::<Vec<f32>>()
    };
    let sea = written(A_SEA).with(&Place {
        at: [0.0, -4.0, 0.0],
        ..Place::default()
    });

    assert_eq!(heard(vec![("sea", sea)]), heard(Vec::new()));
}

fn dives(frames_a_second: u32) -> Vec<f32> {
    let mut room = lies_in_a_sea([
        ("bell", at([2.0, 1.0, -3.0]).with(&ringing_on())),
        ("buoy", at([-2.0, -3.0, -3.0]).with(&ringing_on())),
    ]);
    let a_frame = Duration::from_secs(1) / frames_a_second;
    let mut heard = Vec::new();

    hums(&mut room, 200.0);

    for frame in 0..frames_a_second * 3 {
        let gone = f64::from(frame + 1) / f64::from(frames_a_second);
        let ears = ears_at(DVec3::Y * 1.5 * (gone * std::f64::consts::TAU / 2.0).cos());
        let samples = passes_to(&mut room, &ears, a_frame);

        heard.extend(samples.iter().step_by(2));
    }

    heard
}

#[test]
fn ears_go_under_and_come_up_without_a_click_and_alike_at_any_frame_rate() {
    let [at_30, at_60, at_144] = [30, 60, 144].map(dives);

    let loudest_of_a_tenth = |heard: &[f32]| -> Vec<f32> {
        heard
            .chunks(RATE as usize / 10)
            .map(|tenth| tenth.iter().fold(0.0, |most: f32, one| one.abs().max(most)))
            .collect()
    };
    let loudest = at_60.iter().fold(0.0, |most: f32, one| one.abs().max(most));

    for heard in [&at_30, &at_60, &at_144] {
        let at_most = loudest * TAU * 200.0 / RATE as f32;

        assert!(
            steepest(&heard[2400..]) < 1.1 * at_most,
            "{} {at_most}",
            steepest(heard)
        );
    }

    for other in [&at_30, &at_144] {
        for (one, other) in loudest_of_a_tenth(&at_60)
            .iter()
            .zip(loudest_of_a_tenth(other))
        {
            assert!(
                (one - other).abs() < 0.12 * loudest,
                "{one} {other} of {loudest}"
            );
        }
    }
}

#[test]
fn a_wave_that_washes_over_the_ears_is_heard_to_wash_over_them() {
    let game = Game::default();
    let scene = Scene::read(A_GALE, game.registry()).expect("a scene");
    let mut room = Room::of(&scene);
    let mut heard_at = Vec::new();

    for _ in 0..400 {
        passes_to(&mut room, &EARS, A_TWENTIETH);
        heard_at.push(room.sounds.flooded.share());
    }

    let under = heard_at.iter().filter(|share| **share > 0.9).count();
    let above = heard_at.iter().filter(|share| **share < 0.1).count();
    let farthest_in_a_frame = heard_at
        .windows(2)
        .map(|two| (two[1] - two[0]).abs())
        .fold(0.0, f32::max);

    assert!(under > 20 && above > 20, "{under} {above}");
    assert!(farthest_in_a_frame < 0.4, "{farthest_in_a_frame}");
}

#[test]
fn a_scene_left_under_water_begins_the_next_one_dry() {
    let mut room = lies_in_a_sea([("bell", at([0.0, -3.0, -10.0]).with(&ringing_on()))]);

    decibels_to(&mut room, DVec3::Y * -3.0, LOW);

    assert_eq!(room.sounds.flooded.share(), 1.0);

    room.sounds.fall_silent(Some(&mut room.desk));

    assert_eq!(room.sounds.flooded.share(), 0.0);

    passes_to(&mut room, &ears_at(DVec3::Y * 3.0), A_TWENTIETH);

    assert_eq!(room.sounds.flooded.share(), 0.0);
}

const SECONDS_OF_EACH_TURN: usize = 7;
const TURNS: usize = 7;
const TURNS_LAST: usize = 2 * RATE as usize * SECONDS_OF_EACH_TURN;

struct Banded {
    whole: f32,
    lows: f32,
    highs: f32,
}

fn banded(samples: &[f32]) -> Banded {
    let below = |hertz: f32| {
        let follows = 1.0 - (-TAU * hertz / RATE as f32).exp();

        samples
            .iter()
            .scan([0.0; 2], |held, sample| {
                held[0] += (sample - held[0]) * follows;
                held[1] += (held[0] - held[1]) * follows;

                Some(held[1])
            })
            .collect::<Vec<f32>>()
    };
    let decibels = |of: &mut dyn Iterator<Item = f32>| {
        10.0 * (of.map(|one| one * one).sum::<f32>() / samples.len() as f32)
            .max(1e-14)
            .log10()
    };
    let not_high = below(3000.0);

    Banded {
        whole: decibels(&mut samples.iter().copied()),
        lows: decibels(&mut below(200.0).into_iter()),
        highs: decibels(&mut samples.iter().zip(not_high).map(|(one, low)| one - low)),
    }
}

fn plays_the_sample_of_a_dive() -> Vec<f32> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenes");
    let written = |file: &str| fs::read_to_string(folder.join(file)).expect("a sample");
    let mut game = Game::default();

    let scene = Scene::read(&written("dive.toml"), game.registry()).expect("a scene");

    game.world
        .resource_mut::<Scripts>()
        .read("scripts/dive.rhai", &written("scripts/dive.rhai"))
        .expect("a script");
    game.begin(&scene).expect("it begins");

    let roots = Roots::of(&folder.join("dive.toml"), None, Path::new(""));
    let mut sounds = Sounds::within(roots.clone(), &Watcher::within(roots));

    for sound in game.world.query::<&Sound>().iter(&game.world) {
        sounds.asks_for_every_file_of(sound);
    }

    sounds.wait_for_what_is_being_read();

    let (desk, mixer) = desk_and_mixer();

    let mut room = Room {
        game,
        sounds,
        desk,
        mixer,
    };

    let eyes = room.entity("eyes");
    let mut heard = Vec::new();

    for _ in 0..TURNS * SECONDS_OF_EACH_TURN * 20 {
        let at = room
            .game
            .world
            .get::<Standing>(eyes)
            .expect("the eyes stand")
            .at;

        heard.extend(passes_to(&mut room, &ears_at(at), A_TWENTIETH));
    }

    let faults = &room.game.world.resource::<Faults>().0;

    assert!(faults.is_empty(), "{faults:?}");

    heard
}

#[test]
fn the_sample_of_a_dive_lets_water_and_four_treatments_be_told_from_the_air() {
    let heard = plays_the_sample_of_a_dive();
    let turns: Vec<Banded> = heard
        .chunks(TURNS_LAST)
        .map(|turn| {
            let left: Vec<f32> = turn[TURNS_LAST / 2..].iter().step_by(2).copied().collect();

            banded(&left)
        })
        .collect();

    let [air, water, _, telephone, radio, door, ringing] = &turns[..] else {
        panic!("{} turns", turns.len());
    };

    assert!(water.whole < air.whole - 10.0 && water.highs < air.highs - 9.0);
    assert!(telephone.lows < air.lows - 5.0 && radio.lows < air.lows - 5.0);
    assert!((telephone.whole - air.whole).abs() < 3.0);
    assert!(radio.whole > telephone.whole);
    assert!(door.highs < air.highs - 4.0 && door.lows > telephone.lows + 2.0);
    assert!(ringing.whole < air.whole - 10.0);
}

const MANY: usize = 300;
const FRAMES_MEASURED: usize = 400;

fn many_about(face: Option<f64>) -> Room {
    let sea = face.map(|height| {
        format!(
            "[wind]\nspeed = 12.0\n\n[entities.sea]\nplace.at = [0.0, {height:.1}, 0.0]\nwater = {{ wide = 400.0, long = 400.0 }}\n\n"
        )
    });
    let sounds: String = (0..MANY)
        .map(|sound| {
            let [x, z] = [sound % 20, sound / 20].map(|step| step as f64 * 6.0 - 57.0);
            let y = (sound % 7) as f64 * 0.5 - 1.5;

            format!(
                "[entities.bell-{sound}]\nplace.at = [{x:.1}, {y:.1}, {z:.1}]\nsound = {{ file = \"bell.wav\", loops = true }}\n\n"
            )
        })
        .collect();
    let scene = format!(
        "laurus = \"scene\"\nversion = 1\n\n{}{sounds}",
        sea.unwrap_or_default()
    );
    let game = Game::default();

    Room::of(&Scene::read(&scene, game.registry()).expect("a scene"))
}

#[test]
#[ignore = "it measures and proves nothing"]
fn what_waves_among_many_sounds_cost_a_frame() {
    let mut rooms = [
        ("no water", None, 2.0),
        ("a sea far below", Some(-50.0), 2.0),
        ("waves among them", Some(0.0), 2.0),
        ("waves among them, heard from below", Some(0.0), -4.0),
    ]
    .map(|(said, face, ears)| (said, many_about(face), ears, Vec::new()));

    for frame in 0..FRAMES_MEASURED {
        for (_, room, height, spent) in &mut rooms {
            let ears = ears_at(DVec3::new(frame as f64 * 0.1 - 20.0, *height, 0.0));

            room.game.advance(A_SIXTIETH_OF_A_SECOND);

            let began = Instant::now();

            room.sounds.hear(
                &mut room.game.world,
                Some(&mut room.desk),
                (&ears, 1.0),
                &[],
                A_SIXTIETH_OF_A_SECOND,
            );
            spent.push(began.elapsed().as_secs_f64() * 1e3);
            room.mixer.fill(&mut [0.0; 1600]);
        }
    }

    for (said, _, _, spent) in &mut rooms {
        spent.sort_by(f64::total_cmp);
        println!(
            "{MANY} sounds, {said}: {:.3} ms at best, {:.3} ms in the middle",
            spent[0],
            spent[spent.len() / 2]
        );
    }
}

const A_POND_OF_A_FLAT_SCENE: &str = r#"
laurus = "scene"
version = 1

[flat]

[entities.pond]
place.at = [0.0, -2.0, 0.0]
solid = { size = [200.0, 4.0, 1.0], lets_through = true }
fluid = {}

[entities.bell]
place.at = [0.0, 2.0, 0.0]
sound = { file = "bell.wav", loops = true }
"#;

#[test]
fn a_pond_of_a_flat_scene_takes_from_what_is_heard_from_the_side_alone() {
    let heard_under_the_face = |scene: &str| {
        let game = Game::default();
        let mut room = Room::of(&Scene::read(scene, game.registry()).expect("a scene"));

        decibels_to(&mut room, DVec3::new(0.0, -2.0, 10.0), LOW)
    };
    let from_above = A_POND_OF_A_FLAT_SCENE.replace("[flat]", "[flat]\nfalls = false");

    let lost = heard_under_the_face(&from_above) - heard_under_the_face(A_POND_OF_A_FLAT_SCENE);

    assert!((ACROSS..ACROSS + 1.0).contains(&lost), "{lost}");
}
