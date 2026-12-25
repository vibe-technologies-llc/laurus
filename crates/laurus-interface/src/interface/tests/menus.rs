use std::{
    collections::BTreeSet,
    fmt::Write as _,
    sync::Arc,
    time::{Duration, Instant},
};

use bevy_ecs::{entity::Entity, hierarchy::ChildOf, world::World};
use laurus_core::{Asks, Is, Read};
use laurus_scene::{Id, Known, Registry, Scene};

use super::{SIZE, ink};
use crate::{
    amiss::Amiss,
    interface::{Handled, Interface, Stroke, Toward, Way, read_as},
    laid::Rect,
    parts::{
        Alternative, Aside, Button, Choice, Drags, Field, Panel, Scrolls, Slider, Style, TakesIn,
        Tick, Wears, Words,
    },
    speech::{Speech, Tongue, Vocabulary},
    worn::Wearer,
};

const SCREEN: Rect = Rect {
    at: [0.0; 2],
    size: [SIZE[0] as f32, SIZE[1] as f32],
};

const HOW_HARD: &str = r#"laurus = "scene"
version = 1

[entities.how-hard]
panel = { holds = "across", gap = 10.0, called = "Difficulty" }
choice = { chosen = "plain", tells = "how hard" }

[entities.easy]
parent = "how-hard"
panel = { rank = 1, wide = 200.0, high = 50.0 }
words.says = "Easy"
option.means = "easy"
button = {}

[entities.plain]
parent = "how-hard"
panel = { rank = 2, wide = 200.0, high = 50.0 }
words.says = "Plain"
option.means = "plain"
button = {}

[entities.hard]
parent = "how-hard"
panel = { rank = 3, wide = 200.0, high = 50.0 }
words.says = "Hard"
option.means = "hard"
button.tells = "dared"
"#;

const TABS: &str = r#"laurus = "scene"
version = 1

[entities.tabs]
panel = { stands = "top", holds = "across" }
choice.chosen = "sound"

[entities.to-picture]
parent = "tabs"
panel = { rank = 1, wide = 200.0, high = 50.0 }
words.says = "Picture"
option = { means = "picture", opens = "picture", size = 0.0 }
button = {}

[entities.to-sound]
parent = "tabs"
panel = { rank = 2, wide = 200.0, high = 50.0 }
words.says = "Sound"
option = { means = "sound", opens = "sound", size = 0.0 }
button = {}

[entities.to-keys]
parent = "tabs"
panel = { rank = 3, wide = 200.0, high = 50.0 }
words.says = "Keys"
option = { means = "keys", opens = "keys", size = 0.0 }
button.is_on = false

[entities.picture]
panel = {}

[entities.bright]
parent = "picture"
panel = { wide = 200.0, high = 50.0 }
words.says = "Bright"
tick = {}
button = {}

[entities.sound]
panel = {}

[entities.loud]
parent = "sound"
panel = { wide = 200.0, high = 50.0 }
words.says = "Loud"
tick = {}
button = {}

[entities.keys]
panel = {}
words.says = "None"
"#;

const SLOTS: &str = r#"laurus = "scene"
version = 1

[entities.slots]
panel = { holds = "across", gap = 20.0 }

[entities.first]
parent = "slots"
panel = { rank = 1, wide = 100.0, high = 100.0, holds = "over", called = "First slot" }
takes = {}

[entities.second]
parent = "slots"
panel = { rank = 2, wide = 100.0, high = 100.0, holds = "over", called = "Second slot" }
takes.kinds = "drink, key"

[entities.third]
parent = "slots"
panel = { rank = 3, wide = 100.0, high = 100.0, holds = "over", called = "Third slot" }
takes.kinds = "sword"

[entities.potion]
parent = "first"
panel = { fills = true, called = "Potion" }
drags.kind = "drink"
button = {}
"#;

fn registry() -> Registry {
    Registry::default()
        .with::<Alternative>()
        .with::<Aside>()
        .with::<Button>()
        .with::<Choice>()
        .with::<Drags>()
        .with::<Field>()
        .with::<Panel>()
        .with::<Scrolls>()
        .with::<Slider>()
        .with::<Style>()
        .with::<TakesIn>()
        .with::<Tick>()
        .with::<Wears>()
        .with::<Words>()
}

pub(super) fn shown(scene: &str) -> (World, Interface) {
    let mut world = World::new();
    let mut interface = Interface::default();

    let registry = registry();

    world.init_resource::<Known>();
    Scene::read(scene, &registry)
        .expect("a scene")
        .spawned(&mut world, &registry)
        .expect("its entities");
    interface.lays_out(&mut world, SIZE, &|_| None);

    (world, interface)
}

pub(super) fn entity(world: &World, id: &str) -> Entity {
    world
        .resource::<Known>()
        .entity(&Id::new(id).expect("an id"))
        .expect("it is known")
}

pub(super) fn lays_out(world: &mut World, interface: &mut Interface) {
    interface.lays_out(world, SIZE, &|_| None);
}

pub(super) fn is_over(world: &World, interface: &Interface) -> String {
    let over = interface.over().expect("something is stood on");

    world.get::<Id>(over).expect("an id").as_str().to_owned()
}

fn chosen(world: &World, choice: &str) -> String {
    world
        .get::<Choice>(entity(world, choice))
        .expect("a choice")
        .chosen
        .clone()
}

pub(super) fn lies(world: &World, interface: &Interface, id: &str) -> Rect {
    interface
        .is_laid_in(entity(world, id))
        .unwrap_or_else(|| panic!("{id} is laid out"))
}

pub(super) fn middle_of(world: &World, interface: &Interface, id: &str) -> [f32; 2] {
    lies(world, interface, id).middle()
}

pub(super) fn presses(
    world: &mut World,
    interface: &mut Interface,
    at: [f32; 2],
) -> Option<Entity> {
    let chosen = interface.presses(world, at, false);

    chosen.or(interface.lets_go(world))
}

pub(super) fn read(world: &World, interface: &Interface, id: &str) -> Read {
    let of = entity(world, id);

    interface
        .reads(world, "Test".to_owned())
        .part(read_as(of))
        .unwrap_or_else(|| panic!("{id} is told"))
        .clone()
}

fn is_inside(rect: &Rect, whole: &Rect) -> bool {
    (0..2).all(|axis| {
        rect.at[axis] >= whole.at[axis] - 0.01
            && rect.at[axis] + rect.size[axis] <= whole.at[axis] + whole.size[axis] + 0.01
    })
}

fn a_list(stands: &str, rows: usize) -> String {
    let mut scene = format!(
        r#"laurus = "scene"
version = 1

[entities.quality]
panel = {{ stands = "{stands}", wide = 300.0, high = 50.0, called = "Quality" }}
words.says = "Choose one"
choice = {{ chosen = "row-2", tells = "quality" }}
button = {{}}

[entities.list]
parent = "quality"
panel = {{ apart = 4.0, opacity = 1.0 }}
aside = {{}}
scrolls = {{}}
"#
    );

    for row in 0..rows {
        writeln!(
            scene,
            r#"
[entities.row-{row}]
parent = "list"
panel = {{ rank = {row}, high = 40.0 }}
words.says = "{} {row}"
option.means = "row-{row}"
button = {{}}"#,
            ["Apple", "Berry", "Cherry", "Blackberry"][row % 4]
        )
        .expect("it is written");
    }

    scene
}

#[test]
fn one_of_several_is_chosen_by_keys_and_by_the_pointer_and_told_of_once_it_changes() {
    let (mut world, mut interface) = shown(HOW_HARD);
    let [how_hard, easy, hard] = ["how-hard", "easy", "hard"].map(|id| entity(&world, id));

    interface.moves(&mut world, Way::Down);

    assert_eq!(interface.chooses(&mut world), Some(easy));
    assert_eq!(chosen(&world, "how-hard"), "easy");
    assert_eq!(interface.take_choices_made(), [how_hard]);

    interface.chooses(&mut world);

    assert_eq!(interface.take_choices_made(), []);

    let at = middle_of(&world, &interface, "hard");

    assert_eq!(presses(&mut world, &mut interface, at), Some(hard));
    assert_eq!(chosen(&world, "how-hard"), "hard");
    assert_eq!(interface.take_choices_made(), [how_hard]);
}

#[test]
fn options_are_told_with_which_of_them_is_chosen() {
    let (world, interface) = shown(HOW_HARD);

    let of = |id| read(&world, &interface, id);
    let option = |is_chosen| Is::Option {
        is_chosen,
        is_in_a_list: false,
    };

    assert_eq!(of("easy").is, option(false));
    assert_eq!(of("plain").is, option(true));
    assert_eq!(of("plain").name, "Plain");
    assert_eq!(of("how-hard").is, Is::Group);
}

#[test]
fn what_no_option_means_chooses_none_and_what_several_mean_the_first_and_each_is_said_once() {
    let (mut world, mut interface) =
        shown(&HOW_HARD.replace("chosen = \"plain\"", "chosen = \"gone\""));
    let how_hard = || Wearer::Itself(Id::new("how-hard").expect("an id"));

    assert_eq!(
        interface.take_what_is_newly_amiss(),
        [Amiss::NoneMeansIt {
            choice: how_hard(),
            chosen: "gone".to_owned()
        }]
    );
    assert_eq!(
        read(&world, &interface, "plain").is,
        Is::Option {
            is_chosen: false,
            is_in_a_list: false
        }
    );

    lays_out(&mut world, &mut interface);

    assert_eq!(interface.take_what_is_newly_amiss(), []);

    let (world, mut interface) = shown(&HOW_HARD.replace("means = \"hard\"", "means = \"plain\""));

    assert_eq!(
        interface.take_what_is_newly_amiss(),
        [Amiss::SeveralMeanIt {
            choice: how_hard(),
            chosen: "plain".to_owned()
        }]
    );

    let are_chosen = ["easy", "plain", "hard"].map(|id| {
        matches!(
            read(&world, &interface, id).is,
            Is::Option {
                is_chosen: true,
                ..
            }
        )
    });

    assert_eq!(are_chosen, [false, true, false]);
}

#[test]
fn a_list_drops_down_below_its_button_over_all_else_and_stands_on_what_is_chosen() {
    let (mut world, mut interface) = shown(&a_list("top", 5));
    let quality = entity(&world, "quality");

    assert!(interface.is_laid_in(entity(&world, "list")).is_none());
    assert_eq!(
        read(&world, &interface, "quality").is,
        Is::Opens { is_open: false }
    );
    assert_eq!(read(&world, &interface, "quality").name, "Quality");
    assert_eq!(read(&world, &interface, "quality").says, "Cherry 2");

    interface.moves(&mut world, Way::Down);

    assert_eq!(interface.chooses(&mut world), Some(quality));

    lays_out(&mut world, &mut interface);

    let (button, list) = (
        lies(&world, &interface, "quality"),
        lies(&world, &interface, "list"),
    );

    assert!(interface.is_open());
    assert_eq!(list.at[1], button.at[1] + button.size[1] + 4.0);
    assert_eq!(list.at[0], button.at[0]);
    assert!(list.size[0] >= button.size[0]);
    assert_eq!(is_over(&world, &interface), "row-2");
    assert_eq!(
        read(&world, &interface, "row-2").is,
        Is::Option {
            is_chosen: true,
            is_in_a_list: true
        }
    );
    assert_eq!(read(&world, &interface, "list").is, Is::List);

    interface.moves(&mut world, Way::Down);
    interface.chooses(&mut world);
    lays_out(&mut world, &mut interface);

    assert!(!interface.is_open());
    assert_eq!(chosen(&world, "quality"), "row-3");
    assert_eq!(interface.take_choices_made(), [quality]);
    assert_eq!(is_over(&world, &interface), "quality");
    assert_eq!(read(&world, &interface, "quality").says, "Blackberry 3");
}

#[test]
fn a_list_opens_upward_where_it_does_not_fit_below_and_never_past_the_screen() {
    for (stands, rows) in [
        ("top-left", 5),
        ("bottom-right", 5),
        ("middle", 400),
        ("bottom", 400),
        ("top", 400),
    ] {
        for larger in [1.0, 2.0] {
            let (mut world, mut interface) = shown(&a_list(stands, rows));

            interface.writes_larger(larger);
            lays_out(&mut world, &mut interface);
            interface.moves(&mut world, Way::Down);
            interface.chooses(&mut world);
            lays_out(&mut world, &mut interface);

            let button = lies(&world, &interface, "quality");
            let list = lies(&world, &interface, "list");

            assert!(is_inside(&list, &SCREEN), "{stands} {rows} {list:?}");
            assert_eq!(list.cut_to(Some(&button)).size[1], 0.0, "{stands} {rows}");
            assert_eq!(
                list.at[1] < button.at[1],
                stands.starts_with("bottom"),
                "{stands} {rows}"
            );
            assert_eq!(is_over(&world, &interface), "row-2");
        }
    }
}

#[test]
fn a_list_is_closed_by_going_back_and_by_a_press_beside_it_which_does_nothing_else() {
    let (mut world, mut interface) = shown(&a_list("top", 5));
    let quality = entity(&world, "quality");

    let below = world
        .spawn((
            Panel {
                stands: "bottom".to_owned(),
                wide: Some(200.0),
                high: Some(100.0),
                ..Panel::default()
            },
            Button::default(),
        ))
        .id();
    let opens = |world: &mut World, interface: &mut Interface| {
        lays_out(world, interface);
        interface.stands_on(Some(quality));
        interface.chooses(world);
        lays_out(world, interface);

        assert!(interface.is_open());
    };

    opens(&mut world, &mut interface);
    interface.goes_back();
    lays_out(&mut world, &mut interface);

    assert!(!interface.is_open());
    assert_eq!(interface.over(), Some(quality));

    opens(&mut world, &mut interface);

    let at = interface.is_laid_in(below).expect("a button").middle();

    assert_eq!(interface.points_at(Some(at)), None);
    assert_eq!(presses(&mut world, &mut interface, at), None);

    lays_out(&mut world, &mut interface);

    assert!(!interface.is_open());
    assert_eq!(chosen(&world, "quality"), "row-2");
    assert_eq!(presses(&mut world, &mut interface, at), Some(below));

    opens(&mut world, &mut interface);

    let at = middle_of(&world, &interface, "quality");

    presses(&mut world, &mut interface, at);
    lays_out(&mut world, &mut interface);

    assert!(!interface.is_open());
}

#[test]
fn an_option_is_found_by_its_first_letters_and_by_the_same_letter_again_the_next() {
    let (mut world, mut interface) = shown(&a_list("top", 40));

    interface.moves(&mut world, Way::Down);
    interface.chooses(&mut world);
    lays_out(&mut world, &mut interface);

    let mut types = |interface: &mut Interface, letters: &str| {
        for letter in letters.chars() {
            interface.types(&mut world, Stroke::Letter(letter));
        }

        is_over(&world, interface)
    };

    assert_eq!(types(&mut interface, "B"), "row-3");
    assert_eq!(types(&mut interface, "b"), "row-5");

    interface.time_passes(Duration::from_secs(2));

    assert_eq!(types(&mut interface, "blackberry 1"), "row-11");

    interface.time_passes(Duration::from_secs(2));

    assert_eq!(types(&mut interface, "nothing"), "row-11");

    lays_out(&mut world, &mut interface);

    let list = lies(&world, &interface, "list");

    assert!(is_inside(&lies(&world, &interface, "row-11"), &list));

    let goes = |toward| Stroke::Goes {
        toward,
        chooses: false,
    };

    for (toward, over) in [
        (Toward::End, "row-39"),
        (Toward::Down, "row-39"),
        (Toward::Up, "row-38"),
        (Toward::Start, "row-0"),
    ] {
        interface.types(&mut world, goes(toward));

        assert_eq!(is_over(&world, &interface), over);
    }

    lays_out(&mut world, &mut interface);
    interface.types(&mut world, goes(Toward::PageDown));

    assert_ne!(is_over(&world, &interface), "row-0");
    assert_ne!(is_over(&world, &interface), "row-1");

    interface.types(&mut world, Stroke::Done);

    assert!(!interface.is_open());
    assert_ne!(chosen(&world, "quality"), "row-2");

    interface.types(&mut world, Stroke::Letter('a'));

    assert!(!interface.is_open());
}

#[test]
fn a_list_of_nothing_does_not_open_and_one_of_ten_thousand_does_inside_the_screen() {
    let (mut world, mut interface) = shown(&a_list("top", 0));

    interface.moves(&mut world, Way::Down);
    interface.chooses(&mut world);
    lays_out(&mut world, &mut interface);

    assert!(!interface.is_open());
    assert_eq!(is_over(&world, &interface), "quality");

    let (mut world, mut interface) = shown(&a_list("top", 10_000));

    interface.moves(&mut world, Way::Down);
    interface.chooses(&mut world);
    lays_out(&mut world, &mut interface);
    interface.types(
        &mut world,
        Stroke::Goes {
            toward: Toward::End,
            chooses: false,
        },
    );
    lays_out(&mut world, &mut interface);
    interface.draws(&ink);

    let list = lies(&world, &interface, "list");

    assert!(is_inside(&list, &SCREEN));
    assert!(is_inside(&lies(&world, &interface, "row-9999"), &list));

    interface.chooses(&mut world);

    assert_eq!(chosen(&world, "quality"), "row-9999");
}

#[test]
fn a_page_is_shown_only_while_its_tab_is_chosen_and_the_first_where_none_is() {
    let (mut world, mut interface) = shown(TABS);

    let pages = |world: &World, interface: &Interface| {
        ["picture", "sound", "keys"].map(|id| interface.is_laid_in(entity(world, id)).is_some())
    };

    assert_eq!(pages(&world, &interface), [false, true, false]);
    assert_eq!(
        read(&world, &interface, "to-sound").is,
        Is::Tab { is_open: true }
    );

    let at = middle_of(&world, &interface, "to-picture");

    presses(&mut world, &mut interface, at);
    lays_out(&mut world, &mut interface);

    assert_eq!(pages(&world, &interface), [true, false, false]);

    let tabs = entity(&world, "tabs");

    world.get_mut::<Choice>(tabs).expect("a choice").chosen = "elsewhere".to_owned();
    lays_out(&mut world, &mut interface);

    assert_eq!(pages(&world, &interface), [true, false, false]);
    assert_eq!(chosen(&world, "tabs"), "elsewhere");
    assert_eq!(interface.take_what_is_newly_amiss().len(), 1);
}

#[test]
fn pages_are_turned_round_past_what_is_off_and_one_stands_on_the_first_button_of_the_new() {
    let (mut world, mut interface) = shown(TABS);
    let tabs = entity(&world, "tabs");

    assert!(interface.has_pages());

    for (is_onward, page, stands_on) in [
        (true, "picture", "bright"),
        (true, "sound", "loud"),
        (false, "picture", "bright"),
        (false, "sound", "loud"),
    ] {
        interface.turns_the_page(&mut world, is_onward);
        lays_out(&mut world, &mut interface);

        assert_eq!(chosen(&world, "tabs"), page);
        assert_eq!(interface.take_choices_made(), [tabs]);
        assert_eq!(is_over(&world, &interface), stands_on);
    }

    let (mut world, mut interface) = shown(HOW_HARD);

    assert!(!interface.has_pages());
    assert_eq!(interface.turns_the_page(&mut world, true), None);
}

#[test]
fn an_option_that_opens_what_is_not_there_is_said_once_and_opens_nothing() {
    let (mut world, mut interface) = shown(&TABS.replace("opens = \"keys\"", "opens = \"gone\""));

    assert_eq!(
        interface.take_what_is_newly_amiss(),
        [Amiss::OpensNothing {
            option: Wearer::Itself(Id::new("to-keys").expect("an id")),
            opens: "gone".to_owned()
        }]
    );

    lays_out(&mut world, &mut interface);

    assert_eq!(interface.take_what_is_newly_amiss(), []);
}

fn hinted(stands: &str, side: &str) -> String {
    format!(
        r#"laurus = "scene"
version = 1

[entities.sword]
panel = {{ stands = "{stands}", wide = 100.0, high = 100.0, called = "Sword" }}
button = {{}}

[entities.about]
parent = "sword"
panel = {{ wide = 400.0, within = 10.0, apart = 8.0, opacity = 1.0 }}
aside = {{ comes = "pointed-at", stands = "{side}" }}

[entities.about-title]
parent = "about"
panel.rank = 1
words.says = "Sting"

[entities.about-text]
parent = "about"
panel.rank = 2
words.says = "Glows when orcs are near, which they are."
"#
    )
}

#[test]
fn a_word_comes_beside_what_is_pointed_at_after_a_moment_and_never_under_the_pointer() {
    for stands in ["top-left", "top", "bottom-right", "left", "middle"] {
        for side in ["below", "above", "left", "right"] {
            let (mut world, mut interface) = shown(&hinted(stands, side));
            let sword = entity(&world, "sword");
            let is_there = |world: &World, interface: &Interface| {
                interface.is_laid_in(entity(world, "about")).is_some()
            };

            let at = middle_of(&world, &interface, "sword");

            interface.points_at(Some(at));
            lays_out(&mut world, &mut interface);

            assert!(!is_there(&world, &interface));

            interface.time_passes(Duration::from_millis(600));
            lays_out(&mut world, &mut interface);

            let about = lies(&world, &interface, "about");
            let button = lies(&world, &interface, "sword");

            assert!(is_inside(&about, &SCREEN), "{stands} {side} {about:?}");
            assert_eq!(
                about
                    .cut_to(Some(&button))
                    .size
                    .into_iter()
                    .fold(f32::MAX, f32::min),
                0.0,
                "{stands} {side}"
            );
            assert_eq!(interface.points_at(Some(about.middle())), None);

            interface.points_at(Some(at));
            presses(&mut world, &mut interface, at);
            lays_out(&mut world, &mut interface);

            assert_eq!(interface.over(), Some(sword));
            assert!(!is_there(&world, &interface));
        }
    }
}

#[test]
fn a_word_comes_for_whoever_goes_by_keys_and_is_told_as_a_description_before_it_does() {
    let (mut world, mut interface) = shown(&hinted("middle", "right"));

    let told = read(&world, &interface, "sword");

    assert_eq!(told.name, "Sword");
    assert_eq!(told.says, "");
    assert_eq!(
        told.described,
        "Sting Glows when orcs are near, which they are."
    );

    interface.moves(&mut world, Way::Down);
    interface.time_passes(Duration::from_millis(600));
    lays_out(&mut world, &mut interface);

    let reading = interface.reads(&world, "Test".to_owned());

    assert!(interface.is_laid_in(entity(&world, "about")).is_some());
    assert_eq!(reading.parts.len(), 1);
    assert!(interface.takes_the_keys());
}

fn parent_of(world: &World, id: &str) -> Entity {
    world
        .get::<ChildOf>(entity(world, id))
        .expect("it hangs")
        .parent()
}

#[test]
fn what_drags_goes_with_a_held_pointer_and_is_set_down_where_it_is_let_go() {
    let (mut world, mut interface) = shown(SLOTS);
    let [potion, second, third] = ["potion", "second", "third"].map(|id| entity(&world, id));

    let from = middle_of(&world, &interface, "first");

    interface.presses(&mut world, from, false);

    assert_eq!(interface.carries(), None);

    interface.drags(&mut world, [from[0] + 20.0, from[1]]);

    assert_eq!(interface.carries(), Some(potion));
    assert_eq!(
        interface.take_what_was_handled(),
        [Handled::PickedUp { thing: potion }]
    );

    let to = middle_of(&world, &interface, "third");

    interface.drags(&mut world, to);

    assert_eq!(interface.over(), Some(third));
    assert_eq!(interface.asks_whether(), Some((potion, third)));
    assert!(!Interface::takes_the_kind(&world, potion, third));

    interface.is_answered(third, false);
    lays_out(&mut world, &mut interface);

    let carried = lies(&world, &interface, "potion");

    assert_eq!(carried.middle(), to);
    assert_eq!(
        read(&world, &interface, "third").is,
        Is::Place { takes: Some(false) }
    );

    let to = middle_of(&world, &interface, "second");

    interface.drags(&mut world, to);

    assert_eq!(interface.asks_whether(), Some((potion, second)));
    assert!(Interface::takes_the_kind(&world, potion, second));

    interface.lets_go(&mut world);

    assert_eq!(interface.carries(), None);
    assert_eq!(
        interface.take_what_was_handled(),
        [Handled::SetDown {
            thing: potion,
            on: Some(second)
        }]
    );
    assert_eq!(parent_of(&world, "potion"), entity(&world, "first"));
}

#[test]
fn what_drags_is_set_down_beside_everything_and_given_up() {
    let (mut world, mut interface) = shown(SLOTS);
    let potion = entity(&world, "potion");

    let from = middle_of(&world, &interface, "first");

    interface.presses(&mut world, from, false);
    interface.drags(&mut world, [30.0, 30.0]);
    interface.lets_go(&mut world);

    assert_eq!(
        interface.take_what_was_handled(),
        [
            Handled::PickedUp { thing: potion },
            Handled::SetDown {
                thing: potion,
                on: None
            }
        ]
    );

    lays_out(&mut world, &mut interface);
    interface.presses(&mut world, from, false);
    interface.drags(&mut world, [30.0, 30.0]);
    interface.goes_back();
    interface.lets_go(&mut world);

    assert_eq!(
        interface.take_what_was_handled(),
        [
            Handled::PickedUp { thing: potion },
            Handled::GivenUp { thing: potion }
        ]
    );
}

#[test]
fn a_press_that_does_not_move_picks_up_and_the_next_sets_down_so_no_button_need_be_held() {
    let (mut world, mut interface) = shown(SLOTS);
    let [potion, second] = ["potion", "second"].map(|id| entity(&world, id));

    let from = middle_of(&world, &interface, "first");

    presses(&mut world, &mut interface, from);

    assert_eq!(interface.carries(), Some(potion));

    lays_out(&mut world, &mut interface);

    let to = middle_of(&world, &interface, "second");

    interface.points_at(Some(to));
    interface.lets_go(&mut world);

    assert_eq!(interface.carries(), Some(potion));

    interface.chooses(&mut world);

    assert_eq!(
        interface.take_what_was_handled()[1],
        Handled::SetDown {
            thing: potion,
            on: Some(second)
        }
    );
}

#[test]
fn what_drags_is_carried_from_place_to_place_by_keys_and_stood_on_where_a_script_put_it() {
    let (mut world, mut interface) = shown(SLOTS);
    let [potion, second] = ["potion", "second"].map(|id| entity(&world, id));

    interface.moves(&mut world, Way::Down);
    interface.chooses(&mut world);

    assert_eq!(interface.carries(), Some(potion));
    assert_eq!(is_over(&world, &interface), "first");

    interface.moves(&mut world, Way::Right);
    lays_out(&mut world, &mut interface);

    assert_eq!(is_over(&world, &interface), "second");
    assert!(
        lies(&world, &interface, "second").holds(middle_of(&world, &interface, "potion")),
        "it is seen over the place it would go to"
    );

    interface.chooses(&mut world);
    world.entity_mut(potion).insert(ChildOf(second));
    lays_out(&mut world, &mut interface);

    assert_eq!(is_over(&world, &interface), "potion");
    assert_eq!(
        middle_of(&world, &interface, "potion"),
        middle_of(&world, &interface, "second")
    );
}

#[test]
fn what_is_carried_and_gone_is_no_longer_carried() {
    let (mut world, mut interface) = shown(SLOTS);
    let potion = entity(&world, "potion");

    interface.moves(&mut world, Way::Down);
    interface.chooses(&mut world);
    world.entity_mut(potion).despawn();
    lays_out(&mut world, &mut interface);

    assert_eq!(interface.carries(), None);
    assert_eq!(interface.asks_whether(), None);
}

#[test]
fn a_reader_opens_a_list_chooses_in_it_and_carries_a_thing_to_a_place() {
    let (mut world, mut interface) = shown(&a_list("top", 5));
    let quality = entity(&world, "quality");
    let row = entity(&world, "row-4");

    assert!(
        interface
            .is_asked(&mut world, row, &Asks::ChoosesIt)
            .is_empty()
    );

    interface.is_asked(&mut world, quality, &Asks::ChoosesIt);
    lays_out(&mut world, &mut interface);
    interface.is_asked(&mut world, row, &Asks::ChoosesIt);

    assert_eq!(chosen(&world, "quality"), "row-4");

    let (mut world, mut interface) = shown(SLOTS);
    let [potion, second] = ["potion", "second"].map(|id| entity(&world, id));

    interface.is_asked(&mut world, potion, &Asks::ChoosesIt);
    interface.is_asked(&mut world, second, &Asks::ChoosesIt);

    assert_eq!(
        interface.take_what_was_handled()[1],
        Handled::SetDown {
            thing: potion,
            on: Some(second)
        }
    );
}

fn in_arabic(world: &mut World) {
    let words = Vocabulary::read("laurus = \"words\"\nversion = 1\nplay = \"لعب\"");

    let speech = Speech::of(
        vec![Tongue {
            language: "ar",
            of_the_game: vec![Arc::new(words.expect("words"))],
            of_the_engine: None,
        }],
        None,
        Default::default(),
    );

    world.insert_resource(speech.speaking(Some("ar")));
}

#[test]
fn from_right_to_left_a_list_begins_at_the_right_of_its_button_and_a_word_stands_on_the_other_side()
{
    let (mut world, mut interface) = shown(&a_list("top", 5).replace(
        "panel = { apart = 4.0,",
        "panel = { wide = 500.0, apart = 4.0,",
    ));

    in_arabic(&mut world);
    lays_out(&mut world, &mut interface);
    interface.moves(&mut world, Way::Down);
    interface.chooses(&mut world);
    lays_out(&mut world, &mut interface);

    let [button, list] = ["quality", "list"].map(|id| lies(&world, &interface, id));

    assert_eq!(
        button.at[0] + button.size[0],
        list.at[0] + list.size[0],
        "{button:?} {list:?}"
    );

    for (is_mirrored, side) in [(false, 1.0), (true, -1.0)] {
        let (mut world, mut interface) = shown(&hinted("middle", "right"));

        if is_mirrored {
            in_arabic(&mut world);
        }

        lays_out(&mut world, &mut interface);
        interface.moves(&mut world, Way::Down);
        interface.time_passes(Duration::from_secs(1));
        lays_out(&mut world, &mut interface);

        let [button, about] = ["sword", "about"].map(|id| lies(&world, &interface, id));

        assert!((about.middle()[0] - button.middle()[0]) * side > 0.0);
    }
}

#[test]
fn what_is_looked_into_is_shown_though_nothing_opened_it_or_turned_to_it() {
    let (mut world, mut interface) = shown(&a_list("top", 3));

    let list = entity(&world, "list");

    interface.looks_into([list].into());
    lays_out(&mut world, &mut interface);

    assert!(interface.is_laid_in(list).is_some());
    assert!(!interface.is_open());

    let (mut world, mut interface) = shown(TABS);

    let [picture, bright, loud] = ["picture", "bright", "loud"].map(|id| entity(&world, id));

    interface.looks_into([picture, bright].into());
    lays_out(&mut world, &mut interface);

    assert!(interface.is_laid_in(bright).is_some());
    assert!(interface.is_laid_in(loud).is_none());
    assert_eq!(chosen(&world, "tabs"), "sound");

    interface.looks_into(BTreeSet::new());
    lays_out(&mut world, &mut interface);

    assert!(interface.is_laid_in(bright).is_none());
    assert!(interface.is_laid_in(loud).is_some());
}

#[test]
fn words_written_larger_leave_a_list_and_a_word_beside_a_button_inside_the_screen() {
    for stands in ["top", "bottom", "bottom-right"] {
        let (mut world, mut interface) = shown(&a_list(stands, 30));

        interface.writes_larger(2.0);
        lays_out(&mut world, &mut interface);
        interface.stands_on(Some(entity(&world, "quality")));
        interface.chooses(&mut world);
        lays_out(&mut world, &mut interface);

        assert!(is_inside(&lies(&world, &interface, "list"), &SCREEN));

        let (mut world, mut interface) = shown(&hinted(stands, "below"));

        interface.writes_larger(2.0);
        lays_out(&mut world, &mut interface);
        interface.stands_on(Some(entity(&world, "sword")));
        interface.time_passes(Duration::from_secs(1));
        lays_out(&mut world, &mut interface);

        assert!(is_inside(&lies(&world, &interface, "about"), &SCREEN));
    }
}

fn milliseconds_of_a_frame(world: &mut World, interface: &mut Interface) -> [f64; 2] {
    const FRAMES: usize = 41;

    let mut took: Vec<[f64; 2]> = (0..FRAMES)
        .map(|_| {
            let began = Instant::now();

            lays_out(world, interface);

            let laid = began.elapsed();

            interface.draws(&ink);

            [laid, began.elapsed() - laid].map(|took| took.as_secs_f64() * 1e3)
        })
        .collect();

    took.sort_by(|one, other| one[0].total_cmp(&other[0]));

    took[FRAMES / 2]
}

#[test]
#[ignore = "it measures and proves nothing"]
fn what_a_menu_of_a_thousand_rows_costs_a_frame() {
    for rows in [10, 100, 1000, 10_000] {
        let (mut world, mut interface) = shown(&a_list("top", rows));

        let [shut, shut_drawn] = milliseconds_of_a_frame(&mut world, &mut interface);

        interface.stands_on(Some(entity(&world, "quality")));
        interface.chooses(&mut world);

        let [open, open_drawn] = milliseconds_of_a_frame(&mut world, &mut interface);

        println!(
            "{rows} rows: shut {shut:.3} ms laid out and {shut_drawn:.3} drawn, open {open:.3} and {open_drawn:.3}"
        );
    }
}
