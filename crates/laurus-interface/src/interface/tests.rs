use bevy_ecs::{entity::Entity, hierarchy::ChildOf, world::World};
use laurus_scene::Standing;

use super::{Interface, Seen, Stroke, Way};
use crate::parts::{Button, Field, Label, Panel, Scrolls, Slider, Tick, Words};

const SIZE: [u32; 2] = [1920, 1080];

fn ink(colour: [f32; 3], opacity: f32) -> [u8; 4] {
    let [red, green, blue] = colour.map(|part| (part * opacity * 255.0) as u8);

    [red, green, blue, (opacity * 255.0) as u8]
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

    assert!(!interface.has_buttons());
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
        (x > 0.0).then_some(Seen {
            at: [x as f32 * 100.0, 500.0],
            metres_ahead: x as f32,
        })
    });
    interface.draws(&ink);

    let drawn = interface.drawn();
    let ahead: Vec<_> = drawn.runs.iter().map(|run| run.ahead).collect();

    assert_eq!(ahead, [Some(9.0), Some(2.0)]);
    assert_eq!(drawn.corners[0].at, [850.0, 460.0]);
    assert_eq!(drawn.corners[3].at, [950.0, 500.0]);
    assert_eq!(drawn.corners[0].colour[3], 127);
    assert_eq!(drawn.corners[4].colour[3], 255);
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

    assert_eq!(interface.presses(&mut world, [960.0, 480.0]), Some(first));
    assert_eq!(at(&world), 0.5);
    assert_eq!(interface.drags(&mut world, [5000.0, 0.0]), Some(first));
    assert_eq!(interface.drags(&mut world, [6000.0, 0.0]), None);
    assert_eq!(at(&world), 1.0);

    interface.lets_go();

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
        Stroke::Start,
        Stroke::Right,
        Stroke::Letter('ó'),
        Stroke::Letter('x'),
        Stroke::TakesAhead,
        Stroke::TakesBack,
        Stroke::Letter('ł'),
    ] {
        assert_eq!(interface.types(&mut world, stroke), None);
    }

    assert_eq!(says(&world), "żłba");
    assert_eq!(interface.types(&mut world, Stroke::Done), Some(first));
    assert_eq!(interface.typed_in(), None);

    interface.presses(&mut world, [864.0, 480.0]);
    interface.types(&mut world, Stroke::Letter('A'));

    assert_eq!(says(&world), "Ażłba");

    interface.types(&mut world, Stroke::GivesUp);

    assert_eq!(says(&world), "żłba");
    assert_eq!(interface.typed_in(), None);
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

    interface.presses(&mut world, [field.at[0] + 1.0, field.middle()[1]]);
    interface.types(&mut world, Stroke::End);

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
