use egui::{Event, Key, Modifiers};
use glam::{DVec3, Vec3};
use laurus_render::{Exposure, Grading, Lens, Shutter, View};

use super::{NONE_IS_KEPT, Places};
use crate::{
    bench::{Ask, Bench},
    graphing::tests::Scratch,
    memory::{Memory, Standpoint},
    panels::viewport::Viewport,
    popup::tests::{SCENE, Screen, a_bench},
    shortcuts::shortcuts,
    views::Facing,
};

fn somewhere(x: f64) -> Standpoint {
    Standpoint {
        at: DVec3::new(x, 2.0, 3.0),
        toward: Vec3::NEG_Z,
        from: Facing::Freely,
        high: None,
        metres: 8.0,
    }
}

fn names(memory: &Memory, bench: &Bench) -> Vec<String> {
    let scene = bench.document.as_ref().expect("a scene").path();

    memory
        .vantages(scene)
        .iter()
        .map(|vantage| vantage.name.clone())
        .collect()
}

#[test]
fn places_are_gone_to_renamed_and_removed_by_keys_alone() {
    let scratch = Scratch::new("places-by-keys");
    let mut bench = a_bench("places-by-keys");
    let mut memory = Memory::default();
    let mut places = Places::default();
    let mut screen = Screen::new();

    bench.document = Some(scratch.opened(SCENE));

    let scene = bench.document.as_ref().expect("a scene").path().to_owned();

    for name in ["door", "roof"] {
        memory
            .keeps_a_place(&scene, name, somewhere(1.0))
            .expect("kept");
    }

    macro_rules! press {
        ($key:expr) => {
            screen.presses(Modifiers::NONE, $key, |ui| {
                places.show(ui.ctx(), &mut bench, &mut memory);
            })
        };
    }

    places.opens();
    screen.settles(|ui| {
        places.show(ui.ctx(), &mut bench, &mut memory);
    });

    assert!(screen.labels().contains(&"door, Alt+1"));
    assert!(screen.labels().contains(&"roof, Alt+2"));

    press!(Key::ArrowDown);
    press!(Key::F2);
    screen.frame(vec![Event::Text("tiles".to_owned())], |ui| {
        places.show(ui.ctx(), &mut bench, &mut memory);
    });
    press!(Key::Enter);

    assert_eq!(names(&memory, &bench), ["door", "rooftiles"]);

    press!(Key::Delete);

    assert_eq!(names(&memory, &bench), ["door"]);

    press!(Key::Enter);

    assert!(!places.is_open());
    assert_eq!(bench.asks, [Ask::GoToPlace("door".to_owned())]);
}

#[test]
fn a_scene_of_no_place_says_so_and_escape_leaves() {
    let scratch = Scratch::new("places-none");
    let mut bench = a_bench("places-none");
    let mut memory = Memory::default();
    let mut places = Places::default();
    let mut screen = Screen::new();

    bench.document = Some(scratch.opened(SCENE));
    places.opens();
    screen.settles(|ui| {
        places.show(ui.ctx(), &mut bench, &mut memory);
    });

    assert!(screen.labels().contains(&NONE_IS_KEPT));

    screen.presses(Modifiers::NONE, Key::Escape, |ui| {
        places.show(ui.ctx(), &mut bench, &mut memory);
    });

    assert!(!places.is_open());
}

#[test]
fn alt_and_a_number_goes_and_with_shift_keeps_while_control_still_turns_the_workspace() {
    let scratch = Scratch::new("places-keys");
    let mut bench = a_bench("places-keys");
    let mut screen = Screen::new();

    bench.document = Some(scratch.opened(SCENE));

    for (held, key) in [
        (Modifiers::ALT, Key::Num3),
        (Modifiers::ALT.plus(Modifiers::SHIFT), Key::Num9),
    ] {
        screen.presses(held, key, |ui| shortcuts(ui, &mut bench, false));
    }

    assert_eq!(bench.asks, [Ask::GoToPlaceUnder(3), Ask::KeepPlaceUnder(9)]);

    bench.asks.clear();
    screen.presses(Modifiers::COMMAND, Key::Num1, |ui| {
        shortcuts(ui, &mut bench, false);
    });

    assert!(matches!(bench.asks.as_slice(), [Ask::TurnTo(_)]));
}

#[test]
fn going_to_a_place_stands_the_view_worked_in_there_facing_as_it_did() {
    let mut bench = a_bench("places-stands");
    let mut viewport = Viewport::default();
    let kept = Standpoint {
        at: DVec3::new(4.0, 20.0, 6.0),
        toward: Vec3::NEG_Y,
        from: Facing::FromAbove,
        high: Some(30.0),
        metres: 17.0,
    };
    let view = View {
        position: DVec3::ZERO,
        toward: Vec3::NEG_Z,
        up: Vec3::Y,
        vertical_field: 1.0,
        exposure: Exposure::Held { stops: 9.0 },
        white: None,
        flat: None,
        grade: Grading::NONE,
        lens: Lens::NONE,
        shutter: Shutter::NONE,
    };

    viewport.goes_to_a_standpoint(kept, &view, &mut bench);

    let stands = viewport.stands_at.expect("a view");

    assert_eq!(bench.shows.seen, Facing::FromAbove);
    assert_eq!(stands.up, Vec3::NEG_Z);
    assert_eq!(viewport.standpoint(&stands, &bench), kept);
}
