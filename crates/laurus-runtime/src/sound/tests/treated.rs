use std::{env, f32::consts::TAU, fs, process, sync::Arc, time::Duration};

use laurus_audio::{Clip, Piece, RATE, Treatments};
use laurus_scene::{Clock, Scene};
use laurus_script::{Faults, Script, Scripts};

use super::{A_TWENTIETH, EARS, Held, Room, Volumes, steepest};
use crate::{
    course::Kept,
    game::Game,
    prefabs::PrefabFiles,
    regions::with_the_regions,
    roots::Roots,
    saves::{Saved, taken},
    sound::{EFFECTS, VOICES, treatments::Treats},
    stage::begun_or_come_back,
};

const AT_REST: usize = 40;
pub(super) const THIN: &str = "keeps_from = 800.0, keeps_to = 3000.0, over = 0.2";

fn a_voice_and(entities: &str) -> Room {
    let written = format!(
        "laurus = \"scene\"\nversion = 1\n\n[entities.voice]\nplace.at = [0.0, 0.0, -1.0]\nsound = {{ file = \"bell.wav\", loops = true, group = \"voices\" }}\n\n{entities}"
    );
    let game = Game::default();

    let mut room = Room::of(&Scene::read(&written, game.registry()).expect("a scene"));

    hums(&mut room);

    room
}

pub(super) fn hums(room: &mut Room) {
    let samples = (0..RATE)
        .map(|frame| 0.4 * (TAU * (200.0 * frame as f32 / RATE as f32).fract()).sin())
        .collect();
    let tone = Clip::of(RATE, 1, samples).expect("a clip");

    room.sounds
        .pieces
        .insert("bell.wav".to_owned(), Held::Here(Piece::Clip(tone.into())));
}

fn reads(room: &mut Room, script: &str) {
    room.game
        .world
        .resource_mut::<Scripts>()
        .read("turns.rhai", script)
        .expect("a script");
    room.game.world.spawn(Script {
        file: "turns.rhai".to_owned(),
        ..Script::default()
    });
}

pub(super) fn decibels(strength: f32) -> f32 {
    20.0 * strength.max(1e-7).log10()
}

pub(super) fn settles(room: &mut Room) -> f32 {
    for _ in 0..AT_REST {
        room.passes(true);
    }

    decibels(room.passes(true))
}

fn treats(room: &mut Room, changes: impl FnOnce(&mut Treats)) {
    let world = &mut room.game.world;
    let mut treats = world
        .query::<&mut Treats>()
        .single_mut(world)
        .expect("a treatment");

    changes(&mut treats);
}

fn lost_to(room: &mut Room) -> f32 {
    settles(room) - settles(&mut a_voice_and(""))
}

#[test]
fn a_treatment_of_a_group_changes_what_is_of_it_and_nothing_else() {
    let of = |group: &str| {
        lost_to(&mut a_voice_and(&format!(
            "[entities.line]\ntreats = {{ group = \"{group}\", {THIN} }}\n"
        )))
    };

    assert!(of(VOICES) < -40.0, "{}", of(VOICES));
    assert!(of("all") < -40.0, "{}", of("all"));
    assert_eq!(of(EFFECTS), 0.0);
}

#[test]
fn what_a_player_hears_treated_is_treated_at_once_as_the_ears_come_back_to_them_from_another() {
    let mut room =
        a_voice_and("[entities.line]\ntreats = { group = \"all\", over = 30.0, louder = -60.0 }\n");

    let treated = settles(&mut room);

    room.sounds.lets_its_voices_go(Some(&mut room.desk));
    room.desk.treat(&Treatments::default(), true);

    let mut heard_by_another = vec![0.0; RATE as usize];

    room.mixer.fill(&mut heard_by_another);

    let back = settles(&mut room);

    assert!(treated < -60.0, "{treated}");
    assert!((back - treated).abs() < 0.5, "{back} {treated}");
}

#[test]
fn a_script_brings_a_treatment_on_and_takes_it_off() {
    let mut room = a_voice_and(&format!(
        "[entities.line]\ntreats = {{ share = 0.0, {THIN} }}\n"
    ));

    reads(
        &mut room,
        "let steps = 0; fn each_step(seconds) { steps += 1; let line = find(\"line\"); if steps == 150 { line.treats.share = 1.0; } if steps == 400 { line.treats.share = 0.0; } }",
    );

    let whole = settles(&mut room);
    let treated = settles(&mut room);

    settles(&mut room);
    settles(&mut room);

    let whole_again = settles(&mut room);
    let faults = &room.game.world.resource::<Faults>().0;

    assert!(faults.is_empty(), "{faults:?}");
    assert!(treated < whole - 40.0, "{treated} {whole}");
    assert!((whole_again - whole).abs() < 0.01, "{whole_again} {whole}");
}

const A_CALL_COMING_ON: &str = r#"
laurus = "scene"
version = 1

[entities.voice]
place.at = [0.0, 0.0, -1.0]
sound = { file = "bell.wav", loops = true, group = "voices" }

[entities.line]
treats = { share = 0.0, over = 30.0, louder = -60.0 }
"#;
const ON_THE_LINE: &str = r#"
[entities.call]
cutscene = { plays = true, lasts = 4 }

[entities.comes-on]
parent = "call"
lane = { of = "line", sets = "treats.share", keys = "0.5 0\n2.5 1" }

[entities.line]
treats = { share = 0.0, over = 0.0, louder = -60.0 }
"#;

#[test]
fn a_lane_of_a_cutscene_leads_a_treatment_alike_at_any_frame_rate() {
    let led = |frames_a_second: u32| -> Vec<f32> {
        let mut room = a_voice_and(ON_THE_LINE);
        let a_frame = Duration::from_secs(1) / frames_a_second;
        let mut heard = Vec::new();

        for _ in 0..frames_a_second * 3 {
            let mut samples = vec![0.0; 2 * (RATE / frames_a_second) as usize];

            room.game.advance(a_frame);
            room.sounds.hear(
                &mut room.game.world,
                Some(&mut room.desk),
                (&EARS, 1.0),
                &[],
                a_frame,
            );
            room.mixer.fill(&mut samples);
            heard.extend(samples.iter().step_by(2));
        }

        heard
    };
    let loudest_of_a_tenth = |heard: &[f32]| -> Vec<f32> {
        heard
            .chunks(RATE as usize / 10)
            .map(|tenth| tenth.iter().fold(0.0, |most: f32, one| one.abs().max(most)))
            .collect()
    };

    let [at_30, at_60, at_144] = [30, 60, 144].map(led);
    let whole = loudest_of_a_tenth(&at_60)[3];

    for heard in [&at_30, &at_60, &at_144] {
        let tenths = loudest_of_a_tenth(heard);
        let at_most = whole * TAU * 200.0 / RATE as f32;

        assert!((tenths[15] / whole - 0.5).abs() < 0.06, "{tenths:?}");
        assert!(tenths[28] < 0.01 * whole, "{tenths:?}");
        assert!(steepest(&heard[RATE as usize / 100..]) < 1.1 * at_most);
    }

    for other in [&at_30, &at_144] {
        for (one, other) in loudest_of_a_tenth(&at_60)
            .iter()
            .zip(loudest_of_a_tenth(other))
        {
            assert!((one - other).abs() < 0.03 * whole, "{one} {other}");
        }
    }
}

#[test]
fn a_treatment_saved_midway_is_heard_from_the_first_moment_of_the_save() {
    let folder = env::temp_dir().join(format!("laurus-treated-{}", process::id()));

    fs::create_dir_all(&folder).expect("a folder");

    let files = PrefabFiles::within(Roots::of(&folder.join("call.toml"), None, &folder));
    let mut room = a_voice_and("");

    let scene = Scene::read(A_CALL_COMING_ON, room.game.registry()).expect("a scene");
    let began = Arc::new(
        files
            .clone()
            .to_play(&scene, room.game.registry())
            .expect("a scene"),
    );

    room = Room::of(&Scene::default());
    begun_or_come_back(&mut room.game, &began, files.clone(), None).expect("it begins");
    treats(&mut room, |treats| treats.share = 0.7);

    let path = folder.join("save.toml");

    with_the_regions(&mut room.game.world, |regions, world| {
        taken(world, regions, "call.toml", &began, &Kept::default())
    })
    .written_to(&path)
    .expect("it is saved");

    let mut back = Room::of(&Scene::default());

    let saved = Saved::read(&path, back.game.registry(), back.game.world.resource());

    begun_or_come_back(&mut back.game, &began, files, Some(saved.expect("a save")))
        .expect("it comes back");
    fs::remove_dir_all(&folder).ok();
    hums(&mut back);

    let line = back.entity("line");

    assert_eq!(
        back.game.world.get::<Treats>(line),
        room.game.world.get::<Treats>(room.entity("line"))
    );

    for _ in 0..4 {
        back.passes(true);
    }

    let at_first = decibels(back.passes(true)) - settles(&mut a_voice_and(""));

    assert!(
        (at_first - 20.0 * 0.3_f32.log10()).abs() < 0.3,
        "{at_first}"
    );
}

#[test]
fn a_ringing_is_as_loud_as_it_says_follows_the_person_and_is_still_while_the_world_is() {
    let silence =
        "[entities.ears]\ntreats = { group = \"all\", rings = -40.0, rings_at = 1000.0 }\n";
    let mut room = a_voice_and(silence);

    room.sound("voice").plays = false;
    room.sound("voice").loops = false;

    let rings = settles(&mut room);

    room.game.world.resource_mut::<Clock>().is_paused = true;

    let paused = settles(&mut room);

    room.game.world.resource_mut::<Clock>().is_paused = false;
    room.game.world.resource_mut::<Volumes>().set("whole", 0.5);

    let turned_down = settles(&mut room);

    room.game.world.resource_mut::<Volumes>().set("whole", 0.0);

    let turned_off = settles(&mut room);

    treats(&mut room, |treats| treats.rings = 0.0);
    room.game.world.insert_resource(Volumes::default());

    let louder_than_may_be = settles(&mut room);

    assert!((rings + 46.0).abs() < 0.3, "{rings}");
    assert!(paused < -120.0, "{paused}");
    assert!(
        turned_down < rings - 6.0 && turned_down > rings - 15.0,
        "{turned_down}"
    );
    assert!(turned_off < -120.0, "{turned_off}");
    assert!(
        (louder_than_may_be - rings - 10.0).abs() < 0.3,
        "{louder_than_may_be}"
    );
}

#[test]
fn a_treatment_of_nothing_leaves_every_sample_as_it_was() {
    let filled = |entities: &str| {
        let mut room = a_voice_and(entities);
        let mut heard = Vec::new();

        for _ in 0..40 {
            let mut samples = vec![0.0; 4800];

            room.game.advance(A_TWENTIETH);
            room.sounds.hear(
                &mut room.game.world,
                Some(&mut room.desk),
                (&EARS, 1.0),
                &[],
                A_TWENTIETH,
            );
            room.mixer.fill(&mut samples);
            heard.extend(samples);
        }

        heard
    };
    let plain = filled("");

    assert_eq!(
        filled("[entities.line]\ntreats = { share = 0.0, driven = 30.0, rings = -30.0 }\n"),
        plain
    );
    assert_eq!(
        filled("[entities.line]\ntreats = { group = \"music\", driven = 30.0 }\n"),
        plain
    );
}

#[test]
fn a_scene_that_is_left_goes_silent_at_once_and_what_was_treated_is_not_let_out_as_it_goes() {
    let mut room =
        a_voice_and("[entities.line]\ntreats = { over = 60.0, louder = -50.0, rings = -60.0 }\n");
    let strongest = |samples: &[f32]| {
        samples
            .iter()
            .fold(0.0, |most: f32, one| one.abs().max(most))
    };

    settles(&mut room);

    let mut before = vec![0.0; 9600];
    let mut going = vec![0.0; 9600];
    let mut gone = vec![0.0; 9600];

    room.mixer.fill(&mut before);
    room.sounds.fall_silent(Some(&mut room.desk));
    room.mixer.fill(&mut going);
    room.mixer.fill(&mut gone);

    assert!(strongest(&before) > 1e-3);
    assert!(strongest(&going) < 1.01 * strongest(&before));
    assert!(strongest(&gone) < 1e-6, "{}", strongest(&gone));
}
