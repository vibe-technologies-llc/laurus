use std::fs;

use egui::vec2;
use glam::DVec3;

use super::{Driven, id};
use crate::curves::points_of;

const WALLED: &str = "laurus = \"scene\"
version = 1

[sky]
sun_height = 60.0

[entities.wall]
profile = { points = \"-0.2 0, 0.2 0, 0.2 1, -0.2 1\", upright = true }

[entities.wall-1]
parent = \"wall\"
place.at = [-3.0, 0.0, 0.0]
point.rank = 1

[entities.wall-2]
parent = \"wall\"
place.at = [0.0, 0.0, 0.0]
point.rank = 2

[entities.wall-3]
parent = \"wall\"
place.at = [3.0, 0.0, 0.0]
point.rank = 3

[entities.eye]
place.at = [0.0, 1.0, 10.0]
view = {}
";

fn walled(folder: &str) -> Option<Driven> {
    Driven::with(folder, |folder| {
        fs::write(folder.join("scene.toml"), WALLED).expect("a scene");
    })
}

#[test]
fn a_point_of_a_wall_is_dragged_in_the_view_and_the_curve_goes_with_it() {
    let Some(mut driven) = walled("curves-dragged") else {
        return;
    };
    let point = driven.document().standing(&id("wall-2")).at;

    driven.goes_on(1);
    driven.click(driven.shown(point));

    assert_eq!(driven.editor.bench.foremost, Some(id("wall-2")));

    let led = driven.stage.led_by(&id("wall")).expect("a curve");
    let dragged = driven.shown(point + DVec3::X * 0.5);

    driven.drag(dragged, dragged + vec2(60.0, 0.0));
    driven.goes_on(1);

    let led_then = driven.stage.led_by(&id("wall")).expect("a curve");

    assert_eq!(led.points.len(), 3);
    assert!(led_then.points[1].1.x > led.points[1].1.x + 0.1);
    assert_eq!(driven.document().can_undo(), Some("move"));
}

#[test]
fn another_point_is_added_from_the_menu_only_while_a_curve_is_chosen() {
    let Some(mut driven) = walled("curves-another") else {
        return;
    };

    driven.editor.choose("eye").expect("it is there");
    driven.goes_on(1);

    assert!(!driven.editor.bench.has_a_curve_chosen());

    driven.editor.choose("wall-1").expect("it is there");
    driven.goes_on(1);
    driven.click_on("Add entity");
    driven.click_on("Another point of the curve");

    let points = points_of(driven.document(), &id("wall"));

    assert_eq!(points.len(), 4);
    assert!((points[1].1.x + 1.5).abs() < 1e-3);
    assert_eq!(driven.editor.bench.foremost, Some(points[1].0.clone()));
}
