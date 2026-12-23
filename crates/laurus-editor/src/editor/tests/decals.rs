use std::fs;

use egui::{Rect, vec2};
use glam::{DVec3, Vec3};
use laurus_runtime::Pointed;
use laurus_scene::Decal;

use super::{Driven, id};
use crate::files::{Found, Kind};

const A_WALL: &str = "laurus = \"scene\"
version = 1

[entities.wall]
place = { at = [1.0, 1.0, -1.0], bearing = 40.0, scale = 2.0 }
solid = {}

[entities.sign]
place = { at = [-1.0, 1.0, 0.0] }
decal = { size = [1.0, 0.5, 0.4] }

[entities.view]
place.at = [0.0, 1.0, 4.0]
view = {}
";

fn begun(named: &str) -> Option<Driven> {
    let mut driven = Driven::with(named, |folder| {
        fs::write(folder.join("scene.toml"), A_WALL).expect("a scene");
    })?;

    driven.frame(&[]);

    Some(driven)
}

fn poster() -> Found {
    Found {
        kind: Kind::Picture,
        file: "pictures/poster.png".to_owned(),
    }
}

#[test]
fn a_picture_dropped_on_a_surface_is_a_decal_facing_out_of_it_that_hangs_from_what_it_lies_on() {
    let Some(mut driven) = begun("decal-dropped") else {
        return;
    };

    let facing = Vec3::new(0.6, 0.0, 0.8);

    driven.editor.panels.viewport.places_in_the_middle(poster());
    driven.found = Some(Some(Pointed {
        id: id("wall"),
        metres_ahead: 3.0,
        facing,
        slot: None,
    }));
    driven.frame(&[]);

    let laid = driven.document().scene().entities[&id("poster")].clone();
    let stands = driven.document().standing(&id("poster"));

    assert_eq!(laid.parent, Some(id("wall")));
    assert_eq!(
        laid.part::<Decal>(),
        Some(Decal {
            picture: "pictures/poster.png".to_owned(),
            ..Decal::default()
        })
    );
    assert!(
        stands.at.distance(DVec3::new(0.0, 1.0, 1.0)) < 0.02,
        "{}",
        stands.at
    );
    assert!(stands.turned.z_axis.distance(facing) < 1e-3);
    assert!(stands.turned.y_axis.distance(Vec3::Y) < 1e-3);
    assert_eq!(driven.editor.bench.foremost, Some(id("poster")));

    driven.editor.bench.document.as_mut().expect("one").undo();

    let entities = &driven.document().scene().entities;

    assert!(!entities.contains_key(&id("poster")));
}

#[test]
fn a_picture_dropped_where_nothing_is_lies_on_the_screen() {
    let Some(mut driven) = begun("decal-on-nothing") else {
        return;
    };

    driven.editor.panels.viewport.places_in_the_middle(poster());
    driven.found = Some(None);
    driven.frame(&[]);

    let laid = &driven.document().scene().entities[&id("poster")];

    assert!(laid.parts.contains_key("picture"));
    assert!(!laid.parts.contains_key("decal"));
}

#[test]
fn a_decal_is_chosen_by_its_mark_shown_as_its_box_and_moved_by_its_handles() {
    let Some(mut driven) = begun("decal-box") else {
        return;
    };

    let sign = DVec3::new(-1.0, 1.0, 0.0);
    let front = |driven: &Driven| {
        let corner = |across: f64, up: f64| driven.shown(sign + DVec3::new(across, up, 0.2));

        Rect::from_two_pos(corner(-0.5, 0.25), corner(0.5, -0.25))
    };

    assert!(!driven.is_outlined(front(&driven)));

    driven.click(driven.shown(sign));
    driven.frame(&[]);

    assert_eq!(driven.editor.bench.foremost, Some(id("sign")));
    assert!(driven.is_outlined(front(&driven)));

    let grip = driven.shown(sign) + vec2(60.0, 0.0);

    driven.drag(grip, grip + vec2(50.0, 0.0));

    assert!(driven.place("sign").at[0] > -0.9);
}
