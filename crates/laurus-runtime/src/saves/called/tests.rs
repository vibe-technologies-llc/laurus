use std::{collections::BTreeMap, sync::Arc};

use glam::DVec3;
use laurus_fuzz::Scratch;
use laurus_scene::{Id, Known, Place, Registry, Unfolded};
use toml::{Table, Value};

use super::Heard;
use crate::{
    course::Kept,
    game::Game,
    prefabs::PrefabFiles,
    regions::{LooksFrom, with_the_regions},
    roots::Roots,
    saves::{Saved, taken},
    stage::begun_or_come_back,
};

const SCENE: &str = "scene.toml";
const HUT: &str = "hut.toml";
const CHEST: &str = "chest.toml";
const YARD: &str = "yard.toml";

struct Playing {
    game: Game,
    began: Arc<Unfolded>,
}

fn id(text: &str) -> Id {
    Id::new(text).expect("an id")
}

fn called_anew(said: &str) -> String {
    let lines: Vec<String> = said
        .split_whitespace()
        .map(|pair| {
            let (from, to) = pair.split_once('>').expect("two ids");

            format!("[\"{from}\", \"{to}\"]")
        })
        .collect();

    format!("called_anew = [{}]\n", lines.join(", "))
}

fn holding(called_so: &str, entities: &[&str]) -> String {
    let entities: String = entities
        .iter()
        .map(|said| {
            let (id, rest) = said.split_once(' ').unwrap_or((said, ""));
            let place = if rest.contains("place.at") {
                ""
            } else {
                "place.at = [0, 0, 0]\n"
            };

            format!("\n[entities.{id}]\n{place}{}\n", rest.replace("; ", "\n"))
        })
        .collect();

    format!(
        "laurus = \"scene\"\nversion = 1\n{}{entities}",
        called_anew(called_so)
    )
}

fn released(files: &[(&str, String)]) -> Scratch {
    let scratch = Scratch::made();

    for (file, text) in files {
        scratch.write(file, text.as_bytes());
    }

    scratch
}

fn files_of(scratch: &Scratch) -> PrefabFiles {
    PrefabFiles::within(Roots::of(&scratch.path(SCENE), None, scratch.folder()))
        .leaving_regions_folded()
}

fn saved(text: &str, registry: &Registry) -> Saved {
    Saved::understood(text, registry).expect("a save")
}

fn heard_after(scratch: &Scratch, save: &str) -> (Saved, Heard) {
    let game = Game::default();
    let registry = game.registry();
    let mut files = files_of(scratch);

    let began = files
        .opened_with_regions(&scratch.path(SCENE), registry)
        .expect("a scene");

    saved(save, registry).with_the_names_of_now(&began, &files, registry)
}

impl Playing {
    fn begun(scratch: &Scratch, save: Option<&str>) -> Self {
        let mut game = Game::default();
        let mut files = files_of(scratch);

        let began = files
            .opened_with_regions(&scratch.path(SCENE), game.registry())
            .expect("a scene");
        let save = save.map(|save| saved(save, game.registry()));

        begun_or_come_back(&mut game, &began, files, save).expect("a game");

        Self {
            game,
            began: Arc::new(began),
        }
    }

    fn at(&self, text: &str) -> Option<f64> {
        let world = &self.game.world;
        let entity = world.resource::<Known>().entity(&id(text))?;

        Some(world.get::<Place>(entity)?.at[1])
    }

    fn all_at<const COUNT: usize>(&self, all: [&str; COUNT]) -> [Option<f64>; COUNT] {
        all.map(|text| self.at(text))
    }

    fn lifts(mut self, all: &[(&str, f64)]) -> Self {
        let world = &mut self.game.world;

        for (text, high) in all {
            let entity = world
                .resource::<Known>()
                .entity(&id(text))
                .expect("it is there");

            world.get_mut::<Place>(entity).expect("a place").at[1] = *high;
        }

        self
    }

    fn takes_out(mut self, text: &str) -> Self {
        let world = &mut self.game.world;
        let entity = world
            .resource::<Known>()
            .entity(&id(text))
            .expect("it is there");

        world.despawn(entity);
        self
    }

    fn goes_to(mut self, across: f64) -> Self {
        self.game
            .world
            .insert_resource(LooksFrom::Here(DVec3::new(across, 0.0, 0.0)));

        with_the_regions(&mut self.game.world, |regions, world| {
            while {
                regions.follow_with_no_picture(world);
                !regions.are_settled(world)
            } {}

            regions.follow_with_no_picture(world);
        });
        self
    }

    fn saves(mut self) -> String {
        let scratch = Scratch::made();
        let path = scratch.path("save.toml");
        let began = &self.began;

        let taken = with_the_regions(&mut self.game.world, |regions, world| {
            taken(world, regions, SCENE, began, &Kept::default())
        });

        taken.written_to(&path).expect("a save");

        std::fs::read_to_string(path).expect("a save")
    }
}

fn without_a_word(save: &str) -> String {
    let mut save: Table = save.parse().expect("toml");

    assert!(save.remove("called_anew").is_some());

    save.to_string()
}

fn one(called_so: &str, entities: &[&str]) -> Scratch {
    released(&[(SCENE, holding(called_so, entities))])
}

#[test]
fn a_save_from_before_an_id_changed_goes_on_with_what_it_did_to_the_one_called_so() {
    let before = one("", &["lamp place.at = [1, 0, 0]", "door", "crate"]);
    let after = one(
        "lamp>lantern",
        &["lantern place.at = [1, 0, 0]", "door", "crate"],
    );

    let save = Playing::begun(&before, None)
        .lifts(&[("lamp", 4.0), ("door", 5.0)])
        .takes_out("crate")
        .saves();

    for save in [save.clone(), without_a_word(&save)] {
        let playing = Playing::begun(&after, Some(&save));

        assert_eq!(
            playing.all_at(["lamp", "lantern", "door", "crate"]),
            [None, Some(4.0), Some(5.0), None]
        );
    }

    let taken_out = Playing::begun(&before, None).takes_out("lamp").saves();
    let playing = Playing::begun(&after, Some(&taken_out));

    assert_eq!(playing.all_at(["lamp", "lantern"]), [None, None]);
}

#[test]
fn one_called_anew_twice_is_found_by_a_save_from_before_between_and_after() {
    let releases = [
        one("", &["lamp"]),
        one("lamp>lantern", &["lantern"]),
        one("lamp>lantern lantern>porch", &["porch"]),
    ];

    for (release, name) in releases.iter().zip(["lamp", "lantern", "porch"]) {
        let save = Playing::begun(release, None).lifts(&[(name, 4.0)]).saves();
        let playing = Playing::begun(&releases[2], Some(&save));

        assert_eq!(
            playing.all_at(["lamp", "lantern", "porch"]),
            [None, None, Some(4.0)],
            "{name}"
        );
    }
}

#[test]
fn one_called_as_it_was_again_is_found_by_a_save_from_before_between_and_after() {
    let releases = [
        one("", &["lamp"]),
        one("lamp>lantern", &["lantern"]),
        one("lamp>lantern lantern>lamp", &["lamp"]),
    ];

    for (release, name) in releases.iter().zip(["lamp", "lantern", "lamp"]) {
        let save = Playing::begun(release, None).lifts(&[(name, 4.0)]).saves();
        let playing = Playing::begun(&releases[2], Some(&save));

        assert_eq!(playing.all_at(["lamp", "lantern"]), [Some(4.0), None]);
    }
}

#[test]
fn two_that_swapped_their_names_are_told_apart() {
    let before = one("", &["door", "gate"]);
    let after = one("door>aside gate>door aside>gate", &["door", "gate"]);

    let high = [("door", 4.0), ("gate", 7.0)];
    let from_before = Playing::begun(&before, None).lifts(&high).saves();
    let from_after = Playing::begun(&after, None).lifts(&high).saves();

    let stands = |save: &str| Playing::begun(&after, Some(save)).all_at(["door", "gate", "aside"]);

    assert_eq!(stands(&from_before), [Some(7.0), Some(4.0), None]);
    assert_eq!(
        stands(&without_a_word(&from_before)),
        [Some(7.0), Some(4.0), None]
    );
    assert_eq!(stands(&from_after), [Some(4.0), Some(7.0), None]);
}

#[test]
fn a_name_another_took_means_the_first_in_a_save_from_before_and_the_other_in_one_from_after() {
    let before = one("", &["lamp"]);
    let after = one("lamp>lantern", &["lantern", "lamp place.at = [0, 1, 0]"]);

    let from_before = Playing::begun(&before, None)
        .lifts(&[("lamp", 4.0)])
        .saves();
    let from_after = Playing::begun(&after, None).lifts(&[("lamp", 4.0)]).saves();
    let of_both = Playing::begun(&after, None)
        .lifts(&[("lamp", 4.0), ("lantern", 7.0)])
        .saves();

    let stands = |save: &str| Playing::begun(&after, Some(save)).all_at(["lamp", "lantern"]);

    assert_eq!(stands(&from_before), [Some(1.0), Some(4.0)]);
    assert_eq!(
        stands(&without_a_word(&from_before)),
        [Some(1.0), Some(4.0)]
    );
    assert_eq!(stands(&from_after), [Some(4.0), Some(0.0)]);
    assert_eq!(stands(&of_both), [Some(4.0), Some(7.0)]);
    assert_eq!(stands(&without_a_word(&of_both)), [Some(4.0), Some(7.0)]);
}

#[test]
fn one_taken_out_after_it_was_called_anew_is_not_mistaken_for_whoever_has_its_first_name() {
    let before = one("", &["lamp", "door"]);
    let after = one("lamp>lantern", &["door", "lamp place.at = [0, 1, 0]"]);

    let save = Playing::begun(&before, None)
        .lifts(&[("lamp", 4.0)])
        .saves();
    let playing = Playing::begun(&after, Some(&save));

    assert_eq!(playing.all_at(["lamp", "lantern"]), [Some(1.0), Some(4.0)]);
}

#[test]
fn what_a_save_says_of_one_taken_out_is_let_go_where_another_has_its_name_now() {
    let before = one(
        "",
        &["lamp", "lantern", "hook parent = \"lantern\"", "post"],
    );
    let after = one(
        "lamp>lantern",
        &["lantern place.at = [0, 1, 0]", "hook", "post"],
    );

    let lifted = Playing::begun(&before, None)
        .lifts(&[("lantern", 7.0), ("hook", 2.0)])
        .saves();
    let taken_out = Playing::begun(&before, None)
        .takes_out("hook")
        .takes_out("lantern")
        .saves();

    let stands = |save: &str| Playing::begun(&after, Some(save)).all_at(["lantern", "hook"]);

    assert_eq!(stands(&lifted), [Some(1.0), Some(2.0)]);
    assert_eq!(stands(&taken_out), [Some(1.0), None]);

    let (saved, _) = heard_after(&after, &lifted);

    assert_eq!(saved.changes.entities()[&id("hook")].parent, None);
}

fn huts(
    scene: &str,
    [placed, other]: [&str; 2],
    hut: (&str, &str),
    chest: (&str, &str),
) -> Scratch {
    let (hut_called, lamp) = hut;
    let (chest_called, lid) = chest;
    let from_a_hut = |id: &str| format!("{id} from = \"{HUT}\"");

    released(&[
        (
            SCENE,
            holding(scene, &[&from_a_hut(placed), &from_a_hut(other), "lamp"]),
        ),
        (
            HUT,
            holding(hut_called, &[lamp, &format!("chest from = \"{CHEST}\"")]),
        ),
        (CHEST, holding(chest_called, &[lid])),
    ])
}

#[test]
fn a_name_within_a_prefab_is_followed_wherever_it_is_placed_and_within_prefabs_of_prefabs() {
    let before = huts("", ["hut", "shed"], ("", "lamp"), ("", "lid"));
    let after = huts(
        "hut>cabin",
        ["cabin", "shed"],
        ("lamp>lantern", "lantern"),
        ("lid>cover", "cover"),
    );

    let save = Playing::begun(&before, None)
        .lifts(&[
            ("hut", 1.0),
            ("hut/lamp", 2.0),
            ("hut/chest/lid", 3.0),
            ("shed/lamp", 4.0),
            ("shed/chest/lid", 5.0),
            ("lamp", 6.0),
        ])
        .saves();

    for save in [save.clone(), without_a_word(&save)] {
        let playing = Playing::begun(&after, Some(&save));

        assert_eq!(
            playing.all_at([
                "cabin",
                "cabin/lantern",
                "cabin/chest/cover",
                "shed/lantern",
                "shed/chest/cover",
                "lamp",
            ]),
            [1.0, 2.0, 3.0, 4.0, 5.0, 6.0].map(Some)
        );
        assert_eq!(
            playing.all_at(["hut", "cabin/lamp", "shed/lamp", "shed/chest/lid"]),
            [None; 4]
        );
    }
}

#[test]
fn a_save_from_before_a_prefab_was_parted_from_goes_on_with_what_was_inside_it() {
    let before = huts("", ["hut", "shed"], ("", "lamp"), ("", "lid"));
    let after = released(&[
        (
            SCENE,
            holding(
                "hut/lamp>hut-lamp hut/chest>hut-chest hut>cabin hut-lamp>light",
                &[
                    "cabin",
                    "light parent = \"cabin\"",
                    &format!("hut-chest from = \"{CHEST}\"; parent = \"cabin\""),
                    &format!("shed from = \"{HUT}\""),
                    "lamp",
                ],
            ),
        ),
        (
            HUT,
            holding("", &["lamp", &format!("chest from = \"{CHEST}\"")]),
        ),
        (CHEST, holding("lid>cover", &["cover"])),
    ]);

    let save = Playing::begun(&before, None)
        .lifts(&[
            ("hut", 1.0),
            ("hut/lamp", 2.0),
            ("hut/chest", 3.0),
            ("hut/chest/lid", 4.0),
            ("shed/lamp", 5.0),
            ("lamp", 6.0),
        ])
        .saves();

    for save in [save.clone(), without_a_word(&save)] {
        let playing = Playing::begun(&after, Some(&save));

        assert_eq!(
            playing.all_at([
                "cabin",
                "light",
                "hut-chest",
                "hut-chest/cover",
                "shed/lamp",
                "lamp"
            ]),
            [1.0, 2.0, 3.0, 4.0, 5.0, 6.0].map(Some)
        );
        assert_eq!(playing.all_at(["hut", "hut/lamp", "hut-lamp"]), [None; 3]);
    }
}

#[test]
fn a_save_from_before_an_entity_went_into_a_prefab_finds_it_there() {
    let before = huts("", ["hut", "shed"], ("", "door"), ("", "lid"));
    let after = released(&[
        (
            SCENE,
            holding(
                "lamp>hut/lamp",
                &[
                    &format!("hut from = \"{HUT}\""),
                    &format!("shed from = \"{HUT}\""),
                ],
            ),
        ),
        (
            HUT,
            holding(
                "lamp>lantern",
                &["door", "lantern", &format!("chest from = \"{CHEST}\"")],
            ),
        ),
        (CHEST, holding("", &["lid"])),
    ]);

    let save = Playing::begun(&before, None)
        .lifts(&[("lamp", 6.0), ("hut/door", 2.0)])
        .saves();
    let playing = Playing::begun(&after, Some(&save));

    assert_eq!(
        playing.all_at(["hut/lantern", "hut/door", "shed/lantern", "lamp"]),
        [Some(6.0), Some(2.0), Some(0.0), None]
    );
}

#[test]
fn what_a_script_brought_is_followed_into_the_prefab_it_was_brought_from() {
    let of = |called_so: &str, lamp: &str| {
        released(&[
            (SCENE, holding("", &["door"])),
            (HUT, holding(called_so, &[lamp])),
        ])
    };
    let after = of("lamp>lantern", "lantern");
    let save = format!(
        "laurus = \"save\"\nversion = 1\nscene = \"{SCENE}\"\n\n[called_anew]\n\"{SCENE}\" = []\n\
         \"{HUT}\" = []\n\n[changes.entities.brought-1]\nfrom = \"{HUT}\"\n\n\
         [changes.entities.\"brought-1/lamp\"]\nparent = \"brought-1\"\nplace.at = [0, 3, 0]\n"
    );

    let playing = Playing::begun(&after, Some(&save));

    assert_eq!(
        playing.all_at(["brought-1/lantern", "brought-1/lamp"]),
        [Some(3.0), None]
    );
}

fn land(scene: &str, [yard, hen, chest, lid]: [&str; 4], called: [&str; 2]) -> Scratch {
    let [yard_called, chest_called] = called;
    let far = "region.reach = 50";

    released(&[
        (
            SCENE,
            holding(
                scene,
                &[
                    &format!("{yard} from = \"{YARD}\"; place.at = [0, 0, 0]; {far}"),
                    "lamp",
                ],
            ),
        ),
        (
            YARD,
            holding(
                yard_called,
                &[hen, &format!("{chest} from = \"{CHEST}\"; {far}"), "post"],
            ),
        ),
        (CHEST, holding(chest_called, &[lid])),
    ])
}

const NEAR: f64 = 0.0;
const FAR: f64 = 900.0;

#[test]
fn a_name_within_a_region_is_followed_whether_the_region_is_there_or_was_left_behind() {
    let before = land("", ["yard", "hen", "chest", "lid"], ["", ""]);
    let after = land(
        "yard>court",
        ["court", "goose", "trunk", "cover"],
        ["hen>goose chest>trunk", "lid>cover"],
    );
    let last = land(
        "yard>court",
        ["court", "swan", "trunk", "cover"],
        ["hen>goose chest>trunk goose>swan", "lid>cover"],
    );

    let lifted = || {
        Playing::begun(&before, None).goes_to(NEAR).lifts(&[
            ("yard/hen", 2.0),
            ("yard/chest", 3.0),
            ("yard/chest/lid", 4.0),
        ])
    };
    let while_there = lifted().saves();
    let left_behind = lifted().goes_to(FAR).saves();

    assert!(left_behind.contains("[regions.yard"));

    for save in [&while_there, &left_behind, &without_a_word(&left_behind)] {
        let playing = Playing::begun(&after, Some(save)).goes_to(NEAR);

        assert_eq!(
            playing.all_at(["court/goose", "court/trunk", "court/trunk/cover"]),
            [2.0, 3.0, 4.0].map(Some)
        );
        assert_eq!(
            playing.all_at(["yard", "court/hen", "court/chest"]),
            [None; 3]
        );
    }

    let saved_again_from_afar = Playing::begun(&after, Some(&left_behind))
        .goes_to(FAR)
        .saves();
    let playing = Playing::begun(&last, Some(&saved_again_from_afar)).goes_to(NEAR);

    assert_eq!(
        playing.all_at(["court/swan", "court/trunk/cover", "court/goose"]),
        [Some(2.0), Some(4.0), None]
    );
}

#[test]
fn what_a_save_says_nothing_of_is_looked_for_in_the_files_of_a_region_that_is_away() {
    let after = land("", ["yard", "hen", "chest", "cover"], ["", "lid>cover"]);
    let save = format!(
        "laurus = \"save\"\nversion = 1\nscene = \"{SCENE}\"\n\n[called_anew]\n\"{SCENE}\" = []\n\
         \"{YARD}\" = []\n\"{CHEST}\" = []\n\n[changes.entities.lamp]\nmind.watches = \
         \"yard/chest/lid\"\n\n[regions.yard.changes.entities.\"yard/hen\"]\nparent = \"yard\"\n\
         mind.watches = \"chest/lid\"\n\n[regions.\"yard/chest\".changes.entities.\"yard/chest/lid\"]\nparent = \
         \"yard/chest\"\nplace.at = [0, 4, 0]\n"
    );

    let playing = Playing::begun(&after, Some(&save)).goes_to(NEAR);

    assert_eq!(
        playing.all_at(["yard/chest/cover", "yard/chest/lid"]),
        [Some(4.0), None]
    );

    let (now, _) = heard_after(&after, &save);
    let hen =
        now.regions[&id("yard")]["changes"]["entities"]["yard/hen"]["mind"]["watches"].as_str();

    assert_eq!(
        now.changes.entities()[&id("lamp")].parts["mind"]["watches"].as_str(),
        Some("yard/chest/cover")
    );
    assert_eq!(hen, Some("chest/cover"));
}

const EVERYTHING: &str = r#"laurus = "save"
version = 1
scene = "scene.toml"
watches = "hut/lamp"
asleep = ["hut/shelf", "hut/lamp", "post"]
later = [
    [13.0, "hut/lamp", "later", { table = { of = { entity = "hut/lamp" } } }],
    [13.0, "post", "later", { nothing = true }],
]

[called_anew]
"scene.toml" = []
"hut.toml" = []

[changes]
gone = ["hut/shelf"]

[changes.versions]
place = 1

[changes.whole]
mind = { watches = "hut/lamp" }

[changes.entities.guard]
place.at = [3.0, 4.0, 5.0]
mind = { watches = "hut/lamp" }
pans = { follows = "guard\nhut/lamp\npost" }
script = { file = "a.rhai", near = "post", said = "a lamp" }

[changes.entities."hut/lamp"]
parent = "hut/hook"
order = "hut/a"
script = { file = "a.rhai", by = "hook", over = "lamp" }

[kept]
coins = 4
friend = { entity = "hut/lamp" }
lost = { entity = "post" }
said = "hut/lamp"
all = [{ entity = "hut/lamp" }, { entity = "guard" }]

[kept_before]
friend = { entity = "hut/lamp" }

[scripts."hut/lamp"]
near = { entity = "guard" }
own = { entity = "hut/hook" }

[scripts.post]
coins = 4

[moving]
"hut/lamp" = [[1.0, 0.0, 2.0], [0.0, 3.0, 0.0]]

[films]
"hut/lamp" = 12.25

[sheltered]
"hut/lamp" = 0.25

[pans]
"hut/lamp" = { held = [1.0, 2.0] }

[about_to_break."hut/lamp"]
since = 4
strikers = [{ who = "hut/hook" }, { who = "post" }, { who = "guard" }]
"#;

#[test]
fn everything_in_a_save_that_names_an_entity_names_it_as_it_is_called_now_and_nothing_else_does() {
    let after = released(&[
        (
            SCENE,
            holding(
                "hut>cabin stake>post",
                &["guard", "post", &format!("cabin from = \"{HUT}\"")],
            ),
        ),
        (
            HUT,
            holding(
                "lamp>lantern hook>nail shelf>board",
                &["lantern", "nail", "board"],
            ),
        ),
    ]);
    let expected = EVERYTHING
        .replace("hut/lamp", "cabin/lantern")
        .replace("said = \"cabin/lantern\"", "said = \"hut/lamp\"")
        .replace("hut/hook", "cabin/nail")
        .replace("hut/shelf", "cabin/board")
        .replace("hut/a", "cabin/a")
        .replace("by = \"hook\"", "by = \"nail\"")
        .replace("over = \"lamp\"", "over = \"lantern\"")
        .replace("\"cabin/lantern\", \"post\"]", "\"cabin/lantern\"]")
        .replace("    [13.0, \"post\", \"later\", { nothing = true }],\n", "")
        .replace("[scripts.post]\ncoins = 4\n", "")
        .replace("{ who = \"post\" }, ", "")
        .replace("lost = { entity = \"post\" }", "lost = { nothing = true }");

    let (now, heard) = heard_after(&after, EVERYTHING);
    let expected = saved(&expected, Game::default().registry());

    assert_eq!(now.changes, expected.changes);
    assert_eq!(now.held, expected.held);
    assert_eq!(heard.len(), 2);
}

#[test]
fn a_field_that_named_one_taken_out_names_nobody_where_another_has_its_name_now() {
    let after = one("lamp>lantern", &["guard", "lantern"]);
    let save = format!(
        "laurus = \"save\"\nversion = 1\nscene = \"{SCENE}\"\n\n[called_anew]\n\"{SCENE}\" = []\n\n\
         [changes.entities.guard]\nmind = {{ watches = \"lantern\", sight = 4.0 }}\npans = {{ follows = \
         \"lantern\\nguard\" }}\n\n\
         [changes.entities.lantern]\n"
    );

    let (now, _) = heard_after(&after, &save);
    let parts = &now.changes.entities()[&id("guard")].parts;
    let mind = &parts["mind"];

    assert_eq!(mind.get("watches"), None);
    assert_eq!(mind.get("sight"), Some(&Value::Float(4.0)));
    assert_eq!(parts["pans"]["follows"].as_str(), Some("guard"));
    assert!(!now.changes.entities().contains_key(&id("lantern")));
}

#[test]
fn a_scene_edited_by_hand_moves_nothing_it_cannot_tell_of() {
    let saying = |known: &str, id: &str| {
        format!(
            "laurus = \"save\"\nversion = 1\nscene = \"{SCENE}\"\n\n[called_anew]\n\"{SCENE}\" = \
             {}\n\n[changes.entities.{id}]\nplace.at = [0, 4, 0]\n",
            called_anew(known).trim_start_matches("called_anew = ")
        )
    };
    let named_now = |list: &str, known: &str, id: &str| {
        let (now, _) = heard_after(&one(list, &["other"]), &saying(known, id));

        now.changes
            .entities()
            .keys()
            .map(Id::to_string)
            .collect::<Vec<_>>()
    };

    assert_eq!(named_now("lamp>porch", "", "lamp"), ["porch"]);
    assert_eq!(
        named_now("lamp>porch", "lamp>lantern", "lantern"),
        ["lantern"]
    );
    assert_eq!(named_now("lamp>porch", "lamp>lantern", "lamp"), ["lamp"]);
    assert_eq!(named_now("door>gate", "lamp>lantern", "door"), ["gate"]);
    assert_eq!(named_now("", "lamp>lantern", "lamp"), ["lamp"]);
    assert_eq!(
        named_now("lamp>porch porch>lantern", "porch>lantern", "lamp"),
        ["lamp"]
    );
}

#[test]
fn a_prefab_that_was_moved_is_known_by_its_list_and_one_that_was_copied_is_left_as_it_is() {
    let save = |known: &str| {
        format!(
            "laurus = \"save\"\nversion = 1\nscene = \"{SCENE}\"\n\n[called_anew]\n\"{SCENE}\" = \
             []\n{known}\n[changes.entities.\"hut/lantern\"]\nplace.at = [0, 4, 0]\n"
        )
    };
    let knows_the_hut = save("\"hut.toml\" = [[\"lamp\", \"lantern\"]]\n");
    let list = "lamp>lantern lantern>porch";

    let placing = |file: &str| (SCENE, holding("", &[&format!("hut from = \"{file}\"")]));
    let moved = released(&[
        placing("cabin.toml"),
        ("cabin.toml", holding(list, &["porch"])),
    ]);
    let copied = released(&[
        placing("cabin.toml"),
        ("cabin.toml", holding(list, &["porch"])),
        (HUT, holding("lamp>lantern", &["lantern"])),
    ]);

    let named_now = |scratch: &Scratch, save: &str| {
        let (now, _) = heard_after(scratch, save);

        now.changes.entities().keys().next().map(Id::to_string)
    };

    assert_eq!(
        named_now(&moved, &knows_the_hut).as_deref(),
        Some("hut/porch")
    );
    assert_eq!(
        named_now(&copied, &knows_the_hut).as_deref(),
        Some("hut/lantern")
    );
    assert_eq!(named_now(&moved, &save("")).as_deref(), Some("hut/lantern"));
}

#[test]
fn a_save_says_what_every_file_it_was_played_from_said_and_one_that_garbles_it_is_refused() {
    let scratch = huts("a>hut", ["hut", "shed"], ("", "lamp"), ("b>lid", "lid"));
    let said: Table = Playing::begun(&scratch, None)
        .saves()
        .parse()
        .expect("toml");

    let known: BTreeMap<&str, usize> = said["called_anew"]
        .as_table()
        .expect("a table")
        .iter()
        .map(|(file, said)| (file.as_str(), said.as_array().expect("a list").len()))
        .collect();

    assert_eq!(known, [(CHEST, 1), (HUT, 0), (SCENE, 1)].into());

    for garbled in ["4", "{ \"a.toml\" = 4 }", "{ \"a.toml\" = [[\"b\"]] }"] {
        let text = format!(
            "laurus = \"save\"\nversion = 1\nscene = \"a.toml\"\ncalled_anew = {garbled}\n\n[changes]\n"
        );

        assert!(
            Saved::understood(&text, &Registry::default()).is_err(),
            "{garbled}"
        );
    }
}
