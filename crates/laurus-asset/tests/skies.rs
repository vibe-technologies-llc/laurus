use std::{
    fs::{self, File},
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use laurus_asset::{
    COOKED, Library, Made, Pack, Packing, Since,
    files::{self, Beneath, Laying},
    packed_sky_note,
};

use crate::Scratch;

const WHOLE: Since = Since::Level(0);
const TEN_SECONDS: Duration = Duration::from_secs(10);
const TWENTY_SECONDS: Duration = Duration::from_secs(20);

fn an_even_sky(width: u32, [red, green, blue]: [u8; 3]) -> Vec<u8> {
    let height = width / 2;
    let mut sky =
        format!("#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y {height} +X {width}\n").into_bytes();

    sky.extend([red, green, blue, 129].repeat((width * height) as usize));

    sky
}

fn dated_at(path: &Path, time: SystemTime) {
    File::options()
        .write(true)
        .open(path)
        .and_then(|file| file.set_modified(time))
        .expect("a file time");
}

fn notes_in(library: &Library) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = fs::read_dir(library.folder().join("notes"))
        .into_iter()
        .flatten()
        .map(|entry| entry.expect("a note").path())
        .collect();

    found.sort();
    found
}

#[test]
fn a_sky_is_opened_a_second_time_without_reading_its_source() {
    let scratch = Scratch::made();
    let library = Library::in_folder(scratch.path("library"));
    let path = scratch.write("dusk.hdr", &an_even_sky(8, [200, 40, 40]));
    let settled = SystemTime::now() - TEN_SECONDS;

    dated_at(&path, settled);

    let cooked = library.levels_of_a_sky(&path, WHOLE).expect("dusk");
    let portrait = library.portrait_of_a_sky(&path).expect("dusk portrait");

    assert_eq!(cooked.made, Made::JustNow);
    assert_eq!(portrait.made, Made::JustNow);
    assert_eq!(cooked.name, portrait.name);
    assert_eq!(notes_in(&library).len(), 1);

    let broken = vec![b'X'; fs::metadata(&path).expect("dusk").len() as usize];

    fs::write(&path, broken).expect("swapped bytes");
    dated_at(&path, settled);

    let again = library
        .levels_of_a_sky(&path, WHOLE)
        .expect("opened by note");
    let portrait_again = library
        .portrait_of_a_sky(&path)
        .expect("portrait opened by note");

    assert_eq!(again.made, Made::Before);
    assert_eq!(again.name, cooked.name);
    assert!(again.it == cooked.it);
    assert_eq!(portrait_again.made, Made::Before);
    assert_eq!(portrait_again.name, portrait.name);
    assert_eq!(portrait_again.it.pixels, portrait.it.pixels);
}

#[test]
fn a_sky_whose_length_or_time_changes_is_cooked_anew() {
    let scratch = Scratch::made();
    let library = Library::in_folder(scratch.path("library"));
    let path = scratch.write("dusk.hdr", &an_even_sky(8, [200, 40, 40]));
    let earlier = SystemTime::now() - TWENTY_SECONDS;
    let later = SystemTime::now() - TEN_SECONDS;

    dated_at(&path, earlier);

    let first = library.levels_of_a_sky(&path, WHOLE).expect("first");
    let first_portrait = library.portrait_of_a_sky(&path).expect("first portrait");

    fs::write(&path, an_even_sky(8, [40, 200, 40])).expect("same length");
    dated_at(&path, later);

    let by_time = library.levels_of_a_sky(&path, WHOLE).expect("by time");
    let portrait_by_time = library.portrait_of_a_sky(&path).expect("portrait by time");

    assert_eq!(by_time.made, Made::JustNow);
    assert_ne!(by_time.name, first.name);
    assert_eq!(portrait_by_time.made, Made::JustNow);
    assert_ne!(portrait_by_time.name, first_portrait.name);

    fs::write(&path, an_even_sky(16, [40, 40, 200])).expect("another length");
    dated_at(&path, later);

    let by_length = library.levels_of_a_sky(&path, WHOLE).expect("by length");
    let portrait_by_length = library
        .portrait_of_a_sky(&path)
        .expect("portrait by length");

    assert_eq!(by_length.made, Made::JustNow);
    assert_ne!(by_length.name, by_time.name);
    assert_eq!(portrait_by_length.made, Made::JustNow);
    assert_ne!(portrait_by_length.name, portrait_by_time.name);
}

#[test]
fn a_sky_just_written_or_dated_ahead_gets_no_note() {
    let scratch = Scratch::made();
    let library = Library::in_folder(scratch.path("library"));
    let path = scratch.write("dusk.hdr", &an_even_sky(8, [200, 40, 40]));
    let just_written = fs::metadata(&path)
        .and_then(|held| held.modified())
        .expect("mtime");

    let first = library.levels_of_a_sky(&path, WHOLE).expect("first");
    let first_portrait = library.portrait_of_a_sky(&path).expect("first portrait");

    assert!(notes_in(&library).is_empty());

    fs::write(&path, an_even_sky(8, [40, 200, 40])).expect("rewritten at once");
    dated_at(&path, just_written);

    let second = library.levels_of_a_sky(&path, WHOLE).expect("second");
    let second_portrait = library.portrait_of_a_sky(&path).expect("second portrait");

    assert_eq!(second.made, Made::JustNow);
    assert_ne!(second.name, first.name);
    assert_ne!(second_portrait.name, first_portrait.name);
    assert!(notes_in(&library).is_empty());

    let ahead = SystemTime::now() + TEN_SECONDS;

    dated_at(&path, ahead);

    let _ = library.levels_of_a_sky(&path, WHOLE).expect("ahead");
    let _ = library.portrait_of_a_sky(&path).expect("ahead portrait");

    assert!(notes_in(&library).is_empty());
}

#[test]
fn a_broken_or_dangling_sky_note_falls_back_to_reading_the_source() {
    let scratch = Scratch::made();
    let library = Library::in_folder(scratch.path("library"));
    let path = scratch.write("dusk.hdr", &an_even_sky(8, [200, 40, 40]));
    let settled = SystemTime::now() - TEN_SECONDS;

    dated_at(&path, settled);

    let first = library.levels_of_a_sky(&path, WHOLE).expect("first");
    let note = notes_in(&library).pop().expect("a note");

    fs::write(&note, b"not a note").expect("broken note");

    let after_broken = library
        .levels_of_a_sky(&path, WHOLE)
        .expect("falls back from broken note");

    assert_eq!(after_broken.made, Made::Before);
    assert_eq!(after_broken.name, first.name);

    fs::remove_file(library.path_of_panorama(&first.name)).expect("sky removed");

    let recooked = library
        .levels_of_a_sky(&path, WHOLE)
        .expect("falls back when sky is gone");

    assert_eq!(recooked.made, Made::JustNow);
    assert_eq!(recooked.name, first.name);
    assert!(library.path_of_panorama(&first.name).is_file());
}

#[test]
fn a_packed_sky_opens_by_its_note_and_an_older_pack_without_one_still_opens() {
    let scratch = Scratch::made();
    let library = Library::in_folder(scratch.path("library"));
    let red = an_even_sky(8, [200, 40, 40]);

    let source = scratch.write("dusk.hdr", &red);

    let cooked = library.levels_of_a_sky(&source, WHOLE).expect("cooked");
    let cooked_path = library.path_of_panorama(&cooked.name);
    let panorama_entry = format!(
        "{COOKED}/panoramas/{}",
        cooked_path
            .file_name()
            .and_then(|name| name.to_str())
            .expect("hex name")
    );
    let (note_entry, note_bytes) = packed_sky_note("dusk.hdr", red.len() as u64, &cooked.name);
    let unreadable = scratch.write("unreadable.hdr", &vec![b'X'; red.len()]);

    let with_note = scratch.path("with-note.laurus");

    Pack::written_with(
        &with_note,
        &[
            Packing {
                name: "dusk.hdr".to_owned(),
                from: unreadable,
            },
            Packing {
                name: panorama_entry.clone(),
                from: cooked_path.clone(),
            },
        ],
        &[(&note_entry, &note_bytes)],
    )
    .expect("pack with note");

    let from_pack = Library::in_folder(with_note.join(COOKED))
        .levels_of_a_sky(&with_note.join("dusk.hdr"), WHOLE)
        .expect("opened by note without reading source");

    assert_eq!(from_pack.made, Made::Before);
    assert_eq!(from_pack.name, cooked.name);
    assert!(from_pack.it == cooked.it);

    let older = scratch.path("older.laurus");

    Pack::written(
        &older,
        &[
            Packing {
                name: "dusk.hdr".to_owned(),
                from: source,
            },
            Packing {
                name: panorama_entry,
                from: cooked_path,
            },
        ],
    )
    .expect("older pack without note");

    let from_older = Library::in_folder(older.join(COOKED))
        .levels_of_a_sky(&older.join("dusk.hdr"), WHOLE)
        .expect("older pack still opens");

    assert_eq!(from_older.made, Made::Before);
    assert_eq!(from_older.name, cooked.name);
    assert!(from_older.it == cooked.it);
}

#[test]
fn a_laid_over_sky_wins_over_a_base_pack_and_its_note() {
    let scratch = Scratch::made();
    let library = Library::in_folder(scratch.path("library"));
    let blue = an_even_sky(8, [40, 40, 200]);
    let red = an_even_sky(8, [200, 40, 40]);

    assert_eq!(blue.len(), red.len());

    let blue_source = scratch.write("blue.hdr", &blue);
    let red_source = scratch.write("red.hdr", &red);
    let cooked_blue = library.levels_of_a_sky(&blue_source, WHOLE).expect("blue");
    let cooked_red = library.levels_of_a_sky(&red_source, WHOLE).expect("red");
    let blue_path = library.path_of_panorama(&cooked_blue.name);
    let red_path = library.path_of_panorama(&cooked_red.name);
    let entry_of = |path: &Path| {
        format!(
            "{COOKED}/panoramas/{}",
            path.file_name()
                .and_then(|name| name.to_str())
                .expect("hex name")
        )
    };
    let (blue_note_entry, blue_note_bytes) =
        packed_sky_note("dusk.hdr", blue.len() as u64, &cooked_blue.name);
    let (red_note_entry, red_note_bytes) =
        packed_sky_note("dusk.hdr", red.len() as u64, &cooked_red.name);

    let game = scratch.path("game.laurus");

    Pack::written_with(
        &game,
        &[
            Packing {
                name: "dusk.hdr".to_owned(),
                from: blue_source,
            },
            Packing {
                name: entry_of(&blue_path),
                from: blue_path,
            },
        ],
        &[(&blue_note_entry, &blue_note_bytes)],
    )
    .expect("base pack");

    let uncooked_mod = scratch.path("uncooked-mod.laurus");

    Pack::written(
        &uncooked_mod,
        &[Packing {
            name: "dusk.hdr".to_owned(),
            from: red_source,
        }],
    )
    .expect("mod pack without note");

    let unreadable_red = scratch.write("unreadable-red.hdr", &vec![b'Y'; red.len()]);
    let cooked_mod = scratch.path("cooked-mod.laurus");

    Pack::written_with(
        &cooked_mod,
        &[
            Packing {
                name: "dusk.hdr".to_owned(),
                from: unreadable_red,
            },
            Packing {
                name: entry_of(&red_path),
                from: red_path,
            },
        ],
        &[(&red_note_entry, &red_note_bytes)],
    )
    .expect("mod pack with note");

    let packed_library = Library::in_folder(game.join(COOKED));
    let loose_library = Library::in_folder(scratch.path("loose-library"));

    let base_from_loose = loose_library
        .levels_of_a_sky(&game.join("dusk.hdr"), WHOLE)
        .expect("base via loose library");

    assert_eq!(base_from_loose.name, cooked_blue.name);

    assert!(
        files::lay(
            &game,
            &[Laying {
                under: PathBuf::new(),
                pack: uncooked_mod,
            }],
        )
        .is_empty()
    );

    let from_uncooked = packed_library
        .levels_of_a_sky(&game.join("dusk.hdr"), WHOLE)
        .expect("uncooked mod wins");
    let from_uncooked_loose = loose_library
        .levels_of_a_sky(&game.join("dusk.hdr"), WHOLE)
        .expect("uncooked mod wins in loose library");

    assert_eq!(from_uncooked.name, cooked_red.name);
    assert_eq!(from_uncooked_loose.name, cooked_red.name);

    assert!(
        files::lay(
            &game,
            &[Laying {
                under: PathBuf::new(),
                pack: cooked_mod,
            }],
        )
        .is_empty()
    );

    let from_cooked = packed_library
        .levels_of_a_sky(&game.join("dusk.hdr"), WHOLE)
        .expect("cooked mod opens by its own note");

    assert_eq!(from_cooked.made, Made::Before);
    assert_eq!(from_cooked.name, cooked_red.name);

    files::lay(&game, &[]);

    let mod_folder = scratch.path("mod-folder");

    fs::create_dir_all(&mod_folder).expect("mod folder");
    files::lay_beneath(
        &mod_folder,
        Some(Beneath {
            root: game,
            ..Beneath::default()
        }),
    );

    let from_beneath = loose_library
        .levels_of_a_sky(&mod_folder.join("dusk.hdr"), WHOLE)
        .expect("base beneath mod folder");

    assert_eq!(from_beneath.name, cooked_blue.name);

    let laid_loose = mod_folder.join("dusk.hdr");

    fs::write(&laid_loose, &red).expect("loose sky in mod folder");
    dated_at(&laid_loose, SystemTime::now() - TEN_SECONDS);

    let from_folder = loose_library
        .levels_of_a_sky(&laid_loose, WHOLE)
        .expect("loose sky in mod folder wins");

    assert_eq!(from_folder.name, cooked_red.name);

    files::lay_beneath(&mod_folder, None);
}
