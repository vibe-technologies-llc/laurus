use std::{iter::repeat_n, time::Duration};

use glam::{Affine3A, DVec2, DVec3, Mat3, Vec2, Vec3};
use laurus_color::ImageDescription;
use laurus_core::{Besides, Corner, Grid};
use laurus_platform::Size;
use laurus_render::{
    BedId, Crowd, Culled, Culls, Cut, Detail, Details, Effort, Eye, Finish, Gpu, Loader, Material,
    MeshId, Placing, Placings, Pose, Scene, Shape, Shot, Sighting, Sky, Sprig, Stillness, Studio,
    Textured, Validation, View, Wind, World,
};

use crate::{
    gpu_is_skipped,
    lighting::{Square, held, loaded, matt},
    posing,
};

pub(crate) const PICTURE: Size = Size {
    width: 320,
    height: 200,
};
const ODD: Size = Size {
    width: 333,
    height: 187,
};
const TINY: Size = Size {
    width: 5,
    height: 3,
};
const A_FRAME: Duration = Duration::from_millis(16);
const SPRIGS: usize = 300;
const IN_DAYLIGHT: laurus_render::Exposure = laurus_render::Exposure::Held { stops: 13.0 };

pub(crate) struct Meshes {
    pub(crate) floor: MeshId,
    pub(crate) block: MeshId,
    pub(crate) ragged: MeshId,
    pub(crate) mirror: MeshId,
    pub(crate) strip: MeshId,
    pub(crate) fin: MeshId,
    pub(crate) leaf: MeshId,
    pub(crate) bed: BedId,
}

pub(crate) struct Yard {
    pub(crate) gpu: Gpu,
    pub(crate) studio: Studio,
    pub(crate) world: World,
    pub(crate) of: Meshes,
}

pub(crate) struct Frame {
    pub(crate) placings: Placings,
    pub(crate) crowds: Vec<Crowd>,
    pub(crate) view: View,
    pub(crate) size: Size,
    pub(crate) seconds: f64,
}

fn block(loader: &mut Loader, material: &Material) -> MeshId {
    let sides = [Vec3::X, Vec3::Y, Vec3::Z]
        .into_iter()
        .flat_map(|axis| [axis, -axis])
        .map(|out| (out, out.any_orthonormal_vector()));
    let corners: Vec<Corner> = sides
        .flat_map(|(out, along)| {
            let aside = out.cross(along);

            [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, y)| Corner {
                position: (out + along * x + aside * y).to_array(),
                normal: out.to_array(),
                tangent: along.extend(1.0).to_array(),
                at: [x * 0.5 + 0.5, y * 0.5 + 0.5],
            })
        })
        .collect();
    let indices: Vec<u32> = (0..6)
        .flat_map(|side| [0, 1, 2, 0, 2, 3].map(|corner| side * 4 + corner))
        .collect();
    let grid = Grid::around(corners.iter().map(|corner| corner.position)).expect("a grid");

    let packed: Vec<u8> = corners
        .iter()
        .flat_map(|corner| grid.packed(corner))
        .collect();
    let material = loader.material(material).expect("a material");

    loader
        .mesh(&Shape {
            grid,
            corners: &packed,
            indices: &indices,
            material,
            holds: &[],
            besides: Besides::NOTHING,
            morphs: &[],
        })
        .expect("a mesh")
}

fn ragged() -> Material {
    Material {
        colour: Textured {
            factor: [0.3, 0.6, 0.2, 0.5],
            texture: None,
        },
        cut: Cut::ByChance,
        ..Material::default()
    }
}

fn polished() -> Material {
    Material {
        finish: Finish::MetalAndRoughness {
            metalness: 1.0,
            roughness: 0.05,
            texture: None,
        },
        ..Material::default()
    }
}

const fn upright(half: f32, material: Material) -> Square {
    Square {
        centre: Vec3::ZERO,
        right: Vec3::new(half, 0.0, 0.0),
        up: Vec3::new(0.0, half, 0.0),
        material,
    }
}

impl Yard {
    pub(crate) fn new() -> Self {
        let gpu = Gpu::without_a_window(c"laurus-render tests", Validation::Required)
            .expect("a device that can trace rays")
            .compiling_once_used();
        let mut loader = Loader::new(&gpu).expect("a loader");

        let sprigs: Vec<Sprig> = (0..SPRIGS)
            .map(|number| {
                let along = number as f32;

                Sprig {
                    at: Vec3::new(
                        (along * 2.399).cos() * along.sqrt() * 0.4,
                        0.0,
                        (along * 2.399).sin() * along.sqrt() * 0.4,
                    ),
                    up: Vec3::Y,
                    turn: along * 0.77,
                    size: 0.4 + 0.3 * (along * 0.9).sin().abs(),
                    goes_at: along / SPRIGS as f32,
                }
            })
            .collect();
        let of = Meshes {
            floor: loaded(
                &mut loader,
                &Square {
                    centre: Vec3::ZERO,
                    right: Vec3::X * 80.0,
                    up: Vec3::NEG_Z * 80.0,
                    material: matt(0.5, 0.0),
                },
            ),
            block: block(&mut loader, &matt(0.6, 0.0)),
            ragged: block(&mut loader, &ragged()),
            mirror: loaded(&mut loader, &upright(1.0, polished())),
            strip: posing::loaded(&mut loader, &posing::strip()),
            fin: loaded(&mut loader, &upright(0.5, matt(0.3, 0.0))),
            leaf: loaded(&mut loader, &upright(0.5, ragged())),
            bed: loader.bed(&sprigs).expect("a bed"),
        };

        Self {
            studio: Studio::new(&gpu).expect("a studio"),
            world: loader.finish().expect("a world"),
            gpu,
            of,
        }
    }

    pub(crate) fn floor(&self) -> Placing {
        standing(0, self.of.floor, DVec3::ZERO, Vec3::ONE)
    }

    pub(crate) fn blocks(&self, count: u64) -> impl Iterator<Item = Placing> {
        let of = [self.of.block, self.of.block, self.of.ragged];

        (0..count).map(move |number| {
            let [along, aside] = [number % 20, number / 20].map(|part| part as f64 * 2.5);
            let grown = 0.4 + 0.1 * (number * 7 % 5) as f32;

            Placing {
                turned: Mat3::from_rotation_y(number as f32 * 0.4)
                    * Mat3::from_diagonal(Vec3::new(grown, 1.6 * grown, 0.8 * grown)),
                ..standing(
                    100 + number,
                    of[(number % 3) as usize],
                    DVec3::new(along - 24.0, f64::from(grown), -aside - 4.0),
                    Vec3::ONE,
                )
            }
        })
    }

    fn wall(&self, at: DVec3) -> Placing {
        standing(1, self.of.block, at, Vec3::new(30.0, 8.0, 0.2))
    }

    pub(crate) fn crowd(&self, whose: u64, at: DVec3) -> Crowd {
        Crowd {
            whose,
            bed: self.of.bed,
            details: Details::of(
                self.of.fin,
                [Detail {
                    mesh: self.of.leaf,
                    from: 24.0,
                }],
            ),
            turned: Mat3::IDENTITY,
            at,
            all_within: 14.0,
            widens_to: 2.0,
            bows: 0.5,
            yields: 0.0,
        }
    }

    pub(crate) fn posed(&self, whose: u64, at: DVec3, turn: f32) -> Placing {
        let joints = [
            Affine3A::from_rotation_x(turn * 0.2),
            Affine3A::from_translation(Vec3::new(0.2, turn.sin(), 0.6))
                * Affine3A::from_rotation_y(-turn),
        ];

        Placing {
            pose: Some(Pose::of(joints.iter().map(posing::rows_of))),
            ..standing(whose, self.of.strip, at, Vec3::ONE)
        }
    }

    pub(crate) fn sighted(&mut self, eye: &mut Eye, frame: &Frame) -> Sighting {
        self.studio
            .sighted(&self.world, eye, &shot_of(frame))
            .expect("a frame that ran")
    }

    fn filmed(&mut self, culls: Culls, frame: &Frame) -> (Vec<[f32; 4]>, Culled) {
        self.studio.culls(culls);

        let filmed = self
            .studio
            .filmed(
                &self.world,
                repeat_n(shot_of(frame), 24),
                &ImageDescription::UNDESCRIBED,
            )
            .expect("frames that ran");

        (filmed.light, filmed.spent.culled.expect("what was told"))
    }
}

pub(crate) fn shot_of(frame: &Frame) -> Shot<'_> {
    Shot {
        scene: Scene {
            placings: &frame.placings,
            crowds: &frame.crowds,
            wind: Some(Wind {
                toward: Vec2::X,
                metres_a_second: 8.0,
                blown: DVec2::X * frame.seconds * 8.0,
                seconds: frame.seconds,
            }),
            sky: Sky {
                toward_the_sun: Vec3::new(0.5, 0.8, 0.4).normalize(),
                ..Sky::default()
            },
            ..Scene::default()
        },
        view: frame.view,
        effort: Effort::LIVE,
        size: frame.size,
        since_the_last: A_FRAME,
        reveals: None,
    }
}

pub(crate) fn standing(whose: u64, mesh: MeshId, at: DVec3, grown: Vec3) -> Placing {
    Placing {
        whose,
        mesh,
        turned: Mat3::from_diagonal(grown),
        at,
        pose: None,
        stillness: Stillness::Moves,
    }
}

pub(crate) const fn from(at: DVec3, toward: Vec3) -> View {
    View {
        vertical_field: 0.9,
        ..held(at, toward, Vec3::Y, IN_DAYLIGHT)
    }
}

fn frames_of_a_busy_yard(yard: &Yard) -> Vec<Frame> {
    let wall = yard.wall(DVec3::new(0.0, 8.0, -8.0));
    let leaves = standing(
        2,
        yard.of.ragged,
        DVec3::new(0.0, 1.5, 1.0),
        Vec3::new(3.0, 1.0, 0.05),
    );

    let mut standing = Placings::new();
    let mut slots = Vec::new();

    let mut at = |number: usize, blocks: u64, walled: bool, view: View, size: Size| {
        let turn = number as f32 * 0.3;
        let posed = [(3, -6.0), (4, 0.0), (5, 6.0)]
            .map(|(whose, x)| yard.posed(whose, DVec3::new(x, 1.2, -3.0 - x.abs()), turn));
        let crowds = [(20, -8.0), (21, 2.0), (22, 12.0)]
            .map(|(whose, x)| yard.crowd(whose, DVec3::new(x, 0.0, -12.0)));

        standing.stand_as(
            &mut slots,
            [yard.floor()]
                .into_iter()
                .chain(walled.then(|| wall.clone()))
                .chain([leaves.clone()])
                .chain(posed)
                .chain(yard.blocks(blocks)),
        );

        Frame {
            placings: standing.clone(),
            crowds: crowds.into_iter().skip(number % 5 / 4).collect(),
            view,
            size,
            seconds: number as f64 * 0.016,
        }
    };
    let walking = |number: usize| {
        let along = number as f64 * 0.3;

        from(
            DVec3::new(along - 2.0, 2.0, 6.0 - along),
            Vec3::new(0.05 * number as f32 - 0.2, -0.1, -1.0),
        )
    };
    let elsewhere = from(DVec3::new(20.0, 6.0, -30.0), Vec3::new(-1.0, -0.2, 0.3));
    let inside_a_block = from(DVec3::new(-24.0, 0.4, -4.0), Vec3::new(1.0, 0.0, -0.3));
    let above = from(DVec3::new(0.0, 40.0, -20.0), Vec3::new(0.0, -1.0, 0.01));

    (0..8)
        .map(|number| (number, 300, true, walking(number), PICTURE))
        .chain([
            (8, 300, true, elsewhere, PICTURE),
            (9, 300, true, elsewhere, PICTURE),
            (10, 300, true, walking(2), PICTURE),
            (11, 300, true, walking(2), ODD),
            (12, 300, true, walking(2), ODD),
            (13, 300, false, walking(2), ODD),
            (14, 300, true, walking(2), ODD),
            (15, 140, false, walking(3), ODD),
            (16, 300, true, walking(3), TINY),
            (17, 300, true, inside_a_block, PICTURE),
            (18, 300, true, inside_a_block, PICTURE),
            (19, 300, true, above, PICTURE),
            (20, 300, true, above, PICTURE),
        ])
        .map(|(number, blocks, walled, view, size)| at(number, blocks, walled, view, size))
        .collect()
}

#[test]
fn a_picture_with_what_is_hidden_left_out_is_the_whole_one_pixel_for_pixel() {
    if gpu_is_skipped() {
        return;
    }

    let mut yard = Yard::new();

    let frames = frames_of_a_busy_yard(&yard);
    let mut eyes = [Culls::Nothing, Culls::Outside, Culls::OutsideAndHidden].map(|culls| {
        let mut eye = Eye::new();

        eye.culls(culls);

        eye
    });
    let mut most_hidden = 0;

    for (number, frame) in frames.iter().enumerate() {
        let [whole, in_view, culled] = eyes.each_mut().map(|eye| yard.sighted(eye, frame));

        let [all, some, least] =
            [&whole, &in_view, &culled].map(|sighting| sighting.culled.expect("what was told"));

        let apart = |other: &Sighting| {
            let seen = whole
                .seen
                .iter()
                .zip(&other.seen)
                .filter(|(one, other)| one != other)
                .count();
            let depth = whole
                .depth
                .iter()
                .zip(&other.depth)
                .filter(|(one, other)| one.to_bits() != other.to_bits())
                .count();

            (seen, depth)
        };

        assert_eq!(apart(&in_view), (0, 0), "in view, frame {number}");
        assert_eq!(apart(&culled), (0, 0), "culled, frame {number}");
        assert!(whole.seen.iter().any(|seen| seen[0] > 0));
        assert_eq!((all.outside, all.hidden, some.hidden), (0, 0, 0));
        assert_eq!(some.drawn + some.outside, all.drawn);
        assert_eq!(least.drawn + least.outside + least.hidden, all.drawn);
        assert_eq!(least.outside, some.outside);

        most_hidden = most_hidden.max(least.hidden);
    }

    assert!(most_hidden > 200, "{most_hidden}");
    assert_eq!(yard.gpu.complaints().heard, 0);
}

#[test]
fn what_stands_behind_a_wall_is_not_drawn_and_is_drawn_once_the_wall_is_gone() {
    if gpu_is_skipped() {
        return;
    }

    let mut yard = Yard::new();
    let mut eye = Eye::new();

    eye.culls(Culls::OutsideAndHidden);

    let wall = yard.wall(DVec3::new(0.0, 8.0, -2.0));
    let blocks: Vec<Placing> = yard.blocks(300).collect();
    let frame = |wall: Option<&Placing>| Frame {
        placings: wall.into_iter().chain(&blocks).cloned().collect(),
        crowds: Vec::new(),
        view: from(DVec3::new(0.0, 2.0, 2.0), Vec3::NEG_Z),
        size: PICTURE,
        seconds: 0.0,
    };

    let walled = frame(Some(&wall));
    let open = frame(None);

    let seen: Vec<Culled> = [&walled, &walled, &walled, &open, &open]
        .into_iter()
        .map(|frame| yard.sighted(&mut eye, frame).culled.expect("what was told"))
        .collect();

    assert!(seen[0].drawn > 100 && seen[0].hidden == 0, "{seen:?}");
    assert_eq!(seen[2].drawn, 1, "{seen:?}");
    assert_eq!(seen[2].hidden + seen[2].outside, 300, "{seen:?}");
    assert!(seen[3].drawn > 50 && seen[4].drawn > 50, "{seen:?}");
    assert_eq!(yard.gpu.complaints().heard, 0);
}

#[test]
fn what_is_not_drawn_still_throws_its_shadow_and_is_still_reflected() {
    if gpu_is_skipped() {
        return;
    }

    let mut yard = Yard::new();

    let mirror = standing(
        1,
        yard.of.mirror,
        DVec3::new(0.0, 3.0, -8.0),
        Vec3::new(6.0, 3.0, 1.0),
    );
    let behind_the_eye = standing(2, yard.of.block, DVec3::new(0.5, 2.0, 9.0), Vec3::ONE);
    let behind_the_mirror = standing(
        3,
        yard.of.block,
        DVec3::new(-4.0, 1.0, -14.0),
        Vec3::splat(0.5),
    );
    let frame = |others: &[&Placing]| Frame {
        placings: [&yard.floor(), &mirror]
            .into_iter()
            .chain(others.iter().copied())
            .cloned()
            .collect(),
        crowds: Vec::new(),
        view: from(DVec3::new(0.0, 2.0, 3.0), Vec3::new(0.0, -0.05, -1.0)),
        size: PICTURE,
        seconds: 0.0,
    };

    let with = frame(&[&behind_the_eye, &behind_the_mirror]);
    let without = frame(&[&behind_the_mirror]);

    let (whole, all) = yard.filmed(Culls::Nothing, &with);
    let (culled, least) = yard.filmed(Culls::OutsideAndHidden, &with);
    let (bare, _) = yard.filmed(Culls::OutsideAndHidden, &without);

    let changed = culled
        .iter()
        .zip(&bare)
        .filter(|(one, other)| (one[1] - other[1]).abs() > 0.2 * other[1].max(one[1]))
        .count();

    assert_eq!(all.drawn, 4);
    assert_eq!((least.drawn, least.outside, least.hidden), (2, 1, 1));
    assert!(whole == culled);
    assert!(changed > 300, "{changed}");
    assert_eq!(yard.gpu.complaints().heard, 0);
}
