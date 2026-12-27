use std::{collections::BTreeSet, fs};

use egui::{Pos2, Rect, accesskit::Action, vec2};
use glam::{DVec3, Vec3};
use laurus_platform::{Button, Event, Key, Press, Scroll, Size};
use laurus_render::{Aspect, Lit, Shows, View};
use laurus_runtime::{Beside, EyeId, Overseer as _, Plant, Pointed, plant_into};

use super::{Driven, button, id, moved, started_again};
use crate::{
    bench::Ask,
    camera::Camera,
    dock::workspaces::Workspace,
    editor::{pixels_of, tests::SIZE},
    files::{Found, Kind},
    views::{Facing, Split},
};

const LAMP: DVec3 = DVec3::new(0.0, 1.0, 0.0);
const HUNG: &str = "laurus = \"scene\"
version = 1

[entities.holder]
place.at = [0.0, 1.0, 0.0]

[entities.grass]
parent = \"holder\"
model.file = \"grass.glb\"

[entities.bare]
place.at = [0.0, 1.0, 0.0]

[entities.view]
place.at = [0.0, 1.0, 6.0]
view = {}
";
const FLAT: &str = "laurus = \"scene\"
version = 1

[flat]
high = 6.0

[entities.lamp]
place.at = [1.0, 1.0, 0.0]
lamp = {}

[entities.view]
place.at = [0.0, 0.0, 0.0]
view = {}
";

impl Driven {
    fn asks(&mut self, ask: Ask) {
        self.editor.bench.asks.push(ask);
        self.frame(&[]);
        self.frame(&[]);
    }

    fn worked_in(&self) -> usize {
        self.editor.bench.divided.worked_in
    }

    fn views(&self) -> Vec<(usize, Rect)> {
        let viewport = &self.editor.panels.viewport;
        let eye_of_the_first = u64::MAX - 4;

        viewport
            .beside
            .iter()
            .map(|one| ((one.eye.0 - eye_of_the_first) as usize, one.shown_in))
            .chain([(self.worked_in(), viewport.shown_in)])
            .collect()
    }

    fn view_of(&self, number: usize) -> (View, Rect) {
        let viewport = &self.editor.panels.viewport;

        viewport
            .beside
            .iter()
            .find(|one| one.eye == EyeId(u64::MAX - 4 + number as u64))
            .map_or((self.view, viewport.shown_in), |one| {
                (one.view, one.shown_in)
            })
    }

    fn shown_by(&self, number: usize, at: DVec3) -> Pos2 {
        let (view, shown_in) = self.view_of(number);

        Camera::of(&view, shown_in).shows(at).expect("in sight")
    }
}

fn four(named: &str) -> Option<Driven> {
    let mut driven = Driven::new(named)?;

    driven.asks(Ask::Splits(Split::Four));

    Some(driven)
}

#[test]
fn four_views_part_the_pane_each_an_eye_of_its_own_and_one_is_the_only_one_the_frame_waits_for() {
    let Some(mut driven) = Driven::new("four-views") else {
        return;
    };
    let whole = driven.editor.panels.viewport.shown_in;

    assert!(driven.frame(&[]).beside.is_empty());

    driven.asks(Ask::Splits(Split::Four));

    let overseen = driven.frame(&[]);
    let eyes: BTreeSet<EyeId> = overseen.beside.iter().map(|beside| beside.eye).collect();

    assert_eq!(eyes.len(), 3);
    assert_eq!(driven.worked_in(), 0);
    assert!(
        driven
            .views()
            .iter()
            .all(|(_, at)| whole.contains_rect(*at))
    );

    for (beside, facing) in overseen.beside.iter().zip(&Facing::ALL[1..]) {
        let [toward, up] = facing.toward_and_up().expect("straight on");

        assert_eq!((beside.view.toward, beside.view.up), (toward, up));
        assert!(beside.view.flat.is_some());
        assert_eq!(beside.effort.lit, Lit::Rasterized);
        assert!(beside.one_frame_in > 1 && beside.rests_after.is_some());
    }

    let overlay = driven.editor.overlay().expect("an overlay");

    for onlooker in &driven.editor.panels.viewport.beside {
        let within = pixels_of(onlooker.shown_in, 1.0, SIZE);
        let beside = overseen
            .beside
            .iter()
            .find(|beside| beside.eye == onlooker.eye)
            .expect("asked for");

        assert_eq!(beside.size, within.size);
        assert!(
            overlay
                .pieces
                .iter()
                .any(|piece| { piece.shows == Shows::Eye(onlooker.eye) && piece.within == within })
        );
    }

    assert!(
        ["Top", "Front", "Right"]
            .iter()
            .all(|said| driven.finds(said).is_some())
    );

    driven.asks(Ask::Splits(Split::One));

    assert!(driven.frame(&[]).beside.is_empty());
    assert_eq!(driven.editor.panels.viewport.shown_in, whole);
}

#[test]
fn what_is_pressed_in_another_view_is_chosen_and_dragged_there_at_the_first_press() {
    let Some(mut driven) = four("views-pressed") else {
        return;
    };
    let free = driven.view;

    driven.click(driven.shown_by(1, LAMP));

    assert_eq!(driven.worked_in(), 1);
    assert_eq!(driven.editor.bench.foremost, Some(id("lamp")));
    assert_eq!(driven.view.toward, Vec3::NEG_Y);

    driven.frame(&[]);

    let grip = driven.shown_by(2, LAMP) + vec2(0.0, -60.0);
    let apart = driven.shown_by(2, LAMP + DVec3::Y) - driven.shown_by(2, LAMP);

    driven.drag(grip, grip + apart);

    let [x, y, z] = driven.place("lamp").at;

    assert_eq!(driven.worked_in(), 2);
    assert!((y - 2.0).abs() < 0.01, "{y}");
    assert_eq!([x, z], [0.0, 0.0]);

    driven.asks(Ask::WorksInTheNext);
    driven.asks(Ask::WorksInTheNext);

    assert_eq!(driven.worked_in(), 0);
    assert_eq!(driven.view, free);
}

#[test]
fn a_view_asks_what_is_seen_where_it_was_clicked_and_of_its_own_eye() {
    let Some(mut driven) = four("views-asked") else {
        return;
    };

    let (looked, shown_in) = driven.view_of(3);
    let at = shown_in.center() + vec2(40.0, 30.0);

    driven.frame(&[moved(at)]);

    let pressed = driven.frame(&[button(Button::Left, Press::Pressed)]);
    let asked = driven.frame(&[button(Button::Left, Press::Released)]);

    assert_eq!(pressed.stands_at, Some(looked));
    assert_eq!(asked.world_in, pixels_of(shown_in, 1.0, SIZE));

    let [x, y] = asked.asks_what_is_at.expect("a pixel");
    let expected = at - shown_in.min;

    assert!((x as f32 - expected.x).abs() <= 1.0 && (y as f32 - expected.y).abs() <= 1.0);

    driven.found = Some(Some(Pointed {
        id: id("other"),
        metres_ahead: 1000.0,
        facing: Vec3::X,
        slot: None,
    }));
    driven.frame(&[]);

    assert_eq!(driven.editor.bench.foremost, Some(id("other")));
}

#[test]
fn each_view_keeps_its_own_camera_and_what_it_shows() {
    let Some(mut driven) = four("views-kept") else {
        return;
    };
    let before: Vec<View> = (0..4).map(|number| driven.view_of(number).0).collect();
    let (_, front) = driven.view_of(2);

    driven.frame(&[moved(front.center())]);

    for _ in 0..3 {
        driven.frame(&[Event::Scrolled(Scroll {
            notches_down: -3.0,
            ..Scroll::default()
        })]);
    }

    for _ in 0..30 {
        driven.frame(&[]);
    }

    assert_eq!(driven.worked_in(), 2);
    assert!(driven.view.flat.expect("flat").high < before[2].flat.expect("flat").high * 0.9);

    driven.editor.bench.shows.reveals = Some(Aspect::Normals);
    driven.editor.bench.shows.what_is_not_seen = false;

    driven.asks(Ask::WorksInTheNext);

    let overseen = driven.frame(&[]);
    let revealing: Vec<&Beside> = overseen
        .beside
        .iter()
        .filter(|beside| beside.reveals.is_some())
        .collect();

    assert_eq!(driven.worked_in(), 3);
    assert_eq!(driven.editor.bench.shows.reveals, None);
    assert!(driven.editor.bench.shows.what_is_not_seen);
    assert_eq!(revealing.len(), 1);
    assert_eq!(revealing[0].view, driven.view_of(2).0);
    assert!(driven.finds("Front: Normals").is_some());

    for number in [0, 1, 3] {
        assert_eq!(driven.view_of(number).0, before[number], "{number}");
    }
}

#[test]
fn a_view_is_turned_straight_on_and_back_and_what_it_looked_at_stays_in_its_middle() {
    let Some(mut driven) = Driven::new("views-turned") else {
        return;
    };
    let free = driven.view;

    driven.asks(Ask::SeesFrom(Facing::FromAbove));

    let above = driven.view;

    assert_eq!((above.toward, above.up), (Vec3::NEG_Y, Vec3::NEG_Z));
    assert!(driven.finds("Top").is_some());

    driven.asks(Ask::SeesFrom(Facing::Freely));

    assert_eq!(driven.view.toward, free.toward);
    assert!(driven.view.position.distance(free.position) < 1e-3);
    assert_eq!(driven.view.flat, None);

    driven.asks(Ask::SeesFrom(Facing::FromTheRight));
    driven.asks(Ask::StandAt(free));

    assert_eq!(driven.view, free);
    assert_eq!(driven.editor.bench.shows.seen, Facing::Freely);
}

#[test]
fn a_view_from_above_is_panned_and_what_is_let_go_in_it_lies_on_the_ground_under_the_pointer() {
    let Some(mut driven) = Driven::new("views-above") else {
        return;
    };

    driven.asks(Ask::SeesFrom(Facing::FromAbove));

    let marked = DVec3::new(1.0, 0.0, 2.0);
    let from = driven.shown(marked);
    let to = from + vec2(120.0, -40.0);

    driven.frame(&[moved(from)]);
    driven.frame(&[button(Button::Right, Press::Pressed)]);

    for step in [0.25, 0.5, 1.0] {
        driven.frame(&[moved(from.lerp(to, step))]);
    }

    let overseen = driven.frame(&[button(Button::Right, Press::Released)]);

    assert!(driven.shown(marked).distance(to) < 1.0);
    assert!(overseen.lets_the_pointer_go);

    let middle = driven.view.position;

    driven.editor.panels.viewport.places_in_the_middle(Found {
        kind: Kind::Model,
        file: "crate.glb".to_owned(),
    });
    driven.found = Some(None);
    driven.frame(&[]);

    let [x, y, z] = driven.place("crate").at;

    assert!((x - middle.x).abs() < 0.05 && (z - middle.z).abs() < 0.05);
    assert_eq!(y, 0.0);
}

#[test]
fn views_stand_and_are_parted_as_they_were_when_the_editor_is_started_again() {
    let Some(mut driven) = four("views-again") else {
        return;
    };

    driven.click(driven.view_of(1).1.center());
    driven.asks(Ask::SeesFrom(Facing::FromTheRight));

    let stood: Vec<View> = (0..4).map(|number| driven.view_of(number).0).collect();

    driven.asks(Ask::TurnTo(Workspace::Script));

    assert!(driven.frame(&[]).beside.is_empty());
    assert_eq!(driven.view, stood[0]);

    driven.asks(Ask::TurnTo(Workspace::Build));

    assert_eq!(driven.worked_in(), 1);

    driven.editor.is_asked_to_leave();
    driven.frame(&[]);
    driven.view = driven.stage.view(None).expect("a view");
    started_again(&mut driven);

    for _ in 0..3 {
        driven.frame(&[]);
    }

    assert_eq!(driven.worked_in(), 1);
    assert_eq!(driven.frame(&[]).beside.len(), 3);
    assert_eq!(driven.editor.bench.shows.seen, Facing::FromTheRight);

    for (number, before) in stood.iter().enumerate() {
        let (now, _) = driven.view_of(number);

        assert_eq!((now.toward, now.flat), (before.toward, before.flat));
        assert!(now.position.distance(before.position) < 1e-3, "{number}");
    }
}

#[test]
fn a_game_is_played_in_the_view_worked_in_while_the_others_look_on() {
    let Some(mut driven) = four("views-played") else {
        return;
    };

    driven.click(driven.view_of(2).1.center());
    driven.press(Key::F5);
    driven.frame(&[]);

    let seen: Vec<View> = (0..4).map(|number| driven.view_of(number).0).collect();

    assert!(driven.editor.bench.plays);
    assert_eq!(driven.frame(&[]).beside.len(), 3);

    driven.click(driven.view_of(1).1.center());

    assert_eq!(driven.worked_in(), 2);

    driven.press(Key::F5);
    driven.frame(&[]);

    assert!(!driven.editor.bench.plays);
    assert_eq!(driven.worked_in(), 2);
    assert_eq!(driven.view_of(1).0, seen[1]);
}

#[test]
fn every_view_of_a_flat_scene_is_straight_on_at_a_height_of_its_own() {
    let Some(mut driven) = Driven::with("views-flat", |folder| {
        fs::write(folder.join("scene.toml"), FLAT).expect("a scene");
    }) else {
        return;
    };

    driven.asks(Ask::Splits(Split::Two));

    let (other, _) = driven.view_of(1);

    assert_eq!(driven.frame(&[]).beside.len(), 1);
    assert_eq!(other, driven.view);
    assert_eq!(other.toward, Vec3::NEG_Z);
    assert!(driven.finds("View 2").is_some());

    driven.click(driven.shown_by(1, DVec3::new(1.0, 1.0, 0.0)));
    driven.asks(Ask::Frame);

    assert_eq!(driven.editor.bench.foremost, Some(id("lamp")));
    assert!(driven.view.flat.expect("flat").high < 6.0);
    assert_eq!(driven.view_of(0).0, other);
}

#[test]
fn what_is_chosen_is_boxed_with_all_that_hangs_from_it_in_the_views_not_worked_in() {
    let Some(mut driven) = Driven::with("views-boxed", |folder| {
        plant_into(&folder.join("grass.glb"), Plant::Grass, 1).expect("a plant");
        fs::write(folder.join("scene.toml"), HUNG).expect("a scene");
    }) else {
        return;
    };

    driven.stage.wait_for_what_is_coming();
    driven.asks(Ask::Splits(Split::Four));

    let lines = |driven: &Driven, number: usize| {
        let (_, within) = driven.view_of(number);
        let within = pixels_of(within, 1.0, SIZE);
        let overlay = driven.editor.overlay().expect("an overlay");

        overlay
            .pieces
            .iter()
            .filter(|piece| piece.within == within && matches!(piece.shows, Shows::Sheet(_)))
            .map(|piece| piece.indices)
            .sum::<u32>()
    };
    let before = lines(&driven, 2);

    driven.editor.choose("holder").expect("a holder");
    driven.frame(&[]);

    let of_the_holder = lines(&driven, 2);

    driven.editor.choose("bare").expect("a bare one");
    driven.frame(&[]);

    assert!(of_the_holder > lines(&driven, 2), "{before}");
    assert!(lines(&driven, 2) > before);
}

#[test]
fn four_views_cut_nothing_they_say_short_and_stand_only_where_there_is_room_for_them() {
    let Some(mut driven) = four("views-narrow") else {
        return;
    };

    for (width, shown) in [(1280, 4), (1600, 4), (890, 1), (820, 2)] {
        let size = Size { width, height: 720 };

        for _ in 0..3 {
            driven.frame_at(&[], size, 1.0);
        }

        let views = driven.views();

        assert_eq!(views.len(), shown, "{width}");
        assert!(
            views
                .iter()
                .all(|(_, within)| within.width() >= 264.0 && within.height() >= 150.0),
            "{views:?} at {width}"
        );
        assert_eq!(driven.editor.face.cut_short, Vec::<String>::new());
    }
}

#[test]
fn a_view_gone_to_by_keys_is_worked_in_and_the_keys_follow_the_one_turned_to_by_the_wheel() {
    let Some(mut driven) = four("views-by-keys") else {
        return;
    };

    driven.asks_of(Facing::FromTheRight.title(), Action::Focus);

    assert_eq!(driven.worked_in(), 3);
    assert!(
        driven.stands_on().starts_with("View, nothing selected"),
        "{}",
        driven.stands_on()
    );

    let (_, second) = driven.view_of(1);

    driven.frame(&[
        moved(second.center()),
        Event::Scrolled(Scroll {
            notches_down: -3.0,
            ..Scroll::default()
        }),
    ]);
    driven.frame(&[]);
    driven.frame(&[]);

    assert_eq!(driven.worked_in(), 1);

    let high = |driven: &Driven| driven.view_of(1).0.flat.expect("straight on").high;
    let before = high(&driven);

    driven.press(Key::PageUp);
    driven.frame(&[]);

    assert!(high(&driven) != before);
    assert_eq!(driven.worked_in(), 1);

    driven.stops_only_at_what_has_a_name("four views");
}

const STREWN_ABOUT: &str = "laurus = \"scene\"
version = 1

[entities.holder]
place.at = [0.0, 1.0, 0.0]

[entities.left]
parent = \"holder\"
place.at = [-8.0, 0.0, 0.0]
model.file = \"grass.glb\"

[entities.between]
parent = \"holder\"
place.at = [8.0, 0.0, 0.0]

[entities.right]
parent = \"between\"
model.file = \"grass.glb\"

[entities.bare]
place.at = [0.0, 1.0, 0.0]

[entities.hollow]
place.at = [0.0, 1.0, 0.0]

[entities.lamp]
parent = \"hollow\"
place.at = [30.0, 0.0, 0.0]
lamp = {}

[entities.view]
place.at = [0.0, 1.0, 6.0]
view = {}
";

#[test]
fn framing_what_holds_models_takes_in_all_that_hangs_from_it_at_any_depth() {
    let Some(mut driven) = Driven::with("views-framed", |folder| {
        plant_into(&folder.join("grass.glb"), Plant::Grass, 1).expect("a plant");
        fs::write(folder.join("scene.toml"), STREWN_ABOUT).expect("a scene");
    }) else {
        return;
    };

    driven.stage.wait_for_what_is_coming();

    let framed = |driven: &mut Driven, chosen: &str| {
        driven.editor.choose(chosen).expect("an entity");
        driven.asks(Ask::Frame);

        driven.view.position.distance(DVec3::new(0.0, 1.0, 0.0))
    };
    let at_a_point = framed(&mut driven, "bare");
    let around_a_lamp = framed(&mut driven, "hollow");
    let around_the_models = framed(&mut driven, "holder");

    assert!((around_a_lamp - at_a_point).abs() < 1e-3, "{around_a_lamp}");
    assert!(around_the_models > 8.0, "{around_the_models}");

    for side in [-8.0, 8.0] {
        let shown = driven.shown(DVec3::new(side, 1.0, 0.0));

        assert!(
            driven.editor.panels.viewport.shown_in.contains(shown),
            "{side}: {shown:?}"
        );
    }
}
