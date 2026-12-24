use std::collections::BTreeMap;

use glam::{DVec3, Vec2, Vec3};
use laurus_core::Filled;

use super::{Blockout, Opening, Sort, Way};
use crate::along::{Draws, Strip};

const SIZE: DVec3 = DVec3::new(5.0, 3.0, 0.4);

fn doorway(through: Way, across: [f64; 2], up: [f64; 2]) -> Opening {
    Opening {
        through,
        across,
        up,
    }
}

fn strip_of(block: &Blockout) -> Strip {
    block.strip(&block.parts()[0])
}

fn volume_of(strip: &Strip) -> f64 {
    strip
        .indices
        .as_chunks::<3>()
        .0
        .iter()
        .map(|triangle| {
            let [a, b, c] = triangle
                .map(|corner| Vec3::from(strip.corners[corner as usize].position).as_dvec3());

            a.dot(b.cross(c)) / 6.0
        })
        .sum()
}

fn volume_filled(block: &Blockout) -> f64 {
    block
        .filled()
        .into_iter()
        .map(|filled| match filled {
            Filled::Box([least, most]) => (most - least).element_product(),

            Filled::Wedge([a, b, c, _, e, _]) => {
                (b - a).length() * (c - a).length() * (e - c).length() / 2.0
            }
        })
        .sum()
}

fn is_closed(strip: &Strip) -> bool {
    let mut edges: BTreeMap<[[u32; 3]; 2], i32> = BTreeMap::new();
    let place = |corner: u32| {
        strip.corners[corner as usize]
            .position
            .map(|along| (along + 0.0).to_bits())
    };

    for [a, b, c] in strip.indices.as_chunks::<3>().0 {
        for [from, to] in [[a, b], [b, c], [c, a]] {
            let [from, to] = [place(*from), place(*to)];

            if from < to {
                *edges.entry([from, to]).or_default() += 1;
            } else {
                *edges.entry([to, from]).or_default() -= 1;
            }
        }
    }

    edges.values().all(|times| *times == 0)
}

fn all_sorts() -> Vec<Blockout> {
    let openings = vec![
        doorway(Way::AlongZ, [-1.0, 0.0], [0.0, 2.1]),
        doorway(Way::AlongZ, [1.0, 2.0], [1.0, 2.0]),
        doorway(Way::AlongZ, [1.5, 9.0], [1.5, 2.5]),
        doorway(Way::AlongX, [-0.1, 0.1], [2.6, 2.8]),
    ];

    [
        Sort::Box {
            openings: Vec::new(),
        },
        Sort::Box { openings },
        Sort::Ramp,
        Sort::Stairs { steps: 1 },
        Sort::Stairs { steps: 7 },
    ]
    .into_iter()
    .map(|sort| Blockout::of(SIZE, sort, 1.0))
    .collect()
}

#[test]
fn every_sort_of_block_is_closed_faces_outward_and_is_as_large_seen_as_felt() {
    for block in all_sorts() {
        let strip = strip_of(&block);
        let seen = volume_of(&strip);

        assert!(is_closed(&strip), "{block:?}");
        assert!(
            (seen - volume_filled(&block)).abs() < 0.01,
            "{seen} against {} of {block:?}",
            volume_filled(&block)
        );
        assert!(strip.cooked().is_some());

        for [a, b, c] in strip.indices.as_chunks::<3>().0 {
            let [a, b, c] = [a, b, c].map(|corner| &strip.corners[*corner as usize]);

            let [p, q, r] = [a, b, c].map(|corner| Vec3::from(corner.position));

            let faces = (q - p).cross(r - p).normalize();

            assert!(faces.dot(Vec3::from(a.normal)) > 0.99, "{block:?}");
        }
    }
}

#[test]
fn a_picture_covers_as_many_metres_however_a_block_is_stretched() {
    for covers in [1.0, 2.5] {
        for size in [DVec3::new(1.0, 1.0, 1.0), DVec3::new(7.3, 2.2, 0.35)] {
            for sort in [
                Sort::Box {
                    openings: Vec::new(),
                },
                Sort::Ramp,
                Sort::Stairs { steps: 5 },
            ] {
                let strip = strip_of(&Blockout::of(size, sort, covers));

                for triangle in strip.indices.as_chunks::<3>().0 {
                    let corners = triangle.map(|corner| &strip.corners[corner as usize]);

                    for [from, to] in [[0, 1], [1, 2], [2, 0]] {
                        let [from, to] = [corners[from], corners[to]];

                        let metres = Vec3::from(from.position).distance(to.position.into());
                        let laid = Vec2::from(from.at).distance(to.at.into()) * covers as f32;

                        assert!((metres - laid).abs() < 2e-3, "{metres} against {laid}");
                    }
                }
            }
        }
    }
}

#[test]
fn a_doorway_leaves_two_piers_and_what_lies_over_it() {
    let wall = Blockout::of(
        SIZE,
        Sort::Box {
            openings: vec![doorway(Way::AlongZ, [-0.5, 0.5], [0.0, 2.1])],
        },
        1.0,
    );

    assert_eq!(wall.filled().len(), 3);
    assert!((volume_filled(&wall) - (5.0 * 3.0 - 2.1) * 0.4).abs() < 1e-9);
}

#[test]
fn an_opening_that_reaches_past_a_wall_or_lies_beside_it_cuts_what_there_is() {
    let cut = |across, up| {
        Blockout::of(
            SIZE,
            Sort::Box {
                openings: vec![doorway(Way::AlongZ, across, up)],
            },
            1.0,
        )
    };

    assert!((volume_filled(&cut([2.0, 9.0], [-4.0, 9.0])) - 4.5 * 3.0 * 0.4).abs() < 1e-9);
    assert!((volume_filled(&cut([6.0, 9.0], [0.0, 2.0])) - 6.0).abs() < 1e-9);
    assert!((volume_filled(&cut([1.0, 1.0], [0.0, 2.0])) - 6.0).abs() < 1e-9);
    assert!(cut([-9.0, 9.0], [-9.0, 9.0]).filled().is_empty());
    assert!(strip_of(&cut([-9.0, 9.0], [-9.0, 9.0])).indices.is_empty());
}

#[test]
fn a_block_is_named_by_all_that_makes_it_look_as_it_does() {
    let names: Vec<_> = all_sorts()
        .into_iter()
        .chain([
            Blockout::of(SIZE, Sort::Ramp, 2.0),
            Blockout::of(SIZE * 2.0, Sort::Ramp, 1.0),
        ])
        .map(|block| block.parts()[0].name)
        .collect();
    let mut told_apart = names.clone();

    told_apart.sort_unstable();
    told_apart.dedup();

    assert_eq!(told_apart.len(), names.len());
    assert_eq!(all_sorts()[1].parts()[0].name, names[1]);
}
