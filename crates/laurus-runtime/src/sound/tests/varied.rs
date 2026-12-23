use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    path::Path,
    process,
    sync::Arc,
    time::Duration,
};

use laurus_audio::{Clip, Piece};
use laurus_scene::{Id, Known, Part, Scene, Value};
use laurus_script::{Faults, Script, Scripts};

use super::{A_TWENTIETH, EARS, Held, Room, SILENT, Sound, at};
use crate::{
    course::Kept,
    game::Game,
    prefabs::PrefabFiles,
    regions::with_the_regions,
    roots::Roots,
    saves::{Saved, taken},
    sound::{
        Sounds,
        turns::{Played, which_of},
    },
    stage::begun_or_come_back,
    watch::Watcher,
};

const RATE: u32 = 8000;
const STEPS: [(&str, f32); 4] = [
    ("one.wav", 0.12),
    ("two.wav", 0.22),
    ("three.wav", 0.17),
    ("four.wav", 0.31),
];
const ALL: &str = "one.wav\ntwo.wav\nthree.wav\nfour.wav";

fn of_steps() -> impl Iterator<Item = (&'static str, Piece)> {
    STEPS.into_iter().map(|(file, seconds)| {
        let samples = (0..(RATE as f32 * seconds) as usize)
            .map(|frame| 0.5 * (frame as f32 * 0.7).sin())
            .collect();

        let clip = Clip::of(RATE, 1, samples).expect("a clip");

        (file, Piece::Clip(Arc::new(clip)))
    })
}

fn stepping(files: &str) -> Sound {
    Sound {
        file: files.to_owned(),
        ..Sound::default()
    }
}

fn a_room(sound: &Sound) -> Room {
    with_the_steps(Room::with([("step", at([0.0, 0.0, -1.0]).with(sound))]))
}

fn with_the_steps(mut room: Room) -> Room {
    for (file, piece) in of_steps() {
        room.sounds.lends(file, &piece);
    }

    room
}

fn playing(room: &Room, of: &str) -> Option<(u32, String)> {
    let playing = room.sounds.playing.get(&room.entity(of))?;

    Some((playing.turn, playing.file.clone()))
}

fn begun_times(room: &mut Room, times: usize) -> Vec<String> {
    let mut taken = Vec::new();

    while taken.len() < times {
        if !room.sound("step").plays {
            room.sound("step").plays = true;
        }

        let before = room.sound("step").turn;

        room.passes(true);
        taken.extend(playing(room, "step").map(|(_, file)| file));

        while room.sound("step").turn == before {
            room.passes(true);
        }
    }

    taken
}

fn is_never_twice_running(taken: &[String]) -> bool {
    taken.windows(2).all(|two| two[0] != two[1])
}

#[test]
fn a_sound_of_several_files_plays_another_each_time_it_begins_and_all_of_them_in_time() {
    for files in ["one.wav\ntwo.wav", "one.wav\ntwo.wav\nthree.wav", ALL] {
        let mut room = a_room(&stepping(files));

        let taken = begun_times(&mut room, 24);
        let of_them: BTreeSet<&str> = taken.iter().map(String::as_str).collect();

        assert!(is_never_twice_running(&taken), "{taken:?}");
        assert_eq!(of_them, files.lines().collect());
    }
}

#[test]
fn a_sound_of_one_file_that_strays_by_nothing_never_counts_its_turns() {
    let mut room = a_room(&stepping("one.wav"));

    for _ in 0..4 {
        room.sound("step").plays = true;

        for _ in 0..6 {
            room.passes(true);
        }
    }

    assert!(!room.sound("step").plays);
    assert_eq!(room.sound("step").turn, 0);
}

#[test]
fn a_sound_cut_off_has_had_its_turn_and_one_set_to_another_turn_begins_anew_with_that_one() {
    let mut room = a_room(&stepping(ALL));

    room.passes(true);

    let first = playing(&room, "step").expect("it plays");

    room.sound("step").plays = false;
    room.passes(true);
    room.passes(true);

    assert_eq!(room.sound("step").turn, 1);

    room.sound("step").plays = true;
    room.passes(true);

    let next = playing(&room, "step").expect("it plays");

    assert_eq!((first.0, next.0), (0, 1));
    assert_ne!(first.1, next.1);

    room.sound("step").turn = 7;

    assert!(room.passes(true) > 0.01);
    assert_eq!(
        playing(&room, "step"),
        Some((7, STEPS[which_of("step", 7, STEPS.len())].0.to_owned()))
    );
}

fn heard_going_round(frames_a_second: u32) -> (Vec<String>, Vec<f32>) {
    let mut room = a_room(&Sound {
        loops: true,
        ..stepping(ALL)
    });

    let a_frame = Duration::from_secs(1) / frames_a_second;
    let mut taken: BTreeMap<u32, String> = BTreeMap::new();
    let mut loudest = Vec::new();

    for _ in 0..frames_a_second * 4 {
        let mut samples = vec![0.0; (48_000 / frames_a_second) as usize * 2];

        room.game.advance(a_frame);
        room.sounds.hear(
            &mut room.game.world,
            Some(&mut room.desk),
            (&EARS, 1.0),
            &[],
            a_frame,
        );
        room.mixer.fill(&mut samples);
        taken.extend(playing(&room, "step"));
        loudest.push(
            samples
                .iter()
                .fold(0.0, |most, sample| sample.abs().max(most)),
        );
    }

    (taken.into_values().collect(), loudest)
}

#[test]
fn several_files_that_go_round_follow_one_another_without_a_gap_and_alike_at_any_frame_rate() {
    let [(at_20, _), (at_60, loudest), (at_144, _)] = [20, 60, 144].map(heard_going_round);

    let together = at_20.len().min(at_60.len()).min(at_144.len()) - 1;

    assert!(together > 15);
    assert!(is_never_twice_running(&at_60), "{at_60:?}");
    assert_eq!(at_20[..together], at_60[..together]);
    assert_eq!(at_144[..together], at_60[..together]);
    assert!(
        loudest[2..].iter().all(|loud| *loud > 10.0 * SILENT),
        "{loudest:?}"
    );
}

#[test]
fn a_file_that_is_missing_among_several_is_never_taken_and_with_none_there_the_sound_is_over() {
    let mut room = a_room(&stepping("one.wav\ngone.wav\nthree.wav"));
    let mut silent = a_room(&stepping("gone.wav\nlost.wav"));

    for room in [&mut room, &mut silent] {
        for file in ["gone.wav", "lost.wav"] {
            room.sounds.pieces.insert(file.to_owned(), Held::Missing);
        }
    }

    let taken = begun_times(&mut room, 9);

    silent.passes(true);

    assert!(is_never_twice_running(&taken));
    assert!(!taken.iter().any(|file| file == "gone.wav"), "{taken:?}");
    assert!(!silent.sound("step").plays);
}

#[test]
fn a_sound_waits_until_all_of_its_files_are_known_before_one_is_taken() {
    let mut room = a_room(&stepping(ALL));

    room.sounds
        .pieces
        .insert("two.wav".to_owned(), Held::Reading);

    assert!(room.passes(true) < SILENT);
    assert_eq!(playing(&room, "step"), None);

    for (file, piece) in of_steps() {
        room.sounds
            .pieces
            .insert(file.to_owned(), Held::Here(piece));
    }

    assert!(room.passes(true) > 0.01);
}

#[test]
fn how_loud_and_how_high_a_sound_strays_is_heard_and_kept_within_what_is_said() {
    let mut room = a_room(&Sound {
        volume_strays: 6.0,
        pitch_strays: 0.2,
        ..stepping("four.wav")
    });
    let mut loudness = Vec::new();

    for turn in 0..40 {
        let sound = room.sound("step");

        sound.plays = true;
        sound.turn = turn;
        room.passes(true);
        loudness.push(room.passes(true));
    }

    let mut plain = a_room(&stepping("four.wav"));

    plain.passes(true);

    let as_recorded = plain.passes(true);
    let [quietest, loudest] = loudness
        .iter()
        .fold([f32::MAX, 0.0_f32], |[least, most], loud| {
            [least.min(*loud), most.max(*loud)]
        });

    assert!(quietest > as_recorded * 0.45 && quietest < as_recorded * 0.75);
    assert!(loudest < as_recorded * 2.1 && loudest > as_recorded * 1.4);
}

#[test]
fn a_script_that_plays_several_files_hears_another_each_time_and_a_save_goes_on_from_there() {
    let scene = "laurus = \"scene\"\nversion = 1\n\n[entities.door]\nplace = {}\nsound = { file = \"\"\"\none.wav\ntwo.wav\nthree.wav\"\"\", turn = 5, plays = false }\n";
    let mut game = Game::default();

    let read = Scene::read(scene, game.registry()).expect("a scene");

    game.world
        .resource_mut::<Scripts>()
        .read(
            "rings.rhai",
            r#"fn begins() { for time in 0..7 { play("one.wav\ntwo.wav\nthree.wav", vec(0, 0, -2), 6); } play("one.wav", vec(0, 0, -2), 6); }"#,
        )
        .expect("a script");
    game.world.spawn(Script {
        file: "rings.rhai".to_owned(),
        ..Script::default()
    });

    let folder = env::temp_dir().join(format!("laurus-varied-{}", process::id()));

    fs::create_dir_all(&folder).expect("a folder");

    let files = PrefabFiles::within(Roots::of(&folder.join("door.toml"), None, &folder));
    let began = Arc::new(
        files
            .clone()
            .to_play(&read, game.registry())
            .expect("a scene"),
    );

    begun_or_come_back(&mut game, &began, files.clone(), None).expect("it begins");
    game.advance(Duration::from_millis(20));

    let mut played: Vec<(u32, String)> = game
        .world
        .query::<&Sound>()
        .iter(&game.world)
        .filter(|sound| sound.plays)
        .map(|sound| (sound.turn, sound.file.clone()))
        .collect();

    played.sort();

    let path = folder.join("save.toml");

    with_the_regions(&mut game.world, |regions, world| {
        taken(world, regions, "door.toml", &began, &Kept::default())
    })
    .written_to(&path)
    .expect("it is saved");

    let mut back = Game::default();

    let saved = Saved::read(&path, back.registry(), back.world.resource()).expect("a save");

    begun_or_come_back(&mut back, &began, files, Some(saved)).expect("it comes back");
    fs::remove_dir_all(&folder).ok();

    let door = back
        .world
        .resource::<Known>()
        .entity(&Id::new("door").expect("an id"))
        .expect("a door");
    let faults = &game.world.resource::<Faults>().0;

    assert!(faults.is_empty(), "{faults:?}");
    assert_eq!(
        played
            .iter()
            .filter(|(_, file)| file.contains('\n'))
            .map(|(turn, _)| *turn)
            .collect::<Vec<_>>(),
        (0..7).collect::<Vec<_>>()
    );
    assert_eq!(
        back.world.get::<Sound>(door).map(|sound| sound.turn),
        Some(5)
    );
    assert_eq!(
        back.world.resource::<Played>(),
        game.world.resource::<Played>()
    );
    assert_eq!(
        back.world
            .resource_mut::<Played>()
            .takes_a_turn("one.wav\ntwo.wav\nthree.wav"),
        7
    );
}

#[test]
fn a_world_that_nobody_hears_counts_the_same_turns_as_one_that_is_heard() {
    let said = |loops: bool| Sound {
        loops,
        volume_strays: 3.0,
        pitch_strays: 0.1,
        ..stepping(ALL)
    };

    for loops in [true, false] {
        let step = at([0.0, 0.0, -1.0]).with(&said(loops));
        let mut heard = with_the_steps(Room::with([("step", step.clone())]));
        let mut unheard = with_the_steps(Room::with([("step", step)]));

        for _ in 0..60 {
            heard.passes(true);
            unheard.game.advance(A_TWENTIETH);
            unheard.sounds.counts(&mut unheard.game.world, A_TWENTIETH);

            assert_eq!(unheard.sound("step"), heard.sound("step"));
        }

        assert_eq!(heard.sound("step").plays, loops);
        assert!(heard.sound("step").turn > 0);
    }
}

#[test]
fn a_sound_refuses_more_files_than_it_may_have() {
    let many: String = (0..65).map(|file| format!("{file}.ogg\n")).collect();
    let mut sound = Sound::default();

    let refused = sound.set("file", &Value::Text(many));

    assert!(refused.is_err());
    assert!(sound.file.is_empty());
}

#[test]
fn a_moment_of_a_cue_is_heard_in_the_file_whose_turn_it_is() {
    let roots = Roots::of(Path::new("nowhere/scene.toml"), None, Path::new(""));
    let mut sounds = Sounds::within(roots.clone(), &Watcher::within(roots));

    for (file, piece) in of_steps() {
        sounds.lends(file, &piece);
    }

    let mut game = Game::default();

    let of = game.world.spawn_empty().id();
    let said = Sound {
        loops: true,
        ..stepping(ALL)
    };

    let mut cued = |seconds: f64| sounds.cued((of, "step".to_owned()), &said, EARS.at, seconds);

    let [first, much_later] = [cued(0.0), cued(0.83)];

    assert_eq!(first.said.turn, 0);
    assert_eq!(much_later.said.turn, 4);
    assert!((much_later.seconds - 0.01).abs() < 1e-3, "{much_later:?}");
    assert_ne!(first.sound.file, much_later.sound.file);
}

#[test]
fn the_sample_of_chimes_rings_another_note_each_time_beside_who_speaks_now_and_then() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenes");
    let written = |file: &str| fs::read_to_string(folder.join(file)).expect("a sample");
    let mut game = Game::default();

    let scene = Scene::read(&written("chimes.toml"), game.registry()).expect("a scene");

    game.world
        .resource_mut::<Scripts>()
        .read("scripts/chimes.rhai", &written("scripts/chimes.rhai"))
        .expect("a script");
    game.begin(&scene).expect("it begins");

    let roots = Roots::of(&folder.join("chimes.toml"), None, Path::new(""));
    let mut sounds = Sounds::within(roots.clone(), &Watcher::within(roots));

    for sound in game.world.query::<&Sound>().iter(&game.world) {
        sounds.asks_for_every_file_of(sound);
    }

    sounds.wait_for_what_is_being_read();

    let [chimes, teller] = ["chimes", "teller"].map(|id| {
        game.world
            .resource::<Known>()
            .entity(&Id::new(id).expect("an id"))
            .expect("it is there")
    });
    let mut rung: BTreeMap<u32, String> = BTreeMap::new();
    let mut has_spoken = false;

    for _ in 0..20 * 24 {
        game.advance(A_TWENTIETH);
        sounds.counts(&mut game.world, A_TWENTIETH);
        has_spoken |= sounds.playing.contains_key(&teller);
        rung.extend(
            sounds
                .playing
                .get(&chimes)
                .map(|playing| (playing.turn, playing.file.clone())),
        );
    }

    let rung: Vec<String> = rung.into_values().collect();
    let notes: BTreeSet<&str> = rung.iter().map(String::as_str).collect();
    let faults = &game.world.resource::<Faults>().0;

    assert!(faults.is_empty(), "{faults:?}");
    assert!(has_spoken && !game.world.get::<Sound>(teller).expect("a voice").loops);
    assert!(is_never_twice_running(&rung), "{rung:?}");
    assert_eq!(notes.len(), 5);
}
