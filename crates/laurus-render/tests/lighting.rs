use std::{f32::consts::PI, iter::repeat_n, time::Duration};

use glam::{DVec3, Mat3, Vec3};
use laurus_color::ImageDescription;
use laurus_core::{Coding, Corner, Grid};
use laurus_platform::Size;
use laurus_render::{
    ColoursIn, Cone, Cut, Effort, Exposure, Finish, Gpu, Lamp, Loader, Material, MeshId, Placing,
    Room, Scene, Shape, Shot, Sky, Studio, Texels, Textured, Traced, Turns, Validation, View,
    World,
};

use crate::gpu_is_skipped;

const PICTURE: Size = Size {
    width: 48,
    height: 48,
};
const NIGHT: Sky = Sky {
    toward_the_sun: Vec3::Y,
    lux_above_the_air: 0.0,
    kelvin: 5772.0,
    angle_across_the_sun: 0.0093,
    haze: 1.0,
    ground_reflectance: 0.0,
};
const NO_STOPS: Exposure = Exposure::Held { stops: 0.0 };
const NITS_AT_ONE: f32 = 1.2;

struct Square {
    centre: Vec3,
    right: Vec3,
    up: Vec3,
    material: Material,
}

struct Chamber {
    half: f32,
    material: Material,
}

struct Lit {
    gpu: Gpu,
    studio: Studio,
    world: World,
    placings: Vec<Placing>,
}

const fn matt(reflects: f32, nits: f32) -> Material {
    Material {
        colour: Textured {
            factor: [reflects, reflects, reflects, 1.0],
            texture: None,
        },
        finish: Finish::SpecularAndGloss {
            specular: Vec3::ZERO,
            gloss: 0.0,
            texture: None,
        },
        nits: Textured {
            factor: Vec3::splat(nits),
            texture: None,
        },
        relief: Textured {
            factor: 1.0,
            texture: None,
        },
        cut: Cut::Nothing,
        transmission: 0.0,
        colours_in: ColoursIn::Working,
    }
}

const fn held(position: DVec3, toward: Vec3, up: Vec3, exposure: Exposure) -> View {
    View {
        position,
        toward,
        up,
        vertical_field: 0.1,
        exposure,
        white: None,
    }
}

impl Chamber {
    fn squares(&self) -> Vec<Square> {
        [Vec3::X, Vec3::Y, Vec3::Z]
            .into_iter()
            .flat_map(|axis| [axis, -axis])
            .map(|axis| Square {
                centre: axis * self.half,
                right: axis.any_orthonormal_vector() * self.half,
                up: axis.cross(axis.any_orthonormal_vector()) * self.half,
                material: self.material,
            })
            .collect()
    }
}

fn loaded(loader: &mut Loader, square: &Square) -> MeshId {
    let normal = square.right.cross(square.up).normalize();
    let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, y)| Corner {
        position: (square.right * x + square.up * y).to_array(),
        normal: normal.to_array(),
        tangent: square.right.normalize().extend(1.0).to_array(),
        at: [x * 0.5 + 0.5, y * 0.5 + 0.5],
    });
    let grid = Grid::around(corners.map(|corner| corner.position)).expect("a grid");

    let packed = corners
        .iter()
        .flat_map(|corner| grid.packed(corner))
        .collect::<Vec<_>>();
    let material = loader.material(&square.material).expect("a material");

    loader
        .mesh(&Shape {
            grid,
            corners: &packed,
            indices: &[0, 1, 2, 0, 2, 3],
            material,
        })
        .expect("a mesh")
}

impl Lit {
    fn of(squares: &[Square]) -> Self {
        Self::with(|loader| {
            squares
                .iter()
                .map(|square| (loaded(loader, square), square.centre))
                .collect()
        })
    }

    fn with(load: impl FnOnce(&mut Loader) -> Vec<(MeshId, Vec3)>) -> Self {
        let gpu = Gpu::without_a_window(c"laurus-render tests", Validation::Required)
            .expect("a device that can trace rays");
        let mut loader = Loader::new(
            &gpu,
            Room {
                corners: 64,
                indices: 96,
                materials: 16,
                meshes: 16,
            },
        )
        .expect("a loader");

        let placings = load(&mut loader)
            .into_iter()
            .map(|(mesh, centre)| Placing {
                mesh,
                turned: Mat3::IDENTITY,
                at: centre.as_dvec3(),
            })
            .collect();

        Self {
            studio: Studio::new(&gpu).expect("a studio"),
            world: loader.finish().expect("a world"),
            placings,
            gpu,
        }
    }

    fn shot(&mut self, lamps: &[Lamp], sky: Sky, view: View, frames: u32) -> Vec<[f32; 4]> {
        self.filmed(
            lamps,
            sky,
            Effort::REFERENCE,
            repeat_n(view, frames as usize),
        )
    }

    fn filmed(
        &mut self,
        lamps: &[Lamp],
        sky: Sky,
        effort: Effort,
        views: impl IntoIterator<Item = View>,
    ) -> Vec<[f32; 4]> {
        self.filmed_by(lamps, sky, views.into_iter().map(|view| (view, effort)))
    }

    fn filmed_by(
        &mut self,
        lamps: &[Lamp],
        sky: Sky,
        looks: impl IntoIterator<Item = (View, Effort)>,
    ) -> Vec<[f32; 4]> {
        let shots = looks.into_iter().map(|(view, effort)| Shot {
            scene: Scene {
                placings: &self.placings,
                lamps,
                sky,
            },
            view,
            effort,
            size: PICTURE,
            since_the_last: Duration::MAX,
        });
        let light = self
            .studio
            .filmed(&self.world, shots, &ImageDescription::UNDESCRIBED)
            .expect("frames that ran")
            .light;

        assert!(light.iter().flatten().all(|part| part.is_finite()));

        light
    }

    fn nits(&mut self, lamps: &[Lamp], sky: Sky, view: View, frames: u32) -> Vec3 {
        mean_nits(&self.shot(lamps, sky, view, frames))
    }

    fn heard_nothing(&self) {
        let complaints = self.gpu.complaints();

        assert_eq!(complaints.heard, 0, "{:?}", complaints.kept);
    }
}

fn mean_nits(light: &[[f32; 4]]) -> Vec3 {
    let together = light
        .iter()
        .map(|[red, green, blue, _]| Vec3::new(*red, *green, *blue))
        .sum::<Vec3>();

    together / light.len() as f32 * NITS_AT_ONE
}

fn near(found: Vec3, wanted: f32, share: f32) -> bool {
    (found - Vec3::splat(wanted)).abs().max_element() <= wanted * share
}

fn floor(reflects: f32) -> Square {
    Square {
        centre: Vec3::ZERO,
        right: Vec3::X * 20.0,
        up: Vec3::NEG_Z * 20.0,
        material: matt(reflects, 0.0),
    }
}

fn down_at_the_floor(exposure: Exposure) -> View {
    held(DVec3::new(0.0, 1.0, 0.0), Vec3::NEG_Y, Vec3::Z, exposure)
}

#[test]
fn a_closed_room_that_glows_is_as_bright_as_its_reflections_add_up_to() {
    if gpu_is_skipped() {
        return;
    }

    let reflects = 0.5_f32;
    let mut lit = Lit::of(
        &Chamber {
            half: 2.0,
            material: matt(reflects, 3.0),
        }
        .squares(),
    );

    let found = lit.nits(
        &[],
        NIGHT,
        held(DVec3::ZERO, Vec3::NEG_Z, Vec3::Y, NO_STOPS),
        64,
    );
    let wanted = 3.0
        * (0..=Effort::REFERENCE.bounces as i32)
            .map(|bounce| reflects.powi(bounce))
            .sum::<f32>();

    assert!(near(found, wanted, 0.01), "{found} against {wanted}");

    lit.heard_nothing();
}

#[test]
fn a_lamp_lights_a_floor_by_its_candela_over_the_square_of_how_far_it_is() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[floor(0.5)]);
    let lamp = Lamp {
        at: DVec3::new(0.0, 4.0, 0.0),
        toward: Vec3::NEG_Y,
        candela: Vec3::splat(160.0),
        radius: 0.01,
        cone: None,
    };
    let aimed_away = Lamp {
        toward: Vec3::Y,
        cone: Some(Cone {
            inner: 0.2,
            outer: 0.4,
        }),
        ..lamp
    };

    let wanted = 160.0 / 16.0 * 0.5 / PI;
    let found = lit.nits(&[lamp], NIGHT, down_at_the_floor(NO_STOPS), 8);
    let dark = lit.nits(&[aimed_away], NIGHT, down_at_the_floor(NO_STOPS), 2);

    assert!(near(found, wanted, 0.01), "{found} against {wanted}");
    assert_eq!(dark, Vec3::ZERO);

    lit.heard_nothing();
}

#[test]
fn a_glowing_square_lights_a_floor_by_the_share_of_the_view_it_fills() {
    if gpu_is_skipped() {
        return;
    }

    let half = 1.5_f32;
    let above = 2.0_f32;

    let mut lit = Lit::of(&[
        floor(0.5),
        Square {
            centre: Vec3::Y * above,
            right: Vec3::X * half,
            up: Vec3::Z * half,
            material: matt(0.0, 10.0),
        },
    ]);

    let across = half / above;
    let leaning = across / (1.0 + across * across).sqrt();
    let a_quarter_of_it = leaning * leaning.atan() / PI;
    let wanted = 10.0 * 0.5 * 4.0 * a_quarter_of_it;
    let found = lit.nits(&[], NIGHT, down_at_the_floor(NO_STOPS), 64);

    assert!(near(found, wanted, 0.02), "{found} against {wanted}");

    lit.heard_nothing();
}

fn walked(view: View, step: DVec3, frames: u32) -> impl Iterator<Item = View> {
    (0..frames).map(move |frame| View {
        position: view.position + step * f64::from(frame),
        ..view
    })
}

#[test]
fn light_reused_across_pixels_and_frames_is_as_bright_as_it_should_be_still_or_moving() {
    if gpu_is_skipped() {
        return;
    }

    let reflects = 0.5_f32;
    let mut room = Lit::of(
        &Chamber {
            half: 2.0,
            material: matt(reflects, 3.0),
        }
        .squares(),
    );
    let in_the_room = held(DVec3::ZERO, Vec3::NEG_Z, Vec3::Y, NO_STOPS);
    let wanted_in_the_room = 3.0
        * (0..=Effort::LIVE.bounces as i32)
            .map(|bounce| reflects.powi(bounce))
            .sum::<f32>();

    let mut lit = Lit::of(&[floor(0.5)]);
    let lamp = Lamp {
        at: DVec3::new(0.0, 4.0, 0.0),
        toward: Vec3::NEG_Y,
        candela: Vec3::splat(160.0),
        radius: 0.01,
        cone: None,
    };
    let wanted_on_the_floor = 160.0 / 16.0 * 0.5 / PI;

    for (turns, percent) in [
        (Turns::All, 100),
        (Turns::EveryOther, 100),
        (Turns::OneInFour, 100),
        (Turns::EveryOther, 50),
        (Turns::OneInFour, 67),
    ] {
        let effort = Effort {
            turns,
            traced: Traced::percent_of_each_side(percent),
            ..Effort::LIVE
        };

        for step in [DVec3::ZERO, DVec3::X * 0.001] {
            let found = mean_nits(&room.filmed(&[], NIGHT, effort, walked(in_the_room, step, 32)));
            let on_the_floor = mean_nits(&lit.filmed(
                &[lamp],
                NIGHT,
                effort,
                walked(down_at_the_floor(NO_STOPS), step, 32),
            ));

            assert!(
                near(found, wanted_in_the_room, 0.015),
                "{turns:?} {percent} {step}: {found} against {wanted_in_the_room}"
            );
            assert!(
                near(on_the_floor, wanted_on_the_floor, 0.015),
                "{turns:?} {percent} {step}: {on_the_floor} against {wanted_on_the_floor}"
            );
        }
    }

    room.heard_nothing();
    lit.heard_nothing();
}

#[test]
fn a_still_view_played_live_settles_into_the_mean_of_what_was_traced() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[
        floor(0.5),
        Square {
            centre: Vec3::Y * 2.0,
            right: Vec3::X * 1.5,
            up: Vec3::Z * 1.5,
            material: matt(0.5, 10.0),
        },
    ]);
    let view = down_at_the_floor(NO_STOPS);
    let deep_enough = Effort {
        bounces: Effort::LIVE.bounces,
        ..Effort::REFERENCE
    };

    let wanted = mean_nits(&lit.filmed(&[], NIGHT, deep_enough, repeat_n(view, 256)));

    for percent in [100, 50] {
        let effort = Effort {
            traced: Traced::percent_of_each_side(percent),
            ..Effort::LIVE
        };
        let still = mean_nits(&lit.filmed(&[], NIGHT, effort, repeat_n(view, 400)));

        assert!(
            (still - wanted).abs().max_element() < wanted.x * 0.01,
            "{percent}: {still} against {wanted}"
        );
    }

    lit.heard_nothing();
}

#[test]
fn cloth_lit_by_what_a_wall_returns_does_not_sparkle_at_first_sight_or_stared_at() {
    if gpu_is_skipped() {
        return;
    }

    let weave = (0..64)
        .flat_map(|texel| {
            let [along, across] =
                [[70, 128], [128, 186], [186, 128], [128, 70]][(texel ^ (texel / 8)) % 4];

            [along, across, 230, 255]
        })
        .collect::<Vec<_>>();
    let mut lit = Lit::with(|loader| {
        let texture = loader
            .texture(&Texels {
                coding: Coding::FourBytes,
                size: Size {
                    width: 8,
                    height: 8,
                },
                levels: &[weave],
            })
            .expect("a texture");
        let mut woven = matt(0.5, 0.0);

        woven.relief.texture = Some(texture);

        let cloth = Square {
            centre: Vec3::ZERO,
            right: Vec3::X * 0.1,
            up: Vec3::NEG_Z * 0.1,
            material: woven,
        };
        let wall = Square {
            centre: Vec3::new(1.0, 1.5, 0.0),
            right: Vec3::Z * 0.3,
            up: Vec3::Y * 0.3,
            material: matt(0.9, 0.0),
        };

        vec![
            (loaded(loader, &cloth), cloth.centre),
            (loaded(loader, &wall), wall.centre),
        ]
    });
    let lamp = Lamp {
        at: DVec3::new(0.5, 1.5, 0.0),
        toward: Vec3::X,
        candela: Vec3::splat(8.0),
        radius: 0.01,
        cone: Some(Cone {
            inner: 0.2,
            outer: 0.3,
        }),
    };
    let view = down_at_the_floor(NO_STOPS);

    for frames in [1, 200] {
        let found = lit.filmed(&[lamp], NIGHT, Effort::LIVE, repeat_n(view, frames));
        let usual = mean_nits(&found).y;
        let brightest = found.iter().map(|pixel| pixel[1]).fold(0.0, f32::max) * NITS_AT_ONE;

        assert!(usual > 0.0);
        assert!(
            brightest < usual * 3.0,
            "{frames}: {brightest} where {usual} is usual"
        );
    }

    lit.heard_nothing();
}

#[test]
fn what_is_remembered_outlives_a_change_of_how_much_is_traced() {
    if gpu_is_skipped() {
        return;
    }

    let reflects = 0.5;
    let mut room = Lit::of(
        &Chamber {
            half: 2.0,
            material: matt(reflects, 3.0),
        }
        .squares(),
    );
    let in_the_room = held(DVec3::ZERO, Vec3::NEG_Z, Vec3::Y, NO_STOPS);
    let hurried = Effort {
        turns: Turns::OneInFour,
        traced: Traced::percent_of_each_side(50),
        ..Effort::LIVE
    };
    let spread = |light: &[[f32; 4]]| {
        let mean = mean_nits(light).y / NITS_AT_ONE;
        let square = light
            .iter()
            .map(|pixel| (pixel[1] - mean).powi(2))
            .sum::<f32>();

        (square / light.len() as f32).sqrt() / mean
    };

    let after_a_change = room.filmed_by(
        &[],
        NIGHT,
        walked(in_the_room, DVec3::X * 0.001, 33)
            .zip((0..33).map(|frame| if frame < 32 { Effort::LIVE } else { hurried })),
    );
    let at_first = room.filmed(&[], NIGHT, hurried, [in_the_room]);

    assert!(
        spread(&after_a_change) * 2.0 < spread(&at_first),
        "{} against {}",
        spread(&after_a_change),
        spread(&at_first)
    );

    room.heard_nothing();
}

#[test]
fn a_high_sun_lights_the_ground_as_brightly_as_a_clear_day_does() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[floor(1.0)]);
    let day = |height: f32| Sky {
        toward_the_sun: Vec3::new(height.to_radians().cos(), height.to_radians().sin(), 0.0),
        ..Sky::default()
    };
    let exposure = Exposure::Held { stops: 14.0 };
    let scale = 14.0_f32.exp2();

    let mut lux = |height| lit.nits(&[], day(height), down_at_the_floor(exposure), 64) * scale * PI;

    let noon = lux(60.0);
    let evening = lux(8.0);

    assert!(
        (85_000.0..115_000.0).contains(&noon.y),
        "{noon} lux at noon"
    );
    assert!(
        (4_000.0..14_000.0).contains(&evening.y),
        "{evening} lux in the evening"
    );
    assert!(evening.x / evening.z > noon.x / noon.z);

    lit.heard_nothing();
}

#[test]
fn what_a_texture_cuts_away_neither_shows_nor_shades() {
    if gpu_is_skipped() {
        return;
    }

    let half_of_it = [[255, 255, 255, 0], [255, 255, 255, 255]]
        .concat()
        .repeat(2);
    let mut lit = Lit::with(|loader| {
        let texture = loader
            .texture(&Texels {
                coding: Coding::FourCurvedBytes,
                size: Size {
                    width: 2,
                    height: 2,
                },
                levels: &[half_of_it],
            })
            .expect("a texture");
        let mut leaf = matt(0.0, 0.0);

        leaf.colour.texture = Some(texture);
        leaf.cut = Cut::Below(0.5);

        let leaf = Square {
            centre: Vec3::Y * 2.0,
            right: Vec3::X * 2.0,
            up: Vec3::Z * 2.0,
            material: leaf,
        };
        let ground = floor(0.5);

        vec![
            (loaded(loader, &leaf), leaf.centre),
            (loaded(loader, &ground), ground.centre),
        ]
    });
    let lamp = Lamp {
        at: DVec3::new(0.0, 4.0, 0.0),
        toward: Vec3::NEG_Y,
        candela: Vec3::splat(160.0),
        radius: 0.01,
        cone: None,
    };
    let over = |x: f64, y: f64| held(DVec3::new(x, y, 0.0), Vec3::NEG_Y, Vec3::Z, NO_STOPS);

    let [open, shaded] = [-1.0, 1.0].map(|x| lit.nits(&[lamp], NIGHT, over(x, 1.0), 2));
    let [seen_through, covered] = [-1.0, 1.0].map(|x| lit.nits(&[lamp], NIGHT, over(x, 3.0), 2));

    assert!(open.y > 1.0, "{open}");
    assert!(seen_through.y > 1.0, "{seen_through}");
    assert_eq!(shaded, Vec3::ZERO);
    assert_eq!(covered, Vec3::ZERO);

    lit.heard_nothing();
}

#[test]
fn a_metered_picture_is_shown_alike_however_bright_the_scene_is() {
    if gpu_is_skipped() {
        return;
    }

    let mut shown = [300.0, 8_000.0].map(|nits| {
        let mut lit = Lit::of(
            &Chamber {
                half: 2.0,
                material: matt(0.0, nits),
            }
            .squares(),
        );
        let view = held(
            DVec3::ZERO,
            Vec3::NEG_Z,
            Vec3::Y,
            Exposure::Metered { brighter: 0.0 },
        );

        let pixels = lit
            .studio
            .filmed(
                &lit.world,
                [Shot {
                    scene: Scene {
                        placings: &lit.placings,
                        lamps: &[],
                        sky: NIGHT,
                    },
                    view,
                    effort: Effort::REFERENCE,
                    size: PICTURE,
                    since_the_last: Duration::MAX,
                }],
                &ImageDescription::UNDESCRIBED,
            )
            .expect("a frame that ran")
            .developed;

        lit.heard_nothing();

        pixels[0][1]
    });

    shown.sort_by(f32::total_cmp);

    assert!((shown[1] - shown[0]).abs() < 0.01, "{shown:?}");
    assert!((0.4..0.5).contains(&shown[0]), "{shown:?}");
}

#[test]
fn a_floor_half_in_the_shade_is_sunlit_alike_live_and_traced_to_the_end() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[
        floor(0.5),
        Square {
            centre: Vec3::new(4.5, 5.0, 0.0),
            right: Vec3::X * 2.0,
            up: Vec3::Z * 4.0,
            material: matt(0.5, 0.0),
        },
    ]);
    let day = Sky {
        toward_the_sun: Vec3::new(0.5, 1.0, 0.0),
        ..Sky::default()
    };
    let view = down_at_the_floor(Exposure::Held { stops: 14.0 });

    let deep_enough = Effort {
        bounces: Effort::LIVE.bounces,
        ..Effort::REFERENCE
    };
    let wanted = mean_nits(&lit.filmed(&[], day, deep_enough, repeat_n(view, 256)));

    for step in [DVec3::ZERO, DVec3::Z * 0.001] {
        let found = mean_nits(&lit.filmed(&[], day, Effort::LIVE, walked(view, step, 40)));

        assert!(
            (found - wanted).abs().max_element() < wanted.max_element() * 0.02,
            "{step}: {found} against {wanted}"
        );
    }

    lit.heard_nothing();
}
