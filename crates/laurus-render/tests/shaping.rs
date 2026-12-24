use std::{
    iter::repeat_n,
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
    thread,
    time::Duration,
};

use glam::{DVec3, Mat3, Vec3};
use laurus_color::ImageDescription;
use laurus_core::{
    Beside, Besides, Cluster, Corner, Grid, Group, Hierarchy, Sphere, Stage, packed_tint,
};
use laurus_platform::Size;
use laurus_render::{
    Aspect, Cut, Cuts, Effort, Eye, EyeId, Eyes, Glance, Gpu, HeldFor, Loader, Material, MeshId,
    Part, Placing, Placings, Reveal, Scene, Shape, Shaped, Shot, Sky, Stillness, StoredShape,
    StreamedShape, Validation, View,
};

use crate::{
    gpu_is_skipped,
    lighting::{self, Lit, NIGHT, NO_STOPS, held, loaded, matt},
    staying::of_a_half,
};

const HALF: f32 = 20.0;
const STAGES: u32 = 3;
const SQUARES_OF_A_CLUSTER: u32 = 8;
const PARTS: usize = 2;
const TOLD_FROM_A_METRE_AWAY: f32 = 2e-3;
const WHOLE_WITHIN: f32 = 10.0;
const HALF_WITHIN: f32 = 50.0;
const APART: f32 = 60.0;
const LEAST_PIXELS_OF_A_PLATE: usize = 400;
const A_SLOW_FRAME: Duration = Duration::from_millis(75);
const FRAMES_UNTIL_WHAT_WAS_SEEN_IS_FORGOTTEN: u32 = 60;
const WIDE: Size = Size {
    width: 480,
    height: 240,
};
const SMALL: Size = Size {
    width: 48,
    height: 48,
};
const LARGE: Size = Size {
    width: 240,
    height: 240,
};
const NOON: Sky = Sky {
    lux_above_the_air: 1000.0,
    ..NIGHT
};

struct Plate {
    greys: [f32; STAGES as usize],
    sound: u32,
    reads: AtomicU32,
}

struct Laid {
    corners: Vec<Corner>,
    greys: Vec<f32>,
    indices: Vec<u32>,
    hierarchy: Hierarchy,
}

const fn clusters_across(stage: u32) -> u32 {
    1 << (3 * stage.saturating_sub(1))
}

const fn squares_across(stage: u32) -> u32 {
    if stage == 0 { 1 } else { SQUARES_OF_A_CLUSTER }
}

fn group(stage: u32) -> Group {
    let within = if stage == 1 {
        HALF_WITHIN
    } else {
        WHOLE_WITHIN
    };

    Group {
        around: Sphere {
            centre: [0.0; 3],
            radius: 0.0,
        },
        error: within * TOLD_FROM_A_METRE_AWAY,
        clusters: clusters_across(stage).pow(2),
    }
}

fn grid_of_a_plate() -> Grid {
    Grid::around([[-HALF, 0.0, -HALF], [HALF, 0.0, HALF]]).expect("a grid")
}

impl Plate {
    fn lighter_the_finer() -> Arc<Self> {
        Self::sound_as_far_as(STAGES)
    }

    fn sound_as_far_as(stages: u32) -> Arc<Self> {
        Arc::new(Self {
            greys: [0.2, 0.4, 0.8],
            sound: stages,
            reads: AtomicU32::new(0),
        })
    }

    fn lays(&self, stage: u32, laid: &mut Laid) {
        let clusters = clusters_across(stage);
        let squares = squares_across(stage);

        let step = 2.0 * HALF / (clusters * squares) as f32;

        laid.indices.clear();

        for cluster in 0..clusters * clusters {
            let [along, across] = [cluster % clusters, cluster / clusters].map(|at| at * squares);
            let first = laid.corners.len() as u32;

            let own = (0..(squares + 1).pow(2)).map(|corner| {
                let [x, z] = [
                    along + corner % (squares + 1),
                    across + corner / (squares + 1),
                ]
                .map(|at| at as f32 * step - HALF);

                Corner {
                    position: [x, 0.0, z],
                    normal: [0.0, 1.0, 0.0],
                    tangent: [1.0, 0.0, 0.0, 1.0],
                    at: [0.0; 2],
                }
            });
            let triangles: Vec<[u32; 3]> = (0..squares * squares)
                .flat_map(|square| {
                    let corner = square / squares * (squares + 1) + square % squares;
                    let beyond = corner + squares + 1;

                    [
                        [corner, beyond, corner + 1],
                        [corner + 1, beyond, beyond + 1],
                    ]
                })
                .collect();

            laid.corners.extend(own);
            laid.hierarchy
                .corners
                .extend(first..laid.corners.len() as u32);
            laid.hierarchy.clusters.push(Cluster {
                made_by: (stage + 1 < STAGES).then_some(stage),
                corners: (squares + 1).pow(2) as u8,
                triangles: triangles.len() as u8,
            });
            laid.indices
                .extend(triangles.iter().flatten().map(|corner| first + corner));
            laid.hierarchy.triangles.extend(
                triangles
                    .iter()
                    .map(|triangle| triangle.map(|corner| corner as u8)),
            );
        }

        laid.greys
            .resize(laid.corners.len(), self.greys[stage as usize]);
    }

    fn shaped(&self, stages: u32) -> Shaped {
        let mut laid = Laid {
            corners: Vec::new(),
            greys: Vec::new(),
            indices: Vec::new(),
            hierarchy: Hierarchy {
                topmost: 1,
                groups: (1..STAGES).map(group).collect(),
                ..Hierarchy::default()
            },
        };

        for stage in 0..stages {
            self.lays(stage, &mut laid);
        }

        let grid = grid_of_a_plate();
        let corners = laid.corners.len() as u32;
        let indices = laid.indices.len() as u32;
        let is_in_parts = stages == STAGES;

        let of_the_last = if is_in_parts {
            Part {
                corners: clusters_across(STAGES - 1).pow(2) / 2 * (SQUARES_OF_A_CLUSTER + 1).pow(2),
                indices: indices / 2,
            }
        } else {
            Part {
                corners: 0,
                indices: 0,
            }
        };

        Shaped {
            stages,
            grid,
            corners: laid
                .corners
                .iter()
                .flat_map(|corner| grid.packed(corner))
                .collect(),
            indices: laid.indices,
            besides: Besides {
                what: Beside {
                    is_tinted: true,
                    sets: 0,
                },
                bytes: laid
                    .greys
                    .iter()
                    .flat_map(|grey| packed_tint([*grey, *grey, *grey, 1.0]))
                    .collect(),
            },
            parts: [
                Part {
                    corners: corners - of_the_last.corners,
                    indices: indices - of_the_last.indices,
                },
                of_the_last,
            ][..if is_in_parts { PARTS } else { 1 }]
                .to_vec(),
            hierarchy: laid.hierarchy.begun_with(stages - 1),
        }
    }

    fn stages(&self) -> Vec<Stage> {
        (1..=STAGES)
            .map(|stages| {
                let shaped = self.shaped(stages);

                Stage {
                    corners: (shaped.corners.len() / shaped.grid.packed(&NOWHERE).len()) as u32,
                    covers: shaped.indices.len() as u32 / 3,
                    groups: stages - 1,
                    clusters: shaped.hierarchy.clusters.len() as u32,
                    triangles: shaped.hierarchy.triangles.len() as u32,
                    brings: (stages > 1).then(|| group(stages - 1)),
                }
            })
            .collect()
    }

    fn reads(&self) -> u32 {
        self.reads.load(Ordering::Relaxed)
    }
}

const NOWHERE: Corner = Corner {
    position: [0.0; 3],
    normal: [0.0, 1.0, 0.0],
    tangent: [1.0, 0.0, 0.0, 1.0],
    at: [0.0; 2],
};

impl StoredShape for Plate {
    fn begun_with(&self, stages: u32) -> Option<Shaped> {
        self.reads.fetch_add(1, Ordering::Relaxed);
        (self.sound > 0).then(|| self.shaped(stages.min(self.sound)))
    }
}

fn streamed(loader: &mut Loader, plate: &Arc<Plate>, material: &Material) -> Vec<MeshId> {
    let material = loader.material(material).expect("a material");
    let begun = plate.shaped(1);
    let from: Arc<Plate> = Arc::clone(plate);

    loader
        .streamed_meshes(&StreamedShape {
            begun: Shape {
                grid: begun.grid,
                corners: &begun.corners,
                indices: &begun.indices,
                material,
                holds: &[],
                besides: begun.besides.as_slice(),
                morphs: &[],
            },
            parts: &begun.parts,
            hierarchy: &begun.hierarchy,
            parts_of_the_whole: PARTS,
            stages: plate.stages(),
            from,
        })
        .expect("a mesh")
}

fn plates(from: &[Arc<Plate>]) -> Lit {
    plates_of(from, &matt(1.0, 0.0))
}

fn plates_of(from: &[Arc<Plate>], material: &Material) -> Lit {
    Lit::with(|loader| {
        from.iter()
            .enumerate()
            .flat_map(|(number, plate)| {
                streamed(loader, plate, material)
                    .into_iter()
                    .map(move |mesh| (mesh, Vec3::X * (number as f32 * APART)))
            })
            .collect()
    })
}

fn over(plate: u32, height: f64) -> View {
    held(
        DVec3::new(f64::from(plate) * f64::from(APART), height, 0.0),
        Vec3::NEG_Y,
        Vec3::NEG_Z,
        NO_STOPS,
    )
}

fn streams(lit: &mut Lit) {
    if let Some(raise) = lit.world.streams(A_SLOW_FRAME).expect("what streams") {
        lit.world
            .takes_up(raise.brought())
            .expect("the shapes brought");
    }
}

fn looks_and_brings(lit: &mut Lit, view: View) {
    for _ in 0..FRAMES_UNTIL_WHAT_WAS_SEEN_IS_FORGOTTEN {
        lit.nits(&[], NOON, view, 1);
        streams(lit);
    }
}

fn is_as_light_as(lit: &mut Lit, view: View, reflects: f32) -> bool {
    let mut plain = Lit::with(|loader| {
        let square = lighting::floor(reflects);
        let below = Vec3::X * view.position.x as f32;

        vec![(loaded(loader, &square), below)]
    });

    let wanted = plain.nits(&[], NOON, view, 4);
    let found = lit.nits(&[], NOON, view, 4);

    (found - wanted).abs().max_element() <= wanted.max_element() * 0.01
}

#[test]
fn with_more_runs_than_there_is_room_for_the_finest_clusters_are_drawn_and_nothing_is_lost() {
    if gpu_is_skipped() {
        return;
    }

    let solid = matt(1.0, 0.0);
    let holed = Material {
        cut: Cut::Below(0.5),
        ..solid
    };

    for material in [solid, holed] {
        let mut lit = plates_of(
            &[Plate::lighter_the_finer(), Plate::lighter_the_finer()],
            &material,
        );

        looks_and_brings(&mut lit, over(0, 1.0));
        looks_and_brings(&mut lit, over(1, 1.0));

        let along_both = View {
            vertical_field: 1.0,
            ..held(
                DVec3::new(0.0, 2.0, 0.0),
                Vec3::new(1.0, -0.2, 0.0),
                Vec3::Y,
                NO_STOPS,
            )
        };
        let [roomy, cramped] = [None, Some(0)].map(|room| {
            let mut eye = Eye::new();

            eye.cuts(Cuts::EveryHierarchy);

            if let Some(runs) = room {
                eye.lists_apart_no_more_than(runs);
            }

            let shot = Shot {
                scene: Scene {
                    placings: &lit.placings,
                    sky: NOON,
                    ..Scene::default()
                },
                view: along_both,
                effort: Effort::LIVE,
                size: WIDE,
                since_the_last: A_SLOW_FRAME,
                reveals: None,
            };

            lit.studio
                .sighted(&lit.world, &mut eye, &shot)
                .expect("a frame that ran")
                .seen
        });

        let pixels = || roomy.iter().zip(&cramped);
        let drawn = || pixels().filter(|(roomy, _)| roomy[0] > 0);
        let lost = drawn().filter(|(roomy, cramped)| roomy[0] != cramped[0]);
        let as_cut = drawn().filter(|(roomy, cramped)| roomy == cramped);
        let finer = drawn().filter(|(roomy, cramped)| cramped[1] < roomy[1]);
        let coarser = drawn().filter(|(roomy, cramped)| cramped[1] > roomy[1]);

        assert_eq!(lost.count(), 0);
        assert_eq!(coarser.count(), 0);
        assert!(as_cut.count() > LEAST_PIXELS_OF_A_PLATE);
        assert!(finer.count() > LEAST_PIXELS_OF_A_PLATE);

        lit.heard_nothing();
    }
}

#[test]
fn a_shape_is_its_coarsest_until_an_eye_tells_more_apart_and_then_as_fine_as_it_tells() {
    if gpu_is_skipped() {
        return;
    }

    let plate = Plate::lighter_the_finer();
    let mut lit = plates(&[Arc::clone(&plate)]);

    for (height, grey, reads) in [(100.0, 0.2, 0), (20.0, 0.4, 1), (1.0, 0.8, 2)] {
        looks_and_brings(&mut lit, over(0, height));

        let streaming = lit.world.streaming().shapes;

        assert!(
            is_as_light_as(&mut lit, over(0, height), grey),
            "from {height} m"
        );
        assert_eq!(plate.reads(), reads, "from {height} m");
        assert_eq!((streaming.count, streaming.held), (1, streaming.wanted));
    }

    lit.heard_nothing();
}

#[test]
fn a_shape_out_of_sight_is_brought_as_fine_for_the_rays_that_may_reach_it() {
    if gpu_is_skipped() {
        return;
    }

    let plate = Plate::lighter_the_finer();
    let mut lit = plates(&[plate]);

    looks_and_brings(
        &mut lit,
        View {
            toward: Vec3::Y,
            ..over(0, 1.0)
        },
    );

    assert!(is_as_light_as(&mut lit, over(0, 1.0), 0.8));

    lit.heard_nothing();
}

#[test]
fn what_each_of_two_eyes_is_near_is_brought_whole() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = plates(&[Plate::lighter_the_finer(), Plate::lighter_the_finer()]);
    let mut others = Eyes::new();

    for _ in 0..FRAMES_UNTIL_WHAT_WAS_SEEN_IS_FORGOTTEN {
        let glances = [0, 1].map(|plate| Glance {
            eye: EyeId(u64::from(plate) + 1),
            world: None,
            shot: Shot {
                scene: Scene {
                    placings: &lit.placings,
                    sky: NOON,
                    ..Scene::default()
                },
                view: over(plate, 1.0),
                effort: Effort::LIVE,
                size: SMALL,
                since_the_last: A_SLOW_FRAME,
                reveals: None,
            },
            one_frame_in: 1,
            rests_after: None,
        });

        lit.studio
            .sees_beside(
                &lit.world,
                &mut others,
                &glances,
                &ImageDescription::UNDESCRIBED,
            )
            .expect("what others see");
        streams(&mut lit);
    }

    assert!(is_as_light_as(&mut lit, over(0, 1.0), 0.8));
    assert!(is_as_light_as(&mut lit, over(1, 1.0), 0.8));

    lit.heard_nothing();
}

#[test]
fn as_one_walks_what_is_near_is_whole_and_the_room_given_to_shapes_is_never_passed() {
    const PLATES: u32 = 4;
    const WHOLE_AT_ONCE: u64 = 2;

    if gpu_is_skipped() {
        return;
    }

    let shapes_hold = |lit: &Lit| -> u64 {
        lit.gpu
            .memory_held()
            .into_iter()
            .filter(|(what, _)| [HeldFor::Meshes, HeldFor::Structures].contains(what))
            .map(|(_, bytes)| bytes)
            .sum()
    };
    let whole = {
        let mut lit = plates(&[Plate::lighter_the_finer()]);

        looks_and_brings(&mut lit, over(0, 1.0));
        lit.world.streaming().shapes.held
    };

    let mut lit = plates(&std::array::from_fn::<_, { PLATES as usize }, _>(|_| {
        Plate::lighter_the_finer()
    }));

    let room = whole * WHOLE_AT_ONCE;

    lit.nits(&[], NOON, over(0, 100.0), 1);
    lit.world.gives_what_is_streamed(Some(room));

    let besides = shapes_hold(&lit).saturating_sub(lit.world.streaming().shapes.held);

    for plate in (0..PLATES).chain((0..PLATES).rev()) {
        for _ in 0..FRAMES_UNTIL_WHAT_WAS_SEEN_IS_FORGOTTEN {
            lit.nits(&[], NOON, over(plate, 1.0), 1);
            streams(&mut lit);

            let told = lit.world.streaming().shapes.held;
            let held = shapes_hold(&lit) - besides;

            assert!(told <= room, "{told} of {room}");
            assert!(held <= room, "{held} of {room}, and {told} told");
        }

        assert!(
            is_as_light_as(&mut lit, over(plate, 1.0), 0.8),
            "plate {plate}"
        );
    }

    lit.world.gives_what_is_streamed(Some(0));

    looks_and_brings(&mut lit, over(0, 1.0));

    assert!(is_as_light_as(&mut lit, over(0, 1.0), 0.2));

    lit.world.gives_what_is_streamed(None);

    looks_and_brings(&mut lit, over(0, 1.0));

    assert!(is_as_light_as(&mut lit, over(0, 1.0), 0.8));

    lit.heard_nothing();
}

#[test]
fn a_shape_worn_in_another_material_is_brought_along_with_its_own() {
    if gpu_is_skipped() {
        return;
    }

    let plate = Plate::lighter_the_finer();
    let mut lit = plates(&[]);

    let mut loader = lit.world.loader();

    let own = streamed(&mut loader, &plate, &matt(1.0, 0.0));
    let parcel = loader.parcel().expect("a parcel");
    let parcel = lit.world.take_in(parcel).expect("it is taken in");
    let fitted = lit
        .world
        .puts_on(parcel, &[(0, matt(0.5, 0.0))])
        .expect("an outfit");

    lit.placings = own
        .iter()
        .map(|mesh| fitted.instead[mesh])
        .zip(0..)
        .map(|(mesh, whose)| Placing {
            whose,
            mesh,
            turned: Mat3::IDENTITY,
            at: DVec3::ZERO,
            pose: None,
            stillness: Stillness::Moves,
        })
        .collect();

    assert!(is_as_light_as(&mut lit, over(0, 1.0), 0.1));

    looks_and_brings(&mut lit, over(0, 1.0));

    assert!(is_as_light_as(&mut lit, over(0, 1.0), 0.4));

    lit.placings = Placings::new();
    lit.world.let_go(parcel);

    assert_eq!(lit.world.streaming().shapes.count, 0);

    lit.heard_nothing();
}

#[test]
fn a_shape_that_cannot_be_read_whole_shows_what_can_and_is_not_read_over_and_over() {
    if gpu_is_skipped() {
        return;
    }

    for (sound, grey) in [(0, 0.2), (1, 0.2), (2, 0.4)] {
        let plate = Plate::sound_as_far_as(sound);
        let mut lit = plates(&[Arc::clone(&plate)]);

        for _ in 0..3 {
            looks_and_brings(&mut lit, over(0, 1.0));
        }

        assert!(
            is_as_light_as(&mut lit, over(0, 1.0), grey),
            "{sound} are sound"
        );
        assert_eq!(plate.reads(), 1, "{sound} are sound");

        lit.heard_nothing();
    }
}

#[test]
fn a_shape_that_comes_while_it_is_looked_at_seems_to_have_moved_nowhere() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = plates(&[Plate::lighter_the_finer()]);
    let mut eye = Eye::new();
    let mut changes = 0;

    for _ in 0..FRAMES_UNTIL_WHAT_WAS_SEEN_IS_FORGOTTEN {
        let had = lit.world.streaming().shapes.held;

        streams(&mut lit);
        changes += u32::from(lit.world.streaming().shapes.held != had);

        let shot = Shot {
            scene: Scene {
                placings: &lit.placings,
                sky: NOON,
                ..Scene::default()
            },
            view: over(0, 1.0),
            effort: Effort::LIVE,
            size: SMALL,
            since_the_last: A_SLOW_FRAME,
            reveals: None,
        };
        let sighting = lit
            .studio
            .sighted(&lit.world, &mut eye, &shot)
            .expect("a frame that ran");

        assert!(
            sighting
                .motion_in_halves
                .iter()
                .flat_map(|[along, across, ..]| [along, across])
                .all(|half| of_a_half(*half).abs() < 0.01),
            "after {changes} changes"
        );
    }

    assert!(changes > 0);

    lit.heard_nothing();
}

#[test]
fn a_picture_taken_of_shapes_is_the_same_whatever_was_played_before() {
    if gpu_is_skipped() {
        return;
    }

    let taken = |played: &[View]| {
        let mut lit = plates(&[Plate::lighter_the_finer(), Plate::lighter_the_finer()]);

        let coarsest = lit.world.streaming().shapes.held;

        for view in played {
            looks_and_brings(&mut lit, *view);
        }

        let shot = Shot {
            scene: Scene {
                placings: &lit.placings,
                sky: NOON,
                ..Scene::default()
            },
            view: View {
                vertical_field: 0.9,
                ..held(
                    DVec3::new(0.0, 1.0, 2.0),
                    Vec3::new(1.0, -0.2, -0.3),
                    Vec3::Y,
                    NO_STOPS,
                )
            },
            effort: Effort::REFERENCE,
            size: LARGE,
            since_the_last: Duration::MAX,
            reveals: None,
        };

        lit.studio
            .brings_what_is_wanted(&mut lit.world, &[shot])
            .expect("the shapes");

        let held = lit.world.streaming().shapes;
        let light = lit
            .studio
            .filmed(
                &lit.world,
                repeat_n(shot, 4),
                &ImageDescription::UNDESCRIBED,
            )
            .expect("a picture")
            .light;

        lit.heard_nothing();
        (coarsest, held, light)
    };

    let (coarsest, held, at_once) = taken(&[]);
    let (_, after_going_near, near_first) = taken(&[over(0, 1.0), over(1, 1.0)]);
    let (_, after_going_far, far_first) = taken(&[over(1, 200.0)]);

    assert_eq!(held.held, held.wanted);
    assert!(held.held > coarsest);
    assert_eq!(after_going_near, held);
    assert_eq!(after_going_far, held);
    assert!(near_first == at_once);
    assert!(far_first == at_once);
}

#[test]
fn what_of_a_shape_is_held_against_what_is_wanted_is_shown_by_its_colour() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = plates(&[Plate::lighter_the_finer()]);
    let looks = |lit: &mut Lit, aspect| -> [f32; 3] {
        let shot = Shot {
            scene: Scene {
                placings: &lit.placings,
                sky: NOON,
                ..Scene::default()
            },
            view: over(0, 1.0),
            effort: Effort::LIVE,
            size: SMALL,
            since_the_last: A_SLOW_FRAME,
            reveals: Some(Reveal::of(aspect)),
        };
        let shown = lit
            .studio
            .filmed(&lit.world, [shot], &ImageDescription::UNDESCRIBED)
            .expect("a frame that ran")
            .developed;
        let [red, green, blue, _] = shown[shown.len() / 2];

        [red, green, blue]
    };
    let whole = |[red, green, blue]: [f32; 3]| green > red * 1.5 && green > blue * 1.5;
    let short = |[red, green, blue]: [f32; 3]| red > green && green > blue * 1.5;
    let grey =
        |[red, green, blue]: [f32; 3]| (red - blue).abs() < 0.01 && (red - green).abs() < 0.01;

    looks(&mut lit, Aspect::ClustersHeld);
    lit.world.gives_what_is_streamed(Some(0));
    streams(&mut lit);

    let lacking = looks(&mut lit, Aspect::ClustersHeld);

    lit.world.gives_what_is_streamed(None);
    looks_and_brings(&mut lit, over(0, 1.0));

    let held = looks(&mut lit, Aspect::ClustersHeld);
    let of_no_texture = looks(&mut lit, Aspect::TexturesHeld);

    assert!(short(lacking), "{lacking:?}");
    assert!(whole(held), "{held:?}");
    assert!(grey(of_no_texture), "{of_no_texture:?}");

    lit.heard_nothing();
}

fn plates_are_brought_within_what_a_frame_has_for_them(gpu: Gpu) {
    const PLATES: usize = 24;

    let mut lit = Lit::on(gpu, |loader| {
        (0..PLATES)
            .flat_map(|_| streamed(loader, &Plate::lighter_the_finer(), &matt(1.0, 0.0)))
            .map(|mesh| (mesh, Vec3::ZERO))
            .collect()
    });

    for _ in 0..FRAMES_UNTIL_WHAT_WAS_SEEN_IS_FORGOTTEN {
        lit.nits(&[], NOON, over(0, 1.0), 1);

        let Some(raise) = lit.world.streams(A_SLOW_FRAME).expect("what streams") else {
            continue;
        };
        let brings = thread::spawn(move || raise.brought());

        while !brings.is_finished() {
            let comes_twice = lit.world.streams(Duration::ZERO).expect("what streams");

            assert!(comes_twice.is_none());

            thread::sleep(Duration::from_millis(1));
        }

        lit.world
            .takes_up(brings.join().expect("a thread that ends"))
            .expect("the shapes brought");
    }

    let built = lit.world.built();
    let a_frame = lit.world.triangles_built_a_frame();

    assert!(built.triangles > a_frame);
    assert!(built.most_in_a_turn > 0 && built.most_in_a_turn <= a_frame);
    assert!(is_as_light_as(&mut lit, over(0, 1.0), 0.8));

    lit.heard_nothing();
}

#[test]
fn shapes_that_come_while_frames_are_drawn_are_built_a_little_a_frame_until_all_are_whole() {
    if gpu_is_skipped() {
        return;
    }

    let gpu = Gpu::without_a_window(c"laurus-render tests", Validation::Required)
        .expect("a device that can trace rays")
        .compiling_once_used();

    plates_are_brought_within_what_a_frame_has_for_them(gpu);
}

#[test]
fn shapes_come_as_well_to_a_card_that_has_one_queue_for_all() {
    if gpu_is_skipped() {
        return;
    }

    let gpu = Gpu::with_one_queue(c"laurus-render tests", Validation::Required)
        .expect("a device that can trace rays")
        .compiling_once_used();

    plates_are_brought_within_what_a_frame_has_for_them(gpu);
}
