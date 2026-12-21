use std::{
    env, fs,
    path::{Path, PathBuf},
    process,
    sync::atomic::{AtomicUsize, Ordering},
    time::Duration,
};

use bevy_ecs::{
    entity::Entity,
    query::{Or, With},
    world::Mut,
};
use laurus_interface::{Interface, Rect, Words};
use laurus_scene::{Clock, Id, Known, Lamp, Place, Scene, Standing};
use laurus_script::{Faults, Said, Scripts, script_keeps_the};
use toml::Table;

use super::{Brought, MOST_BROUGHT};
use crate::{
    game::Game,
    interface::Easing,
    prefabs::PrefabFiles,
    roots::Roots,
    saves::{changes_in, comes_back_in, names_what_has_none, section_of},
};

const A_SIXTIETH: Duration = Duration::from_nanos(1_000_000_000 / 60 + 1);
const SIZE: [u32; 2] = [1920, 1080];

const RISES: &str = r#"laurus = "scene"
version = 1

[entities.number]
panel = { stands = "top-left", wide = 100.0, high = 40.0 }
words = { says = "0", size = 30.0 }
"#;
const GLOWS: &str = r#"laurus = "scene"
version = 1

[entities.flame]
lamp.lumens = 100.0
"#;
const HUD: &str = r#"laurus = "scene"
version = 1

[entities.list]
panel = { stands = "bottom-right", holds = "down", wide = 400.0, high = 300.0 }

[entities.post]
place.at = [4.0, 0.0, 0.0]

[entities.striker]
place.at = [0.0, 1.0, 0.0]
script.file = "strikes.rhai"
"#;

static SCRATCHES: AtomicUsize = AtomicUsize::new(0);

struct Playing {
    game: Game,
    began: Scene,
    folder: PathBuf,
}

impl Drop for Playing {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.folder).ok();
    }
}

fn id(text: &str) -> Id {
    Id::new(text).expect("an id")
}

fn with_what_can_be_brought(folder: &Path) -> Game {
    let mut game = Game::default();

    game.world.insert_resource(PrefabFiles::within(Roots::of(
        &folder.join("scene.toml"),
        None,
        folder,
    )));

    game
}

fn playing(script: &str) -> Playing {
    let folder = env::temp_dir().join(format!(
        "laurus-brought-{}-{}",
        process::id(),
        SCRATCHES.fetch_add(1, Ordering::Relaxed)
    ));

    fs::create_dir_all(&folder).expect("a scratch folder");
    fs::write(folder.join("rises.toml"), RISES).expect("a prefab");
    fs::write(folder.join("glows.toml"), GLOWS).expect("a prefab");

    let mut game = with_what_can_be_brought(&folder);

    let began = Scene::read(HUD, game.registry()).expect("a scene");

    game.world
        .resource_mut::<Scripts>()
        .read("strikes.rhai", script)
        .expect("a script");
    game.begin(&began).expect("it begins");

    Playing {
        game,
        began,
        folder,
    }
}

impl Playing {
    fn goes_on(&mut self, frames: usize) {
        for _ in 0..frames {
            self.game.advance(A_SIXTIETH);
        }

        let faults: Vec<String> = self
            .game
            .world
            .resource::<Faults>()
            .0
            .iter()
            .map(|(_, error)| format!("{error:?}"))
            .collect();

        assert!(faults.is_empty(), "{faults:?}");
    }

    fn entity(&self, text: &str) -> Option<Entity> {
        self.game.world.resource::<Known>().entity(&id(text))
    }

    fn keeps(&self, name: &str) -> Said {
        let striker = self.entity("striker").expect("a striker");

        script_keeps_the(&self.game.world, striker, name).expect("it is kept")
    }

    fn laid(&mut self, text: &str) -> Option<Rect> {
        let of = self.entity(text)?;

        self.game
            .world
            .resource_scope(|world, mut interface: Mut<'_, Interface>| {
                interface.lays_out(world, SIZE, &|_| None);
                interface.is_laid_in(of)
            })
    }

    fn standing(&mut self) -> usize {
        let world = &mut self.game.world;

        world
            .query_filtered::<(), With<Brought>>()
            .iter(world)
            .count()
    }

    fn entities(&mut self) -> usize {
        let world = &mut self.game.world;

        world
            .query_filtered::<(), Or<(With<Id>, With<Standing>)>>()
            .iter(world)
            .count()
    }

    fn saved(&mut self) -> Table {
        let everyone: Vec<Entity> = {
            let world = &mut self.game.world;

            world.resource_scope(|world, regions: Mut<'_, crate::regions::Regions>| {
                names_what_has_none(world, &regions);
            });
            world
                .query_filtered::<Entity, With<Id>>()
                .iter(world)
                .collect()
        };

        section_of(&mut self.game.world, &self.began, &everyone)
    }
}

#[test]
fn what_is_brought_says_what_it_was_given_and_is_laid_out_in_the_panel_it_hangs_from() {
    let mut playing = playing(
        r##"
fn begins() {
    let list = find("list");

    bring("rises.toml", list, #{ number: #{ words: #{ says: "25", colour: vec(1, 0, 0) } } });
    bring("rises.toml", list, #{ number: #{ words: #{ says: "40" }, panel: #{ high: 60.0 } } });
    bring("rises.toml", vec(0, 2, 0));
}
"##,
    );

    playing.goes_on(2);

    let words = ["brought-1/number", "brought-2/number", "brought-3/number"].map(|text| {
        let number = playing.entity(text).expect("a number");

        playing
            .game
            .world
            .get::<Words>(number)
            .expect("words")
            .clone()
    });

    assert_eq!(
        words.each_ref().map(|words| &*words.says),
        ["25", "40", "0"]
    );
    assert_eq!(words.each_ref().map(|words| words.size), [30.0; 3]);
    assert_eq!(words[0].colour, [1.0, 0.0, 0.0]);

    assert_eq!(
        playing.laid("brought-1/number"),
        Some(Rect {
            at: [1520.0, 780.0],
            size: [100.0, 40.0]
        })
    );
    assert_eq!(
        playing.laid("brought-2/number"),
        Some(Rect {
            at: [1520.0, 820.0],
            size: [100.0, 60.0]
        })
    );
    assert_eq!(
        playing.laid("brought-3/number"),
        Some(Rect {
            at: [0.0, 0.0],
            size: [100.0, 40.0]
        })
    );
}

#[test]
fn what_hangs_from_an_entity_stands_where_that_stands_and_goes_with_it() {
    let mut playing = playing(
        r##"
let at = ();
let frames = 0;

fn begins() {
    let glowing = bring("glows.toml", find("post"));

    at = stands_at(glowing);
}

fn each_frame(seconds) {
    frames += 1;

    if frames == 5 { remove(find("post")); }
}
"##,
    );

    playing.goes_on(2);

    assert_eq!(playing.keeps("at"), Said::Vector([4.0, 0.0, 0.0].into()));
    assert!(playing.entity("brought-1/flame").is_some());

    playing.goes_on(5);

    assert_eq!(playing.entity("brought-1/flame"), None);
    assert_eq!(playing.standing(), 0);
}

#[test]
fn what_cannot_be_brought_is_refused_with_why_and_leaves_nothing_behind() {
    const REFUSED: [(&str, &str); 9] = [
        (
            "bring(\"rises.toml\", me, #{ letter: #{} })",
            "rises.toml holds nothing called letter",
        ),
        (
            "bring(\"rises.toml\", me, #{ Number: #{} })",
            "Number is not an id: small letters, digits and dashes are",
        ),
        (
            "bring(\"rises.toml\", me, #{ number: #{ wrods: #{} } })",
            "there is no part or property wrods",
        ),
        (
            "bring(\"rises.toml\", me, #{ number: #{ words: #{ size: \"big\" } } })",
            "a words cannot be put there: ",
        ),
        (
            "bring(\"rises.toml\", me, #{ number: #{ words: \"25\" } })",
            "a part is given as a table",
        ),
        ("bring(\"rises.toml\", scene())", "the scene itself cannot"),
        ("bring(\"rises.toml\", gone)", "it is gone"),
        (
            "bring(\"rises.toml\", \"here\")",
            "at has to be a vector or an entity",
        ),
        (
            "bring(\"nowhere.toml\", me)",
            "nowhere.toml cannot be brought in",
        ),
    ];

    for (call, why) in REFUSED {
        let mut playing = playing(&format!(
            "let why = \"\";\n\nfn begins() {{\n    let gone = make();\n\n    remove(gone);\n\n    try {{ {call}; }} catch (refused) {{ why = refused.to_string(); }}\n}}\n"
        ));

        playing.goes_on(1);

        let Said::Text(said) = playing.keeps("why") else {
            panic!("no text");
        };

        assert!(said.contains(why), "{call}: {said}");
        assert_eq!(playing.entities(), playing.began.entities.len(), "{call}");
        assert_eq!(playing.standing(), 0, "{call}");
    }
}

#[test]
fn no_more_are_brought_than_may_stand_at_once_until_one_of_them_goes() {
    let mut playing = playing(
        r##"
let why = "";
let last = ();
let lets_go = false;

fn each_frame(seconds) {
    if lets_go {
        remove(last);
        lets_go = false;
    }

    for one in 0..400 {
        try {
            last = bring("glows.toml", me);
        } catch (refused) {
            why = refused.to_string();

            return;
        }
    }
}

fn told(what, with_it) { lets_go = true; }
"##,
    );

    playing.goes_on(MOST_BROUGHT / 400 - 1);

    assert_eq!(playing.keeps("why"), Said::Text(String::new()));

    playing.goes_on(3);

    assert_eq!(playing.standing(), MOST_BROUGHT);
    assert_eq!(
        playing.keeps("why"),
        Said::Text(format!(
            "more than {MOST_BROUGHT} things brought in stand at once"
        ))
    );
}

#[test]
fn what_is_let_go_goes_after_its_seconds_or_once_it_is_eased_and_a_pause_holds_it() {
    let mut playing = playing(
        r##"
fn begins() {
    let timed = bring("rises.toml", me);
    let eased = bring("rises.toml", me);
    let faded_twice = bring("rises.toml", me);
    let still = bring("rises.toml", me);
    let stays = bring("rises.toml", me);

    timed.goes_after(0.5);

    eased.slide(0, -100, 1.0, "out");
    eased.fade(0.0, 0.25, "in");
    eased.goes_once_eased();

    find("brought-3/number").fade(0.0, 0.25, "linear");
    faded_twice.goes_once_eased();

    still.goes_once_eased();
    stays.fade(0.0, 0.1, "linear");
}
"##,
    );
    let there = |playing: &Playing| {
        [1, 2, 3, 4, 5].map(|one| playing.entity(&format!("brought-{one}/number")).is_some())
    };

    playing.goes_on(1);

    assert_eq!(there(&playing), [true, true, true, false, true]);

    playing.goes_on(10);

    let slid = playing.laid("brought-2/number").expect("it is there");

    assert!(slid.at[1] < 0.0, "{slid:?}");

    playing.game.world.resource_mut::<Clock>().is_paused = true;
    playing.goes_on(120);

    assert_eq!(there(&playing), [true, true, true, false, true]);

    playing.game.world.resource_mut::<Clock>().is_paused = false;
    playing.goes_on(10);

    assert_eq!(there(&playing), [true, true, false, false, true]);

    playing.goes_on(15);

    assert_eq!(there(&playing), [false, true, false, false, true]);

    playing.goes_on(30);

    assert_eq!(there(&playing), [false, false, false, false, true]);
    assert_eq!(playing.standing(), 1);
}

#[test]
fn a_save_keeps_what_was_brought_and_nothing_that_is_on_its_way_out() {
    let mut playing = playing(
        r##"
let holds = ();

fn begins() {
    bring("glows.toml", vec(1, 2, 3), #{ flame: #{ lamp: #{ lumens: 40.0 } } });

    holds = bring("rises.toml", me);
    holds.goes_after(60.0);

    let below = bring("rises.toml", holds);
    let post = find("post");

    post.goes_once_eased();
    find("list").fade(0.5, 60.0, "linear");
}
"##,
    );

    playing.goes_on(1);

    let section = playing.saved();
    let mut back = with_what_can_be_brought(&playing.folder);

    back.world
        .resource_mut::<Scripts>()
        .read("strikes.rhai", "let holds = 1;\n")
        .expect("a script");

    let changed = changes_in(&section, back.registry())
        .and_then(|changes| changes.made_to(playing.began.clone()))
        .expect("a scene");

    assert!(playing.entity("brought-2").is_some());
    assert!(playing.entity("brought-3").is_some());

    back.fill(&changed).expect("it is filled");
    comes_back_in(&mut back.world, &section);
    back.comes_to_life();
    back.advance(A_SIXTIETH);

    let known = |text: &str| back.world.resource::<Known>().entity(&id(text));
    let flame = known("brought-1/flame").expect("a flame");
    let striker = known("striker").expect("a striker");

    assert_eq!(back.world.get::<Lamp>(flame).expect("a lamp").lumens, 40.0);
    assert_eq!(
        known("brought-1").map(|top| back.world.get::<Place>(top).expect("a place").at),
        Some([1.0, 2.0, 3.0])
    );
    assert!(
        [
            "post",
            "brought-2",
            "brought-2/number",
            "brought-3",
            "brought-3/number"
        ]
        .iter()
        .all(|gone| known(gone).is_none())
    );
    assert_eq!(
        script_keeps_the(&back.world, striker, "holds"),
        Some(Said::Nothing)
    );
    assert_eq!(
        back.world
            .query_filtered::<(), With<Brought>>()
            .iter(&back.world)
            .count(),
        1
    );
}

#[test]
fn an_hour_of_strikes_leaves_nothing_of_them_behind() {
    const STRIKES: usize = 3_600;
    const EACH_FRAME: usize = 3;
    const UNTIL_THEY_ARE_GONE: usize = 40;

    let mut playing = playing(
        r##"
let struck = 0;

fn each_frame(seconds) {
    if struck >= 3600 { return; }

    for one in 0..3 {
        let number = bring("rises.toml", me, #{ number: #{ words: #{ says: `${struck}` } } });

        number.slide(0, -100, 0.5, "out");
        number.fade(0.0, 0.5, "in");
        number.goes_once_eased();
        struck += 1;
    }
}
"##,
    );

    let mut most = 0;

    for _ in 0..STRIKES / EACH_FRAME {
        playing.goes_on(1);
        most = most.max(playing.standing());
    }

    playing.goes_on(UNTIL_THEY_ARE_GONE);

    let now = playing.game.world.resource::<Clock>();
    let now = now.since_the_start.as_secs_f64();

    assert_eq!(playing.keeps("struck"), Said::Count(STRIKES as i64));
    assert!(most <= 33 * EACH_FRAME, "{most}");
    assert_eq!(playing.entities(), playing.began.entities.len());
    assert_eq!(
        playing.game.world.resource::<Easing>().go_on(now).count(),
        0
    );
}
