use glam::{DVec2, DVec3, Mat3, Vec3};
use laurus_core::BYTES_OF_A_CORNER;
use laurus_scene::{Sprite, Standing, Tiles};

use super::{
    HELD_BEYOND_THE_EDGES, PLACED_BEYOND_THE_EDGES, reach_of_a_sprite, sprite_placed,
    tiled::{Chunks, TILES_A_CHUNK, Tileset, cut, quad},
};

fn a_map(wide: usize, high: usize) -> Tiles {
    let row = vec!["1"; wide].join(" ");

    Tiles::read(&vec![row; high].join("\n")).expect("a grid")
}

fn standing_at(at: DVec3) -> Standing {
    Standing {
        at,
        turned: Mat3::IDENTITY,
    }
}

fn seen_at(x: f64, y: f64) -> super::Seen {
    super::Seen {
        middle: DVec2::new(x, y),
        half: DVec2::new(8.0, 4.5),
    }
}

#[test]
fn a_tilemap_places_only_the_chunks_it_sees_and_a_margin_beyond_them() {
    let tiles = a_map(1000, 1000);
    let standing = standing_at(DVec3::new(-10.0, 10.0, 0.0));

    let placed = Chunks::seen_in(
        &tiles,
        1.0,
        &standing,
        &seen_at(300.0, -500.0).grown_by(PLACED_BEYOND_THE_EDGES),
    );
    let held = Chunks::seen_in(
        &tiles,
        1.0,
        &standing,
        &seen_at(300.0, -500.0).grown_by(HELD_BEYOND_THE_EDGES),
    );
    let side = f64::from(TILES_A_CHUNK);

    let middle = [(310.0 / side) as u32, (510.0 / side) as u32];
    let far = [middle[0] + 4, middle[1]];
    let beyond_the_edge = [middle[0] + 1, middle[1]];

    assert!(placed.has(middle));
    assert!(placed.has(beyond_the_edge));
    assert!(!placed.has(far));
    assert!(placed.each().count() <= 9, "{placed:?}");
    assert!(held.holds(&placed));
    assert!(!placed.holds(&held));
    assert!(held.each().count() <= 16, "{held:?}");
}

#[test]
fn a_view_beside_a_tilemap_places_none_of_it_and_one_over_its_corner_only_the_corner() {
    let tiles = a_map(64, 64);
    let standing = standing_at(DVec3::ZERO);

    let beside = Chunks::seen_in(&tiles, 0.5, &standing, &seen_at(-100.0, 0.0));
    let over_the_corner = Chunks::seen_in(&tiles, 0.5, &standing, &seen_at(0.0, 0.0));
    let the_whole = Chunks::all_of(&tiles);

    assert!(beside.is_empty());
    assert_eq!(beside.each().count(), 0);
    assert!(over_the_corner.has([0, 0]));
    assert!(!over_the_corner.has([1, 0]));
    assert_eq!(the_whole.each().count(), 16);
}

#[test]
fn a_turned_tilemap_is_seen_in_its_own_grid() {
    let tiles = a_map(64, 64);
    let standing = Standing {
        at: DVec3::ZERO,
        turned: Mat3::from_rotation_z(std::f32::consts::FRAC_PI_2),
    };

    let seen = Chunks::seen_in(&tiles, 1.0, &standing, &seen_at(40.0, 20.0));

    let [across, down] = [20.0 / 16.0, 40.0 / 16.0].map(|at: f64| at as u32);

    assert!(seen.has([across, down]), "{seen:?}");
}

#[test]
fn a_chunk_is_two_triangles_a_tile_and_says_which_tiles_its_set_lacks() {
    let tiles = Tiles::read("0 1 .\n. 9 3\n").expect("a grid");
    let tileset = Tileset {
        wide: 64,
        high: 32,
        pixels: 16,
    };

    let chunk = cut(&tiles, 2.0, tileset, [0, 0]).expect("a chunk");
    let none = cut(&tiles, 2.0, tileset, [1, 0]);

    let corners: Vec<_> = chunk
        .corners
        .as_chunks::<BYTES_OF_A_CORNER>()
        .0
        .iter()
        .map(|bytes| chunk.grid.unpacked(bytes))
        .collect();
    let farthest = corners
        .iter()
        .map(|corner| Vec3::from(corner.position))
        .fold(Vec3::ZERO, |most, at| most.max(at.abs()));

    assert_eq!(corners.len(), 12);
    assert_eq!(chunk.indices.len(), 18);
    assert_eq!(chunk.past_the_set, vec![9]);
    assert!(none.is_none());
    assert!(
        (farthest - Vec3::new(6.0, 4.0, 0.0)).length() < 1e-3,
        "{farthest}"
    );
    assert!(
        corners.iter().all(
            |corner| (0.0..=1.0).contains(&corner.at[0]) && (0.0..=1.0).contains(&corner.at[1])
        )
    );
}

#[test]
fn a_flipped_sprite_reads_its_picture_mirrored_and_its_relief_the_same_way_up() {
    for flips in [[false, false], [true, false], [false, true], [true, true]] {
        let (grid, corners) = quad(flips);

        let corners: Vec<_> = corners
            .as_chunks::<BYTES_OF_A_CORNER>()
            .0
            .iter()
            .map(|bytes| grid.unpacked(bytes))
            .collect();
        let [top_left, top_right, _, bottom_left] = [0, 1, 2, 3].map(|corner| corners[corner]);

        let rightward = top_right.at[0] - top_left.at[0];
        let downward = bottom_left.at[1] - top_left.at[1];
        let tangent = Vec3::from_slice(&top_left.tangent[..3]);
        let bitangent = Vec3::from(top_left.normal).cross(tangent) * top_left.tangent[3];

        assert_eq!(rightward > 0.0, !flips[0], "{flips:?}");
        assert_eq!(downward > 0.0, !flips[1], "{flips:?}");
        assert!(
            (tangent.x - rightward.signum()).abs() < 1e-2,
            "{flips:?} {tangent}"
        );
        assert!(
            (bitangent.y - downward.signum()).abs() < 1e-2,
            "{flips:?} {bitangent}"
        );
    }
}

#[test]
fn a_sprite_stands_by_its_pivot_as_large_as_it_says_and_before_what_is_on_a_lower_layer() {
    let sprite = Sprite {
        wide: 2.0,
        high: 3.0,
        pivot_up: 0.0,
        layer: 4,
        ..Sprite::default()
    };
    let standing = standing_at(DVec3::new(5.0, 1.0, 0.0));

    let (at, turned) = sprite_placed(&sprite, &standing);
    let [least, most] = reach_of_a_sprite(&sprite);

    let feet = at + (turned * Vec3::new(0.0, -0.5, 0.0)).as_dvec3();

    assert!(
        (feet - DVec3::new(5.0, 1.0, 0.04)).length() < 1e-6,
        "{feet}"
    );
    assert!((turned * Vec3::ONE - Vec3::new(2.0, 3.0, 1.0)).length() < 1e-6);
    assert_eq!(least, Vec3::new(-1.0, 0.0, 0.0));
    assert_eq!(most, Vec3::new(1.0, 3.0, 0.0));
}
