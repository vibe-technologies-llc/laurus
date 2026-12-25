use std::{
    fmt::Write as _,
    fs::{self, File},
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};

use bevy_ecs::resource::Resource;
use laurus_physics::{Track, Tracks};
use laurus_runtime::{
    Capture, Error, Filming, Folders, Game, Gpu, Holding, Kept, Plugin, Result, Saves, Size, Stage,
    Validation, captured, without_a_window,
};
use laurus_scene::{Id, Known, Place, Refused, Wrong};
use laurus_script::Said;
use parking_lot::Mutex;
use toml::{Table, Value};

use crate::{
    gpu_is_skipped,
    staging::{Scratch, gpu, shown},
};

const SNOWED_IN: &str = r#"laurus = "scene"
version = 1

[weather]
lies = 0.2

[entities.floor]
static = {}
place = { at = [0, -0.5, 0] }
solid = { size = [40, 1, 40] }

[entities.crate]
place = { at = [0, 0.5, 3] }
body = {}
solid = { size = [1, 1, 1] }
"#;
const STORMY: &str = r#"laurus = "scene"
version = 1

[weather]
rain = 1
turns_within = 1
flashes = 12
"#;
const COINS: &str = "coins";
const AT_FIRST: i64 = 3;
const A_FRAME: Duration = Duration::from_nanos(1_000_000_000 / 60);
const MANY: usize = 2000;
const MEASURED: usize = 30_000;
const TIMES: usize = 10;

#[derive(Clone, Debug, PartialEq, Eq, Resource)]
struct Purse(i64);

struct Banking;

impl Holding for Purse {
    const NAME: &'static str = "purse";

    fn handed_over(&self) -> Table {
        Table::from_iter([(COINS.to_owned(), self.0.into())])
    }

    fn taken_back(held: &Table) -> std::result::Result<Self, Wrong> {
        held.get(COINS)
            .and_then(Value::as_integer)
            .filter(|coins| *coins >= 0)
            .map(Self)
            .ok_or(Wrong::Field {
                field: COINS,
                refused: Refused::OutOfRange,
            })
    }
}

impl Plugin for Banking {
    fn plugged(&self, into: &mut Game) -> Result<()> {
        into.holds::<Purse>()?;
        into.world.insert_resource(Purse(AT_FIRST));

        Ok(())
    }
}

fn banking() -> Game {
    Game::with(&[&Banking]).expect("a game")
}

fn opened(gpu: &Gpu, scratch: &Scratch, game: Game) -> Stage {
    Stage::open(gpu, &scratch.path("scene.toml"), &scratch.folders(), game).expect("a stage")
}

fn coins(stage: &Stage) -> Option<i64> {
    stage
        .game
        .world
        .get_resource::<Purse>()
        .map(|purse| purse.0)
}

#[test]
fn two_plugins_that_hold_something_under_one_name_are_refused_as_the_game_is_made() {
    assert!(matches!(
        Game::with(&[&Banking, &Banking]).err(),
        Some(Error::HeldTwice { name: "purse" })
    ));
}

#[test]
fn what_a_plugin_holds_comes_back_with_a_save_and_outlives_a_game_without_the_plugin() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();
    let [rich, passed_on] = ["rich", "passed-on"].map(|slot| Id::new(slot).expect("an id"));

    let mut stage = opened(&gpu, &scratch, banking());

    stage.game.world.insert_resource(Purse(70));
    stage.save(&rich, None).expect("it is being saved");
    stage.wait_for_its_saves().expect("it is saved");
    stage.start_over(banking()).expect("it starts over");

    assert_eq!(coins(&stage), Some(AT_FIRST));

    stage.load(&rich, banking()).expect("it comes back");

    assert_eq!(coins(&stage), Some(70));

    let mut without = opened(&gpu, &scratch, Game::default());

    without.load(&rich, Game::default()).expect("it comes back");
    without.save(&passed_on, None).expect("it is being saved");
    without.wait_for_its_saves().expect("it is saved");

    assert_eq!(coins(&without), None);

    stage.start_over(banking()).expect("it starts over");
    stage.load(&passed_on, banking()).expect("it comes back");

    assert_eq!(coins(&stage), Some(70));
}

#[test]
fn how_hard_it_stormed_comes_back_with_a_save_so_its_thunder_is_heard_out() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();
    let [ended, again] = ["ended", "again"].map(|slot| Id::new(slot).expect("an id"));

    fs::write(scratch.path("scene.toml"), STORMY).expect("a scene");

    let written = |stage: &mut Stage, slot: &Id| -> Table {
        stage.save(slot, None).expect("it is being saved");
        stage.wait_for_its_saves().expect("it is saved");

        fs::read_to_string(stage.game.world.resource::<Saves>().path(slot))
            .expect("a save")
            .parse()
            .expect("a table")
    };
    let a_minute = |stormed: &Value| stormed[1].as_float().expect("a number");
    let mut stage = opened(&gpu, &scratch, Game::default());

    for _ in 0..600 {
        stage.game.advance(A_FRAME);
    }

    let mut saved = written(&mut stage, &ended);

    let stormed = saved["has_stormed"].as_array().expect("a storm").clone();

    assert_eq!(stormed.len(), 5);
    assert!(a_minute(&stormed[0]) > 11.0 && a_minute(&stormed[4]) == 0.0);

    stage.load(&ended, Game::default()).expect("it comes back");

    assert_eq!(
        written(&mut stage, &again)["has_stormed"],
        stormed.clone().into()
    );

    let path = stage.game.world.resource::<Saves>().path(&ended);
    let mut spoilt = stormed.clone();

    spoilt.extend(
        toml::toml! { all = [[-3, 1.0], "here", [7, "loud"], [8]] }
            .remove("all")
            .expect("a list")
            .as_array()
            .cloned()
            .expect("a list"),
    );
    saved.insert("has_stormed".to_owned(), spoilt.into());
    fs::write(&path, saved.to_string()).expect("a save");
    stage.load(&ended, Game::default()).expect("it comes back");

    assert_eq!(written(&mut stage, &again)["has_stormed"], stormed.into());
}

#[test]
fn what_is_trodden_into_snow_comes_back_with_a_save_and_what_is_no_track_does_not() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();
    let slot = Id::new("snow").expect("an id");

    fs::write(scratch.path("scene.toml"), SNOWED_IN).expect("a scene");

    let trodden = |stage: &Stage| -> Vec<Track> {
        stage
            .game
            .world
            .resource::<Tracks>()
            .all()
            .copied()
            .collect()
    };
    let mut stage = opened(&gpu, &scratch, Game::default());

    for _ in 0..30 {
        stage.game.advance(A_FRAME);
    }

    let laid = trodden(&stage);

    assert_eq!(laid.len(), 1, "{laid:?}");

    stage.save(&slot, None).expect("it is being saved");
    stage.wait_for_its_saves().expect("it is saved");
    stage.start_over(Game::default()).expect("it starts over");

    assert!(trodden(&stage).is_empty());

    stage.load(&slot, Game::default()).expect("it comes back");

    assert_eq!(trodden(&stage), laid);

    let path = stage.game.world.resource::<Saves>().path(&slot);
    let mut saved: Table = fs::read_to_string(&path)
        .expect("a save")
        .parse()
        .expect("a table");

    saved.insert(
        "tracks_in_snow".to_owned(),
        toml::toml! { all = [[1.0], "here", [1e300, 0.0, 0.0, 0.0, 0.0, 0.0, 0.1, 0.1]] }["all"]
            .clone(),
    );
    fs::write(&path, saved.to_string()).expect("a save");
    stage.load(&slot, Game::default()).expect("it comes back");

    assert!(trodden(&stage).is_empty());
}

#[test]
fn a_save_from_before_a_plugin_held_anything_loads_and_one_the_plugin_refuses_does_not() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();
    let slot = Id::new("one").expect("an id");

    let mut stage = opened(&gpu, &scratch, banking());

    stage.save(&slot, None).expect("it is being saved");
    stage.wait_for_its_saves().expect("it is saved");

    let path = stage.game.world.resource::<Saves>().path(&slot);
    let good = fs::read_to_string(&path).expect("a save");
    let before: Table = good.parse().expect("a table");
    let older = Table::from_iter(before.into_iter().filter(|(name, _)| name != "holds"));

    assert_ne!(older.to_string().parse::<Table>(), good.parse::<Table>());

    fs::write(&path, older.to_string()).expect("a file");
    stage.game.world.insert_resource(Purse(9));
    stage.load(&slot, banking()).expect("it comes back");

    assert_eq!(coins(&stage), Some(AT_FIRST));

    fs::write(&path, good.replace("coins = 3", "coins = -3")).expect("a file");
    stage.game.world.insert_resource(Purse(9));

    assert!(matches!(
        stage.load(&slot, banking()),
        Err(Error::NotTakenBack { name: "purse", .. })
    ));
    assert_eq!(coins(&stage), Some(9));
}

#[derive(Clone, Resource)]
struct Heavy(Arc<Mutex<()>>);

impl Holding for Heavy {
    const NAME: &'static str = "heavy";

    fn handed_over(&self) -> Table {
        drop(self.0.lock());

        Table::new()
    }

    fn taken_back(_: &Table) -> std::result::Result<Self, Wrong> {
        Ok(Self(Arc::default()))
    }
}

struct Carrying(Arc<Mutex<()>>);

impl Plugin for Carrying {
    fn plugged(&self, into: &mut Game) -> Result<()> {
        into.holds::<Heavy>()?;
        into.world.insert_resource(Heavy(Arc::clone(&self.0)));

        Ok(())
    }
}

fn carrying(hand: &Arc<Mutex<()>>) -> Game {
    Game::with(&[&Banking, &Carrying(Arc::clone(hand))]).expect("a game")
}

const HEARS: &str = r#"
laurus = "scene"
version = 1

[entities.hearer]
script.file = "hearer.rhai"
"#;

const HEARER: &str = r#"
let heard = [];

fn told(what, with_it) {
    heard.push(`${what} ${with_it} of ${saves().len()}`);
    keep("heard", heard);
}
"#;

fn with_a_hearer() -> Scratch {
    let scratch = Scratch::with_a_scene();

    fs::write(scratch.path("scene.toml"), HEARS).expect("a scene");
    fs::write(scratch.path("hearer.rhai"), HEARER).expect("a script");

    scratch
}

fn saves_for_the_hearer(stage: &mut Stage, slot: &Id) {
    let hearer = stage
        .game
        .world
        .resource::<Known>()
        .entity(&Id::new("hearer").expect("an id"));

    stage.save(slot, hearer).expect("it is being saved");
}

fn heard(stage: &Stage) -> Vec<String> {
    match stage.game.world.resource::<Kept>().0.get("heard") {
        Some(Said::List(heard)) => heard
            .iter()
            .map(|said| match said {
                Said::Text(text) => text.clone(),
                _ => panic!("{said:?}"),
            })
            .collect(),

        _ => Vec::new(),
    }
}

fn names(stage: &Stage) -> Vec<String> {
    stage
        .game
        .world
        .resource::<Saves>()
        .all()
        .into_iter()
        .map(|(name, _)| name)
        .collect()
}

#[test]
fn a_stage_counts_time_played_over_scenes_and_saves_and_says_it_of_each_save() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();
    let [first, second] = ["first", "second"].map(|slot| Id::new(slot).expect("an id"));
    let says = [("chapter".to_owned(), Said::Count(2))].into();

    let mut stage = opened(&gpu, &scratch, Game::default());

    for _ in 0..60 {
        stage.advance(A_FRAME);
    }

    stage
        .save_saying(&first, None, Some(&says))
        .expect("it is being saved");
    stage
        .go_to("scene.toml", Game::default())
        .expect("it goes over");

    for _ in 0..60 {
        stage.advance(A_FRAME);
    }

    stage.save(&second, None).expect("it is being saved");
    stage.wait_for_its_saves().expect("it is saved");

    let saves = stage.game.world.resource::<Saves>().clone();
    let [one, two] = [&first, &second].map(|slot| saves.head_of(slot));

    let [one_played, two_played] = [&one, &two].map(|head| head.played.expect("how long"));

    assert_eq!(one.scene.as_deref(), Some("scene.toml"));
    assert_eq!(one.says, Some(says));
    assert_eq!(two.says, None);
    assert!(two_played >= one_played + A_FRAME * 60);

    stage.load(&first, Game::default()).expect("it comes back");
    stage.save(&second, None).expect("it is being saved");
    stage.wait_for_its_saves().expect("it is saved");

    let back = saves.head_of(&second).played.expect("how long");

    assert!(back.abs_diff(one_played) < A_FRAME * 2);
}

#[test]
fn a_game_goes_on_while_it_is_saved_and_hears_of_it_once_the_file_is_there() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = with_a_hearer();
    let gpu = gpu();
    let hand = Arc::new(Mutex::new(()));
    let slot = Id::new("one").expect("an id");

    let mut stage = opened(&gpu, &scratch, carrying(&hand));

    let holds_it_up = hand.lock();

    saves_for_the_hearer(&mut stage, &slot);

    for _ in 0..5 {
        stage.advance(A_FRAME);
    }

    assert_eq!(heard(&stage), Vec::<String>::new());
    assert_eq!(names(&stage), Vec::<String>::new());

    drop(holds_it_up);
    stage.wait_for_its_saves().expect("it is saved");

    for _ in 0..5 {
        stage.advance(A_FRAME);
    }

    assert_eq!(heard(&stage), ["saved one of 1"]);
    assert_eq!(names(&stage), ["one"]);
}

#[test]
fn a_slot_saved_to_again_and_loaded_at_once_comes_back_as_it_was_last_asked_for() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();
    let hand = Arc::new(Mutex::new(()));
    let [one, other] = ["one", "other"].map(|slot| Id::new(slot).expect("an id"));

    let mut stage = opened(&gpu, &scratch, carrying(&hand));
    let holds_it_up = hand.lock();

    for held in 10..15 {
        stage.game.world.insert_resource(Purse(held));
        stage.save(&one, None).expect("it is being saved");
    }

    stage.game.world.insert_resource(Purse(99));
    stage.save(&other, None).expect("it is being saved");
    drop(holds_it_up);
    stage.load(&one, carrying(&hand)).expect("it comes back");

    assert_eq!(coins(&stage), Some(14));

    stage.load(&other, carrying(&hand)).expect("it comes back");

    assert_eq!(coins(&stage), Some(99));
}

#[test]
fn a_save_asked_for_as_the_game_is_left_is_on_the_disk_whole() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();
    let slot = Id::new("last").expect("an id");

    fs::write(scratch.path("scene.toml"), many(MANY)).expect("a scene");

    let mut left = opened(&gpu, &scratch, banking());

    left.game.world.insert_resource(Purse(5));

    let mut places = left.game.world.query::<&mut Place>();

    for mut place in places.iter_mut(&mut left.game.world) {
        place.at[1] += 1.0;
    }

    left.save(&slot, None).expect("it is being saved");
    drop(left);

    let mut again = opened(&gpu, &scratch, banking());

    again.load(&slot, banking()).expect("it comes back");

    let mut places = again.game.world.query::<&Place>();

    assert_eq!(coins(&again), Some(5));
    assert_eq!(places.iter(&again.game.world).len(), MANY);
    assert!(
        places
            .iter(&again.game.world)
            .all(|place| (place.at[1] - 1.0).abs() < 1e-9)
    );
}

#[test]
fn a_save_that_cannot_be_written_is_said_not_to_be_and_the_next_one_is_tried() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = with_a_hearer();
    let gpu = gpu();
    let slot = Id::new("one").expect("an id");

    fs::write(scratch.path("saves"), "no folder").expect("a file in the way");

    let mut stage = opened(&gpu, &scratch, banking());

    saves_for_the_hearer(&mut stage, &slot);

    assert!(stage.wait_for_its_saves().is_err());

    stage.advance(A_FRAME);
    fs::remove_file(scratch.path("saves")).expect("nothing in the way");
    saves_for_the_hearer(&mut stage, &slot);
    stage.wait_for_its_saves().expect("it is saved");
    stage.advance(A_FRAME);

    assert_eq!(heard(&stage), ["not saved one of 0", "saved one of 1"]);
}

const SHOWS_ITS_SAVE: &str = r#"
laurus = "scene"
version = 1

[entities.shown]
panel.stands = "middle"
picture = {}
script.file = "shows.rhai"
"#;

const SHOWS_WHAT_HAS_A_PICTURE: &str = r#"
let shown = "nothing";

fn each_frame(seconds) {
    for one in saves() {
        if one.picture != () {
            shown = one.picture;
            me.picture.file = one.picture;
        }
    }

    keep("heard", [shown]);
}
"#;

const GREEN: [u8; 3] = [0, 255, 0];
const OF_THE_MENU: Size = Size {
    width: 64,
    height: 64,
};

fn a_green_picture(path: &Path) {
    let file = File::create(path).expect("a file");
    let mut encoder = png::Encoder::new(file, OF_THE_MENU.width, OF_THE_MENU.height);

    encoder.set_color(png::ColorType::Rgb);

    let mut writer = encoder.write_header().expect("a picture");

    writer
        .write_image_data(&GREEN.repeat((OF_THE_MENU.width * OF_THE_MENU.height) as usize))
        .expect("its pixels");
    writer.finish().expect("a picture");
}

#[test]
fn a_save_made_with_nothing_drawn_has_no_picture_and_a_menu_shows_the_one_a_save_has() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();
    let slot = Id::new("one").expect("an id");
    let into = scratch.path("menu.png");

    fs::write(scratch.path("scene.toml"), SHOWS_ITS_SAVE).expect("a scene");
    fs::write(scratch.path("shows.rhai"), SHOWS_WHAT_HAS_A_PICTURE).expect("a script");

    let mut stage = opened(&gpu, &scratch, Game::default());

    let saved = stage.game.world.resource::<Saves>().path(&slot);
    let picture = saved.with_extension("png");

    fs::create_dir_all(saved.parent().expect("a folder")).expect("a folder");
    a_green_picture(&picture);
    stage.save(&slot, None).expect("it is being saved");
    stage.wait_for_its_saves().expect("it is saved");
    stage.advance(A_FRAME);

    assert!(saved.is_file());
    assert!(!picture.exists());
    assert_eq!(heard(&stage), ["nothing"]);

    a_green_picture(&picture);
    stage.advance(A_FRAME);

    assert_eq!(heard(&stage), ["save:one"]);

    let capture = Capture {
        view: None,
        size: OF_THE_MENU,
        frames: 1,
        filming: Filming::Settled,
        hdr: false,
        upscalers: None,
        accounts: false,
        counts_rays: false,
        peeks_at: None,
        into: &into,
    };

    captured(&gpu, &mut stage, &capture).expect("a capture");

    let (info, pixels) = shown(&into);

    let middle = &pixels[32 * info.line_size + 32 * 3..][..3];

    assert!(middle[1] > 200 && middle[0] < 60, "{middle:?}");

    assert!(stage.game.world.resource::<Saves>().forget(&slot));
    assert!(!saved.exists());
    assert!(!picture.exists());
}

fn many(count: usize) -> String {
    let mut scene = String::from("laurus = \"scene\"\nversion = 1\n");

    for number in 0..count {
        writeln!(
            scene,
            "[entities.thing-{number}]\nplace.at = [{}, 0.0, {}]\nmodel.file = \"models/square.gltf\"",
            number % 200,
            number / 200
        )
        .expect("a line");
    }

    scene
}

#[test]
#[ignore = "it measures and proves nothing"]
fn what_a_save_costs_the_frame_that_asks_for_it() {
    let gpu = without_a_window(Validation::Off).expect("a device that can trace rays");
    let scratch = Scratch::with_a_scene();
    let slot = Id::new("measured").expect("an id");
    let folders = Folders {
        saves: scratch.path("saves"),
        ..Folders::of_this_person().expect("folders")
    };
    let scenes = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenes");

    fs::write(scratch.path("many.toml"), many(MEASURED)).expect("a scene");

    for (path, folders) in [
        (scratch.path("many.toml"), scratch.folders()),
        (scenes.join("bistro.toml"), folders.clone()),
        (scenes.join("valley.toml"), folders),
    ] {
        let mut stage = Stage::open(&gpu, &path, &folders, Game::default()).expect("a stage");

        for _ in 0..4 {
            stage.advance(A_FRAME);
        }

        let mut places = stage.game.world.query::<&mut Place>();

        for mut place in places.iter_mut(&mut stage.game.world).step_by(10) {
            place.at[1] += 1.0;
        }

        for _ in 0..TIMES {
            let begun = Instant::now();

            stage.save(&slot, None).expect("it is being saved");

            let asked = begun.elapsed();

            stage.wait_for_its_saves().expect("it is saved");
            println!(
                "{}: {asked:?} of the frame, there after {:?}",
                path.display(),
                begun.elapsed()
            );
        }

        let saved = stage.game.world.resource::<Saves>().path(&slot);

        println!("{} bytes", fs::metadata(saved).expect("a save").len());
    }
}
