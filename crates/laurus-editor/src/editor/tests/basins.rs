use std::fs;

use egui::Rect;
use glam::DVec3;

use super::{Driven, id};

const A_ROOM_AND_A_PIPE: &str = "laurus = \"scene\"
version = 1

[entities.room]
place.at = [-1.0, 1.0, 0.0]
basin = { size = [1.0, 0.8, 0.4], holds = 0.1 }

[entities.pipe]
place.at = [1.0, 1.0, 0.0]
opening = { wide = 0.6, high = 0.4 }

[entities.view]
place.at = [0.0, 1.0, 4.0]
view = {}
";

#[test]
fn a_chosen_room_of_water_is_shown_as_its_box_and_an_opening_as_its_hole() {
    let Some(mut driven) = Driven::with("basin-box", |folder| {
        fs::write(folder.join("scene.toml"), A_ROOM_AND_A_PIPE).expect("a scene");
    }) else {
        return;
    };

    driven.frame(&[]);

    let around = |driven: &Driven, middle: DVec3, half: DVec3| {
        Rect::from_two_pos(
            driven.shown(middle + half * DVec3::new(-1.0, 1.0, 1.0)),
            driven.shown(middle + half * DVec3::new(1.0, -1.0, 1.0)),
        )
    };
    let room = around(
        &driven,
        DVec3::new(-1.0, 1.0, 0.0),
        DVec3::new(0.5, 0.4, 0.2),
    );
    let pipe = around(
        &driven,
        DVec3::new(1.0, 1.0, 0.0),
        DVec3::new(0.3, 0.2, 0.0),
    );

    assert!(!driven.is_outlined(room));
    assert!(!driven.is_outlined(pipe));

    driven.editor.bench.choose(&id("room"), false);
    driven.frame(&[]);

    assert!(driven.is_outlined(room));
    assert!(!driven.is_outlined(pipe));

    driven.editor.bench.choose(&id("pipe"), false);
    driven.frame(&[]);

    assert!(driven.is_outlined(pipe));
    assert!(!driven.is_outlined(room));
}
