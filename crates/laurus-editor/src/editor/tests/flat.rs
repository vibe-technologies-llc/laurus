use std::fs;

use egui::vec2;
use glam::{DVec3, Vec3};
use laurus_platform::{Event, Key, Scroll};
use laurus_render::Flat;
use laurus_scene::{FlatShape, Place, Sprite};

use super::{Driven, id, moved};
use crate::{
    camera::stood_and_seen,
    files::{Found, Kind},
    panels::tree::OF_A_FLAT_SCENE,
};

const FRAMES_THE_WHEEL_TAKES: usize = 30;

const FLAT: &str = "laurus = \"scene\"
version = 1

[flat]
high = 6.0

[entities.lamp]
place.at = [1.0, 1.0, 0.5]
lamp = {}

[entities.view]
place.at = [0.0, 0.0, 0.0]
view = {}
";

#[test]
fn a_flat_scene_is_seen_straight_on_and_zoomed_about_the_pointer() {
    let Some(mut driven) = Driven::with("flat-zoomed", |folder| {
        fs::write(folder.join("scene.toml"), FLAT).expect("a scene");
    }) else {
        return;
    };

    let seen = driven.view;
    let marked = DVec3::new(1.5, 1.0, 0.0);
    let pointer = driven.shown(marked);

    driven.frame(&[moved(pointer)]);
    driven.frame(&[Event::Scrolled(Scroll {
        notches_down: -3.0,
        ..Scroll::default()
    })]);

    for _ in 0..FRAMES_THE_WHEEL_TAKES {
        driven.frame(&[]);
    }

    let zoomed = driven.view.flat.expect("still flat");
    let (stands, taken) = stood_and_seen(&driven.view);

    assert_eq!(seen.toward, Vec3::NEG_Z);
    assert_eq!(seen.flat, Some(Flat { high: 6.0 }));
    assert!(zoomed.high < 5.0, "{zoomed:?}");
    assert!(driven.shown(marked).distance(pointer) < 1.0);
    assert!((taken.high.expect("a height") - zoomed.high).abs() < 0.01);
    assert_eq!(stands.at, driven.view.position);
}

#[test]
fn a_picture_placed_in_a_flat_scene_is_a_sprite_standing_in_its_plane() {
    let Some(mut driven) = Driven::with("flat-placed", |folder| {
        fs::write(folder.join("scene.toml"), FLAT).expect("a scene");
    }) else {
        return;
    };

    driven.editor.panels.viewport.places_in_the_middle(Found {
        kind: Kind::Picture,
        file: "crate.png".to_owned(),
    });
    driven.found = Some(None);
    driven.frame(&[]);

    let placed = &driven.document().scene().entities[&id("crate")];
    let [x, y, z] = driven.place("crate").at;

    assert_eq!(
        placed
            .part::<Sprite>()
            .map(|sprite| (sprite.picture, sprite.wide, sprite.high)),
        Some(("crate.png".to_owned(), None, None))
    );
    assert!(x.abs() < 0.05 && y.abs() < 0.05, "{x} {y}");
    assert_eq!(z, 0.0);
}

#[test]
fn what_is_added_to_a_flat_scene_stands_in_its_plane_and_is_reached_as_it_is_drawn() {
    let Some(mut driven) = Driven::with("flat-shapes", |folder| {
        fs::write(folder.join("scene.toml"), FLAT).expect("a scene");
    }) else {
        return;
    };

    for (said, parts) in OF_A_FLAT_SCENE {
        let parts = toml::from_str(parts).expect("parts");

        driven
            .editor
            .bench
            .add_to_the_plane(&said.to_lowercase(), parts);
        driven.frame(&[]);
        driven.frame(&[]);
    }

    let entities = &driven.document().scene().entities;

    for (said, _) in OF_A_FLAT_SCENE {
        let added = &entities[&id(&said.to_lowercase())];

        assert_eq!(
            added.part::<Place>().map_or([0.0; 3], |place| place.at),
            [0.0; 3]
        );

        if let Some(shape) = added.part::<FlatShape>() {
            assert!(
                shape.cut().is_ok_and(|cut| !cut.triangles.is_empty()),
                "{said}"
            );
        }
    }

    let reach = driven
        .stage
        .reach_of(&id("disc"))
        .expect("a disc is reached");

    assert_eq!(
        reach.within,
        [Vec3::new(-0.5, -0.5, 0.0), Vec3::new(0.5, 0.5, 0.0)]
    );
}

#[test]
fn what_is_not_seen_is_marked_and_chosen_in_a_flat_scene_as_in_any() {
    let Some(mut driven) = Driven::with("flat-marked", |folder| {
        fs::write(folder.join("scene.toml"), FLAT).expect("a scene");
    }) else {
        return;
    };

    driven.frame(&[]);
    driven.click(driven.shown(DVec3::new(1.0, 1.0, 0.5)));

    assert_eq!(driven.editor.bench.foremost, Some(id("lamp")));
}

const A_LAYER_WITH_A_LAMP: &str = "
[entities.hills]
place.at = [1.0, 1.0, -5.0]
parallax = { across = 0.25, up = 1.0 }
lamp = {}

[entities.hut]
parent = \"hills\"
place.at = [0.0, -2.0, 0.0]
lamp = {}
";

#[test]
fn a_layer_is_shown_and_dragged_where_it_stands_as_the_view_goes_by() {
    let Some(mut driven) = Driven::with("flat-layers", |folder| {
        fs::write(
            folder.join("scene.toml"),
            format!("{FLAT}{A_LAYER_WITH_A_LAMP}"),
        )
        .expect("a scene");
    }) else {
        return;
    };

    driven.view.position.x = 4.0;
    driven.frame(&[]);

    for (word, shown, written) in [
        ("hills", [4.0, 1.0], [2.0, 1.0]),
        ("hut", [5.0, -1.0], [1.0, -2.0]),
    ] {
        let seen = DVec3::new(shown[0], shown[1], -5.0);

        driven.click(driven.shown(seen));

        assert_eq!(driven.editor.bench.foremost, Some(id(word)));

        let grip = driven.shown(seen) + vec2(60.0, 0.0);
        let apart = driven.shown(seen + DVec3::X) - driven.shown(seen);

        driven.drag(grip, grip + apart);

        let [x, y, z] = driven.place(word).at;
        let [across, up] = written;

        assert!((x - across).abs() < 0.03, "{word}: {x} {y} {z}");
        assert!((y - up).abs() < 1e-3, "{word}: {x} {y} {z}");
    }
}

#[test]
fn a_layer_looked_for_comes_to_the_middle_though_it_goes_by_as_the_view_does() {
    let Some(mut driven) = Driven::with("flat-layer-framed", |folder| {
        fs::write(
            folder.join("scene.toml"),
            format!("{FLAT}{A_LAYER_WITH_A_LAMP}"),
        )
        .expect("a scene");
    }) else {
        return;
    };

    driven.frame(&[]);
    driven.click(driven.shown(DVec3::new(1.0, 1.0, -5.0)));
    driven.press(Key::KeyF);
    driven.frame(&[]);

    let shown = driven
        .stage
        .standing_of(&id("hills"))
        .expect("hills that stand")
        .at;
    let middle = driven.view.position;

    assert!(
        shown.truncate().distance(middle.truncate()) < 0.01,
        "{shown} is not in the middle, {middle}"
    );
}

#[test]
fn a_chosen_view_that_pans_shows_the_room_there_is_to_move_in_and_the_edges_of_the_level() {
    let room = [[-0.5, 0.25], [2.5, 1.75]];
    let level = [[-3.0, -2.0], [3.0, 2.5]];
    let pans = "\npans = { follows = \"lamp\", room_across = 1.5, room_up = 0.75, left = -3, \
                right = 3, bottom = -2, top = 2.5 }\n";

    for (named, says, are_drawn) in [("flat-pans", pans, true), ("flat-stands", "", false)] {
        let Some(mut driven) = Driven::with(named, |folder| {
            fs::write(folder.join("scene.toml"), format!("{FLAT}{says}")).expect("a scene");
        }) else {
            return;
        };

        driven.editor.choose("view").expect("a view");
        driven.frame(&[]);

        for [least, most] in [room, level] {
            let drawn = egui::Rect::from_two_pos(
                driven.shown(DVec3::new(least[0], least[1], 0.0)),
                driven.shown(DVec3::new(most[0], most[1], 0.0)),
            );

            assert_eq!(driven.is_outlined(drawn), are_drawn, "{drawn:?}");
        }
    }
}
