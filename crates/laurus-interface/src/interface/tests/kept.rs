use bevy_ecs::{entity::Entity, world::World};
use laurus_core::Is;
use laurus_scene::{Known, Registry, Scene};

use super::{
    SIZE,
    menus::{entity, is_over, lays_out, lies, middle_of, presses, read, shown},
};
use crate::{
    drawn::Source,
    interface::{Handled, Interface, Stroke, Toward, Way, read_as},
    parts::{Button, Panel, Scrolls},
};

const ASKS: &str = r#"laurus = "scene"
version = 1

[entities.menu]
panel = { stands = "left", gap = 10.0, wide = 300.0 }

[entities.play]
parent = "menu"
panel = { rank = 1, high = 50.0 }
words.says = "Play"
button.tells = "play"

[entities.quit]
parent = "menu"
panel = { rank = 2, high = 50.0 }
words.says = "Quit"
button.tells = "quit"

[entities.log]
parent = "menu"
panel = { rank = 3, high = 100.0 }
scrolls = {}

[entities.line-1]
parent = "log"
panel = { rank = 1, high = 80.0 }
words.says = "One"

[entities.line-2]
parent = "log"
panel = { rank = 2, high = 80.0 }
words.says = "Two"

[entities.question]
panel = { rank = 10, stands = "right", gap = 10.0, wide = 300.0, keeps_to_itself = true, shown = false }

[entities.sure]
parent = "question"
panel = { rank = 1, high = 50.0 }
words.says = "Really quit?"

[entities.yes]
parent = "question"
panel = { rank = 2, high = 50.0 }
words.says = "Yes"
button.tells = "yes"

[entities.no]
parent = "question"
panel = { rank = 3, high = 50.0 }
words.says = "No"
button.tells = "no"

[entities.page]
panel = { rank = 20, stands = "bottom", shown = false }

[entities.deeper]
parent = "page"
panel = { wide = 300.0, keeps_to_itself = true }

[entities.again]
parent = "deeper"
panel = { rank = 1, high = 50.0 }
words.says = "Again"
button = {}
"#;

fn shows(world: &mut World, interface: &mut Interface, id: &str, is_shown: bool) {
    let of = entity(world, id);

    world.get_mut::<Panel>(of).expect("a panel").shown = is_shown;
    lays_out(world, interface);
}

fn stands_on(world: &mut World, interface: &mut Interface, id: &str) {
    let of = entity(world, id);

    interface.stands_on(Some(of));
    lays_out(world, interface);
}

fn asked() -> (World, Interface) {
    let (mut world, mut interface) = shown(ASKS);

    stands_on(&mut world, &mut interface, "quit");
    shows(&mut world, &mut interface, "question", true);

    (world, interface)
}

fn scrolled(world: &World, id: &str) -> f32 {
    world.get::<Scrolls>(entity(world, id)).expect("a list").at
}

#[test]
fn a_question_takes_the_first_of_its_buttons_and_gives_back_the_one_stood_on_before() {
    let (mut world, mut interface) = asked();

    assert_eq!(is_over(&world, &interface), "yes");

    shows(&mut world, &mut interface, "question", false);

    assert_eq!(is_over(&world, &interface), "quit");
}

#[test]
fn keys_and_pad_go_round_only_within_what_keeps_to_itself() {
    let (mut world, mut interface) = asked();

    for way in [Way::Up, Way::Left, Way::Up, Way::Down, Way::Down, Way::Down] {
        interface.moves(&mut world, way);
    }

    assert_eq!(is_over(&world, &interface), "no");
    assert_eq!(interface.chooses(&mut world), Some(entity(&world, "no")));
}

#[test]
fn a_press_and_a_wheel_outside_reach_nothing_behind() {
    let (mut world, mut interface) = asked();

    let play = middle_of(&world, &interface, "play");
    let log = lies(&world, &interface, "line-1").middle();

    assert!(interface.keeps_from(play));
    assert_eq!(presses(&mut world, &mut interface, play), None);
    assert_eq!(is_over(&world, &interface), "yes");

    assert!(!interface.scrolls(&mut world, log, 60.0));
    assert_eq!(scrolled(&world, "log"), 0.0);
    assert!(interface.takes_the_keys());

    shows(&mut world, &mut interface, "question", false);

    assert!(!interface.keeps_from(play));
    assert!(interface.scrolls(&mut world, log, 60.0));
    assert!(scrolled(&world, "log") > 0.0);
}

#[test]
fn what_is_asked_of_a_button_behind_is_not_done() {
    let (mut world, mut interface) = asked();
    let play = entity(&world, "play");

    let chosen = interface.is_asked(&mut world, play, &laurus_core::Asks::ChoosesIt);

    assert_eq!(chosen, []);
    assert_eq!(is_over(&world, &interface), "yes");
}

#[test]
fn of_two_that_keep_to_themselves_the_last_laid_holds_until_the_page_it_is_in_hides() {
    let (mut world, mut interface) = asked();

    interface.moves(&mut world, Way::Down);
    shows(&mut world, &mut interface, "page", true);

    assert_eq!(is_over(&world, &interface), "again");

    interface.moves(&mut world, Way::Up);

    assert_eq!(is_over(&world, &interface), "again");

    shows(&mut world, &mut interface, "page", false);

    assert_eq!(is_over(&world, &interface), "no");

    shows(&mut world, &mut interface, "question", false);

    assert_eq!(is_over(&world, &interface), "quit");
}

#[test]
fn one_that_goes_from_under_another_hands_on_what_it_would_have_given_back() {
    let (mut world, mut interface) = asked();

    shows(&mut world, &mut interface, "page", true);
    shows(&mut world, &mut interface, "question", false);

    assert_eq!(is_over(&world, &interface), "again");

    shows(&mut world, &mut interface, "page", false);

    assert_eq!(is_over(&world, &interface), "quit");
}

#[test]
fn what_comes_and_goes_between_two_layouts_changes_nothing() {
    let (mut world, mut interface) = shown(ASKS);
    let question = entity(&world, "question");

    stands_on(&mut world, &mut interface, "quit");
    world.get_mut::<Panel>(question).expect("a panel").shown = true;
    world.get_mut::<Panel>(question).expect("a panel").shown = false;
    lays_out(&mut world, &mut interface);

    assert_eq!(is_over(&world, &interface), "quit");
}

#[test]
fn what_was_stood_on_before_is_given_back_only_where_it_is_still_there() {
    let (mut world, mut interface) = asked();
    let quit = entity(&world, "quit");

    world.despawn(quit);
    shows(&mut world, &mut interface, "question", false);

    assert_eq!(interface.over(), None);
}

#[test]
fn nothing_hangs_where_what_is_held_goes_with_its_parent_or_is_despawned_or_turned_off() {
    for way in ["parent", "despawned", "off"] {
        let (mut world, mut interface) = asked();
        let yes = entity(&world, "yes");

        let at = middle_of(&world, &interface, "yes");

        interface.presses(&mut world, at, false);

        match way {
            "parent" => shows(&mut world, &mut interface, "question", false),

            "despawned" => {
                world.despawn(yes);
                lays_out(&mut world, &mut interface);
            }

            _ => {
                world.get_mut::<Button>(yes).expect("a button").is_on = false;
                lays_out(&mut world, &mut interface);
            }
        }

        assert_eq!(interface.lets_go(&mut world), None, "{way}");
        assert_ne!(interface.over(), Some(yes), "{way}");
    }
}

#[test]
fn an_aside_opened_from_within_is_reached_and_one_behind_is_closed() {
    let mut scene = ASKS.to_owned();

    scene.push_str(
        r#"
[entities.choices]
parent = "yes"
panel = {}
aside = {}

[entities.surely]
parent = "choices"
panel = { wide = 200.0, high = 40.0 }
words.says = "Surely"
button = {}

[entities.behind]
parent = "play"
panel = {}
aside = {}

[entities.hidden-one]
parent = "behind"
panel = { wide = 200.0, high = 40.0 }
words.says = "Hidden"
button = {}
"#,
    );

    let (mut world, mut interface) = shown(&scene);

    stands_on(&mut world, &mut interface, "play");
    interface.chooses(&mut world);
    lays_out(&mut world, &mut interface);

    assert!(interface.is_open());

    shows(&mut world, &mut interface, "question", true);

    assert!(!interface.is_open());
    assert_eq!(is_over(&world, &interface), "yes");

    interface.chooses(&mut world);
    lays_out(&mut world, &mut interface);

    assert!(interface.is_open());
    assert_eq!(is_over(&world, &interface), "surely");

    let beside = [5.0, 5.0];

    interface.presses(&mut world, beside, false);
    lays_out(&mut world, &mut interface);

    assert!(!interface.is_open());
    assert_eq!(is_over(&world, &interface), "yes");
}

#[test]
fn what_is_carried_from_behind_is_given_up_as_a_question_comes() {
    let mut scene = ASKS.to_owned();

    scene.push_str(
        r#"
[entities.potion]
parent = "menu"
panel = { rank = 4, high = 50.0 }
drags = {}
button = {}

[entities.slot]
parent = "menu"
panel = { rank = 5, high = 50.0 }
takes = {}
"#,
    );

    let (mut world, mut interface) = shown(&scene);
    let potion = entity(&world, "potion");

    stands_on(&mut world, &mut interface, "potion");
    interface.chooses(&mut world);

    assert_eq!(interface.carries(), Some(potion));

    shows(&mut world, &mut interface, "question", true);

    assert_eq!(interface.carries(), None);
    assert_eq!(
        interface.take_what_was_handled(),
        [
            Handled::PickedUp { thing: potion },
            Handled::GivenUp { thing: potion }
        ]
    );
    assert_eq!(is_over(&world, &interface), "yes");
}

#[test]
fn what_is_typed_behind_is_done_with_as_a_question_comes() {
    let mut scene = ASKS.to_owned();

    scene.push_str(
        r#"
[entities.name]
parent = "menu"
panel = { rank = 4, high = 50.0 }
field = {}
button = {}
"#,
    );

    let (mut world, mut interface) = shown(&scene);

    stands_on(&mut world, &mut interface, "name");
    interface.chooses(&mut world);

    assert!(interface.typed_in().is_some());

    shows(&mut world, &mut interface, "question", true);
    interface.types(&mut world, Stroke::Letter('a'));
    interface.types(
        &mut world,
        Stroke::Goes {
            toward: Toward::Up,
            chooses: false,
        },
    );

    assert_eq!(interface.typed_in(), None);
}

#[test]
fn each_button_come_to_be_stood_on_is_told_once_and_not_by_laying_out_again() {
    let (mut world, mut interface) = shown(ASKS);
    let [play, quit] = ["play", "quit"].map(|id| entity(&world, id));

    interface.moves(&mut world, Way::Down);

    assert_eq!(interface.take_what_is_newly_stood_on(), Some(play));

    lays_out(&mut world, &mut interface);

    assert_eq!(interface.take_what_is_newly_stood_on(), None);

    interface.moves(&mut world, Way::Down);
    interface.moves(&mut world, Way::Up);
    interface.moves(&mut world, Way::Down);

    assert_eq!(interface.take_what_is_newly_stood_on(), Some(quit));

    interface.points_at(Some([5.0, 5.0]));

    assert_eq!(interface.take_what_is_newly_stood_on(), None);

    let at = middle_of(&world, &interface, "quit");

    interface.points_at(Some(at));

    assert_eq!(interface.take_what_is_newly_stood_on(), Some(quit));
}

#[test]
fn a_question_is_told_as_a_dialog_and_nothing_behind_it_is_told() {
    let (mut world, interface) = asked();

    let question = read(&world, &interface, "question");

    assert_eq!(question.is, Is::Dialog);
    assert_eq!(question.name, "Really quit?");

    let told = interface.reads(&world, "Test".to_owned());

    for behind in ["menu", "play", "quit", "line-1", "log"] {
        assert!(
            told.part(read_as(entity(&world, behind))).is_none(),
            "{behind}"
        );
    }

    assert_eq!(told.stands_on, Some(read_as(entity(&world, "yes"))));

    let mut interface = interface;

    shows(&mut world, &mut interface, "question", false);

    assert_eq!(read(&world, &interface, "play").is, Is::Button);
}

#[test]
fn a_button_that_is_off_is_told_as_unavailable_and_cannot_be_stood_on() {
    let (mut world, mut interface) = shown(ASKS);
    let quit = entity(&world, "quit");

    world.get_mut::<Button>(quit).expect("a button").is_on = false;
    lays_out(&mut world, &mut interface);

    let at = middle_of(&world, &interface, "play");

    interface.points_at(Some(at));
    interface.moves(&mut world, Way::Down);

    assert_ne!(interface.over(), Some(quit));
    assert!(read(&world, &interface, "quit").is_off);
    assert!(!read(&world, &interface, "play").is_off);
}

fn grounds(world: &mut World, interface: &mut Interface, id: &str) -> Vec<[f32; 4]> {
    let rect = lies(world, interface, id);
    let inside = |at: [f32; 2]| {
        (0..2).all(|axis| at[axis] >= rect.at[axis] && at[axis] <= rect.at[axis] + rect.size[axis])
    };

    interface.draws(&|colour, opacity| {
        let [red, green, blue] = colour;

        [red, green, blue, opacity]
    });

    let drawn = interface.drawn();
    let mut colours = Vec::new();

    for run in drawn.runs.iter().filter(|run| run.from == Source::Sheet) {
        let from = run.first_index as usize;

        for index in &drawn.indices[from..from + run.indices as usize] {
            let corner = &drawn.corners[*index as usize];

            if inside(corner.at) && !colours.contains(&corner.colour) {
                colours.push(corner.colour);
            }
        }
    }

    colours
}

const RED: [f32; 3] = [1.0, 0.0, 0.0];
const BLUE: [f32; 3] = [0.0, 0.0, 1.0];

#[test]
fn a_button_held_down_or_off_looks_as_it_says_and_as_before_where_it_says_nothing() {
    let (mut world, mut interface) = shown(ASKS);
    let play = entity(&world, "play");

    let at = middle_of(&world, &interface, "play");
    let has = |colours: &[[f32; 4]], [red, green, blue]: [f32; 3]| {
        colours
            .iter()
            .any(|colour| colour[..3] == [red, green, blue])
    };
    let over = Button::default().over;

    interface.presses(&mut world, at, false);
    lays_out(&mut world, &mut interface);

    assert!(has(&grounds(&mut world, &mut interface, "play"), over));

    let mut button = world.get_mut::<Button>(play).expect("a button");

    button.held = Some(RED);
    button.off = Some(BLUE);
    button.off_opacity = Some(1.0);
    lays_out(&mut world, &mut interface);

    assert!(has(&grounds(&mut world, &mut interface, "play"), RED));

    interface.lets_go(&mut world);

    assert!(has(&grounds(&mut world, &mut interface, "play"), over));

    interface.holds_down_by_the_keys(play);

    assert!(has(&grounds(&mut world, &mut interface, "play"), RED));

    interface.lets_the_keys_go();
    world.get_mut::<Button>(play).expect("a button").is_on = false;
    lays_out(&mut world, &mut interface);

    assert!(has(&grounds(&mut world, &mut interface, "play"), BLUE));
}

#[test]
fn a_panel_from_before_keeps_nothing_to_itself_and_a_button_says_no_other_looks() {
    let registry = Registry::default().with::<Panel>().with::<Button>();
    let mut world = World::new();

    world.init_resource::<Known>();
    Scene::read(
        "laurus = \"scene\"\nversion = 1\n\n[entities.one]\npanel = {}\nbutton = {}\n",
        &registry,
    )
    .expect("a scene")
    .spawned(&mut world, &registry)
    .expect("its entities");

    let one: Entity = entity(&world, "one");
    let button = world.get::<Button>(one).expect("a button");

    assert!(!world.get::<Panel>(one).expect("a panel").keeps_to_itself);
    assert!(!button.says_how_it_looks_held() && !button.says_how_it_looks_off());

    let mut interface = Interface::default();

    interface.lays_out(&mut world, SIZE, &|_| None);

    assert!(!interface.keeps_from([5.0, 5.0]));
}
