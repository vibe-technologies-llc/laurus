use std::{
    collections::BTreeSet,
    f32::consts::{PI, TAU},
    iter::repeat_n,
    time::Duration,
};

use glam::{DVec3, Mat3, Vec3};
use laurus_asset::{
    Clump, Cut, Inside, Material as Finish, Mesh, Model, Reflects, Surface, Textured,
};
use laurus_color::ImageDescription;
use laurus_core::{Besides, Corner, Grid, Hierarchy, Seen, Sets, Sphere};
use laurus_platform::Size;
use laurus_render::{
    Aspect, Culls, Cuts, Effort, Error, Exposure, Eye, Gpu, Grading, Lamp, Lens, Lit, Loader,
    Material, MeshId, Part, Placing, Placings, Reveal, Scene, Shape, Shot, Shutter, Sighting, Sky,
    Stillness, Studio, Validation, View, World,
};

use crate::gpu_is_skipped;

const PICTURE: Size = Size {
    width: 480,
    height: 300,
};
const A_FRAME: Duration = Duration::from_millis(16);
const FIELD: f32 = 0.9;
const SHARE_LOST_TO_ROUNDING: f32 = 1e-4;
const HALF_A_FLOOR: f32 = 60.0;
const PIXELS_BESIDE: u32 = 1;
const PIXELS_A_CUT_MAY_LIE_DEEPER: f32 = 3.0;
const PIXELS_OF_A_BLOCK: u32 = 12;
const SHARE_A_BLOCK_MAY_DIFFER_BY: f32 = 0.03;
const SHARE_A_BLOCK_AT_THE_EDGE_OF_A_MAPPED_SHADOW_MAY_DIFFER_BY: f32 = 0.05;
const SHARE_ALL_LIGHT_MAY_DIFFER_BY: f32 = 1e-3;

const PLAIN: Finish = Finish {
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
};

struct Yard {
    studio: Studio,
    world: World,
    lump: Mesh,
    parts: Vec<MeshId>,
    floor: MeshId,
    gpu: Gpu,
}

fn lump(round: u32, rings: u32, bands: u32) -> Mesh {
    let mut corners = Vec::new();
    let mut indices = Vec::new();
    let mut clumps = Vec::new();
    let rings_of_a_band = rings / bands;

    for band in 0..bands {
        let first = corners.len() as u32;
        let first_index = indices.len();

        for ring in 0..=rings_of_a_band {
            for column in 0..=round {
                let (along, across) = ((column % round) as f32 / round as f32 * TAU).sin_cos();
                let up = (band * rings_of_a_band + ring) as f32 / rings as f32 * PI;
                let (out, up) = up.sin_cos();

                let outward = Vec3::new(across * out, -up, -along * out);
                let grown = 1.0 + 0.15 * (outward * 7.0).map(f32::sin).element_product();

                corners.push(Corner {
                    position: (outward * grown).to_array(),
                    normal: outward.to_array(),
                    tangent: outward.any_orthonormal_vector().extend(1.0).to_array(),
                    at: [0.0; 2],
                });
            }
        }

        for square in 0..round * rings_of_a_band {
            let corner = first + square / round * (round + 1) + square % round;
            let above = corner + round + 1;

            indices.extend([corner, corner + 1, above, corner + 1, above + 1, above]);
        }

        clumps.push(Clump {
            corners: corners.len() as u32 - first,
            indices: (indices.len() - first_index) as u32,
        });
    }

    let grid = Grid::around(corners.iter().map(|corner| corner.position)).expect("a grid");
    let model = Model {
        materials: vec![PLAIN],
        meshes: vec![Mesh {
            grid,
            corners: corners.iter().flat_map(|one| grid.packed(one)).collect(),
            indices,
            material: 0,
            holds: Vec::new(),
            besides: Besides::default(),
            clumps,
            hierarchy: Hierarchy::default(),
            pages: Vec::new(),
            morphs: Vec::new(),
        }],
        ..Model::default()
    };

    model.in_hierarchies().meshes.remove(0)
}

fn floor_of(loader: &mut Loader) -> MeshId {
    let places = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]]
        .map(|[along, across]| [along * HALF_A_FLOOR, 0.0, across * HALF_A_FLOOR]);
    let grid = Grid::around(places).expect("a grid");

    let corners: Vec<u8> = places
        .into_iter()
        .flat_map(|position| {
            grid.packed(&Corner {
                position,
                normal: [0.0, 1.0, 0.0],
                tangent: [1.0, 0.0, 0.0, 1.0],
                at: [0.0; 2],
            })
        })
        .collect();
    let material = loader.material(&Material::default()).expect("a material");

    loader
        .mesh(&Shape {
            grid,
            corners: &corners,
            indices: &[0, 2, 1, 0, 3, 2],
            material,
            holds: &[],
            besides: Besides::NOTHING,
            morphs: &[],
        })
        .expect("a floor")
}

fn loaded(loader: &mut Loader, mesh: &Mesh, material: &Material) -> Vec<MeshId> {
    let material = loader.material(material).expect("a material");
    let parts: Vec<Part> = mesh
        .clumps
        .iter()
        .map(|clump| Part {
            corners: clump.corners,
            indices: clump.indices,
        })
        .collect();

    loader
        .meshes(
            &Shape {
                grid: mesh.grid,
                corners: &mesh.corners,
                indices: &mesh.indices,
                material,
                holds: &[],
                besides: Besides::NOTHING,
                morphs: &[],
            },
            &parts,
            &mesh.hierarchy,
        )
        .expect("a mesh")
}

fn placed(hierarchy: &Hierarchy, turned: Mat3, at: Vec3) -> Hierarchy {
    let stretch = [turned.x_axis, turned.y_axis, turned.z_axis]
        .map(Vec3::length)
        .into_iter()
        .fold(0.0, f32::max);
    let mut placed = hierarchy.clone();

    for group in &mut placed.groups {
        group.around = Sphere {
            centre: (turned * Vec3::from(group.around.centre) + at).to_array(),
            radius: group.around.radius * stretch,
        };
        group.error *= stretch;
    }

    placed
}

fn is_nearly_served(hierarchy: &Hierarchy, number: usize, seen: &Seen) -> bool {
    let cluster = hierarchy.each().nth(number).expect("a cluster");

    [cluster.made_by, cluster.goes_into]
        .into_iter()
        .flatten()
        .any(|group| {
            let [closer, farther] = [1.0 - SHARE_LOST_TO_ROUNDING, 1.0 + SHARE_LOST_TO_ROUNDING]
                .map(|share| {
                    let seen = Seen {
                        told_apart_a_metre_away: seen.told_apart_a_metre_away * share,
                        ..*seen
                    };

                    seen.is_served_by(group)
                });

            closer != farther
        })
}

impl Yard {
    fn new(lump: Mesh) -> Self {
        let gpu = Gpu::without_a_window(c"laurus-runtime tests", Validation::Required)
            .expect("a device that can trace rays")
            .compiling_once_used();
        let mut loader = Loader::new(&gpu).expect("a loader");

        let parts = loaded(&mut loader, &lump, &Material::default());
        let floor = floor_of(&mut loader);

        Self {
            studio: Studio::new(&gpu).expect("a studio"),
            world: loader.finish().expect("a world"),
            lump,
            parts,
            floor,
            gpu,
        }
    }

    fn standing(&self, turned: Mat3, at: DVec3) -> impl Iterator<Item = Placing> {
        self.parts.iter().map(move |mesh| Placing {
            whose: 7,
            mesh: *mesh,
            turned,
            at,
            pose: None,
            stillness: Stillness::Moves,
        })
    }

    fn sighted(&mut self, eye: &mut Eye, placings: &Placings, view: View) -> Sighting {
        self.studio
            .sighted(&self.world, eye, &shot(placings, view))
            .expect("a frame that ran")
    }

    fn heard_nothing(self) {
        let Self {
            studio, world, gpu, ..
        } = self;

        drop((studio, world));

        let complaints = gpu.complaints();

        assert_eq!(complaints.heard, 0, "{:?}", complaints.kept);
    }
}

fn shot(placings: &Placings, view: View) -> Shot<'_> {
    Shot {
        scene: Scene {
            placings,
            sky: Sky {
                toward_the_sun: Vec3::new(0.5, 0.8, 0.4).normalize(),
                ..Sky::default()
            },
            ..Scene::default()
        },
        view,
        effort: Effort::LIVE,
        size: PICTURE,
        since_the_last: A_FRAME,
        reveals: None,
    }
}

fn looking(from: DVec3, at: DVec3, vertical_field: f32) -> View {
    View {
        position: from,
        toward: (at - from).as_vec3().normalize(),
        up: Vec3::Y,
        vertical_field,
        exposure: Exposure::Held { stops: 13.0 },
        white: None,
        flat: None,
        grade: Grading::NONE,
        lens: Lens::NONE,
        shutter: Shutter::NONE,
    }
}

fn eye_that(culls: Culls, cuts: Cuts) -> Eye {
    let mut eye = Eye::new();

    eye.culls(culls);
    eye.cuts(cuts);

    eye
}

#[test]
fn the_device_cuts_through_a_hierarchy_as_the_reference_does_from_any_eye_and_under_any_placing() {
    if gpu_is_skipped() {
        return;
    }

    let mut yard = Yard::new(lump(384, 256, 4));

    let hierarchy = yard.lump.hierarchy.clone();
    let order = hierarchy.finest_first();
    let afar = DVec3::new(40_000.25, 12.5, -91_000.75);
    let placings = [
        (Mat3::IDENTITY, DVec3::ZERO),
        (
            Mat3::from_rotation_y(0.7) * Mat3::from_diagonal(Vec3::new(3.0, 0.4, 1.2)),
            DVec3::new(1.0, -2.0, 0.5),
        ),
        (
            Mat3::from_rotation_x(1.9) * Mat3::from_diagonal(Vec3::new(0.02, 0.05, -0.03)),
            afar,
        ),
    ];
    let mut cuts_met = BTreeSet::new();

    for (turned, at) in placings {
        let standing: Placings = yard.standing(turned, at).collect();
        let size = turned.x_axis.length().max(turned.z_axis.length());

        for (away, field) in [
            (1.2, FIELD),
            (4.0, FIELD),
            (30.0, FIELD),
            (300.0, FIELD),
            (300.0, 0.05),
            (30_000.0, FIELD),
        ] {
            let aside = Vec3::new(0.3, 0.4, 1.0).normalize() * away * size;
            let view = looking(at + aside.as_dvec3(), at, field);
            let mut eye = eye_that(Culls::Nothing, Cuts::EveryHierarchy);

            let sighting = yard.sighted(&mut eye, &standing, view);
            let of_the_device: BTreeSet<u32> = sighting
                .clusters
                .iter()
                .map(|drawn| {
                    assert_eq!(drawn.placing, 0);

                    order[drawn.cluster as usize]
                })
                .collect();

            let placed = placed(&hierarchy, turned, (at - view.position).as_vec3());
            let seen = Seen::by_an_eye([0.0; 3], field, PICTURE.height as f32, 1.0);

            let of_the_reference: BTreeSet<u32> = placed
                .each()
                .enumerate()
                .filter(|(_, cluster)| cluster.is_drawn(&seen))
                .map(|(number, _)| number as u32)
                .collect();

            assert_eq!(of_the_device.len(), sighting.clusters.len());

            for number in of_the_device.symmetric_difference(&of_the_reference) {
                assert!(
                    is_nearly_served(&placed, *number as usize, &seen),
                    "cluster {number} from {away} through {field}"
                );
            }

            let triangles: u32 = of_the_device
                .iter()
                .map(|number| u32::from(hierarchy.clusters[*number as usize].triangles))
                .sum();
            let told = sighting.culled.expect("what was told").clusters;

            assert_eq!(told.drawn as usize, of_the_device.len());
            assert_eq!(told.triangles, triangles);

            cuts_met.insert(of_the_device);
        }
    }

    assert!(cuts_met.len() > 6, "{}", cuts_met.len());

    yard.heard_nothing();
}

fn sprawl(yard: &Yard) -> Placings {
    let wall = Mat3::from_diagonal(Vec3::new(6.0, 4.0, 0.3));

    (0..24)
        .map(|number| {
            let [along, behind] = [number % 6, number / 6].map(f64::from);
            let turned = Mat3::from_rotation_y(number as f32 * 0.9)
                * Mat3::from_diagonal(Vec3::new(1.0, 0.7 + 0.1 * (number % 4) as f32, 1.3));

            (
                turned,
                DVec3::new(along * 3.0 - 7.5, 0.0, -behind * 14.0 - 12.0),
            )
        })
        .chain([(wall, DVec3::new(-3.0, 0.0, -8.0))])
        .flat_map(|(turned, at)| yard.standing(turned, at).collect::<Vec<_>>())
        .collect()
}

fn walk(step: u32) -> View {
    let along = f64::from(step);
    let from = DVec3::new(along * 0.13 - 1.0, 1.5 + along * 0.02, 2.0 - along * 0.21);

    looking(
        from,
        from + DVec3::new(0.1 - along * 0.02, -0.1, -1.0),
        FIELD,
    )
}

#[test]
fn a_picture_with_hidden_clusters_left_out_is_the_whole_cut_pixel_for_pixel() {
    if gpu_is_skipped() {
        return;
    }

    let mut yard = Yard::new(lump(384, 256, 4));

    let placings = sprawl(&yard);
    let [mut whole, mut in_view, mut unhidden] =
        [Culls::Nothing, Culls::Outside, Culls::OutsideAndHidden]
            .map(|culls| eye_that(culls, Cuts::EveryHierarchy));
    let mut were_hidden = 0;
    let mut were_outside = 0;

    for step in 0..16 {
        let view = walk(step);

        let all = yard.sighted(&mut whole, &placings, view);

        for eye in [&mut in_view, &mut unhidden] {
            let fewer = yard.sighted(eye, &placings, view);
            let told = fewer.culled.expect("what was told");

            assert!(fewer.seen == all.seen, "step {step}");
            assert!(fewer.depth == all.depth, "step {step}");
            assert!(fewer.clusters.len() < all.clusters.len());
            assert_eq!(told.clusters.drawn as usize, fewer.clusters.len());

            were_hidden += told.hidden + told.clusters.hidden;
            were_outside += told.clusters.outside;
        }
    }

    assert!(were_hidden > 0 && were_outside > 0);

    yard.heard_nothing();
}

#[test]
fn close_up_what_is_cut_is_the_finest_mesh_to_the_last_bit() {
    if gpu_is_skipped() {
        return;
    }

    let mut yard = Yard::new(lump(96, 64, 2));

    let placings: Placings = yard.standing(Mat3::IDENTITY, DVec3::ZERO).collect();
    let view = looking(DVec3::new(0.1, 0.2, 1.25), DVec3::ZERO, FIELD);
    let [mut finest, mut cut] =
        [Cuts::Nothing, Cuts::EveryHierarchy].map(|cuts| eye_that(Culls::OutsideAndHidden, cuts));

    for _ in 0..2 {
        let [finest, cut] = [&mut finest, &mut cut].map(|eye| yard.sighted(eye, &placings, view));

        assert!(finest.clusters.is_empty() && !cut.clusters.is_empty());
        assert!(finest.depth == cut.depth);
        assert!(finest.motion_in_halves == cut.motion_in_halves);
    }

    yard.heard_nothing();
}

fn farthest_from_what_is_beside(one: &[f32], other: &[f32]) -> f32 {
    let Size { width, height } = PICTURE;
    let near = |depth: f32| 1.0 / depth.max(f32::MIN_POSITIVE);
    let around =
        |at: u32, end: u32| at.saturating_sub(PIXELS_BESIDE)..(at + PIXELS_BESIDE + 1).min(end);

    let outside = |pixel: u32| {
        let far = near(one[pixel as usize]);

        let [nearest, farthest] = around(pixel / width, height)
            .flat_map(|row| around(pixel % width, width).map(move |column| row * width + column))
            .map(|beside| near(other[beside as usize]))
            .fold([f32::MAX, 0.0], |[nearest, farthest], far| {
                [far.min(nearest), far.max(farthest)]
            });

        (1.0 - far / nearest).max(far / farthest - 1.0)
    };

    (0..width * height).map(outside).fold(0.0, f32::max)
}

#[test]
fn coming_nearer_step_by_step_a_cut_stays_within_pixels_of_the_finest_so_nothing_pops() {
    if gpu_is_skipped() {
        return;
    }

    let mut yard = Yard::new(lump(384, 256, 4));

    let placings: Placings = yard.standing(Mat3::IDENTITY, DVec3::ZERO).collect();
    let [mut finest, mut cut] =
        [Cuts::Nothing, Cuts::EveryHierarchy].map(|cuts| eye_that(Culls::OutsideAndHidden, cuts));
    let a_pixel = 2.0 * (FIELD * 0.5).tan() / PICTURE.height as f32;
    let mut cuts_met = BTreeSet::new();
    let mut away = 60.0;
    let mut farthest: f32 = 0.0;

    while away > 2.0 {
        let view = looking(
            DVec3::new(0.3, 0.5, 1.0).normalize() * away,
            DVec3::ZERO,
            FIELD,
        );

        let [finest, cut] = [&mut finest, &mut cut].map(|eye| yard.sighted(eye, &placings, view));

        for (one, other) in [(&finest.depth, &cut.depth), (&cut.depth, &finest.depth)] {
            farthest = farthest.max(farthest_from_what_is_beside(one, other) / a_pixel);
        }

        cuts_met.insert(cut.clusters);
        away *= 0.95;
    }

    assert!(cuts_met.len() > 25, "{}", cuts_met.len());
    assert!(farthest < PIXELS_A_CUT_MAY_LIE_DEEPER, "{farthest}");

    yard.heard_nothing();
}

fn means_of_blocks(light: &[[f32; 4]]) -> Vec<f32> {
    let Size { width, height } = PICTURE;

    let [across, down] = [width, height].map(|side| side / PIXELS_OF_A_BLOCK);

    let mut means = vec![0.0; (across * down) as usize];

    for (pixel, [red, green, blue, _]) in (0..).zip(light) {
        let block = pixel / width / PIXELS_OF_A_BLOCK * across + pixel % width / PIXELS_OF_A_BLOCK;

        means[block as usize] +=
            (red + green + blue) / (3 * PIXELS_OF_A_BLOCK * PIXELS_OF_A_BLOCK) as f32;
    }

    means
}

#[test]
fn from_afar_what_is_cut_is_lit_and_throws_its_shadows_as_the_finest_does_traced_and_rasterized() {
    if gpu_is_skipped() {
        return;
    }

    let mut yard = Yard::new(lump(384, 256, 4));

    let mut placings: Placings = (0..5)
        .flat_map(|number| {
            yard.standing(
                Mat3::from_rotation_y(number as f32),
                DVec3::new(
                    f64::from(number) * 3.0 - 6.0,
                    1.0,
                    f64::from(number % 2) * 3.0,
                ),
            )
            .collect::<Vec<_>>()
        })
        .collect();

    placings.stand(Placing {
        whose: 8,
        mesh: yard.floor,
        turned: Mat3::IDENTITY,
        at: DVec3::ZERO,
        pose: None,
        stillness: Stillness::Moves,
    });

    let lamps = [Lamp {
        at: DVec3::new(-1.0, 4.0, 7.0),
        toward: Vec3::NEG_Y,
        candela: Vec3::splat(40_000.0),
        radius: 0.05,
        cone: None,
        pattern: None,
    }];
    let view = View {
        exposure: Exposure::Held { stops: 13.0 },
        ..looking(DVec3::new(2.0, 14.0, 26.0), DVec3::new(0.0, 0.5, 0.0), 0.5)
    };

    for (lit, frames, share) in [
        (
            Lit::Rasterized,
            24,
            SHARE_A_BLOCK_AT_THE_EDGE_OF_A_MAPPED_SHADOW_MAY_DIFFER_BY,
        ),
        (Lit::Traced, 160, SHARE_A_BLOCK_MAY_DIFFER_BY),
    ] {
        let [finest, cut] = [Cuts::Nothing, Cuts::EveryHierarchy].map(|cuts| {
            yard.studio.cuts(cuts);

            let shot = Shot {
                effort: Effort {
                    lit,
                    ..Effort::REFERENCE
                },
                scene: Scene {
                    lamps: &lamps,
                    ..shot(&placings, view).scene
                },
                ..shot(&placings, view)
            };

            yard.studio
                .filmed(
                    &yard.world,
                    repeat_n(shot, frames),
                    &ImageDescription::UNDESCRIBED,
                )
                .expect("frames that ran")
        });

        let [drawn_whole, drawn_cut] =
            [&finest, &cut].map(|filmed| filmed.spent.culled.expect("what was told").clusters);

        assert_eq!(drawn_whole.drawn, 0);
        assert!(drawn_cut.triangles > 0);
        assert!(
            drawn_cut.triangles < yard.lump.indices.len() as u32 / 3,
            "{drawn_cut:?}"
        );

        let [finest, cut] = [finest, cut].map(|filmed| means_of_blocks(&filmed.light));
        let together = finest.iter().sum::<f32>() / finest.len() as f32;

        let apart = finest
            .iter()
            .zip(&cut)
            .map(|(one, other)| (one - other).abs() / together)
            .fold(0.0, f32::max);

        let more = cut.iter().sum::<f32>() / finest.iter().sum::<f32>() - 1.0;

        assert!(apart < share, "{lit:?}: {apart}");
        assert!(
            more.abs() < SHARE_ALL_LIGHT_MAY_DIFFER_BY,
            "{lit:?}: {more}"
        );
    }

    yard.heard_nothing();
}

#[test]
fn parts_that_do_not_add_up_to_a_mesh_and_clusters_that_reach_past_it_are_refused() {
    if gpu_is_skipped() {
        return;
    }

    let gpu = Gpu::without_a_window(c"laurus-runtime tests", Validation::Required)
        .expect("a device that can trace rays")
        .compiling_once_used();
    let mut loader = Loader::new(&gpu).expect("a loader");
    let mesh = lump(48, 32, 1);

    let material = loader.material(&Material::default()).expect("a material");
    let shape = Shape {
        grid: mesh.grid,
        corners: &mesh.corners,
        indices: &mesh.indices,
        material,
        holds: &[],
        besides: Besides::NOTHING,
        morphs: &[],
    };
    let [whole] = [Part {
        corners: mesh.clumps[0].corners,
        indices: mesh.clumps[0].indices,
    }];
    let reaches_past_it = Hierarchy {
        corners: vec![whole.corners; mesh.hierarchy.corners.len()],
        ..mesh.hierarchy.clone()
    };

    for part in [
        Part {
            indices: whole.indices - 3,
            ..whole
        },
        Part {
            corners: whole.corners + 1,
            ..whole
        },
    ] {
        assert!(matches!(
            loader.meshes(&shape, &[part], &mesh.hierarchy),
            Err(Error::PartsAreNotTheWhole { parts: 1, .. })
        ));
    }

    assert!(matches!(
        loader.meshes(&shape, &[whole], &reaches_past_it),
        Err(Error::NoSuchCorner { .. })
    ));
    assert!(loader.meshes(&shape, &[whole], &mesh.hierarchy).is_ok());
}

#[test]
fn each_cluster_is_shown_in_the_colour_of_its_level_and_what_has_none_in_grey() {
    if gpu_is_skipped() {
        return;
    }

    let mut yard = Yard::new(lump(384, 256, 4));
    let middle = (PICTURE.height / 2 * PICTURE.width + PICTURE.width / 2) as usize;
    let under_it = (PICTURE.height * 9 / 10 * PICTURE.width + PICTURE.width / 2) as usize;

    let mut placings: Placings = yard
        .standing(Mat3::IDENTITY, DVec3::new(0.0, 1.0, 0.0))
        .collect();

    placings.stand(Placing {
        whose: 8,
        mesh: yard.floor,
        turned: Mat3::IDENTITY,
        at: DVec3::ZERO,
        pose: None,
        stillness: Stillness::Moves,
    });

    yard.studio.cuts(Cuts::EveryHierarchy);

    let [close, afar] = [1.4, 40.0].map(|away| {
        let view = looking(
            DVec3::new(0.0, 1.0 + away * 0.2, away),
            DVec3::new(0.0, 1.0, 0.0),
            FIELD,
        );
        let shot = Shot {
            reveals: Some(Reveal::of(Aspect::Levels)),
            ..shot(&placings, view)
        };

        yard.studio
            .filmed(&yard.world, [shot], &ImageDescription::UNDESCRIBED)
            .expect("a frame that ran")
            .developed
    });
    let spread = |[red, green, blue, _]: [f32; 4]| {
        let shares = [red, green, blue];

        shares.into_iter().fold(0.0, f32::max) - shares.into_iter().fold(1.0, f32::min)
    };
    let is_greener_than_blue = |[_, green, blue, _]: [f32; 4]| green > blue;

    assert!(spread(afar[under_it]) < 0.01, "{:?}", afar[under_it]);
    assert!(spread(close[middle]) > 0.1, "{:?}", close[middle]);

    assert!(!is_greener_than_blue(close[middle]), "{:?}", close[middle]);
    assert!(is_greener_than_blue(afar[middle]), "{:?}", afar[middle]);

    yard.heard_nothing();
}
