use std::{mem, time::Duration};

use glam::{Affine3A, DVec3, Mat3, Vec3};
use laurus_color::{ImageDescription, Transfer};
use laurus_platform::Size;
use laurus_render::{
    Area, Corner, Cover, Culls, Effort, Exposure, Eye, EyeId, Eyes, Fog, Glance, Gpu, Grading,
    Lamp, Lens, Lit, Loader, MeshId, Outlines, Overlay, Piece, Placing, Placings, Pose, Scene,
    SheetId, Sheets, Shot, Shows, Shutter, Sky, Stillness, Studio, Validation, View, World,
};

use crate::{
    gpu_is_skipped,
    lighting::{self, NIGHT, Square, matt},
    posing::{self, rows_of, strip},
};

const FIRST: EyeId = EyeId(1);
const SECOND: EyeId = EyeId(2);
const WHITE: SheetId = SheetId(1);
const FRAMES: u32 = 12;
const A_FRAME: Duration = Duration::from_millis(16);
const PICTURE: Size = Size {
    width: 96,
    height: 64,
};
const SRGB: ImageDescription = ImageDescription {
    transfer: Transfer::Srgb,
    ..ImageDescription::UNDESCRIBED
};
const LAMP: Lamp = Lamp {
    at: DVec3::new(1.0, 2.5, 0.5),
    toward: Vec3::NEG_Y,
    candela: Vec3::splat(300.0),
    radius: 0.05,
    cone: None,
    pattern: None,
};
const DUSK: Sky = Sky {
    toward_the_sun: Vec3::new(0.5, 0.6, 0.3),
    lux_above_the_air: 400.0,
    ..NIGHT
};
const MIST: Fog = Fog {
    lost_a_metre: 0.02,
    reflects: Vec3::splat(0.9),
    forward: 0.3,
    level: 0.0,
    thins_over: 4.0,
};
const RASTERIZED: Effort = Effort {
    lit: Lit::Rasterized,
    ..Effort::LIVE
};
const RASTERIZED_WITHOUT_BOUNCES: Effort = Effort {
    bounces: 0,
    ..RASTERIZED
};

struct Stand {
    studio: Studio,
    world: World,
    seen_beside: Option<World>,
    floor: MeshId,
    wall: MeshId,
    figure: MeshId,
    gpu: Gpu,
}

fn from(position: DVec3, toward: Vec3) -> View {
    View {
        position,
        toward,
        up: Vec3::Y,
        vertical_field: 0.9,
        exposure: Exposure::Metered { brighter: 0.0 },
        white: None,
        flat: None,
        grade: Grading::NONE,
        lens: Lens::NONE,
        shutter: Shutter::NONE,
    }
}

fn before_the_wall() -> View {
    from(DVec3::new(0.0, 1.2, 5.0), Vec3::new(0.1, -0.1, -1.0))
}

fn behind_the_wall() -> View {
    from(DVec3::new(2.0, 2.0, -6.0), Vec3::new(-0.3, -0.2, 1.0))
}

impl Stand {
    fn set_up() -> Self {
        let gpu = Gpu::without_a_window(c"laurus-render tests", Validation::Required)
            .expect("a device that can trace rays")
            .compiling_once_used();
        let mut loader = Loader::new(&gpu).expect("a loader");

        let mut square = |right: Vec3, up: Vec3, reflects: f32| {
            lighting::loaded(
                &mut loader,
                &Square {
                    centre: Vec3::ZERO,
                    right,
                    up,
                    material: matt(reflects, 0.0),
                },
            )
        };

        let floor = square(Vec3::X * 12.0, Vec3::NEG_Z * 12.0, 0.6);
        let wall = square(Vec3::X * 1.5, Vec3::Y, 0.3);
        let figure = posing::loaded(&mut loader, &strip());

        Self {
            studio: Studio::new(&gpu).expect("a studio"),
            world: loader.finish().expect("a world"),
            seen_beside: None,
            floor,
            wall,
            figure,
            gpu,
        }
    }

    fn stands_at(&self, placings: &mut Placings, slots: &mut Vec<u32>, frame: u32) {
        let passed = frame as f32 * 0.08;
        let place = |whose, mesh, at, pose| Placing {
            whose,
            mesh,
            turned: Mat3::IDENTITY,
            at,
            pose,
            stillness: Stillness::Moves,
        };
        let joints = [
            Affine3A::IDENTITY,
            Affine3A::from_rotation_y(passed) * Affine3A::from_translation(Vec3::Y * passed * 0.3),
        ];

        placings.stand_as(
            slots,
            [
                place(1, self.floor, DVec3::ZERO, None),
                place(2, self.wall, DVec3::new(0.0, 1.0, -1.0), None),
                place(
                    3,
                    self.wall,
                    DVec3::new(f64::from(passed) - 2.0, 1.0, -3.0),
                    None,
                ),
                place(
                    4,
                    self.figure,
                    DVec3::new(1.5, 1.0, 1.0),
                    Some(Pose::of(joints.iter().map(rows_of))),
                ),
            ],
        );
    }

    fn plays(
        &mut self,
        views: &[(EyeId, View)],
        effort: Effort,
        beside: Option<View>,
    ) -> Vec<Vec<[f32; 4]>> {
        let mut placings = Placings::new();
        let mut slots = Vec::new();
        let mut others = Eyes::new();
        let mut eye = Eye::new();

        eye.culls(Culls::OutsideAndHidden);
        others.culls(Culls::OutsideAndHidden);

        for frame in 0..FRAMES {
            self.stands_at(&mut placings, &mut slots, frame);

            let seen = |view| Shot {
                scene: Scene {
                    placings: &placings,
                    lamps: &[LAMP],
                    sky: DUSK,
                    fog: Some(MIST),
                    ..Scene::default()
                },
                view,
                effort,
                size: PICTURE,
                since_the_last: A_FRAME,
                reveals: None,
            };
            let glances: Vec<Glance<'_>> = views
                .iter()
                .map(|(eye, view)| Glance {
                    eye: *eye,
                    world: self.seen_beside.as_ref(),
                    shot: seen(*view),
                    one_frame_in: 1,
                    rests_after: None,
                })
                .collect();

            self.studio
                .sees_beside(&self.world, &mut others, &glances, &SRGB)
                .expect("what others see");

            if let Some(view) = beside {
                self.studio
                    .plays_one(&self.world, &mut eye, &seen(view))
                    .expect("a frame");
            }
        }

        views
            .iter()
            .map(|(eye, _)| {
                self.studio
                    .seen_in_halves_by(&others, *eye)
                    .expect("a picture that can be read")
                    .expect("what the eye saw")
                    .into_iter()
                    .map(|pixel| pixel.map(from_a_half))
                    .collect()
            })
            .collect()
    }

    fn heard_nothing(&self) {
        let complaints = self.gpu.complaints();

        assert_eq!(complaints.heard, 0, "{:?}", complaints.kept);
    }
}

fn from_a_half(half: u16) -> f32 {
    let exponent = i32::from(half >> 10 & 0x1f);
    let part = f32::from(half & 0x3ff) / 1024.0;

    let size = match exponent {
        0 => part * 2.0_f32.powi(-14),
        _ => (1.0 + part) * 2.0_f32.powi(exponent - 15),
    };

    if half >> 15 == 0 { size } else { -size }
}

fn varies(picture: &[[f32; 4]]) -> bool {
    let greens = picture.iter().map(|pixel| pixel[1]);
    let (least, most) = greens.fold((f32::INFINITY, 0.0_f32), |(least, most), green| {
        (least.min(green), most.max(green))
    });

    most > 0.05 && most > least * 1.5
}

#[test]
fn eyes_open_at_once_each_see_to_the_last_bit_what_one_alone_would() {
    if gpu_is_skipped() {
        return;
    }

    let mut stand = Stand::set_up();
    let views = [(FIRST, before_the_wall()), (SECOND, behind_the_wall())];

    for effort in [Effort::LIVE, RASTERIZED_WITHOUT_BOUNCES] {
        let alone = views.map(|one| stand.plays(&[one], effort, None).remove(0));
        let together = stand.plays(&views, effort, None);
        let beside_the_games = stand.plays(&views, effort, Some(behind_the_wall()));

        assert!([varies(&alone[0]), varies(&alone[1])] == [true; 2]);
        assert!(alone[0] != alone[1]);

        for (number, picture) in alone.iter().enumerate() {
            assert!(*picture == together[number], "{:?} {number}", effort.lit);
            assert!(
                *picture == beside_the_games[number],
                "{:?} {number}",
                effort.lit
            );
        }
    }

    stand.heard_nothing();
}

#[test]
fn an_eye_that_looks_at_another_world_than_the_frames_sees_what_it_would_there() {
    if gpu_is_skipped() {
        return;
    }

    let mut stand = Stand::set_up();
    let views = [(FIRST, before_the_wall())];

    let alone = stand.plays(&views, RASTERIZED_WITHOUT_BOUNCES, None);
    let empty = Loader::new(&stand.gpu)
        .expect("a loader")
        .finish()
        .expect("a world");

    stand.seen_beside = Some(mem::replace(&mut stand.world, empty));

    let beside_another = stand.plays(&views, RASTERIZED_WITHOUT_BOUNCES, None);

    assert!(varies(&alone[0]));
    assert!(alone == beside_another);

    stand.heard_nothing();
}

#[test]
fn an_eye_is_drawn_as_often_as_it_is_asked_for_and_rests_once_it_has_settled() {
    if gpu_is_skipped() {
        return;
    }

    let mut stand = Stand::set_up();
    let mut placings = Placings::new();
    let mut others = Eyes::new();

    stand.stands_at(&mut placings, &mut Vec::new(), 0);

    let mut drawn = |frames: u32, view: View, (one_frame_in, rests_after): (u32, Option<u32>)| {
        let glances = [FIRST, SECOND].map(|eye| Glance {
            eye,
            world: None,
            shot: Shot {
                scene: Scene {
                    placings: &placings,
                    lamps: &[LAMP],
                    sky: NIGHT,
                    ..Scene::default()
                },
                view,
                effort: RASTERIZED,
                size: PICTURE,
                since_the_last: A_FRAME,
                reveals: None,
            },
            one_frame_in,
            rests_after,
        });

        (0..frames)
            .map(|_| {
                stand
                    .studio
                    .sees_beside(&stand.world, &mut others, &glances, &SRGB)
                    .expect("what others see");

                others.drawn()
            })
            .collect::<Vec<u32>>()
    };

    let every_other = drawn(9, before_the_wall(), (2, None));
    let until_it_rests = drawn(20, behind_the_wall(), (1, Some(8)));
    let looking_elsewhere = drawn(1, before_the_wall(), (1, Some(8)));
    let through_a_lens = View {
        lens: Lens {
            radius: 0.05,
            focused_at: 1.0,
            blades: 0,
        },
        ..behind_the_wall()
    };
    let rests_again = drawn(20, behind_the_wall(), (1, Some(8)));
    let opened = drawn(1, through_a_lens, (1, Some(8)));

    assert_eq!(rests_again[19], 0);
    assert_eq!(opened, [2]);
    assert_eq!(every_other, [2, 1, 1, 1, 1, 1, 1, 1, 1]);
    assert_eq!(until_it_rests.iter().sum::<u32>(), 16);
    assert_eq!(until_it_rests[19], 0);
    assert_eq!(looking_elsewhere, [2]);

    stand.heard_nothing();
}

#[test]
fn what_an_eye_sees_is_laid_out_tinted_and_cut_as_any_picture_is() {
    const WHOLE: Size = Size {
        width: 300,
        height: 80,
    };

    if gpu_is_skipped() {
        return;
    }

    let mut stand = Stand::set_up();
    let mut placings = Placings::new();
    let mut sheets = Sheets::new(&stand.gpu);

    stand.stands_at(&mut placings, &mut Vec::new(), 0);
    sheets
        .put(
            WHITE,
            Size {
                width: 1,
                height: 1,
            },
            &[[255; 4]],
        )
        .expect("a sheet");

    let shot = |view, size| Shot {
        scene: Scene {
            placings: &placings,
            lamps: &[LAMP],
            sky: NIGHT,
            ..Scene::default()
        },
        view,
        effort: RASTERIZED,
        size,
        since_the_last: Duration::MAX,
        reveals: None,
    };
    let square = |left: f32, colour: f32| {
        let [right, top, bottom] = [left + PICTURE.width as f32, 8.0, 72.0];

        [
            ([left, top], [0.0, 0.0]),
            ([right, top], [1.0, 0.0]),
            ([right, bottom], [1.0, 1.0]),
            ([left, bottom], [0.0, 1.0]),
        ]
        .map(|(at, within)| Corner {
            at,
            within,
            colour: [colour, colour, colour, 1.0],
        })
    };
    let corners = [square(0.0, 1.0), square(100.0, 1.0), square(200.0, 0.5)];
    let indices: Vec<u32> = (0..3)
        .flat_map(|of| [0, 1, 2, 0, 2, 3].map(|corner| of * 4 + corner))
        .collect();
    let piece = |number: u32, shows| Piece {
        first_index: number * 6,
        indices: 6,
        shows,
        within: Area::whole(WHOLE),
        stands: None,
    };
    let glances =
        [(FIRST, before_the_wall()), (SECOND, behind_the_wall())].map(|(eye, view)| Glance {
            eye,
            world: None,
            shot: shot(view, PICTURE),
            one_frame_in: 1,
            rests_after: None,
        });

    let mut laid = |pieces: &[Piece]| {
        let cover = Cover {
            world_in: Area {
                at: [0, 0],
                size: Size {
                    width: 8,
                    height: 8,
                },
            },
            overlays: &[Overlay {
                corners: corners.as_flattened(),
                indices: &indices,
                pieces,
                sheets: &sheets,
            }],
            outlines: Outlines::default(),
            helped: None,
            glances: &glances,
        };

        stand
            .studio
            .filmed_under(
                &stand.world,
                [shot(before_the_wall(), cover.world_in.size)],
                &SRGB,
                Some((&cover, WHOLE)),
            )
            .expect("a picture")
            .developed
    };

    let shown = laid(&[
        piece(0, Shows::Eye(FIRST)),
        piece(1, Shows::Sheet(WHITE)),
        piece(2, Shows::Eye(FIRST)),
    ]);
    let other = laid(&[piece(0, Shows::Eye(SECOND)), piece(2, Shows::Eye(FIRST))]);
    let unknown = laid(&[
        piece(0, Shows::Eye(EyeId(9))),
        piece(1, Shows::Sheet(WHITE)),
    ]);

    let mut others = Eyes::new();

    for _ in 0..48 {
        stand
            .studio
            .sees_beside(&stand.world, &mut others, &glances, &SRGB)
            .expect("what others see");
    }

    let seen: Vec<[f32; 4]> = stand
        .studio
        .seen_in_halves_by(&others, FIRST)
        .expect("a picture that can be read")
        .expect("what the eye saw")
        .into_iter()
        .map(|pixel| pixel.map(from_a_half))
        .collect();
    let at = |of: &[[f32; 4]], x: u32, y: u32| of[(y * WHOLE.width + x) as usize];

    assert!(varies(&seen));

    for (x, y) in (0..PICTURE.width)
        .step_by(7)
        .zip((0..PICTURE.height).step_by(5))
    {
        let light = seen[(y * PICTURE.width + x) as usize];
        let signal = light.map(|light| Transfer::Srgb.encoded(f64::from(light.min(1.0))) as f32);

        for channel in 0..3 {
            let [plain, white, dimmed, beside_another] = [
                at(&shown, x, y + 8),
                at(&shown, x + 100, y + 8),
                at(&shown, x + 200, y + 8),
                at(&other, x + 200, y + 8),
            ]
            .map(|pixel| pixel[channel]);

            assert!((plain - signal[channel]).abs() < 0.01, "{x} {y}");
            assert!((dimmed - signal[channel] * 0.5).abs() < 0.01, "{x} {y}");
            assert!((dimmed - beside_another).abs() < 1e-6);
            assert!((white - 1.0).abs() < 1e-3);
        }
    }

    assert!((0..PICTURE.width).any(|x| at(&shown, x, 40) != at(&other, x, 40)));
    assert!(at(&unknown, 40, 40)[..3].iter().all(|part| *part < 1e-3));
    assert!((at(&unknown, 140, 40)[0] - 1.0).abs() < 1e-3);

    stand.heard_nothing();
}
