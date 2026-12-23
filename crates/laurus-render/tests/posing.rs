use std::{iter::repeat_n, time::Duration};

use glam::{Affine3A, DVec3, Mat3, Mat4, Vec3};
use laurus_color::ImageDescription;
use laurus_core::{Besides, Corner, Grid, Hold, Morph};
use laurus_platform::Size;
use laurus_render::{
    Effort, Exposure, Finish, Gpu, Grading, Lamp, Lens, Lit, Loader, Material, MeshId, Placing,
    Placings, Pose, Scene, Shape, Shot, Shutter, Sky, Stillness, Studio, Textured, Validation,
    View, World,
};

use crate::gpu_is_skipped;

pub const PICTURE: Size = Size {
    width: 96,
    height: 72,
};
const NIGHT: Sky = Sky {
    toward_the_sun: Vec3::Y,
    lux_above_the_air: 0.0,
    kelvin: 5772.0,
    angle_across_the_sun: 0.0093,
    haze: 1.0,
    ground_reflectance: 0.0,
    above_the_sea: 200.0,
    moon: None,
    stars: None,
    picture: None,
};
const VIEW: View = View {
    position: DVec3::ZERO,
    toward: Vec3::NEG_Z,
    up: Vec3::Y,
    vertical_field: 0.7,
    exposure: Exposure::Held { stops: 0.0 },
    white: None,
    flat: None,
    grade: Grading::NONE,
    lens: Lens::NONE,
    shutter: Shutter::NONE,
};
const LAMP: Lamp = Lamp {
    at: DVec3::new(1.5, 2.0, -1.0),
    toward: Vec3::NEG_Y,
    candela: Vec3::splat(160.0),
    radius: 0.05,
    cone: None,
    pattern: None,
};
pub const AHEAD: DVec3 = DVec3::new(0.0, 0.0, -4.0);
const COLUMNS: u32 = 8;

#[derive(Clone)]
pub struct Strip {
    pub corners: Vec<Corner>,
    pub holds: Vec<Hold>,
    pub indices: Vec<u32>,
}

pub struct Stage {
    pub studio: Studio,
    pub world: World,
    pub gpu: Gpu,
}

pub fn strip() -> Strip {
    let columns = (0..=COLUMNS).map(|column| column as f32 / COLUMNS as f32);
    let (corners, holds) = columns
        .flat_map(|along| [(along, -0.5), (along, 0.5)])
        .map(|(along, up)| {
            (
                Corner {
                    position: [along * 2.0 - 1.0, up, 0.0],
                    normal: [0.0, 0.0, 1.0],
                    tangent: [1.0, 0.0, 0.0, 1.0],
                    at: [along, up],
                },
                Hold::strongest([(0, 1.0 - along), (1, along)]),
            )
        })
        .unzip();

    Strip {
        corners,
        holds,
        indices: (0..COLUMNS)
            .map(|column| column * 2)
            .flat_map(|first| [0, 2, 3, 0, 3, 1].map(|corner| first + corner))
            .collect(),
    }
}

fn between_two_that_stand_out_of_sight() -> Strip {
    let mut strip = strip();

    strip.holds.fill(Hold::strongest([(1, 1.0)]));

    for aside in [-6.0, 6.0] {
        let first = strip.corners.len() as u32;

        for (x, y) in [(0.0, 0.0), (0.1, 0.0), (0.0, 0.1)] {
            strip.corners.push(Corner {
                position: [aside + x, y, 0.0],
                ..strip.corners[0]
            });
            strip.holds.push(Hold::FIRST);
        }

        strip.indices.extend([first, first + 1, first + 2]);
    }

    strip
}

pub fn rows_of(transform: &Affine3A) -> [[f32; 4]; 3] {
    let matrix = Mat4::from(*transform);

    [0, 1, 2].map(|row| matrix.row(row).to_array())
}

pub fn bent(strip: &Strip, joints: &[Affine3A; 2]) -> Strip {
    let corners = strip
        .corners
        .iter()
        .zip(&strip.holds)
        .map(|(corner, hold)| {
            let moved = hold
                .pulls()
                .map(|(joint, share)| Mat4::from(joints[usize::from(joint)]) * share)
                .fold(Mat4::ZERO, |all, one| all + one);
            let turned = Mat3::from_mat4(moved);

            Corner {
                position: moved.transform_point3(corner.position.into()).to_array(),
                normal: (turned.inverse().transpose() * Vec3::from(corner.normal))
                    .normalize()
                    .to_array(),
                ..*corner
            }
        })
        .collect();

    Strip {
        corners,
        holds: Vec::new(),
        indices: strip.indices.clone(),
    }
}

pub fn loaded(loader: &mut Loader, strip: &Strip) -> MeshId {
    morphed(loader, strip, &[], &painted())
}

pub fn painted() -> Material {
    Material {
        colour: Textured {
            factor: [0.6, 0.5, 0.4, 1.0],
            texture: None,
        },
        finish: Finish::MetalAndRoughness {
            metalness: 0.0,
            roughness: 0.5,
            texture: None,
        },
        ..Material::default()
    }
}

pub fn morphed(
    loader: &mut Loader,
    strip: &Strip,
    morphs: &[Morph],
    material: &Material,
) -> MeshId {
    let grid = Grid::around(strip.corners.iter().map(|corner| corner.position)).expect("a grid");
    let corners: Vec<u8> = strip
        .corners
        .iter()
        .flat_map(|corner| grid.packed(corner))
        .collect();
    let holds: Vec<u8> = strip.holds.iter().flat_map(Hold::packed).collect();
    let material = loader.material(material).expect("a material");

    loader
        .mesh(&Shape {
            grid,
            corners: &corners,
            indices: &strip.indices,
            material,
            holds: &holds,
            besides: Besides::NOTHING,
            morphs,
        })
        .expect("a mesh")
}

pub const fn placed(mesh: MeshId, at: DVec3, pose: Option<Pose>) -> Placing {
    Placing {
        whose: 7,
        mesh,
        turned: Mat3::IDENTITY,
        at,
        pose,
        stillness: Stillness::Moves,
    }
}

impl Stage {
    pub fn with<T>(load: impl FnOnce(&mut Loader) -> T) -> (Self, T) {
        let gpu = Gpu::without_a_window(c"laurus-render tests", Validation::Required)
            .expect("a device that can trace rays")
            .compiling_once_used();
        let mut loader = Loader::new(&gpu).expect("a loader");

        let held = load(&mut loader);

        (
            Self {
                studio: Studio::new(&gpu).expect("a studio"),
                world: loader.finish().expect("a world"),
                gpu,
            },
            held,
        )
    }

    pub fn filmed(&mut self, effort: Effort, frames: &[Vec<Placing>]) -> Vec<[f32; 4]> {
        let mut standing = Placings::new();
        let mut slots = Vec::new();

        let frames: Vec<Placings> = frames
            .iter()
            .map(|placings| {
                standing.stand_as(&mut slots, placings.iter().cloned());

                standing.clone()
            })
            .collect();
        let shots = frames.iter().map(|placings| Shot {
            scene: Scene {
                placings,
                lamps: &[LAMP],
                sky: NIGHT,
                fog: None,
                ..Scene::default()
            },
            view: VIEW,
            effort,
            size: PICTURE,
            since_the_last: Duration::from_millis(16),
            reveals: None,
        });

        self.studio
            .filmed(&self.world, shots, &ImageDescription::UNDESCRIBED)
            .expect("frames that ran")
            .light
    }
}

pub fn brightness(light: &[[f32; 4]]) -> f32 {
    light.iter().map(|[_, green, ..]| green).sum::<f32>() / light.len() as f32
}

pub fn apart(one: &[[f32; 4]], other: &[[f32; 4]]) -> f32 {
    one.iter()
        .zip(other)
        .map(|(one, other)| (one[1] - other[1]).abs())
        .sum::<f32>()
        / one.len() as f32
}

#[test]
fn a_mesh_posed_by_its_joints_is_lit_as_one_that_was_made_in_that_shape() {
    if gpu_is_skipped() {
        return;
    }

    let joints = [
        Affine3A::from_rotation_x(0.3),
        Affine3A::from_translation(Vec3::new(0.2, 0.4, 0.6)) * Affine3A::from_rotation_y(-0.7),
    ];
    let straight = strip();

    let shaped = bent(&straight, &joints);

    let (mut stage, [posed, made]) =
        Stage::with(|loader| [&straight, &shaped].map(|strip| loaded(loader, strip)));
    let pose = Pose::of(joints.iter().map(rows_of));
    let mut filmed = |placing: Placing| {
        stage.filmed(
            Effort::REFERENCE,
            &repeat_n(vec![placing], 48).collect::<Vec<_>>(),
        )
    };

    let of_the_posed = filmed(placed(posed, AHEAD, Some(pose)));
    let of_the_made = filmed(placed(made, AHEAD, None));
    let of_the_unposed = filmed(placed(posed, AHEAD, None));

    let bright = brightness(&of_the_made);
    let off = apart(&of_the_posed, &of_the_made);
    let unlike = apart(&of_the_unposed, &of_the_made);

    assert!(bright > 0.1, "{bright}");
    assert!(off < bright * 0.03, "{off} of {bright}");
    assert!(unlike > bright * 0.2, "{unlike} of {bright}");
    assert_eq!(stage.gpu.complaints().heard, 0);
}

#[test]
fn what_a_pose_moves_is_followed_as_what_its_place_moves_is() {
    if gpu_is_skipped() {
        return;
    }

    let (mut stage, mesh) =
        Stage::with(|loader| loaded(loader, &between_two_that_stand_out_of_sight()));
    let aside = |frame: u32| Vec3::new((frame as f32 * 0.3).sin() * 0.6, 0.0, 0.0);

    let posed = |frame| {
        let joints = [Vec3::ZERO, aside(frame)].map(Affine3A::from_translation);

        vec![placed(
            mesh,
            AHEAD,
            Some(Pose::of(joints.iter().map(rows_of))),
        )]
    };
    let carried = |frame| vec![placed(mesh, AHEAD + aside(frame).as_dvec3(), None)];
    let stopping = |frame: u32| frame.min(28);

    for frames in [24, 40] {
        let of_the_posed = stage.filmed(
            Effort::LIVE,
            &(0..frames).map(stopping).map(posed).collect::<Vec<_>>(),
        );
        let of_the_carried = stage.filmed(
            Effort::LIVE,
            &(0..frames).map(stopping).map(carried).collect::<Vec<_>>(),
        );

        let bright = brightness(&of_the_carried);
        let off = apart(&of_the_posed, &of_the_carried);

        assert!(bright > 0.1, "{bright}");
        assert!(off < bright * 0.05, "{off} of {bright} after {frames}");
    }

    assert_eq!(stage.gpu.complaints().heard, 0);
}

#[test]
fn room_to_pose_in_is_given_back_once_the_posed_are_gone() {
    if gpu_is_skipped() {
        return;
    }

    let (mut stage, mesh) = Stage::with(|loader| loaded(loader, &strip()));
    let moved = |frame: u32| Pose::of([rows_of(&Affine3A::from_rotation_x(frame as f32 * 0.1)); 2]);
    let before = stage.world.heap_free();

    let crowd: Vec<Vec<Placing>> = (0..6)
        .map(|frame| {
            (0..40)
                .map(|whose| Placing {
                    whose,
                    ..placed(mesh, AHEAD, Some(moved(frame)))
                })
                .collect()
        })
        .collect();

    stage.filmed(Effort::LIVE, &crowd);
    stage.filmed(Effort::LIVE, &vec![Vec::new(); 4]);

    assert_eq!(stage.world.heap_free(), before);
    assert_eq!(stage.gpu.complaints().heard, 0);
}

#[test]
fn a_posed_mesh_throws_the_shadow_of_its_shape_by_raster_in_the_frame_it_bends() {
    if gpu_is_skipped() {
        return;
    }

    let joints = [
        Affine3A::from_translation(Vec3::new(0.3, 0.6, 0.0)),
        Affine3A::from_translation(Vec3::new(-0.2, -0.9, 0.4)),
    ];
    let straight = strip();

    let shaped = bent(&straight, &joints);

    let (mut stage, [posed, made]) =
        Stage::with(|loader| [&straight, &shaped].map(|strip| loaded(loader, strip)));
    let rasterized = Effort {
        lit: Lit::Rasterized,
        ..Effort::REFERENCE
    };
    let before_a_wall = |placing: Placing| {
        vec![
            placing,
            Placing {
                whose: 8,
                turned: Mat3::from_diagonal(Vec3::new(4.0, 6.0, 1.0)),
                ..placed(made, AHEAD + DVec3::NEG_Z * 1.5, None)
            },
        ]
    };

    let in_the_pose = |joints: &[Affine3A]| {
        before_a_wall(placed(
            posed,
            AHEAD,
            Some(Pose::of(joints.iter().map(rows_of))),
        ))
    };
    let at_rest = in_the_pose(&[Affine3A::IDENTITY; 2]);

    let as_made = stage.filmed(
        rasterized,
        &vec![before_a_wall(placed(made, AHEAD, None)); 3],
    );
    let unbent = stage.filmed(rasterized, &vec![at_rest.clone(); 3]);
    let as_it_bent = stage.filmed(
        rasterized,
        &[at_rest.clone(), at_rest, in_the_pose(&joints)],
    );

    let bright = brightness(&as_made);
    let off = apart(&as_it_bent, &as_made);
    let unlike = apart(&unbent, &as_made);

    assert!(bright > 0.1, "{bright}");
    assert!(off < bright * 0.02, "{off} of {bright}");
    assert!(unlike > bright * 0.2, "{unlike} of {bright}");
    assert_eq!(stage.gpu.complaints().heard, 0);
}
