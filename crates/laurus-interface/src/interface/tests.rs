mod again;
mod anew;
mod barred;
mod kept;
mod keys;
mod laying;
mod lines;
mod long;
mod looked;
mod menus;
mod pointers;
mod read;
mod rounded;
mod spoken;

use std::{collections::BTreeSet, time::Duration};

use bevy_ecs::{entity::Entity, hierarchy::ChildOf, world::World};
use laurus_scene::{Id, Order, Registry, Scene, Standing};

use super::{Interface, Seen, Stroke, Taken, Toward, Way};
use crate::{
    drawn::{Drawn, Source},
    easing::Eased,
    parts::{
        Bar, Button, Eyepiece, Field, Followed, Label, Panel, Picture, Scrolls, Slider, Tick, Words,
    },
    typed::Caret,
};

const SIZE: [u32; 2] = [1920, 1080];

fn ink(colour: [f32; 3], opacity: f32) -> [f32; 4] {
    let [red, green, blue] = colour.map(|part| part * opacity);

    [red, green, blue, opacity]
}

fn button(world: &mut World, above: Entity, rank: i32) -> Entity {
    world
        .spawn((
            Panel {
                rank,
                wide: Some(200.0),
                high: Some(40.0),
                ..Panel::default()
            },
            Words {
                says: rank.to_string(),
                ..Words::default()
            },
            Button::default(),
            ChildOf(above),
        ))
        .id()
}

fn with_a_menu() -> (World, Entity, [Entity; 3]) {
    let mut world = World::new();

    let menu = world
        .spawn(Panel {
            gap: 10.0,
            opacity: 0.8,
            ..Panel::default()
        })
        .id();
    let buttons = [3, 1, 2].map(|rank| button(&mut world, menu, rank));

    (world, menu, [buttons[1], buttons[2], buttons[0]])
}

#[test]
fn buttons_are_gone_through_in_the_order_they_stand_in() {
    let (mut world, _, buttons) = with_a_menu();
    let mut interface = Interface::default();

    interface.lays_out(&mut world, SIZE, &|_| None);

    let mut over = Vec::new();

    for way in [
        Way::Down,
        Way::Down,
        Way::Down,
        Way::Down,
        Way::Up,
        Way::Left,
    ] {
        interface.moves(&mut world, way);
        over.push(interface.over().expect("a button"));
    }

    let [first, second, third] = buttons;

    assert_eq!(over, [first, second, third, third, second, second]);
}

#[test]
fn panels_of_one_rank_stand_in_the_order_of_the_scene_and_a_rank_comes_before_it() {
    let (mut world, menu, _) = with_a_menu();
    let mut interface = Interface::default();
    let id = |text: &str| Id::new(text).expect("an id");

    let named =
        [("a", Some("y"), 7), ("x", None, 7), ("z", None, 6)].map(|(named, order, rank)| {
            let button = button(&mut world, menu, rank);
            let mut button = world.entity_mut(button);

            button.insert(id(named));

            if let Some(order) = order {
                button.insert(Order(id(order)));
            }

            button.id()
        });

    interface.lays_out(&mut world, SIZE, &|_| None);

    let mut over = Vec::new();

    for _ in 0..6 {
        interface.moves(&mut world, Way::Down);
        over.push(interface.over().expect("a button"));
    }

    let [a, x, z] = named;

    assert_eq!(over[3..], [z, x, a]);
}

#[test]
fn a_wide_button_is_left_toward_its_neighbour_in_its_row_and_not_toward_the_row_above() {
    let mut world = World::new();
    let mut interface = Interface::default();

    let rows = world
        .spawn(Panel {
            gap: 10.0,
            ..Panel::default()
        })
        .id();
    let row = |world: &mut World, rank: i32| {
        world
            .spawn((
                Panel {
                    rank,
                    holds: "across".to_owned(),
                    gap: 10.0,
                    high: Some(40.0),
                    ..Panel::default()
                },
                ChildOf(rows),
            ))
            .id()
    };
    let key = |world: &mut World, above: Entity, rank: i32, wide: f32| {
        world
            .spawn((
                Panel {
                    rank,
                    wide: Some(wide),
                    ..Panel::default()
                },
                Button::default(),
                ChildOf(above),
            ))
            .id()
    };

    let upper = row(&mut world, 1);
    let lower = row(&mut world, 2);

    for rank in 1..=4 {
        key(&mut world, upper, rank, 150.0);
    }

    let [near, wide, far] = [60.0, 400.0, 60.0]
        .into_iter()
        .zip(1..)
        .map(|(wide, rank)| key(&mut world, lower, rank, wide))
        .collect::<Vec<_>>()
        .try_into()
        .expect("three keys");

    interface.lays_out(&mut world, SIZE, &|_| None);

    let middle = interface.is_laid_in(wide).expect("a key").middle();

    interface.points_at(Some(middle));
    interface.moves(&mut world, Way::Left);

    assert_eq!(interface.over(), Some(near));

    interface.moves(&mut world, Way::Right);
    interface.moves(&mut world, Way::Right);

    assert_eq!(interface.over(), Some(far));
}

#[test]
fn words_with_nothing_behind_them_are_backed_where_a_person_asks_and_no_others_are() {
    let mut world = World::new();
    let mut interface = Interface::default();

    let grounded = world
        .spawn(Panel {
            opacity: 0.9,
            stands: "top".to_owned(),
            ..Panel::default()
        })
        .id();
    let says = |colour: [f32; 3]| Words {
        says: "Seen".to_owned(),
        colour,
        ..Words::default()
    };

    world.spawn((Panel::default(), says([0.5; 3]), ChildOf(grounded)));
    world.spawn((Panel::default(), says([0.9; 3])));

    let backings = |world: &mut World, interface: &mut Interface| {
        colours_drawn(world, interface)
            .into_iter()
            .filter(|colour| *colour == [0.0, 0.0, 0.0, 0.66] || *colour == [0.66; 4])
            .collect::<Vec<_>>()
    };

    assert!(backings(&mut world, &mut interface).is_empty());

    interface.backs_its_words(true);

    assert_eq!(
        backings(&mut world, &mut interface),
        [[0.0, 0.0, 0.0, 0.66]]
    );

    let mut dark = World::new();

    dark.spawn((Panel::default(), says([0.01; 3])));

    assert_eq!(backings(&mut dark, &mut interface), [[0.66; 4]]);
}

#[test]
fn a_button_far_off_in_its_row_is_gone_to_before_a_nearer_one_of_another_row() {
    let mut world = World::new();
    let mut interface = Interface::default();

    let rows = world.spawn(Panel::default()).id();
    let row = |world: &mut World, rank: i32, gap: f32| {
        world
            .spawn((
                Panel {
                    rank,
                    holds: "across".to_owned(),
                    gap,
                    high: Some(40.0),
                    ..Panel::default()
                },
                ChildOf(rows),
            ))
            .id()
    };

    let upper = row(&mut world, 1, 0.0);
    let lower = row(&mut world, 2, 400.0);

    for rank in 1..=3 {
        button(&mut world, upper, rank);
    }

    let [one, other] = [1, 2].map(|rank| button(&mut world, lower, rank));

    interface.lays_out(&mut world, SIZE, &|_| None);
    interface.stands_on(Some(other));
    interface.moves(&mut world, Way::Left);

    assert_eq!(interface.over(), Some(one));
}

#[test]
fn what_shines_is_drawn_brighter_than_white_and_covers_no_more() {
    let mut world = World::new();
    let mut interface = Interface::default();

    world.spawn(Panel {
        wide: Some(10.0),
        high: Some(10.0),
        colour: [1.0, 0.5, 0.0],
        opacity: 0.5,
        shines: 4.0,
        ..Panel::default()
    });
    interface.lays_out(&mut world, SIZE, &|_| None);
    interface.draws(&ink);

    assert_eq!(interface.drawn().corners[0].colour, [2.0, 1.0, 0.0, 0.5]);
}

fn colours_drawn(world: &mut World, interface: &mut Interface) -> Vec<[f32; 4]> {
    interface.lays_out(world, SIZE, &|_| None);
    interface.draws(&ink);

    let mut colours: Vec<_> = interface
        .drawn()
        .corners
        .iter()
        .map(|corner| corner.colour)
        .collect();

    colours.dedup();
    colours
}

fn of_a_plain_size() -> Panel {
    Panel {
        wide: Some(240.0),
        high: Some(60.0),
        ..Panel::default()
    }
}

#[test]
fn a_button_that_shines_is_brighter_than_white_only_while_it_is_chosen() {
    let mut world = World::new();
    let mut interface = Interface::default();

    let button = world
        .spawn((
            of_a_plain_size(),
            Button {
                over: [1.0, 0.5, 0.0],
                over_opacity: 0.5,
                shines: 4.0,
                ..Button::default()
            },
        ))
        .id();

    let left_alone = colours_drawn(&mut world, &mut interface);

    interface.moves(&mut world, Way::Down);

    let chosen = colours_drawn(&mut world, &mut interface);

    assert_eq!(interface.over(), Some(button));
    assert!(left_alone.is_empty(), "{left_alone:?}");
    assert_eq!(chosen, [[2.0, 1.0, 0.0, 0.5]]);
}

#[test]
fn the_mark_of_a_tick_shines_and_the_ground_under_it_does_not() {
    let mut world = World::new();
    let mut interface = Interface::default();

    world.spawn((
        of_a_plain_size(),
        Tick {
            is_ticked: true,
            colour: [1.0, 0.5, 0.25],
            ground: [0.5; 3],
            shines: 4.0,
            ..Tick::default()
        },
    ));

    assert_eq!(
        colours_drawn(&mut world, &mut interface),
        [[0.5, 0.5, 0.5, 1.0], [4.0, 2.0, 1.0, 1.0]]
    );
}

#[test]
fn a_slider_shines_as_far_as_it_is_filled_and_at_its_knob() {
    let mut world = World::new();
    let mut interface = Interface::default();

    world.spawn((
        of_a_plain_size(),
        Slider {
            at: 0.5,
            colour: [1.0, 0.5, 0.25],
            ground: [0.5; 3],
            knob: [0.75; 3],
            shines: 4.0,
            ..Slider::default()
        },
    ));

    assert_eq!(
        colours_drawn(&mut world, &mut interface),
        [
            [0.5, 0.5, 0.5, 1.0],
            [4.0, 2.0, 1.0, 1.0],
            [3.0, 3.0, 3.0, 1.0]
        ]
    );
}

#[test]
fn what_an_older_scene_says_of_buttons_ticks_and_sliders_looks_as_it_did() {
    let registry = Registry::default()
        .with::<Panel>()
        .with::<Button>()
        .with::<Tick>()
        .with::<Slider>();
    let older = "laurus = \"scene\"
version = 1

[entities.one]
panel = { wide = 240.0, high = 60.0, stands = \"top\" }
button.over = [0.5, 0.25, 0.125]
tick = { is_ticked = true, colour = [0.25, 0.5, 0.75], ground = [0.125, 0.125, 0.125] }

[entities.two]
panel = { wide = 240.0, high = 60.0, stands = \"bottom\" }
slider = { at = 0.5, colour = [1.0, 0.5, 0.25], ground = [0.25, 0.25, 0.25], knob = [1.0, 1.0, 1.0] }
";
    let mut world = World::new();
    let mut interface = Interface::default();

    let scene = Scene::read(older, &registry).expect("a scene");

    scene.spawned(&mut world, &registry).expect("its entities");
    interface.lays_out(&mut world, SIZE, &|_| None);
    interface.moves(&mut world, Way::Down);

    assert!(!scene.written(&registry).contains("shines"));
    assert_eq!(
        colours_drawn(&mut world, &mut interface),
        [
            [0.5, 0.25, 0.125, 1.0],
            [0.125, 0.125, 0.125, 1.0],
            [0.25, 0.5, 0.75, 1.0],
            [0.25, 0.25, 0.25, 1.0],
            [1.0, 0.5, 0.25, 1.0],
            [1.0, 1.0, 1.0, 1.0],
        ]
    );
}

#[test]
fn the_pointer_finds_the_button_it_is_over_and_no_hidden_one() {
    let (mut world, menu, [first, ..]) = with_a_menu();
    let mut interface = Interface::default();

    interface.lays_out(&mut world, SIZE, &|_| None);

    assert_eq!(interface.points_at(Some([960.0, 480.0])), Some(first));
    assert_eq!(interface.points_at(Some([960.0, 515.0])), None);
    assert_eq!(interface.points_at(Some([10.0, 10.0])), None);

    world.get_mut::<Panel>(menu).expect("a menu").shown = false;
    interface.lays_out(&mut world, SIZE, &|_| None);

    interface.draws(&ink);

    assert!(!interface.takes_the_keys());
    assert!(interface.drawn().indices.is_empty());
    assert_eq!(interface.points_at(Some([960.0, 480.0])), None);
}

#[test]
fn an_interface_is_as_large_a_share_of_every_screen() {
    let (mut world, ..) = with_a_menu();
    let mut interface = Interface::default();

    let mut right = |size: [u32; 2]| {
        interface.lays_out(&mut world, size, &|_| None);
        interface.draws(&ink);

        interface
            .drawn()
            .corners
            .iter()
            .map(|corner| corner.at[0])
            .fold(0.0, f32::max)
            / size[0] as f32
    };

    assert!((right([1920, 1080]) - right([3840, 2160])).abs() < 1e-3);
}

fn seen(at: Option<[f32; 2]>, metres: f32) -> Seen {
    Seen {
        at,
        toward: [1.0, 0.0],
        metres_ahead: metres,
        metres_away: metres.abs(),
    }
}

#[test]
fn a_label_stands_by_its_foot_where_its_entity_is_seen_and_the_nearest_is_drawn_last() {
    let mut world = World::new();
    let mut interface = Interface::default();
    let mut tagged = |x: f64, reaches: Option<f32>| {
        world.spawn((
            Panel {
                stands: "bottom".to_owned(),
                wide: Some(100.0),
                high: Some(40.0),
                opacity: 1.0,
                ..Panel::default()
            },
            Label {
                reaches,
                ..Label::default()
            },
            Standing {
                at: [x, 0.0, 0.0].into(),
                ..Standing::default()
            },
        ));
    };

    tagged(2.0, None);
    tagged(9.0, Some(10.0));
    tagged(20.0, Some(10.0));
    tagged(-1.0, None);

    interface.lays_out(&mut world, SIZE, &|[x, ..]| {
        Some(seen(
            (x > 0.0).then_some([x as f32 * 100.0, 500.0]),
            x as f32,
        ))
    });
    interface.draws(&ink);

    let drawn = interface.drawn();
    let ahead: Vec<_> = drawn.runs.iter().map(|run| run.ahead).collect();

    assert_eq!(ahead, [Some(9.0), Some(2.0)]);
    assert_eq!(drawn.corners[0].at, [850.0, 460.0]);
    assert_eq!(drawn.corners[3].at, [950.0, 500.0]);
    assert_eq!(drawn.corners[0].colour[3], 0.5);
    assert_eq!(drawn.corners[4].colour[3], 1.0);
}

#[test]
fn a_list_longer_than_its_room_follows_what_is_chosen_and_hides_the_rest_from_the_pointer() {
    let mut world = World::new();
    let mut interface = Interface::default();

    let page = world.spawn(Panel::default()).id();
    let list = world
        .spawn((
            Panel {
                high: Some(100.0),
                wide: Some(200.0),
                ..Panel::default()
            },
            Scrolls::default(),
            ChildOf(page),
        ))
        .id();
    let rows: Vec<_> = (0..5).map(|rank| button(&mut world, list, rank)).collect();
    let below = button(&mut world, page, 9);

    interface.lays_out(&mut world, SIZE, &|_| None);

    let top = interface.buttons[0].rect.at[1];
    let x = 960.0;

    assert_eq!(
        interface.points_at(Some([x, top + 90.0])),
        Some(rows[2]),
        "the half of a row that is in the list"
    );
    assert_eq!(interface.points_at(Some([x, top + 110.0])), Some(below));

    interface.draws(&ink);

    let lowest = interface.drawn().corners.iter().map(|corner| corner.at[1]);

    assert!(lowest.fold(0.0, f32::max) <= top + 140.0);

    interface.points_at(Some([x, top + 10.0]));

    let mut over = Vec::new();

    for _ in 0..5 {
        interface.moves(&mut world, Way::Down);
        interface.lays_out(&mut world, SIZE, &|_| None);
        over.push(interface.over().expect("a button"));
    }

    assert_eq!(over, [rows[1], rows[2], rows[3], rows[4], below]);
    assert_eq!(world.get::<Scrolls>(list).expect("a list").at, 100.0);

    assert!(interface.scrolls(&mut world, [x, top + 50.0], -70.0));
    assert!(!interface.scrolls(&mut world, [10.0, 10.0], -70.0));
    assert_eq!(world.get::<Scrolls>(list).expect("a list").at, 30.0);
}

#[test]
fn a_slider_is_dragged_past_its_end_and_moved_by_its_steps() {
    let (mut world, _, [first, ..]) = with_a_menu();
    let mut interface = Interface::default();

    world.entity_mut(first).insert(Slider::default());
    interface.lays_out(&mut world, SIZE, &|_| None);

    let at = |world: &World| world.get::<Slider>(first).expect("a slider").at;

    assert_eq!(
        interface.presses(&mut world, [960.0, 480.0], false),
        Some(first)
    );
    assert_eq!(at(&world), 0.5);
    assert_eq!(interface.drags(&mut world, [5000.0, 0.0]), Some(first));
    assert_eq!(interface.drags(&mut world, [6000.0, 0.0]), None);
    assert_eq!(at(&world), 1.0);

    interface.lets_go(&mut world);

    assert_eq!(interface.drags(&mut world, [0.0, 0.0]), None);
    assert_eq!(interface.moves(&mut world, Way::Left), Some(first));
    assert!((at(&world) - 0.9).abs() < 1e-6);
    assert_eq!(interface.over(), Some(first));
}

#[test]
fn a_tick_is_turned_over_each_time_it_is_chosen() {
    let (mut world, _, [first, ..]) = with_a_menu();
    let mut interface = Interface::default();

    world.entity_mut(first).insert(Tick::default());
    interface.lays_out(&mut world, SIZE, &|_| None);
    interface.moves(&mut world, Way::Down);

    for is_ticked in [true, false] {
        assert_eq!(interface.chooses(&mut world), Some(first));
        assert_eq!(
            world.get::<Tick>(first).expect("a tick").is_ticked,
            is_ticked
        );
    }
}

const fn goes(toward: Toward) -> Stroke {
    Stroke::Goes {
        toward,
        chooses: false,
    }
}

const fn chooses(toward: Toward) -> Stroke {
    Stroke::Goes {
        toward,
        chooses: true,
    }
}

fn typing_in(says: &str, field: Field) -> (World, Interface, Entity) {
    let (mut world, _, [first, ..]) = with_a_menu();
    let mut interface = Interface::default();

    world.entity_mut(first).insert((
        field,
        Words {
            says: says.to_owned(),
            ..Words::default()
        },
    ));
    interface.lays_out(&mut world, SIZE, &|_| None);
    interface.moves(&mut world, Way::Down);
    interface.chooses(&mut world);

    (world, interface, first)
}

fn said(world: &World, of: Entity) -> &str {
    &world.get::<Words>(of).expect("words").says
}

#[test]
fn a_part_of_the_text_is_chosen_taken_away_and_put_in_again() {
    let (mut world, mut interface, of) = typing_in("one two three", Field::default());

    let mut types = |strokes: Vec<Stroke>| {
        for stroke in strokes {
            interface.types(&mut world, stroke);
        }

        (said(&world, of).to_owned(), interface.take_what_is_copied())
    };

    assert_eq!(
        types(vec![
            goes(Toward::WordLeft),
            chooses(Toward::WordLeft),
            Stroke::Copies,
        ]),
        ("one two three".to_owned(), Some("two ".to_owned()))
    );
    assert_eq!(
        types(vec![Stroke::Cuts]),
        ("one three".to_owned(), Some("two ".to_owned()))
    );
    assert_eq!(
        types(vec![Stroke::Cuts, Stroke::Copies]),
        ("one three".to_owned(), None),
        "nothing is chosen"
    );
    assert_eq!(
        types(vec![
            goes(Toward::End),
            chooses(Toward::Left),
            chooses(Toward::Left),
            goes(Toward::Left),
            Stroke::Letter('!'),
        ])
        .0,
        "one thr!ee"
    );
    assert_eq!(
        types(vec![
            goes(Toward::Start),
            chooses(Toward::Right),
            goes(Toward::Right),
            Stroke::Takes(Taken::WordAhead),
        ])
        .0,
        "o thr!ee"
    );
    assert_eq!(
        types(vec![Stroke::ChoosesAll, Stroke::Writes("a\nb".to_owned())]).0,
        "a b"
    );
}

#[test]
fn a_secret_is_never_copied_and_its_words_are_not_given_away() {
    let (mut world, mut interface, of) = typing_in(
        "one two",
        Field {
            is_secret: true,
            ..Field::default()
        },
    );

    for stroke in [Stroke::ChoosesAll, Stroke::Copies, Stroke::Cuts] {
        interface.types(&mut world, stroke);
    }

    assert_eq!(interface.take_what_is_copied(), None);
    assert_eq!(said(&world, of), "one two");

    interface.types(&mut world, goes(Toward::End));
    interface.types(&mut world, goes(Toward::WordLeft));
    interface.types(&mut world, Stroke::Letter('a'));

    assert_eq!(said(&world, of), "aone two");

    interface.lays_out(&mut world, SIZE, &|_| None);

    assert!(interface.writes_at().is_some_and(|at| at.is_secret));
}

#[test]
fn what_is_composed_is_shown_and_not_said_until_it_is_written() {
    let (mut world, mut interface, of) = typing_in("ab", Field::default());
    let composes = |says: &str| Stroke::Composes {
        says: says.to_owned(),
        caret: Some([says.len(); 2]),
    };

    let before = {
        interface.lays_out(&mut world, SIZE, &|_| None);
        interface.writes_at().expect("a caret").caret
    };

    interface.types(&mut world, chooses(Toward::Left));
    interface.types(&mut world, composes("ni"));
    interface.types(&mut world, composes("nihon"));
    interface.lays_out(&mut world, SIZE, &|_| None);
    interface.draws(&ink);

    let at = interface.writes_at().expect("a caret").caret;

    assert_eq!(said(&world, of), "a");
    assert!(at.at[0] > before.at[0]);
    assert_eq!(at.size, before.size);

    let is_thin =
        |corners: &[crate::Corner]| (1.0..=2.0).contains(&(corners[2].at[1] - corners[0].at[1]));
    let lines = interface.drawn().corners.as_chunks::<4>().0.iter();

    assert_eq!(lines.filter(|four| is_thin(&four[..])).count(), 1);

    interface.types(&mut world, Stroke::Writes("日本".to_owned()));

    assert_eq!(said(&world, of), "a日本");
    assert!(interface.writes_at().is_some());

    interface.types(&mut world, composes("ni"));
    interface.types(&mut world, goes(Toward::Start));
    interface.lays_out(&mut world, SIZE, &|_| None);

    assert_eq!(interface.writes_at(), None, "the input method is told");
    assert!(interface.writes_at().is_some());
    assert_eq!(said(&world, of), "a日本");
}

#[test]
fn letters_are_taken_back_beside_what_is_chosen_while_something_is_composed_there() {
    let (mut world, mut interface, of) = typing_in("ab日cd", Field::default());
    let takes_back = |before, after| Stroke::TakesBack { before, after };

    interface.types(&mut world, goes(Toward::Left));
    interface.types(&mut world, chooses(Toward::Left));
    interface.types(&mut world, takes_back(2, 0));

    assert_eq!(said(&world, of), "acd");

    interface.types(&mut world, Stroke::Writes("x".to_owned()));

    assert_eq!(said(&world, of), "axd");

    interface.types(
        &mut world,
        Stroke::Composes {
            says: "ni".to_owned(),
            caret: None,
        },
    );
    interface.types(&mut world, takes_back(1, usize::MAX));

    assert_eq!(said(&world, of), "a");
    assert_eq!(
        interface.what_is_typed(&world),
        Some(("a", Caret::standing(1)))
    );

    interface.lays_out(&mut world, SIZE, &|_| None);

    assert!(interface.writes_at().is_some(), "it is composed on");
}

#[test]
fn presses_put_the_caret_choose_a_word_and_choose_all_and_a_drag_goes_on_from_there() {
    let (mut world, mut interface, of) = typing_in("one two three", Field::default());

    interface.lays_out(&mut world, SIZE, &|_| None);

    let field = interface.buttons[0].rect;
    let (left, y) = (field.at[0], field.middle()[1]);
    let x_of = |interface: &mut Interface, world: &World, at: usize| {
        interface.page(world, of).expect("a page").places.x_of(at)
    };
    let within_two = x_of(&mut interface, &world, 5);
    let within_three = x_of(&mut interface, &world, 10);

    let copied = |interface: &mut Interface, world: &mut World| {
        interface.types(world, Stroke::Copies);
        interface.take_what_is_copied()
    };

    for wanted in [None, Some("two"), Some("one two three"), None] {
        interface.presses(&mut world, [within_two, y], false);
        interface.lets_go(&mut world);

        assert_eq!(copied(&mut interface, &mut world).as_deref(), wanted);
    }

    interface.time_passes(Duration::from_secs(1));
    interface.presses(&mut world, [within_two, y], false);
    interface.lets_go(&mut world);
    interface.time_passes(Duration::from_millis(100));
    interface.presses(&mut world, [within_two, y], false);
    interface.drags(&mut world, [within_two, y]);

    assert_eq!(copied(&mut interface, &mut world).as_deref(), Some("two"));

    interface.drags(&mut world, [within_three, y]);

    assert_eq!(
        copied(&mut interface, &mut world).as_deref(),
        Some("two three")
    );

    interface.drags(&mut world, [left - 50.0, y + 300.0]);

    assert_eq!(
        copied(&mut interface, &mut world).as_deref(),
        Some("one two")
    );

    interface.lets_go(&mut world);
    interface.time_passes(Duration::from_secs(1));
    interface.presses(&mut world, [left, y], false);
    interface.lets_go(&mut world);
    interface.presses(&mut world, [within_two, y], true);

    assert_eq!(copied(&mut interface, &mut world).as_deref(), Some("one t"));
}

#[test]
fn what_is_chosen_is_offered_once_it_settles_and_a_secret_never_is() {
    let (mut world, mut interface, of) = typing_in("one two three", Field::default());

    interface.lays_out(&mut world, SIZE, &|_| None);

    let field = interface.buttons[0].rect;
    let (left, y) = (field.at[0], field.middle()[1]);

    assert_eq!(interface.take_what_is_selected(&world), None);

    interface.types(&mut world, Stroke::ChoosesAll);

    assert_eq!(
        interface.take_what_is_selected(&world).as_deref(),
        Some("one two three")
    );
    assert_eq!(interface.take_what_is_selected(&world), None);

    interface.types(&mut world, goes(Toward::Start));
    interface.types(&mut world, chooses(Toward::WordRight));

    assert_eq!(
        interface.take_what_is_selected(&world).as_deref(),
        Some("one")
    );

    interface.types(&mut world, goes(Toward::Start));

    assert_eq!(interface.take_what_is_selected(&world), None);

    interface.types(&mut world, chooses(Toward::WordRight));

    assert_eq!(
        interface.take_what_is_selected(&world).as_deref(),
        Some("one"),
        "a part chosen again is offered again"
    );

    interface.time_passes(Duration::from_secs(1));
    interface.presses(&mut world, [left, y], false);
    interface.drags(&mut world, [left + 400.0, y]);

    assert_eq!(
        interface.take_what_is_selected(&world),
        None,
        "a drag goes on"
    );

    interface.lets_go(&mut world);

    assert!(interface.take_what_is_selected(&world).is_some());

    world.get_mut::<Field>(of).expect("a field").is_secret = true;
    interface.types(&mut world, Stroke::ChoosesAll);

    assert_eq!(interface.take_what_is_selected(&world), None);
}

#[test]
fn a_paste_at_a_point_begins_typing_in_the_field_there_and_puts_the_caret_where_it_was_pointed() {
    let (mut world, mut interface, of) = typing_in("one two three", Field::default());
    let [_, other, plain] = {
        let buttons = interface.buttons.iter().map(|button| button.of);

        buttons
            .collect::<Vec<_>>()
            .try_into()
            .expect("three buttons")
    };

    world.entity_mut(other).insert(Field::default());
    interface.lays_out(&mut world, SIZE, &|_| None);

    let place = |interface: &mut Interface, world: &World, of: Entity, at: usize| {
        let reached = interface.reachable(of).expect("reachable").rect;
        let x = interface.page(world, of).expect("a page").places.x_of(at);

        [x, reached.middle()[1]]
    };
    let within_two = place(&mut interface, &world, of, 5);
    let into_the_other = place(&mut interface, &world, other, 0);
    let on_a_button = interface.reachable(plain).expect("reachable").rect.middle();

    assert!(interface.is_over_a_field(&world, within_two));
    assert!(!interface.is_over_a_field(&world, on_a_button));

    let pastes = |at, says: &str| Stroke::PastesAt {
        at,
        says: says.to_owned(),
    };

    assert_eq!(interface.types(&mut world, pastes(within_two, "[x]")), None);
    assert_eq!(said(&world, of), "one t[x]wo three");
    assert_eq!(interface.typed_in(), Some(of));

    assert_eq!(interface.types(&mut world, pastes(on_a_button, "no")), None);
    assert_eq!(said(&world, of), "one t[x]wo three");
    assert_eq!(interface.typed_in(), Some(of));

    assert_eq!(
        interface.types(&mut world, pastes(into_the_other, "a\nb")),
        Some(of)
    );
    assert_eq!(said(&world, other), "a b2");
    assert_eq!(interface.typed_in(), Some(other));

    assert_eq!(interface.types(&mut world, Stroke::Letter('!')), None);
    assert_eq!(said(&world, other), "a b!2");
}

#[test]
fn a_box_too_narrow_slides_only_as_far_as_the_caret_needs() {
    let (mut world, mut interface, _) = typing_in(&"wide words ".repeat(5), Field::default());

    let mut caret_after = |stroke: Stroke| {
        interface.types(&mut world, stroke);
        interface.lays_out(&mut world, SIZE, &|_| None);

        interface.writes_at().expect("a caret").caret.at[0]
    };

    let [end, one_back, start, one_on] = [Toward::End, Toward::Left, Toward::Start, Toward::Right]
        .map(|toward| caret_after(goes(toward)));

    assert!((1058.0 - end).abs() < 1.0, "{end}");
    assert!(one_back < end, "{one_back}");
    assert_eq!(start, 860.0);
    assert!(one_on > start);
}

#[test]
fn nothing_that_is_typed_stops_the_game() {
    let odd = [
        "",
        "\0",
        "\u{202e}",
        "\u{200d}",
        "\u{301}",
        "\r\n",
        "\u{2029}",
        "🇵",
        "👨\u{200d}",
        "שלום",
        "ffi",
        "\u{feff}",
        "𝔘",
        "กำ",
        "한",
    ];
    let (mut world, mut interface, of) = typing_in("", Field::default());
    let mut dice = 7_usize;

    for _ in 0..3000 {
        dice = dice.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1) >> 1;

        let says = odd[dice % odd.len()].to_owned();
        let far = dice / 64 % 12;
        let toward = [
            Toward::Left,
            Toward::Right,
            Toward::WordLeft,
            Toward::WordRight,
            Toward::Start,
            Toward::End,
        ][far % 6];

        let stroke = match dice / 1024 % 10 {
            0 => Stroke::Writes(says),
            1 | 2 => Stroke::Composes {
                says,
                caret: Some([far, far / 2]),
            },
            3 => Stroke::Goes {
                toward,
                chooses: far > 6,
            },
            4 => Stroke::Takes(Taken::Back),
            5 => Stroke::Takes(Taken::WordAhead),
            6 => Stroke::Cuts,
            7 => Stroke::TakesBack {
                before: far,
                after: far / 3,
            },
            _ => says
                .chars()
                .next()
                .map_or(Stroke::ChoosesAll, Stroke::Letter),
        };

        interface.types(&mut world, stroke);

        if far == 3 {
            world.get_mut::<Words>(of).expect("words").says = "กำ\nที่".to_owned();
        }

        if far == 4 {
            interface.lays_out(&mut world, SIZE, &|_| None);
            interface.draws(&ink);
        }

        assert!(said(&world, of).chars().count() <= 64);
    }

    assert_eq!(interface.typed_in(), Some(of));
}

#[test]
fn what_is_typed_goes_where_the_caret_is_and_can_be_given_up() {
    let (mut world, _, [first, ..]) = with_a_menu();
    let mut interface = Interface::default();

    world.entity_mut(first).insert((
        Field {
            most: 5,
            ..Field::default()
        },
        Words {
            says: "żab".to_owned(),
            ..Words::default()
        },
    ));
    interface.lays_out(&mut world, SIZE, &|_| None);
    interface.moves(&mut world, Way::Down);

    let says = |world: &World| world.get::<Words>(first).expect("words").says.clone();

    assert_eq!(interface.chooses(&mut world), None);
    assert_eq!(interface.typed_in(), Some(first));

    for stroke in [
        Stroke::Letter('a'),
        goes(Toward::Start),
        goes(Toward::Right),
        Stroke::Letter('ó'),
        Stroke::Letter('x'),
        Stroke::Takes(Taken::Ahead),
        Stroke::Takes(Taken::Back),
        Stroke::Letter('ł'),
    ] {
        assert_eq!(interface.types(&mut world, stroke), None);
    }

    assert_eq!(says(&world), "żłba");
    assert_eq!(interface.types(&mut world, Stroke::Done), Some(first));
    assert_eq!(interface.typed_in(), None);

    interface.presses(&mut world, [864.0, 480.0], false);
    interface.types(&mut world, Stroke::Letter('A'));

    assert_eq!(says(&world), "Ażłba");

    interface.types(&mut world, Stroke::GivesUp);

    assert_eq!(says(&world), "żłba");
    assert_eq!(interface.typed_in(), None);
}

#[test]
fn a_field_that_lies_in_the_room_taken_is_lifted_above_it_while_it_is_typed_in() {
    let mut world = World::new();
    let mut interface = Interface::default();

    let panel = world
        .spawn(Panel {
            stands: "bottom".to_owned(),
            ..Panel::default()
        })
        .id();
    let field = button(&mut world, panel, 1);

    world.entity_mut(field).insert(Field::default());
    interface.lays_out(&mut world, SIZE, &|_| None);

    let before = interface.is_laid_in(field).expect("a field");

    interface.makes_room_below(300.0);
    interface.lays_out(&mut world, SIZE, &|_| None);

    assert_eq!(interface.is_laid_in(field), Some(before));

    interface.moves(&mut world, Way::Down);
    interface.chooses(&mut world);
    interface.lays_out(&mut world, SIZE, &|_| None);

    let lifted = interface.is_laid_in(field).expect("a field");

    assert_eq!(interface.typed_in(), Some(field));
    assert!(lifted.at[1] + lifted.size[1] <= 1080.0 - 300.0 - 16.0 + 0.01);
    assert!(lifted.at[1] >= 0.0);
    assert_eq!(lifted.size, before.size);

    interface.makes_room_below(0.0);
    interface.lays_out(&mut world, SIZE, &|_| None);

    assert_eq!(interface.is_laid_in(field), Some(before));
}

#[test]
fn a_long_text_is_shown_where_it_is_typed_and_a_secret_not_at_all() {
    let (mut world, _, [first, ..]) = with_a_menu();
    let mut interface = Interface::default();

    world.entity_mut(first).insert((
        Field {
            is_secret: true,
            ..Field::default()
        },
        Words {
            says: "iiiiiiiiii iiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiii iiiiiiiii".to_owned(),
            ..Words::default()
        },
    ));
    interface.lays_out(&mut world, SIZE, &|_| None);

    let field = interface.buttons[0].rect;

    interface.presses(&mut world, [field.at[0] + 1.0, field.middle()[1]], false);
    interface.types(&mut world, goes(Toward::End));

    let edges = |interface: &mut Interface| {
        interface.draws(&ink);

        let across = interface.drawn().corners.iter().map(|corner| corner.at[0]);

        (
            across.clone().fold(f32::MAX, f32::min),
            across.fold(0.0, f32::max),
        )
    };
    let (left, right) = edges(&mut interface);

    assert!(left >= field.at[0] && right <= field.at[0] + field.size[0] + 1.0);
    assert!(
        interface.laid.shown[interface.buttons[0].block]
            .words
            .as_ref()
            .is_some_and(|words| words.says.chars().all(|letter| letter == '•'))
    );
}

fn labelled(world: &mut World, x: f64, label: Label) -> Entity {
    world
        .spawn((
            Panel {
                wide: Some(100.0),
                high: Some(40.0),
                apart: 10.0,
                opacity: 1.0,
                ..Panel::default()
            },
            label,
            Button::default(),
            Id::new(&format!("at-{x}")).expect("an id"),
            Standing {
                at: [x, 0.0, 0.0].into(),
                ..Standing::default()
            },
        ))
        .id()
}

#[test]
fn a_label_shrinks_as_it_goes_farther_and_no_smaller_than_it_says() {
    let mut world = World::new();
    let mut interface = Interface::default();
    let shrinks = Label {
        shrinks_from: Some(10.0),
        smallest: 0.25,
        ..Label::default()
    };

    for x in [5.0, 20.0, 90.0] {
        labelled(&mut world, x, shrinks.clone());
    }

    interface.lays_out(&mut world, SIZE, &|[x, ..]| {
        Some(seen(Some([500.0, 500.0]), x as f32))
    });

    let wide: Vec<f32> = interface
        .buttons
        .iter()
        .map(|button| button.rect.size[0])
        .collect();

    assert_eq!(wide, [25.0, 50.0, 100.0]);
}

#[test]
fn a_label_held_on_screen_points_at_what_is_out_of_sight_and_is_hidden_by_nothing() {
    let mut world = World::new();
    let mut interface = Interface::default();
    let stays = Label {
        stays_on_screen: true,
        ..Label::default()
    };

    for x in [1.0, 2.0, 3.0] {
        labelled(&mut world, x, stays.clone());
    }

    interface.lays_out(&mut world, SIZE, &|[x, ..]| {
        Some(match x {
            1.0 => seen(Some([500.0, 500.0]), 4.0),
            2.0 => seen(Some([960.0, -900.0]), 3.0),
            _ => seen(None, -2.0),
        })
    });

    let at: Vec<_> = interface
        .buttons
        .iter()
        .map(|button| button.rect.middle())
        .collect();
    let held: Vec<_> = interface
        .laid
        .tops
        .iter()
        .map(|top| (top.ahead, top.held_toward))
        .collect();

    assert_eq!(at, [[500.0, 500.0], [960.0, 30.0], [1860.0, 540.0]]);
    assert_eq!(
        held,
        [
            (Some(4.0), None),
            (None, Some([0.0, -1.0])),
            (None, Some([1.0, 0.0])),
        ]
    );
}

#[test]
fn a_button_that_must_be_seen_is_none_while_it_is_hidden() {
    let mut world = World::new();
    let mut interface = Interface::default();
    let eye = |[x, ..]: [f64; 3]| Some(seen(Some([x as f32 * 300.0, 500.0]), 4.0));

    let must = labelled(
        &mut world,
        1.0,
        Label {
            must_be_seen: true,
            ..Label::default()
        },
    );
    let need_not = labelled(&mut world, 2.0, Label::default());
    let mut found = |interface: &mut Interface| {
        interface.lays_out(&mut world, SIZE, &eye);

        [300.0, 600.0].map(|x| interface.points_at(Some([x, 500.0])))
    };

    assert_eq!(found(&mut interface), [Some(must), Some(need_not)]);

    let both = ["at-1", "at-2"].map(|id| Id::new(id).expect("an id"));

    interface.knows_what_is_unseen(&both.into());

    assert_eq!(found(&mut interface), [None, Some(need_not)]);

    let [sight] = interface.sights()[..] else {
        panic!("one that must be seen");
    };

    assert_eq!((sight.of, sight.ahead), (must, 4.0));
    assert_eq!(sight.rect.size, [100.0, 40.0]);

    interface.knows_what_is_unseen(&BTreeSet::new());

    assert_eq!(found(&mut interface), [Some(must), Some(need_not)]);
}

fn with_a_text_to_read(takes_the_keys: bool) -> (World, Interface, Entity, Entity) {
    let mut world = World::new();

    let page = world.spawn(Panel::default()).id();
    let list = world
        .spawn((
            Panel {
                high: Some(200.0),
                wide: Some(200.0),
                ..Panel::default()
            },
            Scrolls {
                takes_the_keys,
                ..Scrolls::default()
            },
            ChildOf(page),
        ))
        .id();

    world.spawn((
        Panel {
            high: Some(350.0),
            ..Panel::default()
        },
        ChildOf(list),
    ));

    (world, Interface::default(), page, list)
}

#[test]
fn a_list_without_buttons_is_gone_through_and_left_at_its_ends() {
    let (mut world, mut interface, page, list) = with_a_text_to_read(false);

    let below = button(&mut world, page, 9);
    let mut went = Vec::new();

    for way in [
        Way::Down,
        Way::Up,
        Way::Down,
        Way::Down,
        Way::Down,
        Way::Up,
        Way::Up,
    ] {
        interface.lays_out(&mut world, SIZE, &|_| None);
        interface.moves(&mut world, way);

        let at = world.get::<Scrolls>(list).expect("a list").at;

        went.push((interface.over() == Some(below), at));
    }

    assert_eq!(
        went,
        [
            (true, 0.0),
            (false, 0.0),
            (false, 90.0),
            (false, 150.0),
            (true, 150.0),
            (false, 150.0),
            (false, 60.0),
        ]
    );
    assert_eq!(interface.chooses(&mut world), None);
}

#[test]
fn a_list_alone_takes_the_keys_only_where_it_says_so() {
    for takes_the_keys in [false, true] {
        let (mut world, mut interface, _, list) = with_a_text_to_read(takes_the_keys);

        interface.lays_out(&mut world, SIZE, &|_| None);

        assert_eq!(interface.takes_the_keys(), takes_the_keys);

        interface.moves(&mut world, Way::Down);

        assert_eq!(world.get::<Scrolls>(list).expect("a list").at, 90.0);
        assert_eq!(interface.over(), Some(list));

        interface.draws(&ink);

        assert!(!interface.drawn().indices.is_empty());
    }
}

#[test]
fn what_lies_under_a_point_is_told_the_innermost_first_and_what_nobody_sees_is_not() {
    let mut world = World::new();
    let mut interface = Interface::default();

    let unseen = world
        .spawn(Panel {
            fills: true,
            ..Panel::default()
        })
        .id();
    let window = world
        .spawn((
            Panel {
                wide: Some(400.0),
                high: Some(200.0),
                opacity: 0.5,
                ..Panel::default()
            },
            ChildOf(unseen),
        ))
        .id();
    let row = world
        .spawn((
            Panel {
                high: Some(60.0),
                ..Panel::default()
            },
            ChildOf(window),
        ))
        .id();
    let chosen = button(&mut world, row, 1);

    interface.lays_out(&mut world, SIZE, &|_| None);

    let there = |at| -> Vec<Entity> { interface.lies_at(at).iter().map(|one| one.of).collect() };
    let [window_at, button_at] =
        [window, chosen].map(|of| interface.is_laid_in(of).expect("it is laid out"));

    assert_eq!(there(button_at.middle()), [chosen, row, window, unseen]);
    assert_eq!(
        there([window_at.at[0] + 390.0, window_at.at[1] + 190.0]),
        [window, unseen]
    );
    assert_eq!(there([1900.0, 1000.0]), []);
}

#[test]
fn what_a_list_has_cut_off_does_not_lie_there() {
    let (mut world, menu, buttons) = with_a_menu();
    let mut interface = Interface::default();

    world.entity_mut(menu).insert(Scrolls::default());
    world.get_mut::<Panel>(menu).expect("a menu").high = Some(60.0);
    interface.lays_out(&mut world, SIZE, &|_| None);

    let list = interface.is_laid_in(menu).expect("a list");
    let cut = interface.is_laid_in(buttons[1]).expect("a button");

    let below = [cut.at[0] + 5.0, list.at[1] + list.size[1] + 5.0];

    assert!((cut.size[1] - 10.0).abs() < 1e-3, "{cut:?}");
    assert_eq!(interface.lies_at(below), []);
}

#[test]
fn larger_words_take_more_room_and_what_is_around_them_gives_it() {
    let (mut world, menu, buttons) = with_a_menu();
    let mut interface = Interface::default();

    let long = world
        .spawn((
            Panel {
                rank: 9,
                wide: Some(200.0),
                high: Some(40.0),
                ..Panel::default()
            },
            Words {
                says: "Incomprehensibilities of every kind".to_owned(),
                ..Words::default()
            },
            ChildOf(menu),
        ))
        .id();

    let mut laid = |times: f32| {
        interface.writes_larger(times);
        interface.lays_out(&mut world, SIZE, &|_| None);

        [menu, buttons[0], long].map(|of| interface.is_laid_in(of).expect("it is laid out"))
    };

    let as_authored = laid(1.0);
    let larger = laid(2.0);
    let back = laid(1.0);

    assert_eq!(as_authored, back);
    assert_eq!(as_authored[1].size, [200.0, 40.0]);
    assert_eq!(as_authored[2].size, [200.0, 40.0]);
    assert!(larger[1].size[1] > 45.0, "{larger:?}");
    assert!(larger[2].size[0] > 300.0, "{larger:?}");
    assert!(larger[2].size[1] > 90.0, "{larger:?}");
    assert!(larger[0].size[1] > as_authored[0].size[1] + 50.0);
    assert!(larger[0].at[1] < as_authored[0].at[1]);
}

#[test]
fn buttons_that_share_a_row_part_it_by_what_their_larger_words_need_and_evenly_otherwise() {
    let mut world = World::new();
    let mut interface = Interface::default();

    let row = world
        .spawn(Panel {
            wide: Some(600.0),
            high: Some(60.0),
            holds: "across".to_owned(),
            ..Panel::default()
        })
        .id();
    let [short, long] = ["On", "Incomprehensibly"].map(|says| {
        world
            .spawn((
                Panel {
                    fills: true,
                    ..Panel::default()
                },
                Words {
                    says: says.to_owned(),
                    size: 26.0,
                    ..Words::default()
                },
                Button::default(),
                ChildOf(row),
            ))
            .id()
    });

    let mut wide_at = |times: f32| {
        interface.writes_larger(times);
        interface.lays_out(&mut world, SIZE, &|_| None);

        [short, long].map(|of| interface.is_laid_in(of).expect("it is laid out").size[0])
    };

    let as_authored = wide_at(1.0);
    let larger = wide_at(2.0);

    assert_eq!(as_authored, [300.0, 300.0]);
    assert!(larger[1] > 400.0, "{larger:?}");
    assert!((larger[0] + larger[1] - 600.0).abs() < 0.01, "{larger:?}");
}

#[test]
fn a_box_one_types_in_and_its_caret_are_as_large_as_its_words() {
    let mut world = World::new();
    let mut interface = Interface::default();
    let field = world
        .spawn((
            Panel::default(),
            Words::default(),
            Button::default(),
            Field::default(),
        ))
        .id();

    let mut typed = |times: f32| {
        interface.writes_larger(times);
        interface.lays_out(&mut world, SIZE, &|_| None);

        let at = interface.is_laid_in(field).expect("a field");

        interface.presses(&mut world, at.middle(), false);
        interface.lays_out(&mut world, SIZE, &|_| None);

        (
            at.size,
            interface.writes_at().expect("a caret").caret.size[1],
        )
    };

    let (plain, caret) = typed(1.0);
    let (larger, higher) = typed(1.5);

    assert!((larger[0] - plain[0] * 1.5).abs() < 1e-3);
    assert!((higher - caret * 1.5).abs() < 1e-3);
}

const LIT: [f32; 3] = [1.0, 0.5, 0.25];
const GROUND: [f32; 3] = [0.25; 3];
const OUT_OF_RANGE: [(f32, f32); 3] = [(1.5, 1.0), (-0.5, 0.0), (f32::NAN, 0.0)];

fn area_where(drawn: &Drawn, counts: impl Fn(usize) -> bool) -> f32 {
    drawn
        .indices
        .as_chunks::<3>()
        .0
        .iter()
        .enumerate()
        .filter(|(index, _)| counts(3 * index))
        .map(|(_, three)| {
            let [one, two, three] = three.map(|index| drawn.corners[index as usize].at);

            ((two[0] - one[0]) * (three[1] - one[1]) - (three[0] - one[0]) * (two[1] - one[1]))
                .abs()
                / 2.0
        })
        .sum()
}

fn area_of_colour(drawn: &Drawn, colour: [f32; 3]) -> f32 {
    let colour = ink(colour, 1.0);

    area_where(drawn, |index| {
        drawn.corners[drawn.indices[index] as usize].colour == colour
    })
}

fn bar_drawn(bar: Bar) -> (Drawn, super::Rect) {
    let mut world = World::new();
    let mut interface = Interface::default();

    let of = world
        .spawn(Bar {
            colour: LIT,
            ground: GROUND,
            ..bar
        })
        .id();

    interface.lays_out(&mut world, SIZE, &|_| None);
    interface.draws(&ink);

    let laid = interface.is_laid_in(of).expect("a bar");

    (interface.drawn().clone(), laid)
}

#[test]
fn a_bar_alone_is_as_large_as_a_plain_one_and_lit_as_far_as_its_share() {
    for (way, size, lit_side) in [
        ("across", [200.0, 12.0], [100.0, 12.0]),
        ("down", [12.0, 200.0], [12.0, 100.0]),
        ("up", [12.0, 200.0], [12.0, 100.0]),
    ] {
        let laid_as = |share| {
            bar_drawn(Bar {
                share,
                way: way.to_owned(),
                ..Bar::default()
            })
        };

        let (none, laid) = laid_as(0.0);
        let (half, _) = laid_as(0.5);
        let (whole, _) = laid_as(1.0);

        assert_eq!(laid.size, size);
        assert_eq!(area_of_colour(&none, GROUND), size[0] * size[1]);
        assert_eq!(area_of_colour(&none, LIT), 0.0);
        assert_eq!(area_of_colour(&half, LIT), lit_side[0] * lit_side[1]);
        assert_eq!(area_of_colour(&whole, LIT), size[0] * size[1]);

        for (beyond, held_to) in OUT_OF_RANGE {
            assert_eq!(laid_as(beyond).0, laid_as(held_to).0, "{way} {beyond}");
        }
    }

    let (half_up, laid) = bar_drawn(Bar {
        share: 0.5,
        way: "up".to_owned(),
        ..Bar::default()
    });
    let lowest_lit = half_up
        .corners
        .iter()
        .filter(|corner| corner.colour == ink(LIT, 1.0))
        .map(|corner| corner.at[1])
        .fold(f32::MAX, f32::min);

    assert_eq!(lowest_lit, laid.at[1] + 100.0);
}

#[test]
fn a_ring_is_lit_around_from_the_top_as_far_as_its_share() {
    let ring = |share| {
        bar_drawn(Bar {
            share,
            way: "around".to_owned(),
            thick: 16.0,
            ..Bar::default()
        })
    };

    let (none, laid) = ring(0.0);
    let (half, _) = ring(0.5);
    let (whole, _) = ring(1.0);

    let band_and_its_soft_edges = std::f32::consts::PI * (32.5_f32.powi(2) - 15.5_f32.powi(2));
    let ground = area_where(&none, |_| true);
    let lit_half = area_of_colour(&half, LIT);
    let middle = laid.middle();

    assert_eq!(laid.size, [64.0, 64.0]);
    assert!(
        (ground - band_and_its_soft_edges).abs() < band_and_its_soft_edges * 0.01,
        "{ground} {band_and_its_soft_edges}"
    );
    assert_eq!(area_of_colour(&none, LIT), 0.0);
    assert!(lit_half > 0.0);
    assert!(
        half.corners
            .iter()
            .filter(|corner| corner.colour == ink(LIT, 1.0))
            .all(|corner| corner.at[0] >= middle[0] - 1e-3),
        "half of a ring is lit on the right"
    );
    assert_eq!(
        whole.corners.len(),
        2 * none.corners.len(),
        "a whole ring is lit all the way round"
    );

    for (beyond, held_to) in OUT_OF_RANGE {
        assert_eq!(ring(beyond).0, ring(held_to).0, "{beyond}");
    }
}

fn picture_drawn(picture: Picture) -> Drawn {
    let mut world = World::new();
    let mut interface = Interface::default();

    world.spawn((
        Panel {
            wide: Some(100.0),
            high: Some(100.0),
            ..Panel::default()
        },
        Picture {
            file: "cooling.png".to_owned(),
            colour: LIT,
            ..picture
        },
    ));

    interface.lays_out(&mut world, SIZE, &|_| None);
    interface.give_picture("cooling.png", [50, 50]);
    interface.lays_out(&mut world, SIZE, &|_| None);
    interface.draws(&ink);

    interface.drawn().clone()
}

fn area_of_the_picture(drawn: &Drawn) -> f32 {
    let of_the_picture = |index: usize| {
        drawn.runs.iter().any(|run| {
            matches!(run.from, Source::Picture(_))
                && (run.first_index..run.first_index + run.indices).contains(&(index as u32))
        })
    };

    area_where(drawn, of_the_picture)
}

#[test]
fn a_picture_is_cut_to_its_share_across_down_up_and_around_and_tinted_by_its_colour() {
    for way in ["across", "down", "up", "around"] {
        let cut_to = |share| {
            picture_drawn(Picture {
                share,
                way: way.to_owned(),
                ..Picture::default()
            })
        };

        let none = cut_to(0.0);
        let half = cut_to(0.5);
        let whole = cut_to(1.0);

        let half_covered = area_of_the_picture(&half);

        assert_eq!(area_of_the_picture(&none), 0.0, "{way}");
        assert!((half_covered - 5000.0).abs() < 1e-2, "{way} {half_covered}");
        assert_eq!(area_of_the_picture(&whole), 10000.0, "{way}");
        assert!(
            half.corners
                .iter()
                .chain(&whole.corners)
                .all(|corner| corner.colour == ink(LIT, 1.0)),
            "{way}"
        );

        for (beyond, held_to) in OUT_OF_RANGE {
            assert_eq!(cut_to(beyond), cut_to(held_to), "{way} {beyond}");
        }
    }

    let quarter_around = picture_drawn(Picture {
        share: 0.25,
        way: "around".to_owned(),
        ..Picture::default()
    });
    let shown_of_it = |axis: usize| {
        quarter_around
            .corners
            .iter()
            .map(|corner| corner.within[axis])
            .fold([f32::MAX, f32::MIN], |[least, most], at| {
                [least.min(at), most.max(at)]
            })
    };

    assert_eq!(shown_of_it(0), [0.5, 1.0]);
    assert_eq!(shown_of_it(1), [0.0, 0.5]);
}

#[test]
fn what_a_part_follows_is_shown_in_place_of_its_share_and_never_written_into_it() {
    let mut world = World::new();
    let mut interface = Interface::default();

    let bar = world
        .spawn(Bar {
            share: 1.0,
            colour: LIT,
            ..Bar::default()
        })
        .id();

    let lit = |world: &mut World, interface: &mut Interface| {
        interface.lays_out(world, SIZE, &|_| None);
        interface.draws(&ink);

        area_of_colour(interface.drawn(), LIT)
    };

    let authored = lit(&mut world, &mut interface);

    interface.follows([(bar, shown(0.25, None))].into());

    let followed = lit(&mut world, &mut interface);

    interface.follows([(bar, shown(4.0, None))].into());

    let beyond = lit(&mut world, &mut interface);

    assert_eq!(authored, 200.0 * 12.0);
    assert_eq!(followed, 50.0 * 12.0);
    assert_eq!(beyond, authored);
    assert_eq!(world.get::<Bar>(bar).map(|bar| bar.share), Some(1.0));
}

fn shown(share: f32, says: Option<&str>) -> Followed {
    Followed {
        share,
        says: says.map(str::to_owned),
        given: None,
    }
}

#[test]
fn followed_words_say_what_they_are_given_in_place_of_what_is_written() {
    let mut world = World::new();
    let mut interface = Interface::default();

    let words = world
        .spawn(Words {
            says: "0".to_owned(),
            ..Words::default()
        })
        .id();

    let wide = |world: &mut World, interface: &mut Interface| {
        interface.lays_out(world, SIZE, &|_| None);
        interface.is_laid_in(words).map(|rect| rect.size[0])
    };

    let authored = wide(&mut world, &mut interface);

    interface.follows([(words, shown(1.0, Some("1200 left")))].into());

    let followed = wide(&mut world, &mut interface);

    interface.follows([(words, shown(1.0, None))].into());

    let as_written = wide(&mut world, &mut interface);

    interface.follows([(words, shown(0.0, Some("")))].into());

    let nothing = wide(&mut world, &mut interface);

    assert!(
        followed > authored.map(|wide| wide * 4.0),
        "{authored:?} {followed:?}"
    );
    assert_eq!(as_written, authored);
    assert_eq!(nothing, Some(0.0));
    assert_eq!(
        world.get::<Words>(words).map(|words| words.says.as_str()),
        Some("0")
    );
}

fn an_eased_panel() -> (World, Entity, Entity) {
    let mut world = World::new();

    let panel = world
        .spawn(Panel {
            stands: "top-left".to_owned(),
            wide: Some(200.0),
            high: Some(100.0),
            within: 10.0,
            colour: LIT,
            opacity: 1.0,
            ..Panel::default()
        })
        .id();
    let button = world
        .spawn((
            Panel {
                wide: Some(50.0),
                high: Some(20.0),
                stands: "top-left".to_owned(),
                ..Panel::default()
            },
            Button::default(),
            ChildOf(panel),
        ))
        .id();

    (world, panel, button)
}

fn eased(opacity: f32, offset: [f32; 2], grows: f32) -> Eased {
    Eased {
        opacity,
        offset,
        grows,
    }
}

#[test]
fn an_eased_panel_is_faded_moved_and_grown_with_all_it_holds_and_never_written() {
    let (mut world, panel, button) = an_eased_panel();
    let mut interface = Interface::default();

    let written = world.get::<Panel>(panel).cloned();
    let laid = |world: &mut World, interface: &mut Interface| {
        interface.lays_out(world, SIZE, &|_| None);
        interface.draws(&ink);

        let opacity = interface.drawn().corners[0].colour[3];

        [panel, button]
            .map(|of| interface.is_laid_in(of).expect("laid"))
            .map(|rect| (rect.at, rect.size, opacity))
    };

    let authored = laid(&mut world, &mut interface);

    interface.eases([(panel, eased(0.5, [100.0, 50.0], 2.0))].into());

    let grown_about_its_middle_and_moved_by_half_of_it = laid(&mut world, &mut interface);

    interface.eases([(button, eased(1.0, [-5.0, 0.0], 1.0))].into());

    let moved_alone = laid(&mut world, &mut interface);

    assert_eq!(authored[0], ([0.0, 0.0], [200.0, 100.0], 1.0));
    assert_eq!(authored[1].0, [10.0, 10.0]);
    assert_eq!(
        grown_about_its_middle_and_moved_by_half_of_it,
        authored.map(|(at, size, _)| (at.map(|at| at * 2.0), size.map(|size| size * 2.0), 0.5))
    );
    assert_eq!(moved_alone[0], authored[0]);
    assert_eq!(moved_alone[1].0, [5.0, 10.0]);
    assert_eq!(interface.points_at(Some([7.0, 12.0])), Some(button));
    assert_eq!(world.get::<Panel>(panel).cloned(), written);
}

#[test]
fn what_is_faded_out_or_grown_to_nothing_is_no_button_and_is_not_drawn() {
    for gone in [eased(0.0, [0.0; 2], 1.0), eased(1.0, [0.0; 2], 0.0)] {
        let (mut world, panel, button) = an_eased_panel();
        let mut interface = Interface::default();

        interface.eases([(panel, gone)].into());
        interface.lays_out(&mut world, SIZE, &|_| None);
        interface.draws(&ink);

        assert!(!interface.takes_the_keys(), "{gone:?}");
        assert_eq!(interface.points_at(Some([15.0, 15.0])), None, "{gone:?}");
        assert!(
            interface
                .drawn()
                .corners
                .iter()
                .all(|corner| corner.colour[3] == 0.0),
            "{gone:?}"
        );
        assert!(interface.is_laid_in(button).is_some());
    }
}

#[test]
fn a_panel_grows_in_the_steps_a_label_shrinks_in_and_no_farther_than_eight_times() {
    let (mut world, panel, _) = an_eased_panel();
    let mut interface = Interface::default();

    let mut wide_at = |grows: f32| {
        interface.eases([(panel, eased(1.0, [0.0; 2], grows))].into());
        interface.lays_out(&mut world, SIZE, &|_| None);
        interface.is_laid_in(panel).expect("laid").size[0]
    };

    let a_step: f32 = 2.0_f32.powf(1.0 / 24.0);

    assert_eq!(wide_at(1.01), 200.0);
    assert!((wide_at(a_step * 0.999) - 200.0 * a_step).abs() < 1e-3);
    assert_eq!(wide_at(100.0), 1600.0);
    assert_eq!(wide_at(f32::NAN), wide_at(0.0));
}

fn from_the_door() -> Eyepiece {
    Eyepiece {
        of: "door".to_owned(),
        ..Eyepiece::default()
    }
}

#[test]
fn a_panel_with_an_eye_is_filled_by_what_is_seen_and_worn_as_a_picture_is() {
    let mut world = World::new();
    let mut interface = Interface::default();

    let panel = Panel {
        wide: Some(400.0),
        high: Some(100.0),
        within: 10.0,
        ..Panel::default()
    };
    let half_of_it = Picture {
        colour: LIT,
        opacity: 0.5,
        share: 0.5,
        ..Picture::default()
    };

    let plain = world.spawn((panel.clone(), from_the_door())).id();
    let tinted = world.spawn((panel, from_the_door(), half_of_it)).id();

    interface.lays_out(&mut world, SIZE, &|_| None);
    interface.draws(&ink);

    let eyes = interface.eyes();
    let drawn = interface.drawn();
    let run_of = |panel: Entity| {
        drawn
            .runs
            .iter()
            .find(|run| run.from == Source::Eye(panel))
            .copied()
            .expect("a run")
    };

    let area_of = |panel: Entity| {
        let run = run_of(panel);

        area_where(drawn, |index| {
            (run.first_index..run.first_index + run.indices).contains(&(index as u32))
        })
    };
    let colour_of = |panel: Entity| {
        let first = drawn.indices[run_of(panel).first_index as usize];

        drawn.corners[first as usize].colour
    };

    assert_eq!(eyes.len(), 2);
    assert!(eyes.iter().all(|laid| laid.size == [380.0, 80.0]));
    assert_eq!(area_of(plain), 380.0 * 80.0);
    assert_eq!(area_of(tinted), 190.0 * 80.0);
    assert_eq!(colour_of(plain), [1.0; 4]);
    assert_eq!(colour_of(tinted), ink(LIT, 0.5));
    assert!(interface.pictures_lacking().is_empty());
}

#[test]
fn an_eye_is_open_only_where_something_of_it_is_seen() {
    let is_open = |panel: Panel, opacity: f32, of: &str| {
        let mut world = World::new();
        let mut interface = Interface::default();

        world.spawn((
            panel,
            Picture {
                opacity,
                ..Picture::default()
            },
            Eyepiece {
                of: of.to_owned(),
                ..Eyepiece::default()
            },
        ));
        interface.lays_out(&mut world, SIZE, &|_| None);

        !interface.eyes().is_empty()
    };
    let hidden = Panel {
        shown: false,
        ..Panel::default()
    };
    let closed = Panel {
        high: Some(0.0),
        ..Panel::default()
    };

    assert!(is_open(Panel::default(), 1.0, "door"));
    assert!(!is_open(Panel::default(), 0.0, "door"));
    assert!(!is_open(Panel::default(), 1.0, ""));
    assert!(!is_open(hidden, 1.0, "door"));
    assert!(!is_open(closed, 1.0, "door"));
}

#[test]
fn an_eye_scrolled_out_of_its_list_is_closed_and_a_mirror_turns_over_what_it_sees() {
    let mut world = World::new();
    let mut interface = Interface::default();

    let list = world
        .spawn((
            Panel {
                wide: Some(200.0),
                high: Some(100.0),
                ..Panel::default()
            },
            Scrolls::default(),
        ))
        .id();
    let [first, _] = [0, 1].map(|rank| {
        world
            .spawn((
                Panel {
                    rank,
                    high: Some(150.0),
                    ..Panel::default()
                },
                Eyepiece {
                    flips: true,
                    ..from_the_door()
                },
                ChildOf(list),
            ))
            .id()
    });

    interface.lays_out(&mut world, SIZE, &|_| None);
    interface.draws(&ink);

    let open: Vec<Entity> = interface.eyes().iter().map(|laid| laid.shown_by).collect();
    let across: Vec<f32> = interface.drawn().corners[..2]
        .iter()
        .map(|corner| corner.within[0])
        .collect();

    assert_eq!(open, [first]);
    assert_eq!(across, [1.0, 0.0]);
}
