use std::sync::Arc;

use bevy_ecs::{entity::Entity, world::World};
use laurus_core::{Asks, Is, Read, Reading, Slid, Typed};
use laurus_scene::{Id, Registry, Scene};

use super::SIZE;
use crate::{
    easing::Eased,
    interface::{Interface, Stroke, Way, read_as},
    parts::{Bar, Button, Field, Panel, Picture, Scrolls, Slider, Tick, Words},
    speech::{Speech, Tongue, Vocabulary},
};

const SHOP: &str = r#"laurus = "scene"
version = 1

[entities.shop]
panel = { called = "Shop", gap = 10.0 }

[entities.title]
parent = "shop"
panel.rank = 1
words.says = "What will it be?"

[entities.close]
parent = "shop"
panel = { rank = 2, called = "Close", wide = 40.0, high = 40.0 }
button.tells = "close"

[entities.sign]
parent = "close"
panel.shown = true
picture.file = "pictures/cross.png"

[entities.decor]
parent = "shop"
panel = { rank = 3, wide = 40.0, high = 40.0 }
picture.file = "pictures/flower.png"

[entities.owner]
parent = "shop"
panel = { rank = 4, called = "The owner, an old man", wide = 40.0, high = 40.0 }
picture.file = "pictures/owner.png"

[entities.health]
parent = "shop"
panel = { rank = 5, called = "Health", wide = 40.0, high = 10.0 }
bar.share = 0.25

[entities.row]
parent = "shop"
panel = { rank = 6, holds = "across" }

[entities.row-said]
parent = "row"
panel.rank = 1
words.says = "How many"

[entities.many]
parent = "row"
panel = { rank = 2, wide = 100.0, high = 20.0 }
slider = { at = 2.0, least = 1.0, most = 5.0, step = 1.0 }
button.tells = "many"

[entities.gift]
parent = "shop"
panel = { rank = 7, wide = 200.0, high = 40.0 }
words.says = "As a gift"
tick.is_ticked = true
button.tells = "gift"

[entities.goods]
parent = "shop"
panel = { rank = 8, called = "Goods", wide = 200.0, high = 50.0 }
scrolls = {}

[entities.bread]
parent = "goods"
panel = { rank = 1, high = 40.0 }
words.says = "Bread"
button.tells = "buy"

[entities.salt]
parent = "goods"
panel = { rank = 2, high = 40.0, called = "Salt" }
words.says = "3 coins"
button.tells = "buy"

[entities.told]
parent = "shop"
panel = { rank = 9, speaks_up = true }
words.says = "Not enough coins"

[entities.hidden]
panel.shown = false
words.says = "Never told"
"#;

const IN_ARABIC: &str = "laurus = \"words\"\nversion = 1\nclose = \"أغلق\"\n";

fn registry() -> Registry {
    Registry::default()
        .with::<Panel>()
        .with::<Words>()
        .with::<Picture>()
        .with::<Bar>()
        .with::<Button>()
        .with::<Tick>()
        .with::<Slider>()
        .with::<Scrolls>()
        .with::<Field>()
}

fn laid(scene: &str) -> (World, Interface) {
    let mut world = World::new();
    let mut interface = Interface::default();
    let registry = registry();

    Scene::read(scene, &registry)
        .expect("a scene")
        .spawned(&mut world, &registry)
        .expect("its entities");
    interface.lays_out(&mut world, SIZE, &|_| None);

    (world, interface)
}

fn entity(world: &mut World, id: &str) -> Entity {
    world
        .query::<(Entity, &Id)>()
        .iter(world)
        .find(|(_, one)| one.as_str() == id)
        .unwrap_or_else(|| panic!("no {id}"))
        .0
}

fn read(world: &World, interface: &Interface) -> Reading {
    interface.reads(world, "A game".to_owned())
}

fn told<'a>(world: &mut World, reading: &'a Reading, id: &str) -> Option<&'a Read> {
    reading.part(read_as(entity(world, id)))
}

fn as_said(reading: &Reading) -> Vec<(&str, &str)> {
    reading
        .parts
        .iter()
        .map(|part| (part.name.as_str(), part.says.as_str()))
        .collect()
}

#[test]
fn what_is_shown_is_told_by_its_kind_its_name_and_what_it_says() {
    let (mut world, interface) = laid(SHOP);

    let reading = read(&world, &interface);
    let is = |id: &str, world: &mut World| {
        told(world, &reading, id)
            .unwrap_or_else(|| panic!("{id} is told"))
            .is
            .clone()
    };

    assert_eq!(
        as_said(&reading),
        [
            ("Shop", ""),
            ("What will it be?", ""),
            ("Close", ""),
            ("The owner, an old man", ""),
            ("Health", ""),
            ("How many", ""),
            ("How many", ""),
            ("As a gift", ""),
            ("Goods", ""),
            ("Bread", ""),
            ("Salt", "3 coins"),
            ("Not enough coins", ""),
        ]
    );
    assert_eq!(is("shop", &mut world), Is::Group);
    assert_eq!(is("title", &mut world), Is::Words);
    assert_eq!(is("close", &mut world), Is::Button);
    assert_eq!(is("owner", &mut world), Is::Picture);
    assert_eq!(is("health", &mut world), Is::Filled { share: 0.25 });
    assert_eq!(is("gift", &mut world), Is::Tick { is_ticked: true });
    assert_eq!(is("goods", &mut world), Is::List);
    assert_eq!(
        is("many", &mut world),
        Is::Slider(Slid {
            at: 2.0,
            least: 1.0,
            most: 5.0,
            step: 1.0,
        })
    );
}

#[test]
fn a_part_is_told_inside_what_holds_it_and_what_says_nothing_is_passed_over() {
    let (mut world, interface) = laid(SHOP);

    let reading = read(&world, &interface);
    let [shop, goods, many, bread, salt] =
        ["shop", "goods", "many", "bread", "salt"].map(|id| read_as(entity(&mut world, id)));

    let held_by = |id| &reading.part(id).expect("a part").holds;

    assert_eq!(reading.tops, [shop]);
    assert!(held_by(shop).contains(&many));
    assert!(held_by(shop).contains(&goods));
    assert_eq!(held_by(goods), &[bread, salt]);
    assert_eq!(told(&mut world, &reading, "row"), None);
    assert_eq!(told(&mut world, &reading, "decor"), None);
    assert_eq!(told(&mut world, &reading, "sign"), None);
}

#[test]
fn every_part_but_the_tops_is_held_by_exactly_one_and_every_one_held_is_told() {
    let (_, interface) = laid(SHOP);
    let (world, _) = laid(SHOP);

    let reading = read(&world, &interface);
    let mut held: Vec<_> = reading
        .parts
        .iter()
        .flat_map(|part| part.holds.iter().copied())
        .chain(reading.tops.iter().copied())
        .collect();
    let mut told: Vec<_> = reading.parts.iter().map(|part| part.id).collect();

    held.sort();
    told.sort();

    assert_eq!(held, told);
}

#[test]
fn what_is_faded_out_is_no_longer_told() {
    let (mut world, mut interface) = laid(SHOP);
    let [shop, goods] = ["shop", "goods"].map(|id| entity(&mut world, id));
    let gone = Eased {
        opacity: 0.0,
        ..Eased::default()
    };

    interface.eases([(goods, gone)].into());
    interface.lays_out(&mut world, SIZE, &|_| None);

    let without_goods = read(&world, &interface);

    interface.eases([(shop, gone)].into());
    interface.lays_out(&mut world, SIZE, &|_| None);

    assert_eq!(told(&mut world, &without_goods, "bread"), None);
    assert!(told(&mut world, &without_goods, "gift").is_some());
    assert_eq!(read(&world, &interface).parts, []);
}

#[test]
fn only_what_asks_to_speak_up_does() {
    let (_, interface) = laid(SHOP);
    let (world, _) = laid(SHOP);

    let reading = read(&world, &interface);
    let speak_up: Vec<&str> = reading
        .parts
        .iter()
        .filter(|part| part.speaks_up)
        .map(|part| part.name.as_str())
        .collect();

    assert_eq!(speak_up, ["Not enough coins"]);
}

#[test]
fn a_part_is_called_in_the_language_of_who_plays_and_the_way_it_runs_is_told() {
    let words = Vocabulary::read(IN_ARABIC).expect("words");
    let speech = Speech::of(
        vec![Tongue {
            language: "ar",
            of_the_game: vec![Arc::new(words)],
            of_the_engine: None,
        }],
        None,
        [].into(),
    )
    .speaking(Some("ar"));
    let (mut world, mut interface) = laid(&SHOP.replace(
        "called = \"Close\"",
        "called = \"Close\", called_key = \"close\"",
    ));

    world.insert_resource(speech);
    interface.lays_out(&mut world, SIZE, &|_| None);

    let reading = read(&world, &interface);
    let close = told(&mut world, &reading, "close").expect("a button");

    assert_eq!(close.name, "أغلق");
    assert_eq!(reading.language, "ar");
    assert!(reading.runs_left);
}

#[test]
fn what_one_stands_on_is_told_as_one_goes() {
    let (mut world, mut interface) = laid(SHOP);

    assert_eq!(read(&world, &interface).stands_on, None);

    interface.moves(&mut world, Way::Down);

    let close = read_as(entity(&mut world, "close"));

    assert_eq!(read(&world, &interface).stands_on, Some(close));
}

const SIGNS_IN: &str = r#"laurus = "scene"
version = 1

[entities.sheet]
panel.gap = 10.0

[entities.name]
parent = "sheet"
panel = { rank = 1, wide = 300.0, high = 40.0 }
words.says = "Ada"
field.hint = "Your name"
button.tells = "name"

[entities.word]
parent = "sheet"
panel = { rank = 2, called = "Password", wide = 300.0, high = 40.0 }
words.says = "swordfish"
field = { is_secret = true, hint = "Your password" }
button.tells = "word"

[entities.code]
parent = "sheet"
panel = { rank = 3, wide = 300.0, high = 40.0 }
field.hint = "A code"
button.tells = "code"
"#;

#[test]
fn a_box_one_types_in_tells_its_words_what_is_chosen_of_them_and_never_a_secret() {
    let (mut world, mut interface) = laid(SIGNS_IN);
    let name = entity(&mut world, "name");

    interface.moves(&mut world, Way::Down);
    interface.chooses(&mut world);
    interface.types(&mut world, Stroke::ChoosesAll);
    interface.lays_out(&mut world, SIZE, &|_| None);

    let reading = read(&world, &interface);
    let [named, secret, code] =
        ["name", "word", "code"].map(|id| told(&mut world, &reading, id).expect("a box").clone());

    assert_eq!(reading.stands_on, Some(read_as(name)));
    assert_eq!(named.says, "Ada");
    assert_eq!(
        named.is,
        Is::Field(Typed {
            hint: String::new(),
            chosen: [0, 3],
            is_of_lines: false,
            is_secret: false,
            rows_begin: Vec::new(),
        })
    );

    assert_eq!(secret.name, "Password");
    assert!(!secret.says.is_empty());
    assert!(!format!("{reading:?}").contains("swordfish"));

    assert_eq!((code.name.as_str(), code.says.as_str()), ("A code", ""));
    assert_eq!(
        code.is,
        Is::Field(Typed {
            hint: "A code".to_owned(),
            chosen: [0, 0],
            is_of_lines: false,
            is_secret: false,
            rows_begin: Vec::new(),
        })
    );
}

#[test]
fn a_reader_chooses_moves_sets_and_writes_as_a_hand_does() {
    let (mut world, mut interface) = laid(SHOP);
    let [close, many, gift, salt] =
        ["close", "many", "gift", "salt"].map(|id| entity(&mut world, id));

    let mut asked = |of, asks| interface.is_asked(&mut world, of, &asks);

    assert_eq!(asked(close, Asks::ChoosesIt), [close]);
    assert_eq!(asked(gift, Asks::ChoosesIt), [gift]);
    assert_eq!(asked(many, Asks::SetsItTo(4.2)), [many]);
    assert_eq!(asked(many, Asks::TakesAStep { is_more: true }), [many]);
    assert_eq!(asked(many, Asks::TakesAStep { is_more: true }), []);
    assert_eq!(asked(many, Asks::SetsItTo(f64::NAN)), []);
    assert_eq!(asked(salt, Asks::StandsOnIt), []);

    assert_eq!(interface.over(), Some(salt));
    assert_eq!(world.get::<Slider>(many).expect("a slider").at, 5.0);
    assert!(!world.get::<Tick>(gift).expect("a tick").is_ticked);

    let goods = entity(&mut world, "goods");

    assert!(world.get::<Scrolls>(goods).expect("a list").at > 0.0);
}

#[test]
fn a_reader_writes_into_a_box_and_leaves_the_one_that_was_typed_in() {
    let (mut world, mut interface) = laid(SIGNS_IN);
    let [name, code] = ["name", "code"].map(|id| entity(&mut world, id));

    let written = interface.is_asked(&mut world, name, &Asks::Writes("Grace".to_owned()));
    let left = interface.is_asked(&mut world, code, &Asks::Writes("42".to_owned()));

    assert_eq!(written, []);
    assert_eq!(left, [name]);
    assert_eq!(world.get::<Words>(name).expect("words").says, "Grace");
    assert_eq!(world.get::<Words>(code).expect("words").says, "42");
    assert_eq!(interface.typed_in(), Some(code));
}

#[test]
fn nothing_is_asked_of_what_is_no_button_or_is_not_shown() {
    let (mut world, mut interface) = laid(SHOP);
    let [title, hidden] = ["title", "hidden"].map(|id| entity(&mut world, id));

    for of in [title, hidden, Entity::PLACEHOLDER] {
        assert_eq!(interface.is_asked(&mut world, of, &Asks::ChoosesIt), []);
    }

    assert_eq!(interface.over(), None);
}

#[test]
fn a_scene_from_before_readers_is_written_as_it_was() {
    let registry = registry();
    let older = "laurus = \"scene\"
version = 1

[entities.one]
panel = { wide = 240.0, high = 60.0 }
words.says = \"Hello\"
button.tells = \"hello\"
";

    let scene = Scene::read(older, &registry).expect("a scene");
    let written = scene.written(&registry);

    for field in ["called", "called_key", "speaks_up"] {
        assert!(!written.contains(field), "{field}");
    }
}
