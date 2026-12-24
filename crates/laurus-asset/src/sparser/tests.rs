use std::f32::consts::{PI, TAU};

use glam::Vec3;
use laurus_core::{BYTES_OF_A_CORNER, Beside, Besides, Corner, Sets, packed_spot, packed_tint};

use super::{Loose, corners_of, packed, pieces_of};
use crate::{
    model::{Cut, Follows, Inside, Material, Mesh, Model, Placing, Reflects, Surface, Textured},
    tidied::ordered::misses,
};

const fn plain() -> Material {
    Material {
        colour: Textured {
            factor: [1.0; 4],
            texture: None,
        },
        surface: Surface::MetalAndRoughness {
            metalness: 0.0,
            roughness: 1.0,
            texture: None,
        },
        glow: Textured {
            factor: [0.0; 3],
            texture: None,
        },
        relief: Textured {
            factor: 1.0,
            texture: None,
        },
        cut: Cut::Nothing,
        transmission: 0.0,
        index: 1.5,
        inside: Inside::Nothing,
        lets_through: 0.0,
        reflects: Reflects::AS_ITS_INDEX_SAYS,
        sets: Sets::THE_CORNERS_OWN,
        said_to_be: None,
        sheen: None,
        seeps: None,
        coat: None,
        grain: None,
    }
}

fn strip(corners: &mut Vec<Corner>, indices: &mut Vec<u32>, root: Vec3, size: [f32; 2]) {
    let first = corners.len() as u32;
    let [wide, high] = size;

    corners.extend(
        [[0.0, 0.0], [wide, 0.0], [wide, high], [0.0, high]].map(|[x, y]| Corner {
            position: (root + Vec3::new(x, y, 0.0)).to_array(),
            normal: [0.0, 0.0, 1.0],
            tangent: [1.0, 0.0, 0.0, 1.0],
            at: [x, y],
        }),
    );
    indices.extend([0, 1, 2, 0, 2, 3].map(|corner| corner + first));
}

fn area_of(mesh: &Mesh) -> f32 {
    pieces_of(&corners_of(mesh), &mesh.indices)
        .iter()
        .map(|piece| piece.area)
        .sum()
}

fn bush() -> Mesh {
    let mut corners = Vec::new();
    let mut indices = Vec::new();

    strip(&mut corners, &mut indices, Vec3::ZERO, [0.2, 4.0]);

    for leaf in 0..800 {
        let turn = leaf as f32 * 2.399;
        let out = (leaf as f32 / 800.0).sqrt() * 2.0;

        let root = Vec3::new(
            turn.cos() * out,
            1.0 + (turn * 3.7).sin().abs() * 3.0,
            turn.sin() * out,
        );

        strip(&mut corners, &mut indices, root, [0.05, 0.1]);
    }

    packed(&corners, &Loose::default(), &indices, 3).expect("a mesh")
}

#[test]
fn a_sparser_mesh_has_the_share_asked_for_and_covers_as_much() {
    let bush = bush();

    for share in [0.5, 0.25, 0.1] {
        let sparser = bush.sparser(share).expect("a sparser one");
        let found = sparser.triangles() as f32 / bush.triangles() as f32;
        let covers = area_of(&sparser) / area_of(&bush);

        assert!((found - share).abs() < 0.03, "{found} for {share}");
        assert!((covers - 1.0).abs() < 0.12, "{covers} at {share}");
        assert_eq!(sparser.material, 3);
    }
}

#[test]
fn what_is_large_in_a_mesh_outlasts_what_is_small() {
    let sparser = bush().sparser(0.1).expect("a sparser one");

    let tallest = pieces_of(&corners_of(&sparser), &sparser.indices)
        .iter()
        .map(|piece| piece.area)
        .fold(0.0, f32::max);

    assert!((tallest - 0.8).abs() < 0.02, "{tallest}");
}

#[test]
fn what_is_left_of_a_mesh_grows_no_longer_than_a_part_of_it() {
    let bush = bush();

    for share in [0.1, 0.02, 0.008] {
        let sparser = bush.sparser(share).expect("a sparser one");
        let grown = sparser.grid.half / bush.grid.half;

        assert!(grown < 1.2, "{grown} at {share}");
    }
}

#[test]
fn long_blades_grow_wider_and_no_longer() {
    let mut corners = Vec::new();
    let mut indices = Vec::new();

    for blade in 0..64 {
        strip(
            &mut corners,
            &mut indices,
            Vec3::new((blade % 8) as f32 * 0.1, 0.0, (blade / 8) as f32 * 0.1),
            [0.01, 1.0],
        );
    }

    let sparser = packed(&corners, &Loose::default(), &indices, 0)
        .and_then(|tuft| tuft.sparser(0.25))
        .expect("a sparser one");

    let heights = corners_of(&sparser);
    let [least, most] = heights
        .iter()
        .fold([f32::MAX, f32::MIN], |[least, most], corner| {
            [least.min(corner.position[1]), most.max(corner.position[1])]
        });

    assert!(
        least.abs() < 1e-3 && (most - 1.0).abs() < 1e-3,
        "{least} {most}"
    );
    assert!((area_of(&sparser) - 0.64).abs() < 0.05);
}

#[test]
fn what_is_of_one_piece_is_not_made_sparser() {
    let mut corners = Vec::new();
    let mut indices = Vec::new();

    strip(&mut corners, &mut indices, Vec3::ZERO, [1.0, 1.0]);

    let whole = packed(&corners, &Loose::default(), &indices, 0).expect("a mesh");

    assert!(whole.sparser(0.1).is_none());
}

#[test]
fn a_model_becomes_a_mesh_a_material_with_all_of_it_where_it_was_placed() {
    let mut corners = Vec::new();
    let mut indices = Vec::new();

    strip(&mut corners, &mut indices, Vec3::ZERO, [1.0, 2.0]);

    let mesh = |material| packed(&corners, &Loose::default(), &indices, material).expect("a mesh");
    let placed = |mesh, at: [f32; 3], flip: f32| Placing {
        mesh,
        rows: [
            [flip, 0.0, 0.0, at[0]],
            [0.0, 1.0, 0.0, at[1]],
            [0.0, 0.0, 1.0, at[2]],
        ],
        follows: Follows::Nothing,
        morphs: None,
    };

    let model = Model {
        materials: vec![plain(); 2],
        meshes: vec![mesh(0), mesh(1)],
        placings: vec![
            placed(0, [0.0; 3], 1.0),
            placed(1, [5.0, 0.0, 0.0], 1.0),
            placed(0, [0.0, 3.0, 0.0], -1.0),
        ],
        ..Model::default()
    };
    let whole = model.as_one_thing();

    assert_eq!(whole.len(), 2);
    assert_eq!([whole[0].triangles(), whole[1].triangles()], [4, 2]);

    let reach = corners_of(&whole[0]).iter().fold(
        [Vec3::INFINITY, Vec3::NEG_INFINITY],
        |[least, most], corner| {
            let place = Vec3::from(corner.position);

            [least.min(place), most.max(place)]
        },
    );

    assert!(reach[0].abs_diff_eq(Vec3::new(-1.0, 0.0, 0.0), 1e-3));
    assert!(reach[1].abs_diff_eq(Vec3::new(1.0, 5.0, 0.0), 1e-3));

    for piece in pieces_of(&corners_of(&whole[0]), &whole[0].indices) {
        assert!(piece.toward.z > 0.0, "{:?}", piece.toward);
    }
}

#[test]
fn a_thing_of_one_piece_is_made_of_fewer_triangles_and_keeps_its_shape() {
    let mut corners = Vec::new();
    let mut indices = Vec::new();

    const ROUND: u32 = 48;

    for (ring, side) in (0..=ROUND).flat_map(|ring| (0..=ROUND).map(move |side| (ring, side))) {
        let [down, round] = [
            ring as f32 / ROUND as f32 * PI,
            side as f32 / ROUND as f32 * TAU,
        ];

        let out = Vec3::new(
            down.sin() * round.cos(),
            down.cos(),
            down.sin() * round.sin(),
        );

        corners.push(Corner {
            position: out.to_array(),
            normal: out.to_array(),
            tangent: [-round.sin(), 0.0, round.cos(), 1.0],
            at: [side as f32 / ROUND as f32, ring as f32 / ROUND as f32],
        });

        if ring < ROUND && side < ROUND {
            let first = ring * (ROUND + 1) + side;
            let below = first + ROUND + 1;

            indices.extend([first, first + 1, below, below, first + 1, below + 1]);
        }
    }

    let ball = packed(&corners, &Loose::default(), &indices, 0).expect("a ball");
    let coarse = ball.coarser(0.1).expect("a coarser one");

    let share = coarse.triangles() as f32 / ball.triangles() as f32;

    assert!((0.05..=0.1).contains(&share), "{share}");
    assert!((area_of(&coarse) / area_of(&ball) - 1.0).abs() < 0.12);

    for corner in corners_of(&coarse) {
        let place = Vec3::from(corner.position);

        assert!((0.8..=1.001).contains(&place.length()), "{place}");
        assert!(Vec3::from(corner.normal).dot(place.normalize()) > 0.8);
    }

    assert!(coarse.coarser(1.0).is_none());
}

fn with_its_place_beside(mesh: Mesh) -> Mesh {
    let bytes = corners_of(&mesh)
        .into_iter()
        .flat_map(|corner| {
            let [x, y, z] = corner.position;

            packed_tint([0.5 + x / 8.0, 0.5 + y / 8.0, 0.5 + z / 8.0, 1.0])
                .into_iter()
                .chain(packed_spot([x, y]))
        })
        .collect();

    Mesh {
        besides: Besides {
            what: Beside {
                is_tinted: true,
                sets: 1,
            },
            bytes,
        },
        ..mesh
    }
}

#[test]
fn what_stands_beside_the_corners_comes_along_into_a_lighter_mesh() {
    let bush = with_its_place_beside(bush());

    let coarser = bush.coarser(0.3).expect("a coarser one");
    let sparser = bush.sparser(0.3).expect("a sparser one");

    assert!(coarser.besides.is_for(corners_of(&coarser).len()));
    assert!(sparser.besides.is_for(corners_of(&sparser).len()));

    let was: Vec<_> = (0..corners_of(&bush).len())
        .map(|corner| bush.besides.of_corner(corner))
        .collect();

    for corner in 0..corners_of(&sparser).len() {
        assert!(was.contains(&sparser.besides.of_corner(corner)));
    }

    for (number, corner) in corners_of(&coarser).iter().enumerate() {
        let [red, ..] = coarser.besides.tint(number);
        let [x, _] = coarser.besides.spot(number, 1).expect("a second set");

        assert!((x - corner.position[0]).abs() < 0.3, "{x} at {corner:?}");
        assert!(((red - 0.5) * 8.0 - x).abs() < 1e-2);
    }
}

#[test]
fn a_mesh_with_nothing_beside_it_is_white_and_read_by_its_own_coordinates_among_those_with_more() {
    let mut corners = Vec::new();
    let mut indices = Vec::new();

    strip(&mut corners, &mut indices, Vec3::ZERO, [1.0, 2.0]);

    let plainly = packed(&corners, &Loose::default(), &indices, 0).expect("a mesh");

    let placed = |mesh| Placing {
        mesh,
        rows: [
            [1.0, 0.0, 0.0, mesh as f32 * 5.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
        ],
        follows: Follows::Nothing,
        morphs: None,
    };
    let model = Model {
        materials: vec![plain()],
        meshes: vec![plainly.clone(), with_its_place_beside(plainly)],
        placings: vec![placed(0), placed(1)],
        ..Model::default()
    };

    let whole = model.as_one_thing();
    let half = corners.len();

    assert!(whole[0].besides.is_for(half * 2));

    for (number, corner) in corners_of(&whole[0]).iter().enumerate() {
        let [x, y, _] = corner.position;
        let is_the_first = number < half;

        let spot = whole[0].besides.spot(number, 1).expect("a second set");
        let wanted = if is_the_first {
            corner.at
        } else {
            [x - 5.0, y]
        };

        assert_eq!(whole[0].besides.tint(number) == [1.0; 4], is_the_first);
        assert!(
            spot.iter()
                .zip(wanted)
                .all(|(found, wanted)| (found - wanted).abs() < 2e-3)
        );
    }
}

#[test]
fn what_is_made_lighter_is_in_clumps_and_in_the_order_the_cache_is_kind_to() {
    let (mut corners, mut indices) = (Vec::new(), Vec::new());

    for number in 0..1200 {
        let at = Vec3::new((number * 7 % 40) as f32, 0.0, (number * 13 % 30) as f32);

        strip(&mut corners, &mut indices, at, [0.4, 0.6]);
    }

    indices
        .as_chunks_mut::<3>()
        .0
        .sort_by_key(|triangle| (triangle[0] * 31 + triangle[2]) * 7919 % 4801);

    let shuffled = misses(&indices, corners.len());
    let whole = packed(&corners, &Loose::default(), &indices, 0).expect("a mesh");
    let lighter = whole.lighter(0.5).expect("a lighter one");

    for mesh in [&whole, &lighter] {
        let count = mesh.corners.len() / BYTES_OF_A_CORNER;
        let in_clumps: u32 = mesh.clumps.iter().map(|clump| clump.indices).sum();

        let mut met = 0;

        for index in &mesh.indices {
            assert!(*index <= met);

            met = met.max(index + 1);
        }

        assert!(mesh.clumps.len() > 1);
        assert_eq!(in_clumps as usize, mesh.indices.len());
        assert_eq!(misses(&mesh.indices, count), count as u64);
    }

    assert_eq!(whole.triangles(), indices.len() / 3);
    assert!(misses(&whole.indices, corners.len()) < shuffled);
}
