use std::{
    env, fs,
    path::PathBuf,
    process,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use bevy_ecs::entity::Entity;
use laurus_asset::{Cells, Goes, Slices, Tag};
use laurus_scene::{Clock, Flipbook, Sprite};
use laurus_script::{Script, Scripts};
use parking_lot::Mutex;

use super::{Played, TaggedClip, TagsOfFiles};
use crate::{
    cook::{OneCooked, cooked_ahead},
    game::Game,
    roots::Roots,
    sprites::{
        pictures_of_a_sprite,
        sheet::{InFrames, Sheet},
    },
    stage::Folders,
    uses::{Finding, Uses},
    watch::Watcher,
};

const A_SIXTIETH: Duration = Duration::from_nanos(1_000_000_000 / 60 + 1);
const LONG_ENOUGH_TO_BE_TOLD: Duration = Duration::from_secs(20);
const FILE: &str = "hero.aseprite";
const RED: [u8; 4] = [255, 0, 0, 255];
const TIMES: [u16; 3] = [100, 50, 200];

static SCRATCHES: AtomicUsize = AtomicUsize::new(0);

type TagWritten<'a> = (&'a str, [u16; 2], u8, u16);

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let folder = env::temp_dir().join(format!(
            "laurus-tags-{}-{}",
            process::id(),
            SCRATCHES.fetch_add(1, Ordering::Relaxed)
        ));

        fs::create_dir_all(&folder).expect("a scratch folder");

        Self(folder)
    }

    fn roots(&self) -> Roots {
        Roots::of(&self.0.join("scene.toml"), None, &self.0.join("sources"))
    }

    fn write(&self, file: &str, bytes: &[u8]) {
        fs::write(self.0.join(file), bytes).expect("a file");
    }

    fn game(&self) -> Game {
        let mut game = Game::default();

        game.world.insert_resource(TagsOfFiles::within(
            self.roots(),
            &Watcher::within(self.roots()),
        ));
        game
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

fn chunk(kind: u16, bytes: &[u8]) -> Vec<u8> {
    [
        &(bytes.len() as u32 + 6).to_le_bytes()[..],
        &kind.to_le_bytes(),
        bytes,
    ]
    .concat()
}

fn a_layer() -> Vec<u8> {
    let mut bytes = vec![0; 18];

    bytes[0] = 1;
    bytes[12] = 255;

    chunk(0x2004, &bytes)
}

fn a_dot() -> Vec<u8> {
    let mut bytes = vec![0; 16];

    bytes[6] = 255;
    bytes.extend([1, 0, 1, 0]);
    bytes.extend(RED);

    chunk(0x2005, &bytes)
}

fn told_tags(tags: &[TagWritten<'_>]) -> Vec<u8> {
    let mut bytes = (tags.len() as u16).to_le_bytes().to_vec();

    bytes.extend([0; 8]);

    for (name, [from, to], goes, times) in tags {
        bytes.extend(from.to_le_bytes());
        bytes.extend(to.to_le_bytes());
        bytes.push(*goes);
        bytes.extend(times.to_le_bytes());
        bytes.extend([0; 10]);
        bytes.extend((name.len() as u16).to_le_bytes());
        bytes.extend(name.as_bytes());
    }

    chunk(0x2018, &bytes)
}

fn film(milliseconds: &[u16], tags: &[TagWritten<'_>]) -> Vec<u8> {
    let mut bytes = vec![0; 128];

    bytes[4..6].copy_from_slice(&0xa5e0_u16.to_le_bytes());
    bytes[6..8].copy_from_slice(&(milliseconds.len() as u16).to_le_bytes());
    bytes[8..10].copy_from_slice(&16_u16.to_le_bytes());
    bytes[10..12].copy_from_slice(&8_u16.to_le_bytes());
    bytes[12] = 32;
    bytes[14] = 1;

    for (at, lasts) in milliseconds.iter().enumerate() {
        let chunks = if at == 0 {
            vec![a_layer(), told_tags(tags), a_dot()]
        } else {
            vec![a_dot()]
        };
        let count = chunks.len() as u16;
        let chunks = chunks.concat();

        bytes.extend((chunks.len() as u32 + 16).to_le_bytes());
        bytes.extend(0xf1fa_u16.to_le_bytes());
        bytes.extend(count.to_le_bytes());
        bytes.extend(lasts.to_le_bytes());
        bytes.extend([0; 2]);
        bytes.extend(u32::from(count).to_le_bytes());
        bytes.extend(chunks);
    }

    bytes
}

fn drawn(clip: &str) -> (Sprite, Flipbook) {
    (
        Sprite {
            picture: FILE.to_owned(),
            ..Sprite::default()
        },
        Flipbook {
            clip: clip.to_owned(),
            ..Flipbook::default()
        },
    )
}

fn frame_of(game: &Game, figure: Entity) -> u32 {
    game.world.get::<Sprite>(figure).expect("a sprite").frame
}

fn flipbook_of(game: &Game, figure: Entity) -> &Flipbook {
    game.world.get::<Flipbook>(figure).expect("a flipbook")
}

fn frames_by_the_step(game: &mut Game, figure: Entity, steps: u64) -> Vec<u32> {
    let mut frames = Vec::new();

    while (frames.len() as u64) < steps {
        let before = game.world.resource::<Clock>().steps;

        game.advance(A_SIXTIETH);

        if game.world.resource::<Clock>().steps > before {
            frames.push(frame_of(game, figure));
        }
    }

    frames
}

fn runs_of(frames: &[u32]) -> Vec<(u32, usize)> {
    frames
        .chunk_by(|one, other| one == other)
        .map(|run| (run[0], run.len()))
        .collect()
}

fn clip_of(goes: Goes, along: [u32; 2], times: Option<u32>) -> TaggedClip {
    let [from, to] = along;

    TaggedClip::of(
        &Tag {
            name: "clip".to_owned(),
            from,
            to,
            goes,
            times,
        },
        &TIMES.map(u32::from),
    )
}

fn seen_in(clip: &TaggedClip, milliseconds: u32) -> Vec<(u32, usize)> {
    let frames: Vec<u32> = (0..milliseconds / 10)
        .map(|at| clip.frame_at(at as f32 * 0.01))
        .collect();

    runs_of(&frames)
}

#[test]
fn every_way_a_tag_goes_shows_each_frame_for_its_own_time() {
    let across = [0, 2];

    assert_eq!(
        seen_in(&clip_of(Goes::Forward, across, None), 700),
        [(0, 10), (1, 5), (2, 20), (0, 10), (1, 5), (2, 20)]
    );
    assert_eq!(
        seen_in(&clip_of(Goes::Backward, across, None), 700),
        [(2, 20), (1, 5), (0, 10), (2, 20), (1, 5), (0, 10)]
    );
    assert_eq!(
        seen_in(&clip_of(Goes::ToAndFro, across, None), 800),
        [
            (0, 10),
            (1, 5),
            (2, 20),
            (1, 5),
            (0, 10),
            (1, 5),
            (2, 20),
            (1, 5)
        ]
    );
    assert_eq!(
        seen_in(&clip_of(Goes::FroAndTo, across, None), 800),
        [
            (2, 20),
            (1, 5),
            (0, 10),
            (1, 5),
            (2, 20),
            (1, 5),
            (0, 10),
            (1, 5)
        ]
    );
    assert_eq!(
        seen_in(&clip_of(Goes::ToAndFro, [1, 1], None), 300),
        [(1, 30)]
    );
}

#[test]
fn a_tag_played_so_many_times_ends_on_the_last_frame_it_shows() {
    for (goes, times, lasts, last) in [
        (Goes::Forward, 1, 0.35, 2),
        (Goes::Forward, 3, 1.05, 2),
        (Goes::Backward, 2, 0.7, 0),
        (Goes::ToAndFro, 1, 0.35, 2),
        (Goes::ToAndFro, 2, 0.5, 0),
        (Goes::ToAndFro, 3, 0.75, 2),
        (Goes::FroAndTo, 2, 0.6, 2),
    ] {
        let clip = clip_of(goes, [0, 2], Some(times));

        assert!((clip.seconds() - lasts).abs() < 1e-5, "{goes:?} {times}");
        assert!(!clip.has_ended_at(lasts - 0.01));
        assert!(clip.has_ended_at(lasts));
        assert_eq!(clip.frame_at(lasts), last, "{goes:?} {times}");
        assert_eq!(clip.frame_at(100.0), last);
    }

    let once = Played::Tagged(clip_of(Goes::Forward, [0, 2], Some(1)).into());
    let without_end = clip_of(Goes::Forward, [0, 2], None);

    assert!(!once.loops());
    assert!(!without_end.has_ended_at(1e6));
}

#[test]
fn a_tag_is_played_by_the_step_as_the_file_times_it() {
    let scratch = Scratch::new();

    scratch.write(FILE, &film(&TIMES, &[("walk", [0, 2], 0, 0)]));

    let mut game = scratch.game();

    let figure = game.world.spawn(drawn("walk")).id();
    let frames = frames_by_the_step(&mut game, figure, 41);

    assert_eq!(
        runs_of(&frames),
        [(0, 5), (1, 3), (2, 12), (0, 6), (1, 3), (2, 12)]
    );
}

#[test]
fn a_tag_that_ends_goes_on_with_the_next_or_stops() {
    let scratch = Scratch::new();

    scratch.write(
        FILE,
        &film(&TIMES, &[("walk", [0, 1], 0, 0), ("land", [2, 2], 0, 1)]),
    );

    let mut game = scratch.game();

    let stops = game.world.spawn(drawn("land")).id();
    let mut goes_on = drawn("land");

    goes_on.1.next = "walk".to_owned();

    let goes_on = game.world.spawn(goes_on).id();

    frames_by_the_step(&mut game, stops, 14);

    assert_eq!(frame_of(&game, stops), 2);
    assert!(!flipbook_of(&game, stops).plays);
    assert_eq!(flipbook_of(&game, goes_on).clip, "walk");
    assert!(frame_of(&game, goes_on) < 2);
}

#[test]
fn a_tag_repeated_to_and_fro_says_it_is_done_once_and_one_that_loops_never() {
    let scratch = Scratch::new();

    scratch.write(
        FILE,
        &film(&TIMES, &[("swing", [0, 2], 2, 2), ("walk", [0, 1], 0, 0)]),
    );

    let mut game = scratch.game();

    game.world
        .resource_mut::<Scripts>()
        .read(
            "counts.rhai",
            "fn finishes(clip, sprite) { sprite.sprite.layer += 1; }",
        )
        .expect("a script");

    let counted = |clip: &str| {
        (
            drawn(clip),
            Script {
                file: "counts.rhai".to_owned(),
                ..Script::default()
            },
        )
    };
    let swings = game.world.spawn(counted("swing")).id();
    let walks = game.world.spawn(counted("walk")).id();

    frames_by_the_step(&mut game, swings, 90);

    let layer_of = |game: &Game, figure| game.world.get::<Sprite>(figure).expect("a sprite").layer;

    assert_eq!(layer_of(&game, swings), 1);
    assert_eq!(layer_of(&game, walks), 0);
    assert!(!flipbook_of(&game, swings).plays);
}

#[test]
fn a_file_with_no_tags_has_one_clip_of_all_its_frames() {
    let scratch = Scratch::new();

    scratch.write(FILE, &film(&TIMES, &[]));

    let mut tags = scratch
        .game()
        .world
        .remove_resource::<TagsOfFiles>()
        .expect("tags");

    let all = tags.clip_named(FILE, "all").expect("a clip");

    assert!((all.seconds() - 0.35).abs() < 1e-6);
    assert!(tags.clip_named(FILE, "walk").is_none());
    assert!(tags.clip_named("nowhere.ase", "all").is_none());
}

#[test]
fn clips_that_are_typed_are_played_and_none_of_the_files() {
    let scratch = Scratch::new();

    scratch.write(
        FILE,
        &film(&TIMES, &[("walk", [0, 2], 0, 0), ("land", [2, 2], 0, 0)]),
    );

    let mut game = scratch.game();
    let typed = |clip| {
        let (sprite, flipbook) = drawn(clip);

        (
            sprite,
            Flipbook {
                clips: "walk 1-1 10".to_owned(),
                ..flipbook
            },
        )
    };

    let walks = game.world.spawn(typed("walk")).id();
    let lands = game.world.spawn(typed("land")).id();

    game.advance(A_SIXTIETH);
    game.advance(A_SIXTIETH);

    assert_eq!(frame_of(&game, walks), 1);
    assert_eq!(frame_of(&game, lands), 0);
}

#[test]
fn a_file_saved_while_it_plays_is_followed_and_a_broken_one_leaves_the_last_that_was_whole() {
    let scratch = Scratch::new();

    scratch.write(FILE, &film(&TIMES, &[("walk", [0, 0], 0, 0)]));

    let mut game = scratch.game();

    let figure = game.world.spawn(drawn("walk")).id();
    let mut plays_until = |frame: u32| {
        let since = Instant::now();

        while frame_of(&game, figure) != frame && since.elapsed() < LONG_ENOUGH_TO_BE_TOLD {
            game.advance(A_SIXTIETH);
            thread::sleep(Duration::from_millis(5));
        }

        frame_of(&game, figure)
    };

    plays_until(0);
    scratch.write(FILE, &film(&[100; 5], &[("walk", [4, 4], 0, 0)]));

    assert_eq!(plays_until(4), 4);

    scratch.write(FILE, b"torn");

    let since = Instant::now();

    while since.elapsed() < Duration::from_secs(2) {
        assert_eq!(plays_until(4), 4);

        thread::sleep(Duration::from_millis(20));
    }

    scratch.write(FILE, &film(&[100; 7], &[("walk", [6, 6], 0, 0)]));

    assert_eq!(plays_until(6), 6);
}

#[test]
fn a_file_says_its_own_columns_and_rows_whatever_is_typed_and_any_other_picture_does_not() {
    let scratch = Scratch::new();

    scratch.write(FILE, &film(&[100; 5], &[]));

    let roots = scratch.roots();
    let found = |file: &str| roots.found(file).ok();
    let sprite = |picture: &str| Sprite {
        picture: picture.to_owned(),
        columns: 7,
        rows: 3,
        ..Sprite::default()
    };
    let in_frames = |picture: &str| {
        let sprite = sprite(picture);

        InFrames::of_the_picture((&sprite.picture, false), Sheet::of(&sprite), found, |_| {})
    };
    let sheet = |columns, rows| Sheet { columns, rows };

    assert_eq!(
        in_frames(FILE),
        InFrames {
            is_loose: false,
            slices: Arc::new(Slices {
                size: [16, 8],
                each: Vec::new(),
            }),
            sheet: sheet(2, 3),
            frames: 5
        }
    );
    assert_eq!(
        in_frames("hero.png"),
        InFrames {
            is_loose: false,
            slices: Arc::default(),
            sheet: sheet(7, 3),
            frames: 21
        }
    );
    assert_eq!(in_frames("nowhere.ase").sheet, sheet(1, 1));

    let cells = |nearest| {
        let sprite = Sprite {
            nearest,
            ..sprite(FILE)
        };

        pictures_of_a_sprite(&sprite, found).0[0].1.cells
    };

    assert_eq!(cells(true), Cells::Adjoining([2, 3]));
    assert_eq!(cells(false), Cells::Frames([2, 3]));
}

#[test]
fn a_project_is_cooked_ahead_and_checked_with_what_aseprite_wrote() {
    let scratch = Scratch::new();
    let sheets = "laurus = \"scene\"\nversion = 1\n\n[entities.one]\nsprite = { picture = \"hero.aseprite\", nearest = true }\n\n[entities.two]\nsprite.picture = \"hero.aseprite\"\n\n[entities.three]\nsprite.picture = \"wide.ase\"\n";
    let folders = Folders {
        library: scratch.0.join("library"),
        sources: scratch.0.join("sources"),
        settings: scratch.0.join("settings"),
        saves: scratch.0.join("saves"),
        upscalers: scratch.0.join("upscalers"),
        packs: scratch.0.join("packs"),
    };
    let mut wide = film(&TIMES, &[]);

    wide[34] = 2;
    wide[35] = 1;

    scratch.write(
        "project.toml",
        b"laurus = \"project\"\nversion = 2\nname = \"Mill\"\nopens = \"scene.toml\"\n",
    );
    scratch.write("scene.toml", sheets.as_bytes());
    scratch.write(FILE, &film(&TIMES, &[]));
    scratch.write("wide.ase", &wide);

    let told = Mutex::new(Vec::new());
    let cooks = || {
        cooked_ahead(&scratch.0, &folders, |one| {
            if let OneCooked::Failed { file, .. } = one {
                told.lock().push(file.to_owned());
            }
        })
        .expect("a project to cook")
    };
    let first = cooks();
    let again = cooks();
    let checked = Uses::of(&scratch.0, &folders).expect("what uses what");

    let unread: Vec<_> = checked
        .found
        .iter()
        .filter(|found| matches!(found.is, Finding::DoesNotRead { .. }))
        .collect();

    assert_eq!([first.made, first.failed], [2, 1]);
    assert_eq!([again.made, again.there_before, again.failed], [0, 2, 1]);
    assert_eq!(*told.lock(), ["wide.ase", "wide.ase"]);
    assert_eq!(unread.len(), 1, "{:?}", checked.found);
}
