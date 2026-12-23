use std::{
    collections::{BTreeMap, BTreeSet},
    f32::consts::{FRAC_PI_3, PI, TAU},
};

use glam::{Vec2, Vec3};
use laurus_core::{
    BYTES_OF_A_CORNER, Besides, Cluster, Hierarchy, Hold, MOST_CORNERS_OF_A_CLUSTER,
    MOST_TRIANGLES_OF_A_CLUSTER, OneCluster, Seen, Sets, spot_of_a_corner,
};

use super::{
    Kept,
    borders::{open_places_of, that_must_stay},
    climb::climbed,
    strays::Tree,
    surface::Surface,
};
use crate::{
    model::{
        Cut, Follows, Inside, Material, Mesh, Model, Placing, Reflects, Surface as Finish, Textured,
    },
    tidied::{Place, Rough, Spots, place_of},
};

const PLAIN: Material = Material {
    colour: Textured {
        factor: [1.0; 4],
        texture: None,
    },
    surface: Finish::MetalAndRoughness {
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
};

const IN_PLACE: [[f32; 4]; 3] = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
];
const PIXELS_HIGH: f32 = 1080.0;
const ASKED_ALONG_A_TRIANGLE: u16 = 12;
const STEPS_LOST_TO_ROUNDING: f32 = 0.05;

#[derive(Default)]
struct Shape {
    places: Vec<[f32; 3]>,
    normals: Vec<Vec3>,
    at: Vec<[f32; 2]>,
    indices: Vec<u32>,
}

impl Shape {
    fn patch(&mut self, [across, along]: [u32; 2], at: impl Fn(u32, u32) -> (Vec3, Vec3)) {
        let first = self.places.len() as u32;

        for row in 0..=along {
            for column in 0..=across {
                let (place, normal) = at(column, row);

                self.places.push(place.to_array());
                self.normals.push(normal);
                self.at
                    .push([column as f32 / across as f32, row as f32 / along as f32]);
            }
        }

        for square in 0..across * along {
            let corner = first + square / across * (across + 1) + square % across;
            let above = corner + across + 1;

            self.indices
                .extend([corner, corner + 1, above, corner + 1, above + 1, above]);
        }
    }

    fn mesh(self) -> Mesh {
        let rough = Rough {
            places: self.places,
            normals: Some(self.normals),
            tangents: None,
            at: self.at,
            holds: Vec::new(),
            besides: Besides::default(),
            indices: self.indices,
            morphs: Vec::new(),
            spots: Spots::Exactly,
        };

        rough.tidied(&PLAIN, 0).0.expect("a mesh")
    }
}

fn ball(middle: Vec3, [round, rings]: [u32; 2], lumps: f32) -> Shape {
    let mut shape = Shape::default();

    shape.patch([round, rings], |column, ring| {
        let (along, across) = ((column % round) as f32 / round as f32 * TAU).sin_cos();
        let (out, up) = match ring {
            0 => (0.0, -1.0),
            _ if ring == rings => (0.0, 1.0),

            _ => {
                let (out, up) = (ring as f32 / rings as f32 * PI).sin_cos();

                (out, -up)
            }
        };

        let outward = Vec3::new(across * out, up, -along * out);
        let lump = (outward * 7.0).map(f32::sin).element_product() * lumps;

        (middle + outward * (1.0 + lump), outward)
    });

    shape
}

fn doughnut() -> Shape {
    let [round, about] = [160, 48];
    let mut shape = Shape::default();

    shape.patch([round, about], |column, row| {
        let (along, across) = ((column % round) as f32 / round as f32 * TAU).sin_cos();
        let (up, out) = ((row % about) as f32 / about as f32 * TAU).sin_cos();

        let normal = Vec3::new(across * out, up, -along * out);

        (Vec3::new(across, 0.0, -along) * 2.0 + normal * 0.6, normal)
    });

    shape
}

fn crate_with_hard_edges() -> Shape {
    const ACROSS: u32 = 36;

    let mut shape = Shape::default();
    let along = |step: u32| step as f32 / ACROSS as f32 * 2.0 - 1.0;

    for (right, up) in [
        (Vec3::X, Vec3::Y),
        (Vec3::Y, Vec3::X),
        (Vec3::Y, Vec3::Z),
        (Vec3::Z, Vec3::Y),
        (Vec3::Z, Vec3::X),
        (Vec3::X, Vec3::Z),
    ] {
        let normal = right.cross(up);

        shape.patch([ACROSS; 2], |column, row| {
            let dent = [column, row]
                .map(|step| (step as f32 / ACROSS as f32 * PI).sin())
                .iter()
                .product::<f32>()
                .powi(4)
                * 0.2;

            (
                right * along(column) + up * along(row) + normal * (1.0 - dent),
                normal,
            )
        });
    }

    shape
}

fn many_small_balls() -> Shape {
    let mut all = Shape::default();

    for number in 0..120_u32 {
        let middle = Vec3::from([number % 5, number / 5 % 4, number / 20].map(|step| step as f32));
        let one = ball(middle * 2.5, [12, 8], 0.0);
        let first = all.places.len() as u32;

        all.places.extend(one.places);
        all.normals.extend(one.normals);
        all.at.extend(one.at);
        all.indices
            .extend(one.indices.iter().map(|corner| corner + first));
    }

    all
}

fn sheet(from: f32, to: f32) -> Shape {
    let mut shape = Shape::default();

    shape.patch([72, 72], |column, row| {
        let x = from + (to - from) * column as f32 / 72.0;
        let z = row as f32 / 72.0 * 2.0;

        (
            Vec3::new(x, ((x * 3.0).sin() + (z * 4.0).cos()) * 0.1, z),
            Vec3::Y,
        )
    });

    shape
}

pub fn closed_shapes() -> Vec<(&'static str, Mesh)> {
    vec![
        ("a ball", ball(Vec3::ZERO, [96, 64], 0.0).mesh()),
        ("a lump", ball(Vec3::ZERO, [120, 80], 0.15).mesh()),
        ("a wild lump", ball(Vec3::ZERO, [160, 108], 0.5).mesh()),
        ("a doughnut", doughnut().mesh()),
        ("a crate", crate_with_hard_edges().mesh()),
        ("many small balls", many_small_balls().mesh()),
    ]
}

pub fn in_a_hierarchy(mesh: Mesh) -> Mesh {
    let model = Model {
        materials: vec![PLAIN],
        meshes: vec![mesh],
        ..Model::default()
    };

    let mut model = model.in_hierarchies();

    assert!(model.is_whole());

    model.meshes.remove(0)
}

fn corner_of(mesh: &Mesh, corner: u32) -> &[u8; BYTES_OF_A_CORNER] {
    &mesh.corners.as_chunks().0[corner as usize]
}

pub fn places_of(mesh: &Mesh, triangle: [u32; 3]) -> [Place; 3] {
    triangle.map(|corner| place_of(corner_of(mesh, corner)))
}

pub fn eyes() -> impl Iterator<Item = Seen> {
    [
        Vec3::new(1.05, 0.0, 0.0),
        Vec3::new(0.0, 1.3, 0.2),
        Vec3::new(-2.0, 1.0, 3.0),
        Vec3::new(4.0, -9.0, 2.0),
        Vec3::new(60.0, 5.0, 5.0),
    ]
    .into_iter()
    .flat_map(|from| {
        [0.25, 1.0, 5.0, 40.0]
            .map(|pixels| Seen::by_an_eye(from.to_array(), FRAC_PI_3, PIXELS_HIGH, pixels))
    })
}

pub fn drawn(mesh: &Mesh, seen: &Seen) -> Vec<[u32; 3]> {
    mesh.hierarchy
        .cut(seen)
        .flat_map(|cluster| cluster.indices().collect::<Vec<_>>())
        .collect()
}

pub fn open_edges(triangles: impl IntoIterator<Item = [Place; 3]>) -> BTreeSet<[Place; 2]> {
    let mut ways: BTreeMap<[Place; 2], i32> = BTreeMap::new();

    for [a, b, c] in triangles {
        for [from, to] in [[a, b], [b, c], [c, a]] {
            *ways.entry([from.min(to), from.max(to)]).or_default() +=
                if from < to { 1 } else { -1 };
        }
    }

    ways.into_iter()
        .filter(|(_, ways)| *ways != 0)
        .map(|(edge, _)| edge)
        .collect()
}

fn whole_indices(mesh: &Mesh) -> &[[u32; 3]] {
    mesh.indices.as_chunks::<3>().0
}

fn metres_a_step(mesh: &Mesh) -> f32 {
    mesh.grid.half / f32::from(i16::MAX)
}

#[test]
fn the_finest_clusters_are_the_mesh_to_the_last_bit() {
    for (what, mesh) in closed_shapes() {
        let mesh = in_a_hierarchy(mesh);
        let in_one_order = |triangle: [u32; 3]| {
            let mut corners = triangle.map(|corner| *corner_of(&mesh, corner));

            let least = (0..3).min_by_key(|at| corners[*at]).unwrap_or(0);

            corners.rotate_left(least);
            corners
        };

        let mut was: Vec<_> = whole_indices(&mesh)
            .iter()
            .copied()
            .map(in_one_order)
            .collect();
        let mut finest: Vec<_> = mesh
            .hierarchy
            .each()
            .filter(|cluster| cluster.made_by.is_none())
            .flat_map(|cluster| cluster.indices().collect::<Vec<_>>())
            .map(in_one_order)
            .collect();
        let seen = Seen::by_an_eye([1e6; 3], FRAC_PI_3, PIXELS_HIGH, 0.0);

        was.sort_unstable();
        finest.sort_unstable();

        assert!(was == finest, "{what}");
        assert_eq!(drawn(&mesh, &seen).len(), was.len(), "{what}");
    }
}

#[test]
fn any_cut_of_a_closed_mesh_is_closed_whatever_levels_meet_in_it() {
    let mut most_levels = 0;

    for (what, mesh) in closed_shapes() {
        let mesh = in_a_hierarchy(mesh);

        assert!(
            open_edges(
                whole_indices(&mesh)
                    .iter()
                    .map(|one| places_of(&mesh, *one))
            )
            .is_empty()
        );

        for seen in eyes() {
            let cut = drawn(&mesh, &seen);
            let open = open_edges(cut.iter().map(|triangle| places_of(&mesh, *triangle)));
            let errors: BTreeSet<u32> = mesh
                .hierarchy
                .cut(&seen)
                .map(|cluster| cluster.made_by.map_or(0, |group| group.error.to_bits()))
                .collect();

            assert!(open.is_empty(), "{what} {seen:?} {}", open.len());

            most_levels = most_levels.max(errors.len());
        }
    }

    assert!(most_levels > 10, "{most_levels}");
}

#[test]
fn a_mesh_taken_off_by_at_most_so_much_is_closed_and_has_fewer_triangles_the_more_it_may_be_off() {
    for (what, mesh) in closed_shapes() {
        let mesh = in_a_hierarchy(mesh);
        let taken = |error: f32| -> Vec<[u32; 3]> {
            mesh.hierarchy
                .off_by_at_most(error)
                .flat_map(|cluster| cluster.indices().collect::<Vec<_>>())
                .collect()
        };

        let taken = [0.0, 0.002, 0.02, 0.2, f32::INFINITY].map(taken);
        let triangles: Vec<usize> = taken.iter().map(Vec::len).collect();
        let are_closed = taken.iter().all(|triangles| {
            open_edges(triangles.iter().map(|one| places_of(&mesh, *one))).is_empty()
        });

        assert!(are_closed, "{what}");
        assert_eq!(triangles[0], whole_indices(&mesh).len(), "{what}");
        assert!(
            triangles.is_sorted_by(|finer, coarser| finer >= coarser),
            "{what} {triangles:?}"
        );
        assert_eq!(
            triangles[4] as u64,
            mesh.hierarchy.triangles_at_the_coarsest(),
            "{what}"
        );
    }
}

#[test]
fn a_cut_lies_over_every_place_once() {
    let mesh = in_a_hierarchy(ball(Vec3::ZERO, [96, 64], 0.0).mesh());

    for seen in eyes() {
        let cut: Vec<[Vec3; 3]> = drawn(&mesh, &seen)
            .iter()
            .map(|triangle| {
                triangle.map(|corner| mesh.grid.unpacked(corner_of(&mesh, corner)).position.into())
            })
            .collect();

        for step in 0..60_u8 {
            let turn = f32::from(step) * 2.399_963 + 0.1;
            let up = (f32::from(step) + 0.5) / 30.0 - 1.0;
            let out = (1.0 - up * up).sqrt();

            let toward = Vec3::new(turn.cos() * out, up, turn.sin() * out);
            let crossed = cut
                .iter()
                .filter(|[a, b, c]| {
                    [[a, b], [b, c], [c, a]]
                        .iter()
                        .all(|[from, to]| from.cross(**to).dot(toward) > 0.0)
                })
                .count();

            assert_eq!(crossed, 1, "{seen:?} {toward}");
        }
    }
}

#[test]
fn a_group_errs_at_least_as_much_as_any_below_it_and_holds_their_spheres() {
    for (what, mesh) in closed_shapes() {
        let mesh = in_a_hierarchy(mesh);

        assert!(mesh.hierarchy.groups.len() > 4, "{what}");

        for cluster in mesh.hierarchy.each() {
            let Some(above) = cluster.goes_into else {
                continue;
            };
            let Some(below) = cluster.made_by else {
                let centre = Vec3::from(above.around.centre);

                for corner in cluster.corners {
                    let place = mesh.grid.unpacked(corner_of(&mesh, *corner)).position;

                    assert!(
                        centre.distance(place.into()) <= above.around.radius,
                        "{what}"
                    );
                }

                continue;
            };

            let aside = Vec3::from(above.around.centre).distance(below.around.centre.into());

            assert!(above.error > below.error, "{what}");
            assert!(aside + below.around.radius < above.around.radius, "{what}");

            for seen in eyes() {
                assert!(
                    !seen.is_served_by(above) || seen.is_served_by(below),
                    "{what}"
                );
            }
        }
    }
}

fn asked_of(triangle: [Vec3; 3]) -> impl Iterator<Item = Vec3> {
    let [a, b, c] = triangle;

    (0..=ASKED_ALONG_A_TRIANGLE).flat_map(move |right| {
        (0..=ASKED_ALONG_A_TRIANGLE - right).map(move |up| {
            let [right, up] =
                [right, up].map(|steps| f32::from(steps) / f32::from(ASKED_ALONG_A_TRIANGLE));

            a + (b - a) * right + (c - a) * up
        })
    })
}

#[test]
fn no_place_of_a_cut_or_of_the_mesh_is_farther_from_the_other_than_the_cut_says() {
    for (what, mesh) in closed_shapes() {
        let mesh = in_a_hierarchy(mesh);
        let surface = Surface::of(&mesh);
        let finest = Tree::over(&surface, &surface.triangles);
        let on_the_steps = |triangle: [u32; 3]| {
            places_of(&mesh, triangle).map(|place| Vec3::from(place.map(f32::from)))
        };
        let says = |cluster: &OneCluster<'_>| {
            cluster
                .made_by
                .map_or(0.0, |group| group.error / metres_a_step(&mesh))
                + STEPS_LOST_TO_ROUNDING
        };

        let mut search = finest.search();

        for cluster in mesh.hierarchy.each() {
            for place in cluster
                .indices()
                .flat_map(|one| asked_of(on_the_steps(one)))
            {
                let off = search.off(place);

                assert!(off <= says(&cluster), "{what} {off} {}", says(&cluster));
            }
        }

        for seen in eyes().step_by(3) {
            let own = Mesh {
                indices: drawn(&mesh, &seen).concat(),
                ..mesh.clone()
            };
            let most = mesh
                .hierarchy
                .cut(&seen)
                .map(|cluster| says(&cluster))
                .fold(0.0, f32::max);

            let cut = Surface::of(&own);
            let tree = Tree::over(&cut, &cut.triangles);
            let mut search = tree.search();

            for place in whole_indices(&mesh)
                .iter()
                .step_by(7)
                .flat_map(|one| asked_of(on_the_steps(*one)))
            {
                let off = search.off(place);

                assert!(off <= most, "{what} {off} {most}");
            }
        }
    }
}

#[test]
fn no_triangle_spans_the_seam_of_a_texture_at_any_level() {
    let mesh = in_a_hierarchy(ball(Vec3::ZERO, [96, 64], 0.1).mesh());
    let spot = |corner: u32| Vec2::from(spot_of_a_corner(corner_of(&mesh, corner)));
    let place = |corner: u32| Vec3::from(mesh.grid.unpacked(corner_of(&mesh, corner)).position);

    for cluster in mesh.hierarchy.each() {
        let Some(group) = cluster.made_by else {
            continue;
        };

        if group.error > 0.1 {
            continue;
        }

        for [a, b, c] in cluster.indices() {
            for [from, to] in [[a, b], [b, c], [c, a]] {
                let middle = (place(from) + place(to)) * 0.5;

                if middle.y.abs() > 0.8 {
                    continue;
                }

                let across = (spot(from).x - spot(to).x).abs() * TAU * middle.with_y(0.0).length();
                let apart = place(from).distance(place(to));

                assert!(
                    across <= apart * 1.6 + group.error * 2.0,
                    "{across} {apart}"
                );
            }
        }
    }
}

#[test]
fn fewer_triangles_are_drawn_the_farther_away_the_eye_is_down_to_the_topmost() {
    let mesh = in_a_hierarchy(ball(Vec3::ZERO, [192, 128], 0.1).mesh());

    let counts: Vec<usize> = [2.0, 4.0, 8.0, 16.0, 64.0, 1e5]
        .map(|away| Seen::by_an_eye([0.0, 0.0, away], FRAC_PI_3, PIXELS_HIGH, 1.0))
        .iter()
        .map(|seen| drawn(&mesh, seen).len())
        .collect();

    assert!(counts.is_sorted_by(|near, far| near > far), "{counts:?}");
    assert!(counts[2] * 3 < mesh.triangles(), "{counts:?}");
    assert_eq!(counts[5] as u64, mesh.hierarchy.triangles_at_the_coarsest());
    assert!(counts[5] <= MOST_TRIANGLES_OF_A_CLUSTER, "{counts:?}");
}

#[test]
fn where_two_meshes_meet_neither_moves_and_elsewhere_an_open_border_may() {
    let model = Model {
        materials: vec![PLAIN],
        meshes: vec![sheet(0.0, 2.0).mesh(), sheet(2.0, 5.0).mesh()],
        placings: [0, 1]
            .map(|mesh| Placing {
                mesh,
                rows: IN_PLACE,
                follows: Follows::Nothing,
                morphs: None,
            })
            .to_vec(),
        ..Model::default()
    };
    let model = model.in_hierarchies();

    let far = Seen::by_an_eye([2.0, 40.0, 1.0], FRAC_PI_3, PIXELS_HIGH, 4.0);

    for mesh in &model.meshes {
        let finest = open_edges(whole_indices(mesh).iter().map(|one| places_of(mesh, *one)));
        let coarse = open_edges(
            drawn(mesh, &far)
                .into_iter()
                .map(|one| places_of(mesh, one)),
        );
        let where_they_meet = |edges: &BTreeSet<[Place; 2]>| -> BTreeSet<[Place; 2]> {
            edges
                .iter()
                .filter(|edge| {
                    edge.iter().all(|place| {
                        let x = mesh.grid.centre[0] + f32::from(place[0]) * metres_a_step(mesh);

                        (x - 2.0).abs() < 1e-3
                    })
                })
                .copied()
                .collect()
        };

        assert_eq!(where_they_meet(&finest).len(), 72);
        assert_eq!(where_they_meet(&coarse), where_they_meet(&finest));
        assert!(coarse.len() < finest.len(), "{}", coarse.len());
    }
}

#[test]
fn an_open_sheet_opens_nowhere_but_along_its_border() {
    let mesh = in_a_hierarchy(sheet(0.0, 3.0).mesh());
    let surface = Surface::of(&mesh);

    let on_the_border: BTreeSet<Place> = open_places_of(&surface)
        .into_iter()
        .flat_map(|open| {
            (0..surface.places.len() as u32)
                .filter(|corner| surface.place_under(*corner) == open as usize)
                .map(|corner| place_of(corner_of(&mesh, surface.first_alike[corner as usize])))
                .collect::<Vec<_>>()
        })
        .collect();

    assert_eq!(on_the_border.len(), 72 * 4);

    for seen in eyes() {
        let cut = drawn(&mesh, &seen);

        for edge in open_edges(cut.into_iter().map(|one| places_of(&mesh, one))) {
            assert!(edge.iter().all(|place| on_the_border.contains(place)));
        }
    }
}

#[test]
fn a_placing_that_turns_and_stretches_is_met_where_it_stands() {
    let mesh = sheet(0.0, 1.0).mesh();
    let surfaces = [Some(Surface::of(&mesh))];
    let placing = |rows| Placing {
        mesh: 0,
        rows,
        follows: Follows::Nothing,
        morphs: None,
    };
    let turned_about = placing([
        [-3.0, 0.0, 0.0, 0.0],
        [0.0, 3.0, 0.0, 0.0],
        [0.0, 0.0, -3.0, 0.0],
    ]);
    let beside = placing([
        [3.0, 0.0, 0.0, -3.0],
        [0.0, 3.0, 0.0, 0.0],
        [0.0, 0.0, 3.0, 0.0],
    ]);

    let count = |placings: &[Placing]| {
        that_must_stay(&surfaces, &[mesh.grid], placings)[0]
            .iter()
            .filter(|stays| **stays)
            .count()
    };

    assert_eq!(count(&[placing(IN_PLACE)]), 0);
    assert_eq!(count(&[beside, beside]), 72 * 4);
    assert!((1..8).contains(&count(&[turned_about, beside])));
}

fn fan(around: impl Iterator<Item = Vec3>) -> Shape {
    let mut shape = Shape::default();

    for place in around {
        let first = shape.places.len() as u32;

        shape
            .places
            .extend([Vec3::ZERO, Vec3::Y, place].map(|place| place.to_array()));
        shape.indices.extend([0, 1, 2].map(|corner| first + corner));
    }

    shape.normals = vec![Vec3::X; shape.places.len()];
    shape.at = shape.places.iter().map(|[x, y, _]| [*x, *y]).collect();
    shape
}

fn scaled(mut shape: Shape, by: f32) -> Shape {
    for place in shape.places.as_flattened_mut() {
        *place *= by;
    }

    shape
}

#[test]
fn whatever_is_thrown_at_it_is_cooked_into_a_hierarchy_that_makes_sense() {
    let stray = |number: u16| {
        let [x, y, z] = [7, 11, 13].map(|by: u16| f32::from(number.wrapping_mul(by * 977) % 1000));

        Vec3::new(x, y, z)
    };
    let without_a_texture = |mut shape: Shape| {
        shape.at.fill([0.5; 2]);
        shape
    };
    let with_a_wild_texture = |mut shape: Shape| {
        for (number, at) in shape.at.iter_mut().enumerate() {
            *at = [f32::MAX, -f32::MAX, 0.0, 1e-38].map(|far| [far, -far])[number % 4];
        }

        shape
    };
    let lumps = || ball(Vec3::ZERO, [48, 32], 0.2);

    for (what, shape) in [
        ("one triangle", fan([Vec3::X].into_iter())),
        ("two triangles", fan([Vec3::X, Vec3::Z].into_iter())),
        ("a fan about one edge", fan((1..2000).map(stray))),
        (
            "lines",
            fan((1..900_u16).map(|step| Vec3::Y * f32::from(step))),
        ),
        ("a tiny lump", scaled(lumps(), 1e-30)),
        ("a huge lump", scaled(lumps(), 1e38)),
        ("the hugest lump", scaled(lumps(), f32::MAX / 1.3)),
        ("no texture", without_a_texture(lumps())),
        ("a wild texture", with_a_wild_texture(lumps())),
        ("a needle", {
            let mut shape = lumps();

            for place in &mut shape.places {
                place[0] *= 1e6;
            }

            shape
        }),
    ] {
        let Some(mesh) = Rough {
            places: shape.places,
            normals: Some(shape.normals),
            tangents: None,
            at: shape.at,
            holds: Vec::new(),
            besides: Besides::default(),
            indices: shape.indices,
            morphs: Vec::new(),
            spots: Spots::Exactly,
        }
        .tidied(&PLAIN, 0)
        .0
        else {
            continue;
        };

        let mesh = in_a_hierarchy(mesh);

        assert!(!mesh.hierarchy.is_empty(), "{what}");

        for seen in eyes() {
            assert!(!drawn(&mesh, &seen).is_empty(), "{what}");
        }
    }
}

#[test]
fn a_mesh_that_is_held_has_no_hierarchy() {
    let mesh = ball(Vec3::ZERO, [48, 32], 0.0).mesh();
    let corners = mesh.corners.len() / BYTES_OF_A_CORNER;

    let held = Mesh {
        holds: Hold {
            joints: [0; 4],
            shares: [1.0, 0.0, 0.0, 0.0],
        }
        .packed()
        .repeat(corners),
        ..mesh
    };

    assert!(in_a_hierarchy(held).hierarchy.is_empty());
}

#[test]
fn a_hierarchy_is_the_same_whatever_the_number_of_threads() {
    let cooked = |threads: usize| {
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .expect("threads")
            .install(|| {
                closed_shapes()
                    .into_iter()
                    .map(|(_, mesh)| in_a_hierarchy(mesh).hierarchy)
                    .collect::<Vec<Hierarchy>>()
            })
    };

    assert!(cooked(1) == cooked(7));
}

#[test]
fn a_hierarchy_that_lies_is_refused() {
    let mesh = in_a_hierarchy(ball(Vec3::ZERO, [96, 64], 0.1).mesh());
    let last = mesh.hierarchy.groups.len() - 1;
    let made = mesh
        .hierarchy
        .clusters
        .iter()
        .rposition(|cluster| cluster.made_by.is_some())
        .expect("a cluster made of others");

    let lies: [&dyn Fn(&mut Hierarchy); 22] = [
        &|told| told.topmost = 0,
        &|told| told.topmost += 1,
        &|told| told.topmost = u32::MAX,
        &|told| told.groups[last].clusters += 1,
        &|told| told.groups[last].clusters = u32::MAX,
        &|told| told.groups[last].error = f32::NAN,
        &|told| told.groups[last].error = -1.0,
        &|told| told.groups[last].error = told.groups[0].error * 2.0,
        &|told| told.groups[0].error = 0.0,
        &|told| told.groups[0].around.radius *= 0.5,
        &|told| told.groups[0].around.radius = f32::INFINITY,
        &|told| told.groups[0].around.centre[1] += told.groups[0].around.radius,
        &|told| told.clusters[made].made_by = Some(u32::MAX - 1),
        &|told| told.clusters[made].made_by = Some(0),
        &|told| told.clusters[made].made_by = None,
        &|told| told.clusters[0].corners -= 1,
        &|told| {
            told.clusters[0].triangles = 0;
            told.triangles
                .drain(..usize::from(mesh.hierarchy.clusters[0].triangles));
        },
        &|told| told.corners[7] = (mesh.corners.len() / BYTES_OF_A_CORNER) as u32,
        &|told| told.triangles[0][0] = MOST_CORNERS_OF_A_CLUSTER as u8,
        &|told| {
            told.triangles.pop();
        },
        &|told| {
            told.clusters.clear();
        },
        &|told| {
            told.clusters.push(Cluster::default());
        },
    ];

    assert!(mesh.hierarchy.is_of(&mesh));

    for (number, lie) in lies.iter().enumerate() {
        let mut told = mesh.hierarchy.clone();

        lie(&mut told);

        assert!(!told.is_of(&mesh), "{number}");
    }
}

#[test]
fn nothing_that_must_stay_is_gone_from_any_level() {
    let mesh = sheet(0.0, 3.0).mesh();
    let surface = Surface::of(&mesh);
    let stays: Vec<bool> = (0..surface.places_met)
        .map(|place| place % 9 == 0)
        .collect();

    let hierarchy = climbed(&surface, mesh.grid, &stays);
    let at_the_top: BTreeSet<Place> = hierarchy
        .each()
        .filter(|cluster| cluster.goes_into.is_none())
        .flat_map(|cluster| cluster.corners)
        .map(|corner| place_of(corner_of(&mesh, *corner)))
        .collect();

    for (corner, first) in surface.first_alike.iter().enumerate() {
        if stays[surface.place_under(corner as u32)] {
            assert!(at_the_top.contains(&place_of(corner_of(&mesh, *first))));
        }
    }
}
