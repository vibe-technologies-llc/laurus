use bevy_ecs::world::World;
use laurus_scene::{Known, Registry, Scene};

use super::{SIZE, with_a_menu};
use crate::{
    interface::{Interface, is_of_the_interface, is_shown_by_itself},
    parts::{Choice, Panel, Pointer, Style, Wears},
};

const WORN: &str = r#"laurus = "scene"
version = 1

[entities.of-gold]
style = {}
pointer = { file = "gold.png", high = 48.0 }

[entities.hand]
wears.style = "of-gold"
pointer.across = 0.5
"#;

fn drawn_by(file: &str) -> Pointer {
    Pointer {
        file: file.to_owned(),
        ..Pointer::default()
    }
}

fn file_at(world: &mut World, interface: &Interface, at: Option<[f32; 2]>) -> Option<String> {
    interface.points_with(world, at).map(|pointer| pointer.file)
}

#[test]
fn the_innermost_panel_under_the_pointer_says_what_it_is_drawn_by_and_elsewhere_the_whole_game() {
    let (mut world, menu, [first, second, _]) = with_a_menu();
    let mut interface = Interface::default();

    world.entity_mut(menu).insert(drawn_by("hand.png"));
    world.entity_mut(first).insert(drawn_by("grip.png"));

    interface.lays_out(&mut world, SIZE, &|_| None);

    let [over_first, over_second] =
        [first, second].map(|of| Some(interface.is_laid_in(of).expect("a panel").middle()));

    let file = |world: &mut World, at| file_at(world, &interface, at);

    assert_eq!(file(&mut world, over_first).as_deref(), Some("grip.png"));
    assert_eq!(file(&mut world, over_second).as_deref(), Some("hand.png"));
    assert_eq!(file(&mut world, Some([1.0, 1.0])), None);
    assert_eq!(file(&mut world, None), None);

    world.spawn(drawn_by("arrow.png"));

    assert_eq!(file(&mut world, over_second).as_deref(), Some("hand.png"));

    for elsewhere in [Some([1.0, 1.0]), None] {
        assert_eq!(file(&mut world, elsewhere).as_deref(), Some("arrow.png"));
    }
}

#[test]
fn a_panel_that_is_not_shown_and_a_picture_that_is_not_said_draw_no_pointer() {
    let (mut world, menu, [first, ..]) = with_a_menu();
    let mut interface = Interface::default();

    world.entity_mut(first).insert(drawn_by("grip.png"));

    interface.lays_out(&mut world, SIZE, &|_| None);

    let over: Option<[f32; 2]> = interface.is_laid_in(first).map(|rect| rect.middle());

    assert!(file_at(&mut world, &interface, over).is_some());

    world.get_mut::<Pointer>(first).expect("a pointer").file = String::new();

    assert_eq!(file_at(&mut world, &interface, over), None);

    world.entity_mut(first).insert(drawn_by("grip.png"));
    world.get_mut::<Panel>(menu).expect("a panel").shown = false;
    interface.lays_out(&mut world, SIZE, &|_| None);

    assert_eq!(file_at(&mut world, &interface, over), None);
}

#[test]
fn a_pointer_wears_a_style_and_the_style_itself_draws_none() {
    let registry = Registry::default()
        .with::<Pointer>()
        .with::<Style>()
        .with::<Wears>();

    let mut world = World::new();

    world.init_resource::<Known>();
    Scene::read(WORN, &registry)
        .and_then(|scene| scene.spawned(&mut world, &registry))
        .expect("a scene");

    let worn = Interface::default()
        .points_with(&mut world, None)
        .expect("a pointer");

    assert_eq!(worn.file, "gold.png");
    assert_eq!([worn.high, worn.across], [48.0, 0.5]);
}

#[test]
fn a_choice_and_a_pointer_are_of_the_interface_though_no_panel_is_beside_them() {
    let mut world = World::new();

    let choice = world.spawn(Choice::default()).id();
    let pointer = world.spawn(Pointer::default()).id();
    let style = world.spawn((Pointer::default(), Style::default())).id();
    let nothing = world.spawn_empty().id();

    let is_of_it = |of| is_of_the_interface(world.entity(of));

    assert!(is_of_it(choice) && is_of_it(pointer));
    assert!(!is_of_it(style) && !is_of_it(nothing));
    assert!(!is_shown_by_itself(world.entity(choice)));
}
