use std::{collections::BTreeMap, sync::Arc};

use glam::Vec3;
use laurus_core::Corner;

use super::{Area, Covering, Ground, Heights, Lay, Tile, TileId};

const LAY: Lay = Lay {
    across: 300.0,
    rises: 50.0,
};

fn hills(wide: u32, deep: u32) -> Heights {
    Heights::made(wide, deep, |x, z| {
        0.5 + 0.3 * (x as f32 * 0.11).sin() * (z as f32 * 0.07).cos() + 0.1 * (x as f32 * 0.9).sin()
    })
}

fn corners_of(tile: &Tile) -> Vec<Corner> {
    tile.corners
        .as_chunks()
        .0
        .iter()
        .map(|corner| tile.grid.unpacked(corner))
        .collect()
}

fn all_below(ground: &Ground, of: TileId) -> Vec<TileId> {
    let mut found = vec![of];
    let mut next = 0;

    while next < found.len() {
        let parts: Vec<TileId> = ground.parts_of(found[next]).collect();

        found.extend(parts);
        next += 1;
    }

    found
}

#[test]
fn the_finest_tiles_hold_every_sample_where_it_is_and_cover_the_ground_once() {
    let heights = Arc::new(hills(151, 90));
    let ground = Ground::of(Arc::clone(&heights), LAY, &[]);

    let mut covered = 0.0;

    for id in all_below(&ground, ground.whole())
        .into_iter()
        .filter(|id| id.level == 0)
    {
        let tile = ground.cut(id).expect("a tile");
        let corners = corners_of(&tile);

        for triangle in tile.indices.as_chunks::<3>().0 {
            let [a, b, c] = triangle.map(|index| Vec3::from(corners[index as usize].position));

            let spanned = (b - a).cross(c - a);

            if spanned.normalize_or_zero().y < 0.1 {
                continue;
            }

            covered += spanned.y * 0.5;

            for place in [a, b, c] {
                let inside = LAY.size(&heights) * 0.49999;
                let held = place.clamp(-inside, inside);
                let known = LAY
                    .height_at(&heights, held.x, held.z)
                    .expect("a place on it");

                assert!((known - place.y).abs() < 0.02, "{known} {place}");
            }
        }

        assert!(ground.off_by(id) == 0.0);
    }

    let size = LAY.size(&heights);

    assert!((covered - size.x * size.z).abs() < size.x * size.z * 1e-3);
}

#[test]
fn a_coarser_tile_is_off_by_no_more_than_it_says_and_no_less_than_its_parts() {
    let heights = Arc::new(hills(257, 257));
    let ground = Ground::of(Arc::clone(&heights), LAY, &[]);
    let whole = ground.whole();

    assert!(ground.off_by(whole) > 0.5);

    for id in all_below(&ground, whole) {
        let tile = ground.cut(id).expect("a tile");
        let corners = corners_of(&tile);
        let off_by = ground.off_by(id);
        let [least, most] = ground.around(id);

        for part in ground.parts_of(id) {
            assert!(ground.off_by(part) <= off_by);
        }

        for triangle in tile.indices.as_chunks::<3>().0 {
            let [a, b, c] = triangle.map(|index| Vec3::from(corners[index as usize].position));

            let middle = (a + b + c) / 3.0;

            if (b - a).cross(c - a).normalize_or_zero().y < 0.1 {
                continue;
            }

            let known = LAY
                .height_at(&heights, middle.x, middle.z)
                .expect("a place on it");

            assert!((known - middle.y).abs() <= off_by + 0.01);
            assert!(middle.y > least.y - 0.01 && middle.y < most.y + 0.01);
        }
    }
}

#[test]
fn a_skirt_hangs_below_the_edge_of_whatever_lies_beside_it() {
    let heights = Arc::new(hills(257, 257));
    let ground = Ground::of(Arc::clone(&heights), LAY, &[]);
    let coarse = ground
        .parts_of(ground.whole())
        .next()
        .expect("a part of the whole");

    for id in ground.parts_of(coarse) {
        let mut lowest: BTreeMap<[i64; 2], f32> = BTreeMap::new();
        let tile = ground.cut(id).expect("a tile");

        for corner in corners_of(&tile) {
            let [x, y, z] = corner.position;

            let at = [x, z].map(|part| (part * 100.0).round() as i64);
            let held = lowest.entry(at).or_insert(y);

            *held = held.min(y);
        }

        let [least, most] = ground.around(id);

        for ([x, z], y) in lowest {
            let [x, z] = [x, z].map(|part| part as f32 / 100.0);

            let is_at_the_edge = [x - least.x, most.x - x, z - least.z, most.z - z]
                .into_iter()
                .any(|away| away.abs() < 0.02);

            if is_at_the_edge {
                let known = LAY.height_at(&heights, x, z).expect("a place on it");

                assert!(y <= known - ground.off_by(coarse));
            }
        }
    }
}

#[test]
fn a_texture_of_a_tile_goes_on_past_its_edge_as_the_next_one_begins() {
    let heights = Arc::new(hills(513, 513));
    let ground = Ground::of(heights, LAY, &[]);
    let tile = ground
        .cut(TileId {
            level: 2,
            x: 0,
            z: 0,
        })
        .expect("a tile");

    assert_eq!((tile.leans.width, tile.leans.levels.len()), (264, 3));
    assert!((tile.texels_a_metre * 300.0 / 2.0 - 256.0 / 264.0).abs() < 1e-3);

    let corners = corners_of(&tile);
    let [least, most] = corners.iter().fold(
        [f32::INFINITY, f32::NEG_INFINITY],
        |[least, most], corner| [least.min(corner.at[0]), most.max(corner.at[0])],
    );

    assert!((least - 4.0 / 264.0).abs() < 1e-6 && (most - 260.0 / 264.0).abs() < 1e-6);
}

fn covering(painted: Option<Heights>) -> Covering {
    Covering {
        flattest: 0.0,
        steepest: 40.0,
        lowest: None,
        highest: Some(35.0),
        painted: painted.map(Arc::new),
    }
}

fn is_as_if_made_whole(partly: &Ground, before: &Ground, touched: Option<Area>) -> usize {
    let whole = Ground::of(
        Arc::clone(partly.heights()),
        partly.lay(),
        partly.coverings(),
    );
    let mut as_before = 0;

    for id in all_below(&whole, whole.whole()) {
        assert_eq!(partly.off_by(id), whole.off_by(id), "{id:?}");
        assert_eq!(partly.around(id), whole.around(id), "{id:?}");

        let cut = partly.cut(id);

        assert!(cut == whole.cut(id), "{id:?}");

        if partly.is_cut_as_before(before, touched, id) {
            as_before += 1;

            assert!(cut == before.cut(id), "{id:?}");
        }
    }

    as_before
}

#[test]
fn a_ground_changed_in_part_is_the_one_made_whole_tile_for_tile() {
    let heights = Arc::new(hills(300, 190));
    let painted = Heights::made(151, 120, |x, _| if x < 75 { 1.0 } else { 0.25 });
    let coverings = [covering(None), covering(Some(painted.clone()))];

    let ground = Ground::of(Arc::clone(&heights), LAY, &coverings);

    for (least, most) in [
        ([0, 0], [3, 3]),
        ([127, 128], [128, 170]),
        ([299, 0], [299, 189]),
    ] {
        let area = Area { least, most };
        let raised = heights.with(area, |x, z| (heights.steps_at(x, z) * 0.5) as u16);
        let (changed, touched) = ground.changed_to(Arc::new(raised), &coverings);

        assert_eq!(touched, Some(area));
        assert!(is_as_if_made_whole(&changed, &ground, touched) > 0);

        let (back, _) = changed.changed_to(Arc::clone(&heights), &coverings);

        is_as_if_made_whole(&back, &changed, touched);
    }

    let dab = Area {
        least: [70, 10],
        most: [80, 22],
    };
    let repainted = [
        covering(None),
        covering(Some(painted.with(dab, |_, _| u16::MAX / 2))),
    ];
    let (changed, touched) = ground.changed_to(Arc::clone(&heights), &repainted);

    assert!(is_as_if_made_whole(&changed, &ground, touched) > 4);

    let all = [covering(None), covering(None)];
    let (unpainted, touched) = ground.changed_to(heights, &all);

    is_as_if_made_whole(&unpainted, &ground, touched);
}

#[test]
fn a_sheet_painted_whole_lies_as_none_does() {
    let heights = Arc::new(hills(257, 257));
    let ground = Ground::of(Arc::clone(&heights), LAY, &[covering(None)]);
    let sheet = heights.filled_like(1.0);

    let (changed, touched) = ground.changed_to(heights, &[covering(Some(sheet))]);

    assert_eq!(touched, None);

    is_as_if_made_whole(&changed, &ground, touched);
}
