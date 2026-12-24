use std::{
    collections::{BTreeMap, BTreeSet},
    f32::consts::{PI, TAU},
};

use glam::Vec3;
use laurus_core::{
    BYTES_OF_A_CORNER, BYTES_OF_A_HOLD, Beside, Besides, Corner, Hold, Sets, packed_spot,
    packed_tint,
};

use super::{Place, Rough, STEPS_OF_A_REPEAT, Spots, Tidied, place_of};
use crate::model::{Cut, Inside, Material, Mesh, Reflects, Surface, Textured};

const SIDE_OF_THE_SHEET: u32 = 48;
const MISSES_OF_A_GOOD_ORDER: f32 = 0.8;

const fn solid() -> Material {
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

const fn in_relief() -> Material {
    Material {
        relief: Textured {
            factor: 1.0,
            texture: Some(0),
        },
        ..solid()
    }
}

struct Dice(u64);

impl Dice {
    fn rolled(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn under(&mut self, most: usize) -> usize {
        (self.rolled() % most as u64) as usize
    }
}

fn shuffled(indices: &mut [u32]) {
    let mut dice = Dice(0x9e37_79b9_7f4a_7c15);
    let (triangles, _) = indices.as_chunks_mut::<3>();

    for last in (1..triangles.len()).rev() {
        triangles.swap(last, dice.under(last + 1));
    }
}

fn rough(places: Vec<[f32; 3]>, indices: Vec<u32>) -> Rough {
    let normals = places
        .iter()
        .map(|place| Vec3::from(*place).normalize_or(Vec3::Y))
        .collect();

    Rough {
        at: places.iter().map(|[x, _, z]| [*x, *z]).collect(),
        normals: Some(normals),
        tangents: None,
        holds: Vec::new(),
        besides: Besides::default(),
        places,
        indices,
        morphs: Vec::new(),
        spots: Spots::Exactly,
    }
}

fn sheet() -> Rough {
    let across = SIDE_OF_THE_SHEET + 1;
    let places = (0..across * across)
        .map(|corner| {
            let [x, z] = [corner % across, corner / across].map(|step| step as f32 * 0.1);

            [x, (x * 2.0).sin() * z.cos() * 0.3, z]
        })
        .collect();
    let mut indices: Vec<u32> = (0..SIDE_OF_THE_SHEET * SIDE_OF_THE_SHEET)
        .flat_map(|square| {
            let first = square / SIDE_OF_THE_SHEET * across + square % SIDE_OF_THE_SHEET;

            [0, across, 1, 1, across, across + 1].map(|corner| first + corner)
        })
        .collect();

    shuffled(&mut indices);

    rough(places, indices)
}

fn ball(round: u32, rings: u32) -> Rough {
    let mut places = vec![[0.0, 1.0, 0.0], [0.0, -1.0, 0.0]];
    let mut indices = Vec::new();

    for ring in 1..rings {
        let (out, up) = (ring as f32 / rings as f32 * PI).sin_cos();

        places.extend((0..round).map(|step| {
            let (z, x) = (step as f32 / round as f32 * TAU).sin_cos();

            [x * out, up, z * out]
        }));
    }

    let corner = |ring: u32, step: u32| match ring {
        0 => 0,
        _ if ring == rings => 1,
        _ => 2 + (ring - 1) * round + step % round,
    };

    for ring in 0..rings {
        for step in 0..round {
            let [a, b] = [corner(ring, step), corner(ring, step + 1)];
            let [c, d] = [corner(ring + 1, step), corner(ring + 1, step + 1)];

            if a != b {
                indices.extend([a, b, c]);
            }

            if c != d {
                indices.extend([b, d, c]);
            }
        }
    }

    rough(places, indices)
}

fn made(rough: Rough, material: &Material) -> (Mesh, Tidied) {
    let (mesh, report) = rough.tidied(material, 0);

    (mesh.expect("a mesh with something left of it"), report)
}

fn places_in(mesh: &Mesh) -> Vec<[Place; 3]> {
    let (corners, _) = mesh.corners.as_chunks();

    mesh.indices
        .as_chunks::<3>()
        .0
        .iter()
        .map(|triangle| triangle.map(|corner| place_of(&corners[corner as usize])))
        .collect()
}

fn places_on_the_grid_of(mesh: &Mesh, rough: &Rough) -> Vec<[Place; 3]> {
    rough
        .indices
        .as_chunks::<3>()
        .0
        .iter()
        .map(|triangle| {
            triangle.map(|corner| {
                place_of(&mesh.grid.packed(&Corner {
                    position: rough.places[corner as usize],
                    normal: [0.0, 1.0, 0.0],
                    tangent: [1.0, 0.0, 0.0, 1.0],
                    at: [0.0; 2],
                }))
            })
        })
        .collect()
}

fn in_one_order(mut triangle: [Place; 3]) -> [Place; 3] {
    triangle.sort_unstable();

    triangle
}

fn is_collapsed([a, b, c]: &[Place; 3]) -> bool {
    a == b || b == c || c == a
}

fn edges_of_only_one(triangles: &[[Place; 3]]) -> BTreeSet<[Place; 2]> {
    let mut beside: BTreeMap<[Place; 2], usize> = BTreeMap::new();

    for [a, b, c] in triangles {
        for [from, to] in [[a, b], [b, c], [c, a]] {
            *beside.entry([*from.min(to), *from.max(to)]).or_default() += 1;
        }
    }

    beside
        .into_iter()
        .filter(|(_, triangles)| *triangles == 1)
        .map(|(edge, _)| edge)
        .collect()
}

fn copied(rough: &Rough) -> Rough {
    Rough {
        places: rough.places.clone(),
        normals: rough.normals.clone(),
        tangents: rough.tangents.clone(),
        at: rough.at.clone(),
        holds: rough.holds.clone(),
        besides: rough.besides.clone(),
        indices: rough.indices.clone(),
        morphs: Vec::new(),
        spots: Spots::Exactly,
    }
}

#[test]
fn a_tidied_surface_is_the_one_it_was_given_within_what_it_says() {
    for source in [sheet(), ball(96, 64), ball(7, 5)] {
        for material in [solid(), in_relief()] {
            let (mesh, report) = made(copied(&source), &material);
            let stays: BTreeSet<[Place; 3]> =
                places_in(&mesh).into_iter().map(in_one_order).collect();
            let was: BTreeSet<[Place; 3]> = places_on_the_grid_of(&mesh, &source)
                .into_iter()
                .filter(|triangle| !is_collapsed(triangle))
                .map(in_one_order)
                .collect();

            assert_eq!(stays, was);
            assert_eq!(report.moved_at_most, mesh.grid.moves_a_place_at_most());
            assert!(report.moved_at_most < 2e-4, "{report:?}");

            for place in &source.places {
                let back = mesh.grid.unpacked(&mesh.grid.packed(&Corner {
                    position: *place,
                    normal: [0.0, 1.0, 0.0],
                    tangent: [1.0, 0.0, 0.0, 1.0],
                    at: [0.0; 2],
                }));

                assert!(
                    Vec3::from(back.position).distance(Vec3::from(*place)) <= report.moved_at_most
                );
            }
        }
    }
}

#[test]
fn every_index_is_in_its_clump_and_no_triangle_has_two_corners_in_one_place() {
    for source in [sheet(), ball(96, 64), ball(7, 5)] {
        let (mesh, report) = made(source, &in_relief());

        assert_eq!(report.clumps, mesh.clumps.len() as u64);
        assert!(!places_in(&mesh).iter().any(is_collapsed));

        for clump in mesh.each_clump() {
            let corners = (clump.corners.len() / BYTES_OF_A_CORNER) as u32;
            let named: BTreeSet<u32> = clump.indices.iter().copied().collect();

            assert!(named.into_iter().eq(0..corners));
        }
    }
}

#[test]
fn a_shuffled_sheet_is_put_in_an_order_the_cache_is_kind_to() {
    let triangles = (SIDE_OF_THE_SHEET * SIDE_OF_THE_SHEET * 2) as f32;
    let (_, report) = made(sheet(), &solid());

    assert!(report.misses.before as f32 > triangles * 2.5, "{report:?}");
    assert!(
        (report.misses.after as f32) < triangles * MISSES_OF_A_GOOD_ORDER,
        "{report:?}"
    );
}

#[test]
fn a_closed_surface_stays_closed_when_what_is_flat_or_double_is_dropped() {
    let mut source = ball(64, 48);

    for place in &mut source.places {
        place[0] *= 30.0;
    }

    let faces: Vec<[u32; 3]> = source.indices.as_chunks::<3>().0.to_vec();

    for [a, b, c] in faces.iter().step_by(5) {
        let nudged = source.places.len() as u32;

        source.places.push(source.places[*a as usize]);
        source.at.push([7.0; 2]);

        if let Some(normals) = &mut source.normals {
            normals.push(Vec3::X);
        }

        source.indices.extend(
            [
                [*a, *b, *a],
                [*b, *a, nudged],
                [*a, *b, *c],
                [*c, *b, nudged],
            ]
            .as_flattened(),
        );
    }

    shuffled(&mut source.indices);

    let (mesh, report) = made(source, &solid());
    let triangles = places_in(&mesh);

    assert_eq!(triangles.len(), faces.len());
    assert!(mesh.clumps.len() > 1);
    assert_eq!(report.collapsed, faces.len().div_ceil(5) as u64 * 2);
    assert_eq!(report.doubled, faces.len().div_ceil(5) as u64 * 2);
    assert_eq!(edges_of_only_one(&triangles), BTreeSet::new());
}

#[test]
fn a_flat_triangle_that_fills_the_seam_between_one_long_edge_and_two_short_ones_stays() {
    let places = vec![
        [-1.0, 0.0, 0.0],
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, -1.0, 0.0],
    ];
    let above = [0, 2, 3];
    let below = [[1, 0, 4], [2, 1, 4]];
    let between = [0, 1, 2];

    let source = rough(
        places,
        [above, below[0], below[1], between].as_flattened().to_vec(),
    );
    let (mesh, report) = made(source, &solid());

    assert_eq!(mesh.triangles(), 4);
    assert_eq!(report.collapsed, 0);
    assert_eq!(edges_of_only_one(&places_in(&mesh)).len(), 4);
}

#[test]
fn what_lies_under_another_goes_only_where_it_could_not_be_seen() {
    let places = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]].repeat(2);
    let same = || rough(places.clone(), vec![0, 1, 2, 4, 3, 5]);
    let otherwise_pictured = || {
        let mut source = same();

        source.at[3] = [9.0; 2];

        source
    };
    let left = |source: Rough, material: Material| made(source, &material).0.triangles();
    let cut = Material {
        cut: Cut::Below(0.5),
        ..solid()
    };
    let faint = Material {
        cut: Cut::ByChance,
        ..solid()
    };
    let clear = Material {
        transmission: 1.0,
        ..solid()
    };

    assert_eq!(left(same(), solid()), 1);
    assert_eq!(left(otherwise_pictured(), solid()), 1);
    assert_eq!(left(same(), cut), 1);
    assert_eq!(left(otherwise_pictured(), cut), 2);
    assert_eq!(left(same(), faint), 2);
    assert_eq!(left(same(), clear), 2);
}

#[test]
fn corners_are_one_only_where_they_are_alike_in_all_that_is_read_of_them() {
    let quad = || {
        let places = [
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
            [0.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
        ];
        let mut source = rough(places.to_vec(), vec![0, 1, 2, 3, 4, 5]);

        source.normals = Some(vec![Vec3::Z; 6]);
        source.tangents = Some(vec![[1.0, 0.0, 0.0, 1.0]; 6]);

        source
    };
    let corners = |source: Rough, material: Material| made(source, &material).1.corners.after;

    let mut turned = quad();
    let mut pictured = quad();
    let mut leaning = quad();

    turned.normals.as_mut().expect("normals")[3] = Vec3::X;
    pictured.at[3] = [0.5; 2];
    leaning.tangents.as_mut().expect("tangents")[3] = [0.0, 1.0, 0.0, 1.0];

    assert_eq!(corners(quad(), in_relief()), 4);
    assert_eq!(corners(turned, solid()), 5);
    assert_eq!(corners(pictured, solid()), 5);
    assert_eq!(corners(copied(&leaning), in_relief()), 5);
    assert_eq!(corners(leaning, solid()), 5);
}

#[test]
fn a_mesh_that_lies_on_a_picture_has_tangents_though_its_own_material_has_no_relief() {
    let leaned = |mesh: &Mesh| -> Vec<[f32; 4]> {
        mesh.corners
            .as_chunks()
            .0
            .iter()
            .map(|corner| mesh.grid.unpacked(corner).tangent)
            .collect()
    };
    let (plain, report) = made(sheet(), &solid());
    let (relieved, _) = made(sheet(), &in_relief());

    assert_eq!(report.given_tangents, 1);
    assert_eq!(leaned(&plain), leaned(&relieved));

    let mut on_no_picture = sheet();

    on_no_picture.at.fill([0.0; 2]);

    assert_eq!(made(on_no_picture, &solid()).1.given_tangents, 0);
}

#[test]
fn holds_follow_their_corners_and_keep_apart_what_moves_apart() {
    let hold_of = |corner: usize| {
        Hold {
            joints: [(corner % 5) as u16, 5, 0, 0],
            shares: [0.75, 0.25, 0.0, 0.0],
        }
        .packed()
    };
    let mut source = ball(48, 32);

    source.holds = (0..source.places.len()).map(hold_of).collect();
    shuffled(&mut source.indices);

    let first = source.indices[0] as usize;
    let twin = source.places.len() as u32;

    source.places.push(source.places[first]);
    source.at.push(source.at[first]);
    source.holds.push(hold_of(first + 1));

    if let Some(normals) = &mut source.normals {
        normals.push(normals[first]);
    }

    source
        .indices
        .extend([twin, source.indices[1], source.indices[2]]);

    let (mesh, report) = made(copied(&source), &solid());
    let (corners, _) = mesh.corners.as_chunks::<BYTES_OF_A_CORNER>();
    let (holds, rest) = mesh.holds.as_chunks::<BYTES_OF_A_HOLD>();
    let mut wanted: BTreeMap<Place, BTreeSet<[u8; BYTES_OF_A_HOLD]>> = BTreeMap::new();

    for (triangle, places) in source
        .indices
        .as_chunks::<3>()
        .0
        .iter()
        .zip(places_on_the_grid_of(&mesh, &source))
    {
        for (corner, place) in triangle.iter().zip(places) {
            wanted
                .entry(place)
                .or_default()
                .insert(source.holds[*corner as usize]);
        }
    }

    let mut held: BTreeMap<Place, BTreeSet<[u8; BYTES_OF_A_HOLD]>> = BTreeMap::new();

    for (corner, hold) in corners.iter().zip(holds) {
        held.entry(place_of(corner)).or_default().insert(*hold);
    }

    assert!(rest.is_empty());
    assert_eq!(corners.len(), holds.len());
    assert_eq!(held, wanted);
    assert_eq!(report.doubled, 0);
    assert_eq!(mesh.clumps.len(), 1);
}

#[test]
fn tangents_run_along_the_picture_and_turn_over_where_it_is_mirrored() {
    let places = vec![
        [-1.0, 0.0, 0.0],
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [-1.0, 1.0, 0.0],
        [0.0, 1.0, 0.0],
        [1.0, 1.0, 0.0],
    ];
    let source = Rough {
        at: places
            .iter()
            .map(|place: &[f32; 3]| [place[0].abs(), 1.0 - place[1]])
            .collect(),
        normals: Some(vec![Vec3::Z; 6]),
        tangents: None,
        holds: Vec::new(),
        besides: Besides::default(),
        places,
        indices: vec![0, 1, 4, 0, 4, 3, 1, 2, 5, 1, 5, 4],
        morphs: Vec::new(),
        spots: Spots::Exactly,
    };

    let (mesh, report) = made(source, &in_relief());
    let (corners, _) = mesh.corners.as_chunks();

    assert_eq!(report.given_tangents, 1);
    assert_eq!(corners.len(), 8);

    for triangle in mesh.indices.as_chunks::<3>().0 {
        let corners = triangle.map(|corner| mesh.grid.unpacked(&corners[corner as usize]));
        let middle = corners.iter().map(|corner| corner.position[0]).sum::<f32>();

        for corner in corners {
            let [x, y, z, handed] = corner.tangent;

            let along = Vec3::new(x, y, z);
            let up_the_picture = Vec3::from(corner.normal).cross(along) * handed;

            assert!(
                along.distance(Vec3::X * middle.signum()) < 1e-3,
                "{corner:?}"
            );
            assert!(up_the_picture.distance(Vec3::Y) < 1e-3, "{corner:?}");
        }
    }
}

fn with_beside(rough: Rough, of_corner: impl Fn(usize) -> ([f32; 4], [f32; 2])) -> Rough {
    let bytes = (0..rough.places.len()).flat_map(|corner| {
        let (tint, spot) = of_corner(corner);

        packed_tint(tint).into_iter().chain(packed_spot(spot))
    });

    Rough {
        besides: Besides {
            what: Beside {
                is_tinted: true,
                sets: 1,
            },
            bytes: bytes.collect(),
        },
        ..rough
    }
}

#[test]
fn what_stands_beside_a_corner_stays_beside_it_through_the_tidying() {
    let source = sheet();
    let reach = SIDE_OF_THE_SHEET as f32 * 0.1;
    let places = source.places.clone();

    let source = with_beside(source, |corner| {
        let [x, _, z] = places[corner];

        ([x / reach, 0.5, z / reach, 1.0], [-x, z * 2.0])
    });
    let (mesh, report) = made(source, &solid());
    let (corners, _) = mesh.corners.as_chunks();

    assert_eq!(report.triangles.after, report.triangles.before);
    assert!(mesh.besides.is_for(corners.len()));

    for (number, corner) in corners.iter().enumerate() {
        let [x, _, z] = mesh.grid.unpacked(corner).position;
        let [red, _, blue, _] = mesh.besides.tint(number);
        let spot = mesh.besides.spot(number, 1).expect("a second set");

        assert!((red * reach - x).abs() < 1e-3 && (blue * reach - z).abs() < 1e-3);
        assert!((spot[0] + x).abs() < 1e-3 && (spot[1] - z * 2.0).abs() < 1e-3);
    }
}

#[test]
fn corners_that_differ_only_in_what_stands_beside_them_are_not_one() {
    let square = |second: [f32; 4]| {
        let places = [[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [1.0, 1.0, 0.0]];
        let corners = [0, 1, 2, 2, 1, 3];

        let mut source = rough(
            corners.map(|corner| places[corner]).to_vec(),
            (0..6).collect(),
        );

        source.normals = Some(vec![Vec3::Z; 6]);

        with_beside(source, |corner| {
            (if corner < 3 { [1.0; 4] } else { second }, [0.0; 2])
        })
    };
    let corners_of_one = |second| {
        let (mesh, _) = made(square(second), &solid());

        mesh.corners.len() / BYTES_OF_A_CORNER
    };

    assert_eq!(corners_of_one([1.0; 4]), 4);
    assert_eq!(corners_of_one([1.0, 0.0, 0.0, 1.0]), 6);
}

#[test]
fn tangents_run_along_the_coordinates_the_relief_is_read_by() {
    let places = vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [1.0, 1.0, 0.0]];
    let mut source = rough(places.clone(), vec![0, 1, 2, 2, 1, 3]);

    source.normals = Some(vec![Vec3::Z; 4]);
    source.at = places.iter().map(|[x, y, _]| [*x, -y]).collect();

    let source = with_beside(source, |corner| {
        let [x, y, _] = places[corner];

        ([1.0; 4], [y, x])
    });
    let along_for = |set| {
        let material = Material {
            sets: Sets {
                relief: set,
                ..Sets::THE_CORNERS_OWN
            },
            ..in_relief()
        };
        let (mesh, _) = made(copied(&source), &material);
        let [x, y, z, _] = mesh
            .grid
            .unpacked(mesh.corners.first_chunk().expect("a corner"))
            .tangent;

        Vec3::new(x, y, z)
    };

    assert!(along_for(0).distance(Vec3::X) < 1e-3);
    assert!(along_for(1).distance(Vec3::Y) < 1e-3);
}

#[test]
fn a_mesh_without_normals_is_flat_and_the_tangents_it_came_with_are_made_again() {
    let mut source = ball(8, 6);

    source.normals = None;
    source.tangents = Some(vec![[0.0; 4]; source.places.len()]);

    let (mesh, report) = made(source, &in_relief());
    let (corners, _) = mesh.corners.as_chunks();

    assert_eq!(report.given_normals, 1);

    for triangle in mesh.indices.as_chunks::<3>().0 {
        let corners = triangle.map(|corner| mesh.grid.unpacked(&corners[corner as usize]));
        let [a, b, c] = corners.map(|corner| Vec3::from(corner.position));

        let faces = (b - a).cross(c - a).normalize();

        for corner in corners {
            let [x, y, z, _] = corner.tangent;

            assert!(faces.dot(Vec3::from(corner.normal)) > 0.999, "{corner:?}");
            assert!(faces.dot(Vec3::new(x, y, z)).abs() < 0.01, "{corner:?}");
        }
    }
}

#[test]
fn a_mesh_is_clumped_where_it_lies_apart_and_one_that_is_held_is_not() {
    let two_balls = || {
        let mut source = ball(24, 16);

        let corners = source.places.len() as u32;
        let beside: Vec<[f32; 3]> = source
            .places
            .iter()
            .map(|[x, y, z]| [x + 50.0, *y, *z])
            .collect();

        source.places.extend(beside);
        source.at.extend_from_within(..);
        source
            .normals
            .as_mut()
            .expect("normals")
            .extend_from_within(..);

        let indices: Vec<u32> = source.indices.iter().map(|index| index + corners).collect();

        source.indices.extend(indices);
        shuffled(&mut source.indices);

        source
    };
    let held = || {
        let mut source = two_balls();

        source.holds = vec![Hold::FIRST.packed(); source.places.len()];

        source
    };
    let (apart, _) = made(two_balls(), &solid());

    for clump in apart.each_clump() {
        let (corners, _) = clump.corners.as_chunks();
        let sides: BTreeSet<bool> = corners
            .iter()
            .map(|corner| apart.grid.unpacked(corner).position[0] > 25.0)
            .collect();

        assert_eq!(sides.len(), 1);
    }

    assert!(apart.clumps.len() >= 2);
    assert_eq!(made(held(), &solid()).0.clumps.len(), 1);
    assert_eq!(made(ball(7, 5), &solid()).0.clumps.len(), 1);
}

#[test]
fn corners_nothing_names_are_gone_and_do_not_widen_the_grid() {
    let mut source = ball(8, 6);

    source.places.push([4000.0; 3]);
    source.at.push([0.0; 2]);
    source.at.fill([0.0; 2]);
    source.normals.as_mut().expect("normals").push(Vec3::Y);

    let (mesh, report) = made(source, &solid());

    assert_eq!(report.corners.after + 1, report.corners.before);
    assert!(mesh.grid.half <= 1.0);
}

#[test]
fn a_mesh_with_nothing_but_flat_triangles_is_no_mesh() {
    let source = rough(vec![[0.0; 3], [1.0; 3]], vec![0, 1, 0, 1, 1, 0]);
    let (mesh, report) = source.tidied(&in_relief(), 0);

    assert_eq!(mesh, None);
    assert_eq!(report.collapsed, 2);
    assert_eq!(report.triangles.after, 0);
}

#[test]
fn a_fan_of_thousands_round_one_corner_is_given_tangents_all_the_same() {
    const BLADES: u32 = 3000;

    let round = |step: u32| {
        let (z, x) = (step as f32 / BLADES as f32 * TAU).sin_cos();

        [x, 0.0, z]
    };
    let places = [[0.0; 3]]
        .into_iter()
        .chain((0..BLADES).map(round))
        .collect();
    let indices = (0..BLADES)
        .flat_map(|step| [0, 1 + (step + 1) % BLADES, 1 + step])
        .collect();

    let mut source = rough(places, indices);

    source.normals = Some(vec![Vec3::Y; source.places.len()]);

    let (mesh, _) = made(source, &in_relief());
    let (corners, _) = mesh.corners.as_chunks();

    for corner in corners {
        let [x, y, z, _] = mesh.grid.unpacked(corner).tangent;

        assert!(Vec3::new(x, y, z).distance(Vec3::X) < 1e-2);
    }
}

#[test]
fn no_number_a_file_can_hold_stops_a_mesh_from_being_tidied() {
    const NUMBERS: [f32; 12] = [
        0.0,
        -0.0,
        1.0,
        -1.0,
        0.5,
        3.0,
        1e-40,
        1e-20,
        1e18,
        -1e18,
        f32::MIN_POSITIVE,
        f32::EPSILON,
    ];

    let mut dice = Dice(7);

    for _ in 0..4000 {
        let corners = 1 + dice.under(9);
        let triangles = 1 + dice.under(14);
        let mut number = || NUMBERS[dice.under(NUMBERS.len())];

        let places: Vec<[f32; 3]> = (0..corners).map(|_| [0; 3].map(|_| number())).collect();
        let at = (0..corners).map(|_| [0; 2].map(|_| number())).collect();
        let normals = (0..corners)
            .map(|_| Vec3::from([0; 3].map(|_| number())).normalize_or(Vec3::Y))
            .collect();
        let indices = (0..triangles * 3)
            .map(|_| dice.under(corners) as u32)
            .collect();

        let source = Rough {
            places,
            normals: (dice.under(3) > 0).then_some(normals),
            tangents: None,
            at,
            holds: Vec::new(),
            besides: Besides::default(),
            indices,
            morphs: Vec::new(),
            spots: Spots::Exactly,
        };

        let (mesh, report) = source.tidied(&in_relief(), 0);

        assert_eq!(
            report.triangles.before,
            report.triangles.after + report.collapsed + report.doubled
        );

        let Some(mesh) = mesh else {
            continue;
        };
        let (corners, _) = mesh.corners.as_chunks();

        for corner in corners {
            let corner = mesh.grid.unpacked(corner);

            assert!(corner.tangent.into_iter().all(f32::is_finite));
            assert!(corner.position.into_iter().all(f32::is_finite));
        }
    }
}

#[test]
fn coordinates_are_kept_in_fine_steps_unless_they_are_to_be_exact() {
    let farthest = 0.5 / STEPS_OF_A_REPEAT;
    let source = sheet();
    let places = source.places.clone();
    let own = |[x, _, z]: [f32; 3]| [x * 0.317 - 1.0, z * 0.113];

    let mut source = with_beside(source, |corner| ([1.0; 4], [900.001, places[corner][0]]));

    source.at = places.iter().copied().map(own).collect();

    let spots_under = |spots| {
        let (mesh, report) = made(
            Rough {
                spots,
                ..copied(&source)
            },
            &solid(),
        );
        let (corners, _) = mesh.corners.as_chunks();

        let spots: Vec<[[f32; 2]; 2]> = (0..)
            .zip(corners)
            .map(|(number, corner)| {
                let beside = mesh.besides.spot(number, 1).expect("a second set");

                [mesh.grid.unpacked(corner).at, beside]
            })
            .collect();

        (spots, report.slid_at_most)
    };
    let (exact, none) = spots_under(Spots::Exactly);
    let (stepped, slid) = spots_under(Spots::InFineSteps);

    assert_eq!(none, 0.0);
    assert!(slid > 0.0 && slid <= farthest, "{slid}");
    assert!(
        source
            .at
            .iter()
            .all(|at| exact.iter().any(|[own, _]| own == at))
    );
    assert_eq!(exact.len(), stepped.len());

    for [own, beside] in &stepped {
        let in_steps = [own[0], own[1], beside[1]].map(|along| along * STEPS_OF_A_REPEAT);

        assert!(in_steps.iter().all(|steps| steps.fract() == 0.0));
        assert_eq!(beside[0], 900.001);
        assert!(exact.iter().any(|[was, _]| {
            (was[0] - own[0]).abs() <= farthest && (was[1] - own[1]).abs() <= farthest
        }));
    }
}
