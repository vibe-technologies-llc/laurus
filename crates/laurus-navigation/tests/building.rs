use glam::DVec3;
use laurus_navigation::{Able, Mesh, Shape, Stride, Tile, TileAt};

use crate::shapes::{boxed, floor, laid, rising_east, stair, tiles};

fn a_course() -> Mesh {
    let mut shapes = vec![floor(32.0)];

    shapes.push(boxed([6.0, 0.0, 6.0], [8.0, 2.0, 8.0]));
    shapes.push(rising_east([10.0, 0.0, 2.0], [14.0, 1.0, 5.0]));
    shapes.push(boxed([14.0, 0.0, 2.0], [16.0, 1.0, 5.0]));
    shapes.extend(stair([20.0, 0.0, 2.0], 5, 0.2, 0.5, 3.0));
    shapes.push(boxed([20.0, 0.0, 4.5], [23.0, 1.0, 7.0]));
    shapes.push(rising_east([2.0, 0.0, 20.0], [3.0, 2.0, 24.0]));
    shapes.push(boxed([3.0, 0.0, 20.0], [5.0, 2.0, 24.0]));
    shapes.push(boxed([10.0, 0.9, 20.0], [13.0, 1.0, 23.0]));

    laid(Stride::default(), &shapes, &tiles(2))
}

#[test]
fn a_walker_stands_on_floors_ramps_and_stairs_and_not_in_walls_on_cliffs_or_under_tables() {
    let course = a_course();
    let stands = |x: f64, y: f64, z: f64| course.stands(DVec3::new(x, y, z));

    assert!(stands(1.5, 0.0, 12.0), "the open floor");
    assert!(stands(8.5, 0.0, 7.0), "beside the box");
    assert!(stands(12.0, 0.5, 3.5), "halfway up the ramp");
    assert!(stands(15.0, 1.0, 3.5), "atop the ramp");
    assert!(stands(21.5, 0.6, 3.25), "on the third step");
    assert!(stands(21.5, 1.0, 6.0), "atop the stair");
    assert!(stands(11.5, 1.0, 21.5), "on the table");

    assert!(!stands(7.0, 0.0, 7.0), "in the box");
    assert!(!stands(8.1, 0.0, 7.0), "closer to the box than its round");
    assert!(!stands(2.5, 1.0, 22.0), "on a slope too steep");
    assert!(!stands(11.5, 0.0, 21.5), "under the table");
}

#[test]
fn nothing_solid_makes_an_empty_tile() {
    let tile = Tile::built(TileAt { x: 3, z: -2 }, &Stride::default(), &[]).expect("a tile");

    assert!(tile.is_empty());
    assert_eq!(tile.at(), TileAt { x: 3, z: -2 });
}

#[test]
fn a_tile_far_from_the_origin_is_laid_where_its_floor_is() {
    let far = 1.0e6;
    let at = TileAt::of(DVec3::new(far, 0.0, far));
    let least = at.least();
    let shapes = [boxed(
        [least.x - 1.0, 99.0, least.y - 1.0],
        [least.x + 17.0, 100.0, least.y + 17.0],
    )];

    let mesh = laid(Stride::default(), &shapes, &[at]);

    assert!(mesh.stands(DVec3::new(least.x + 8.0, 100.0, least.y + 8.0)));
    assert!(!mesh.stands(DVec3::new(least.x + 8.0, 99.0 - 2.0, least.y + 8.0)));
}

#[test]
fn what_lies_loose_is_gone_around_and_never_stood_on_or_led_over_however_low_it_is() {
    let stride = Stride {
        leaves_the_ground: true,
        ..Stride::default()
    };
    let able = Able {
        vaults: 1.2,
        leaps: 4.0,
        ..Able::default()
    };
    let start = DVec3::new(2.0, 0.0, 8.0);
    let goal = DVec3::new(14.0, 0.0, 8.0);

    let long = |high: f64, is_loose: bool| {
        let slab = Shape {
            is_loose,
            ..boxed([7.8, 0.0, 2.0], [8.1, high, 14.0])
        };

        laid(stride, &[floor(16.0), slab], &tiles(1))
    };
    let farthest_aside = |mesh: &Mesh| {
        let way = mesh.way_of(&able, start, goal).expect("a way");

        way.points
            .iter()
            .map(|at| (at.z - 8.0).abs())
            .fold(0.0, f64::max)
    };

    for (high, stands) in [(0.15, 0.15), (0.8, 0.8)] {
        let [still, loose] = [false, true].map(|is_loose| long(high, is_loose));
        let on_top = DVec3::new(8.0, stands, 8.0);

        assert!(farthest_aside(&still) < 2.5, "{high}");
        assert!(farthest_aside(&loose) > 6.0, "{high}");
        assert!(!loose.stands(on_top) && !loose.stands(on_top.with_y(0.0)));
    }
}
