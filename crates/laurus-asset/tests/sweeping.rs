use std::{
    fs::{self, File},
    os::unix::fs::symlink,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use laurus_asset::{
    Cutting, Error, Kind, Library, Made, Model, Plain, Role, Since, Step, SurfaceWorked, Swept,
    Why, imported, name_of_a_model, write_stored,
};

use crate::{
    BYTES_SINCE_ANYTHING_STOOD_BESIDE, Scratch,
    importing::{Bench, DOCUMENT, picture},
    in_no_hierarchies, in_one_piece,
};

const A_DAY: Duration = Duration::from_secs(24 * 60 * 60);
const A_MONTH: Duration = Duration::from_secs(30 * 24 * 60 * 60);
const WHOLE: Since = Since::Level(0);
const OLDER_THAN_ANY: u32 = 1;
const NEWER_THAN_ANY: u32 = u32::MAX;

fn last_used(path: &Path) -> Duration {
    fs::metadata(path)
        .and_then(|held| held.modified())
        .expect("when it was used")
        .elapsed()
        .unwrap_or_default()
}

fn unused_for(path: &Path, days: u32) {
    File::options()
        .write(true)
        .open(path)
        .and_then(|file| file.set_modified(SystemTime::now() - A_DAY * days))
        .expect("an older time");
}

fn all_in(library: &Library) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = [
        "models",
        "textures",
        "pictures",
        "portraits",
        "panoramas",
        "surfaces",
        "notes",
    ]
    .into_iter()
    .filter_map(|shelf| fs::read_dir(library.folder().join(shelf)).ok())
    .flatten()
    .map(|entry| entry.expect("a file").path())
    .collect();

    all.sort();

    all
}

fn told(swept: &Swept) -> Vec<(&Path, Why)> {
    swept
        .stale
        .iter()
        .map(|stale| (stale.path.as_path(), stale.why))
        .collect()
}

fn unstepped(bytes: Vec<u8>) -> laurus_asset::Result<Vec<u8>> {
    Ok(bytes)
}

fn cooked_as(path: &Path, (kind, steps): (Kind, &[Step]), numbers: &[u32], packed: &[u8]) {
    let payload: Vec<u8> = numbers
        .iter()
        .flat_map(|number| number.to_le_bytes())
        .chain(packed.iter().copied())
        .collect();

    write_stored(path, kind, steps, &payload).expect("a stored file");
}

const A_TEXTURE: (Kind, &[Step]) = (Kind::Texture, &[unstepped, unstepped]);
const A_TEXTURE_BEFORE_IT_SAID_HOW: (Kind, &[Step]) = (Kind::Texture, &[]);
const A_MODEL: (Kind, &[Step]) = (
    Kind::Model,
    &[
        unstepped, unstepped, unstepped, unstepped, unstepped, unstepped, unstepped, unstepped,
        unstepped, unstepped, unstepped, unstepped, unstepped, unstepped, unstepped, unstepped,
        unstepped, unstepped, unstepped,
    ],
);
const A_MODEL_BEFORE_IT_SAID_HOW: (Kind, &[Step]) = (Kind::Model, &[unstepped]);

struct Shelved {
    model: PathBuf,
    textures: Vec<PathBuf>,
    it: Model,
}

fn shelved(bench: &Bench) -> Shelved {
    let cooked = imported(&bench.document(DOCUMENT), &bench.library).expect("a model");

    Shelved {
        model: bench.library.path_of_model(&cooked.name),
        textures: cooked
            .it
            .textures
            .iter()
            .map(|name| bench.library.path_of_texture(name))
            .collect(),
        it: cooked.it,
    }
}

fn strange_name(digit: char) -> String {
    digit.to_string().repeat(64)
}

#[test]
fn what_a_model_was_before_its_picture_changed_goes_and_what_it_is_now_stays() {
    let bench = Bench::set_up();

    let before = shelved(&bench);

    bench.scratch.write("a picture.png", &picture(|_| 255));

    let now = shelved(&bench);

    for path in before.textures.iter().chain([&before.model]) {
        unused_for(path, 40);
    }

    for path in &now.textures {
        unused_for(path, 40);
    }

    let swept = bench.library.swept(A_MONTH).expect("a sweep");
    let kept = all_in(&bench.library);

    assert_eq!(
        told(&swept)[0],
        (before.model.as_path(), Why::LongUnused),
        "a model says nothing of whose it is and goes by its age"
    );
    assert!(
        told(&swept)[1..]
            .iter()
            .all(|(_, why)| *why == Why::NamedByNothing)
    );
    assert_eq!(swept.stale.len(), 1 + before.textures.len());
    assert_eq!(kept.len(), 1 + now.textures.len());
    assert_eq!(swept.files_kept, kept.len());

    let again = imported(&bench.document(DOCUMENT), &bench.library).expect("a model");

    assert_eq!(again.made, Made::Before);
    assert!(again.it == now.it);
}

#[test]
fn a_texture_no_model_names_goes_once_no_cook_can_be_about_to_name_it() {
    let bench = Bench::set_up();

    let Shelved {
        model, textures, ..
    } = shelved(&bench);

    fs::remove_file(model).expect("a model gone");
    unused_for(&textures[0], 2);

    let swept = bench.library.swept(A_MONTH).expect("a sweep");

    assert_eq!(told(&swept), [(&*textures[0], Why::NamedByNothing)]);
    assert_eq!(all_in(&bench.library), textures[1..]);
}

#[test]
fn pieces_a_model_was_cut_into_keep_their_textures_and_go_once_long_unused() {
    let scratch = Scratch::made();
    let source = scratch.write("box.glb", &Plain::Box.as_glb());
    let library = Library::in_folder(scratch.path("library"));

    let whole = imported(&source, &library).expect("a model");
    let pieces = library
        .chips_of(&whole.it, Cutting::into(6, 1))
        .expect("pieces");

    let [whole, pieces] = [&whole.name, &pieces.name].map(|name| library.path_of_model(name));

    unused_for(&whole, 31);

    let swept = library.swept(A_MONTH).expect("a sweep");

    assert_eq!(told(&swept), [(&*whole, Why::LongUnused)]);
    assert!(pieces.is_file());

    unused_for(&pieces, 31);

    let swept = library.swept(A_MONTH).expect("a later sweep");

    assert!(told(&swept).contains(&(&*pieces, Why::LongUnused)));
}

#[test]
fn what_an_older_laurus_cooked_goes_at_once_and_what_a_newer_one_did_goes_by_its_age() {
    let bench = Bench::set_up();

    let now = shelved(&bench);
    let packed = bench
        .library
        .texture(&now.it.textures[0])
        .expect("a texture")
        .packed();
    let on_shelf =
        |shelf: &str, digit| bench.library.folder().join(shelf).join(strange_name(digit));

    let older_model = on_shelf("models", 'a');
    let newer_model = on_shelf("models", 'b');
    let older_texture = on_shelf("textures", 'a');
    let newer_texture = on_shelf("textures", 'b');
    let older_picture = on_shelf("pictures", 'a');

    cooked_as(
        &older_model,
        A_MODEL,
        &[OLDER_THAN_ANY; 2],
        &now.it.pressed(),
    );
    cooked_as(
        &newer_model,
        A_MODEL,
        &[NEWER_THAN_ANY; 2],
        &now.it.pressed(),
    );
    cooked_as(&older_texture, A_TEXTURE, &[OLDER_THAN_ANY], &packed);
    cooked_as(&newer_texture, A_TEXTURE, &[NEWER_THAN_ANY], &packed);
    cooked_as(&older_picture, A_TEXTURE, &[OLDER_THAN_ANY], &packed);

    let swept = bench.library.swept(A_MONTH).expect("a sweep");

    assert_eq!(
        told(&swept),
        [&older_model, &older_texture, &older_picture]
            .map(|path| (path.as_path(), Why::CookedOtherwise))
    );
    assert!(newer_model.is_file() && newer_texture.is_file() && now.model.is_file());

    unused_for(&newer_model, 31);
    unused_for(&newer_texture, 31);

    let swept = bench.library.swept(A_MONTH).expect("a later sweep");

    assert_eq!(
        told(&swept),
        [&newer_model, &newer_texture].map(|path| (path.as_path(), Why::LongUnused))
    );
}

#[test]
fn what_was_cooked_before_it_said_how_is_read_all_the_same_and_goes_by_its_age() {
    let bench = Bench::set_up();

    let now = shelved(&bench);
    let name = now.it.textures[0];
    let texture = bench.library.texture(&name).expect("a texture");
    let nobodys = bench
        .library
        .folder()
        .join("textures")
        .join(strange_name('c'));

    let as_it_was = in_no_hierarchies(&now.it);
    let packed = as_it_was.packed();

    cooked_as(
        &now.model,
        A_MODEL_BEFORE_IT_SAID_HOW,
        &[],
        &packed[..packed.len() - BYTES_SINCE_ANYTHING_STOOD_BESIDE],
    );

    for path in [&now.textures[0], &nobodys] {
        cooked_as(
            path,
            A_TEXTURE_BEFORE_IT_SAID_HOW,
            &[],
            &in_one_piece(&texture),
        );
    }

    let again = imported(&bench.document(DOCUMENT), &bench.library).expect("a model");

    assert_eq!(again.made, Made::Before);
    assert!(again.it == as_it_was);
    assert!(bench.library.texture(&name).expect("the texture") == texture);

    unused_for(&now.textures[0], 31);
    unused_for(&nobodys, 29);

    assert!(told(&bench.library.swept(A_MONTH).expect("a sweep")).is_empty());

    unused_for(&nobodys, 31);

    assert_eq!(
        told(&bench.library.swept(A_MONTH).expect("a sweep")),
        [(nobodys.as_path(), Why::LongUnused)],
        "a texture a model names is as young as the model"
    );
}

#[test]
fn a_picture_cooked_by_itself_is_no_orphan_and_is_taken_from_among_the_textures_it_was_kept_with() {
    let bench = Bench::set_up();
    let path = bench.scratch.write("moss.png", &picture(|_| 255));

    let first = bench.library.picture(&path, Role::Colour).expect("moss");
    let shelf = bench.library.path_of_picture(&first.name);
    let before_there_was_a_shelf = bench.library.path_of_texture(&first.name);

    assert_eq!(first.made, Made::JustNow);
    assert!(!before_there_was_a_shelf.exists());

    fs::create_dir_all(bench.library.folder().join("textures")).expect("a shelf");
    fs::rename(&shelf, &before_there_was_a_shelf).expect("a texture among the others");

    let again = bench.library.picture(&path, Role::Colour).expect("moss");

    assert_eq!(again.made, Made::Before);
    assert!(again.it == first.it);

    unused_for(&shelf, 20);
    unused_for(&before_there_was_a_shelf, 20);

    assert_eq!(
        told(&bench.library.swept(A_MONTH).expect("a sweep")),
        [(before_there_was_a_shelf.as_path(), Why::NamedByNothing)]
    );
    assert_eq!(
        bench
            .library
            .picture(&path, Role::Colour)
            .expect("moss")
            .made,
        Made::Before
    );
}

#[test]
fn a_surface_worked_out_is_kept_by_its_sources_and_goes_by_its_age() {
    let bench = Bench::set_up();

    let worked = SurfaceWorked {
        vocabulary: [1; 32],
        compiler: "2026.18.2".to_owned(),
        properties: Vec::new(),
        words: vec![1, 2, 3],
    };
    let [before, now] = [[3; 32], [4; 32]];

    for sources in [&before, &now] {
        bench
            .library
            .keeps_a_worked_surface(sources, &worked)
            .expect("it is kept");
    }

    assert_eq!(
        bench.library.worked_surface(&before).expect("it is there"),
        worked
    );
    assert!(bench.library.worked_surface(&[5; 32]).is_err());

    let [before, now] =
        [before, now].map(|sources| bench.library.path_of_a_worked_surface(&sources));

    unused_for(&before, 40);

    assert_eq!(
        told(&bench.library.swept(A_MONTH).expect("a sweep")),
        [(before.as_path(), Why::LongUnused)]
    );
    assert_eq!(all_in(&bench.library), [now]);
}

fn an_even_sky(light: u8) -> Vec<u8> {
    let mut sky = b"#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y 4 +X 8\n".to_vec();

    sky.extend([light, light, light, 129].repeat(4 * 8));

    sky
}

#[test]
fn a_panorama_is_kept_while_it_is_used_and_goes_by_its_age_once_its_picture_changes() {
    let bench = Bench::set_up();

    let path = bench.scratch.write("dusk.hdr", &an_even_sky(128));
    let before = bench.library.levels_of_a_sky(&path, WHOLE).expect("dusk");
    let again = bench.library.levels_of_a_sky(&path, WHOLE).expect("dusk");

    assert_eq!([before.made, again.made], [Made::JustNow, Made::Before]);
    assert!(before.it == again.it);

    bench.scratch.write("dusk.hdr", &an_even_sky(200));

    let now = bench
        .library
        .levels_of_a_sky(&path, WHOLE)
        .expect("another dusk");
    let [before, now] = [before, now].map(|cooked| bench.library.path_of_panorama(&cooked.name));

    assert_ne!(before, now);

    unused_for(&before, 40);

    assert_eq!(
        told(&bench.library.swept(A_MONTH).expect("a sweep")),
        [(before.as_path(), Why::LongUnused)]
    );
    assert_eq!(all_in(&bench.library), [now]);
}

#[test]
fn a_portrait_is_named_by_its_model_read_back_whole_and_goes_by_its_age_once_the_model_changes() {
    let bench = Bench::set_up();
    let document = bench.document(DOCUMENT);
    let png = picture(|_| 255);

    let before = name_of_a_model(&document).expect("a name");
    let cooked = imported(&document, &bench.library).expect("a model");

    bench
        .library
        .keeps_a_portrait(&before, &png)
        .expect("a portrait kept");

    let read = bench
        .library
        .portrait(&before)
        .expect("a portrait read back");
    let kept = bench.library.path_of_portrait(&before);

    assert_eq!(before, cooked.name);
    assert_eq!((read.width, read.height), (8, 8));
    assert!(
        read.pixels
            .iter()
            .all(|pixel| *pixel == [200, 100, 50, 255])
    );

    bench.scratch.write("a picture.png", &picture(|_| 128));

    let now = name_of_a_model(&document).expect("a name");

    assert_ne!(now, before);
    assert!(matches!(
        bench.library.portrait(&now),
        Err(Error::Reading { .. })
    ));

    unused_for(&kept, 40);

    let swept = bench.library.swept(A_MONTH).expect("a sweep");

    assert!(
        told(&swept).contains(&(kept.as_path(), Why::LongUnused)),
        "{:?}",
        told(&swept)
    );
    assert!(!kept.exists());
}

#[test]
fn a_sky_is_drawn_small_once_without_being_cooked_and_again_once_its_picture_changes() {
    let bench = Bench::set_up();
    let path = bench.scratch.write("dusk.hdr", &an_even_sky(128));

    let before = bench.library.portrait_of_a_sky(&path).expect("dusk");
    let again = bench.library.portrait_of_a_sky(&path).expect("dusk");

    assert_eq!([before.made, again.made], [Made::JustNow, Made::Before]);
    assert_eq!(before.it.pixels, again.it.pixels);
    assert_eq!(before.it.width, 2 * before.it.height);
    assert!(!bench.library.path_of_panorama(&before.name).exists());

    bench.scratch.write("dusk.hdr", &an_even_sky(200));

    let now = bench
        .library
        .portrait_of_a_sky(&path)
        .expect("another dusk");

    assert_eq!(now.made, Made::JustNow);
    assert_ne!(now.name, before.name);

    bench.scratch.write("dusk.hdr", b"no sky at all");

    assert!(bench.library.portrait_of_a_sky(&path).is_err());
}

#[test]
fn a_sky_note_goes_when_idle_or_once_its_sky_is_gone_and_never_keeps_its_sky() {
    let bench = Bench::set_up();
    let settled = SystemTime::now() - Duration::from_secs(10);
    let path = bench.scratch.write("dusk.hdr", &an_even_sky(128));

    File::options()
        .write(true)
        .open(&path)
        .and_then(|file| file.set_modified(settled))
        .expect("settled time");

    let cooked = bench.library.levels_of_a_sky(&path, WHOLE).expect("dusk");
    let panorama = bench.library.path_of_panorama(&cooked.name);
    let notes = || -> Vec<PathBuf> {
        fs::read_dir(bench.library.folder().join("notes"))
            .into_iter()
            .flatten()
            .map(|entry| entry.expect("a note").path())
            .collect()
    };
    let note = notes().pop().expect("a note");

    unused_for(&note, 40);

    assert_eq!(
        told(&bench.library.swept(A_MONTH).expect("idle note")),
        [(note.as_path(), Why::LongUnused)]
    );
    assert!(panorama.is_file());

    let again = bench.library.levels_of_a_sky(&path, WHOLE).expect("dusk");
    let note = notes().pop().expect("a note again");

    assert_eq!(again.made, Made::Before);

    unused_for(&panorama, 40);

    assert_eq!(
        told(&bench.library.swept(A_MONTH).expect("sky and its note")),
        [
            (panorama.as_path(), Why::LongUnused),
            (note.as_path(), Why::NamesNothing),
        ]
    );
    assert!(all_in(&bench.library).is_empty());

    let portrait = bench.library.portrait_of_a_sky(&path).expect("portrait");
    let portrait_path = bench.library.path_of_portrait(&portrait.name);
    let note = notes().pop().expect("portrait note");

    assert!(told(&bench.library.swept(A_MONTH).expect("kept")).is_empty());

    fs::remove_file(&portrait_path).expect("portrait gone");

    assert_eq!(
        told(&bench.library.swept(A_MONTH).expect("dangling note")),
        [(note.as_path(), Why::NamesNothing)]
    );

    let whole = bench
        .library
        .portrait_of_a_sky(&path)
        .expect("portrait for damaged note");
    let note = notes().pop().expect("a note to damage");
    let mut bytes = fs::read(&note).expect("valid note");

    bytes.pop();
    fs::write(&note, bytes).expect("cut short");

    assert_eq!(
        told(&bench.library.swept(A_MONTH).expect("broken note")),
        [(note.as_path(), Why::Unreadable)]
    );
    assert!(bench.library.path_of_portrait(&whole.name).is_file());
}

#[test]
fn a_portrait_that_is_no_picture_is_refused_and_one_cut_short_is_swept_at_once() {
    let bench = Bench::set_up();
    let document = bench.document(DOCUMENT);
    let name = name_of_a_model(&document).expect("a name");

    let kept = bench.library.path_of_portrait(&name);

    bench
        .library
        .keeps_a_portrait(&name, b"no picture at all")
        .expect("what is kept");

    assert!(bench.library.portrait(&name).is_err());

    let mut whole = fs::read(&kept).expect("a portrait");

    whole.pop();
    fs::write(&kept, &whole).expect("a portrait cut short");

    assert!(matches!(
        bench.library.portrait(&name),
        Err(Error::Damaged { .. })
    ));
    assert_eq!(
        told(&bench.library.swept(A_MONTH).expect("a sweep")),
        [(kept.as_path(), Why::Unreadable)]
    );
}

#[test]
fn what_is_read_is_marked_as_used_once_an_hour_at_most() {
    let bench = Bench::set_up();

    let Shelved {
        model,
        textures,
        it,
        ..
    } = shelved(&bench);

    unused_for(&model, 40);
    unused_for(&textures[0], 40);

    shelved(&bench);
    bench.library.texture(&it.textures[0]).expect("a texture");

    assert!(last_used(&model) < A_DAY);
    assert!(last_used(&textures[0]) < A_DAY);

    let marked = fs::metadata(&model).and_then(|held| held.modified()).ok();

    shelved(&bench);

    assert_eq!(
        fs::metadata(&model).and_then(|held| held.modified()).ok(),
        marked
    );
}

#[test]
fn a_look_at_what_is_stale_changes_nothing_and_marks_nothing() {
    let bench = Bench::set_up();

    let Shelved {
        model, textures, ..
    } = shelved(&bench);

    unused_for(&model, 40);
    unused_for(&textures[0], 40);

    let before = all_in(&bench.library);
    let stale = bench.library.stale(A_MONTH).expect("a look");

    assert_eq!(
        told(&stale),
        [
            (model.as_path(), Why::LongUnused),
            (textures[0].as_path(), Why::NamedByNothing)
        ]
    );
    assert_eq!(all_in(&bench.library), before);
    assert!(last_used(&model) > A_MONTH);
}

#[test]
fn nothing_used_within_a_day_goes_however_short_a_time_is_asked_for() {
    let bench = Bench::set_up();

    shelved(&bench);

    assert!(told(&bench.library.swept(Duration::ZERO).expect("a sweep")).is_empty());
}

#[test]
fn what_is_damaged_goes_at_once_and_what_was_never_finished_after_a_day() {
    let bench = Bench::set_up();

    let Shelved {
        model, textures, ..
    } = shelved(&bench);
    let long_left = textures[0].with_extension("12-3.part");
    let being_written = textures[0].with_extension("12-4.part");
    let stored = fs::read(&textures[0]).expect("a texture");
    let mut damaged = fs::read(&model).expect("a model");

    fs::write(&textures[0], &stored[..stored.len() / 2]).expect("a texture cut short");
    fs::write(&long_left, &stored[..9]).expect("an unfinished texture");
    fs::write(&being_written, &stored[..9]).expect("another");
    unused_for(&long_left, 2);

    let last = damaged.len() - 1;

    damaged[last] ^= 1;
    fs::write(&model, damaged).expect("a damaged model");

    let swept = bench.library.swept(A_MONTH).expect("a sweep");

    assert_eq!(
        told(&swept),
        [
            (model.as_path(), Why::Unreadable),
            (textures[0].as_path(), Why::Unreadable),
            (long_left.as_path(), Why::NeverFinished),
        ]
    );
    assert!(being_written.is_file());
}

#[test]
fn links_and_what_strangers_put_there_are_left_alone() {
    let bench = Bench::set_up();

    let Shelved {
        model, textures, ..
    } = shelved(&bench);
    let library = bench.library.folder();
    let elsewhere = bench.scratch.path("elsewhere");
    let linked = library.join("textures").join(strange_name('d'));

    fs::create_dir_all(elsewhere.join("inside")).expect("a folder elsewhere");
    fs::create_dir_all(library.join("pipelines")).expect("compiled pipelines");
    fs::remove_file(&model).expect("a model gone");

    let carried = elsewhere.join(strange_name('e'));

    fs::rename(&textures[0], &carried).expect("a texture elsewhere");
    unused_for(&carried, 99);
    symlink(&carried, &linked).expect("a link to it");
    symlink(&elsewhere, library.join("pictures")).expect("a shelf that is a link");

    let strangers = [
        library.join("notes.txt"),
        library.join("pipelines").join(strange_name('f')),
        library.join("textures").join(strange_name('f')),
        library.join("textures").join(strange_name('F')),
        library.join("textures/notes.txt"),
        library.join("textures/notes.1-2.part"),
        library.join("models").join(strange_name('0')),
    ];

    for path in &strangers[..6] {
        fs::write(path, "somebody's").expect("a stranger's file");
        unused_for(path, 99);
    }

    fs::copy(&carried, &strangers[6]).expect("a texture among the models");
    unused_for(&strangers[6], 99);

    for path in &textures[1..] {
        fs::remove_file(path).expect("the other textures gone");
    }

    let swept = bench.library.swept(A_MONTH).expect("a sweep");

    assert!(told(&swept).is_empty(), "{swept:?}");
    assert!(strangers.iter().all(|path| path.is_file()));
    assert!(linked.is_symlink() && carried.is_file());
}

#[test]
fn a_folder_that_is_no_library_is_refused() {
    let bench = Bench::set_up();

    shelved(&bench);

    let scratch = Scratch::made();
    let a_link = scratch.path("link");

    fs::create_dir_all(scratch.path("photographs/holidays")).expect("a folder");
    symlink(bench.library.folder(), &a_link).expect("a link to a library");

    for folder in [scratch.path("photographs"), scratch.path("nowhere"), a_link] {
        assert!(
            matches!(
                Library::in_folder(&folder).swept(A_MONTH),
                Err(Error::NotALibrary { path }) if path == folder
            ),
            "{}",
            folder.display()
        );
    }
}
