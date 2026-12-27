use std::{
    cell::RefCell,
    collections::BTreeMap,
    f32::consts::PI,
    iter::repeat_n,
    sync::{Arc, OnceLock},
    time::Duration,
};

use glam::{DVec2, DVec3, Mat3, Vec3};
use laurus_color::ImageDescription;
use laurus_core::{Besides, Coding, Corner, Grid, Sets};
use laurus_platform::Size;
use laurus_render::{
    Aspect, Clouds, ColoursIn, Cone, Cut, Decal, DecalsDrawn, Effort, Emitter, Error, Exposure,
    Finish, Fog, Gpu, Grading, INDEX_OF_GLASS, Inside, Lamp, Lens, Loader, Material, MeshId, Murk,
    ParticlesDrawn, Patch, Placing, Placings, Reflects, Reveal, Scene, Shape, Shot, Shutter, Sky,
    Stillness, Stirred, Stirring, Studio, Texels, Textured, Tiling, Traced, Track, Turns,
    Validation, View, Weather, Wind, World,
};

use crate::gpu_is_skipped;

const WIDER_THAN_THE_FOG_IS_SMOOTHED: Size = Size {
    width: 192,
    height: 192,
};
const FILLS_MOST_OF_A_BLOCK: u32 = 3800;
const UNDER_A_QUARTER_OF_A_BLOCK: u32 = 1600;
const PICTURE: Size = Size {
    width: 48,
    height: 48,
};
pub(crate) const ROOM: Size = Size {
    width: 240,
    height: 160,
};
pub(crate) const NIGHT: Sky = Sky {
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
pub(crate) const NO_STOPS: Exposure = Exposure::Held { stops: 0.0 };
pub(crate) const CORNERS: [[f32; 2]; 4] = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];
const NITS_AT_ONE: f32 = 1.2;
const FAR_BRIGHTER: f32 = 1.25;

#[derive(Clone, Copy, Debug)]
pub(crate) enum Shaders {
    ThoseUsed,
    All,
}

static SHADERS_CHECKED: OnceLock<Shaders> = OnceLock::new();

pub(crate) fn checks_too(shaders: Shaders) {
    SHADERS_CHECKED.set(shaders).expect("a test says it once");
}

pub(crate) fn gpu_checked_as(_validation: Validation) -> Gpu {
    Gpu::without_a_window(c"laurus-render tests", Validation::Off)
        .expect("a device that can trace rays")
}

thread_local! {
    static TEST_GPU: RefCell<Option<Gpu>> = const { RefCell::new(None) };
}

fn gpu_of_this_test() -> Gpu {
    let _ = SHADERS_CHECKED.get();

    TEST_GPU.with(|cell| {
        let mut slot = cell.borrow_mut();

        slot.get_or_insert_with(|| gpu_checked_as(Validation::Off).compiling_once_used())
            .clone()
    })
}

#[derive(Clone, Copy)]
pub(crate) struct Square {
    pub(crate) centre: Vec3,
    pub(crate) right: Vec3,
    pub(crate) up: Vec3,
    pub(crate) material: Material,
}

pub(crate) struct Chamber {
    pub(crate) half: f32,
    pub(crate) material: Material,
}

pub(crate) struct Lit {
    pub(crate) gpu: Gpu,
    pub(crate) studio: Studio,
    pub(crate) world: World,
    pub(crate) placings: Placings,
    pub(crate) fog: Option<Fog>,
    pub(crate) murks: Vec<Murk>,
    pub(crate) patches: Vec<Patch>,
    pub(crate) emitters: Vec<Vec<Emitter>>,
    pub(crate) particles: ParticlesDrawn,
    pub(crate) decals: Vec<Decal>,
    pub(crate) decals_drawn: DecalsDrawn,
    pub(crate) clouds: Option<Clouds>,
    pub(crate) weather: Option<Weather>,
    pub(crate) tracks: Option<Arc<[Track]>>,
    pub(crate) size: Size,
    pub(crate) wind: Option<Wind>,
    pub(crate) seconds_a_frame: f64,
    pub(crate) blown_a_frame: DVec2,
    pub(crate) stirred: Vec<Stirred>,
}

pub(crate) const fn matt(reflects: f32, nits: f32) -> Material {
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
        index: INDEX_OF_GLASS,
        inside: Inside::Nothing,
        lets_through: 0.0,
        waves: 0.0,
        runs: None,
        colours_in: ColoursIn::Working,
        reflects: Reflects::AS_ITS_INDEX_SAYS,
        sets: Sets::THE_CORNERS_OWN,
        occlusion: Textured {
            factor: 1.0,
            texture: None,
        },
        laid: Tiling::AS_THE_CORNERS_SAY,
        sheen: None,
        seeps: None,
        coat: None,
        grain: None,
    }
}

pub(crate) const fn held(position: DVec3, toward: Vec3, up: Vec3, exposure: Exposure) -> View {
    View {
        position,
        toward,
        up,
        vertical_field: 0.1,
        exposure,
        white: None,
        flat: None,
        grade: Grading::NONE,
        lens: Lens::NONE,
        shutter: Shutter::NONE,
    }
}

impl Chamber {
    pub(crate) fn squares(&self) -> [Square; 6] {
        [
            Vec3::X,
            Vec3::Y,
            Vec3::Z,
            Vec3::NEG_X,
            Vec3::NEG_Y,
            Vec3::NEG_Z,
        ]
        .map(|axis| Square {
            centre: axis * self.half,
            right: axis.any_orthonormal_vector() * self.half,
            up: axis.cross(axis.any_orthonormal_vector()) * self.half,
            material: self.material,
        })
    }
}

pub(crate) struct Dressing<'a> {
    pub(crate) laid: fn([f32; 2]) -> [f32; 2],
    pub(crate) besides: Besides<&'a [u8]>,
}

pub(crate) fn loaded(loader: &mut Loader, square: &Square) -> MeshId {
    dressed(
        loader,
        square,
        &Dressing {
            laid: |across| across,
            besides: Besides::NOTHING,
        },
    )
    .expect("a mesh")
}

pub(crate) fn dressed(
    loader: &mut Loader,
    square: &Square,
    dressing: &Dressing<'_>,
) -> Result<MeshId, Error> {
    let normal = square.right.cross(square.up).normalize();
    let corners = CORNERS.map(|[x, y]| Corner {
        position: (square.right * x + square.up * y).to_array(),
        normal: normal.to_array(),
        tangent: square.right.normalize().extend(1.0).to_array(),
        at: (dressing.laid)([x * 0.5 + 0.5, y * 0.5 + 0.5]),
    });
    let grid = Grid::around(corners.map(|corner| corner.position)).expect("a grid");

    let packed = corners
        .iter()
        .flat_map(|corner| grid.packed(corner))
        .collect::<Vec<_>>();
    let material = loader.material(&square.material).expect("a material");

    loader.mesh(&Shape {
        grid,
        corners: &packed,
        indices: &[0, 1, 2, 0, 2, 3],
        material,
        holds: &[],
        besides: dressing.besides,
        morphs: &[],
    })
}

impl Lit {
    pub(crate) fn of(squares: &[Square]) -> Self {
        Self::of_on(gpu_of_this_test(), squares)
    }

    pub(crate) fn of_on(gpu: Gpu, squares: &[Square]) -> Self {
        Self::on(gpu, |loader| {
            squares
                .iter()
                .map(|square| (loaded(loader, square), square.centre))
                .collect()
        })
    }

    pub(crate) fn with(load: impl FnOnce(&mut Loader) -> Vec<(MeshId, Vec3)>) -> Self {
        Self::on(gpu_of_this_test(), load)
    }

    pub(crate) fn on(gpu: Gpu, load: impl FnOnce(&mut Loader) -> Vec<(MeshId, Vec3)>) -> Self {
        let mut loader = Loader::new(&gpu).expect("a loader");

        let placings = load(&mut loader)
            .into_iter()
            .zip(0..)
            .map(|((mesh, centre), whose)| Placing {
                whose,
                mesh,
                turned: Mat3::IDENTITY,
                at: centre.as_dvec3(),
                pose: None,
                stillness: Stillness::Moves,
            })
            .collect();

        Self {
            studio: Studio::new(&gpu).expect("a studio"),
            world: loader.finish().expect("a world"),
            placings,
            wind: None,
            stirred: Vec::new(),
            seconds_a_frame: 0.0,
            blown_a_frame: DVec2::ZERO,
            fog: None,
            murks: Vec::new(),
            patches: Vec::new(),
            emitters: Vec::new(),
            particles: ParticlesDrawn::default(),
            decals: Vec::new(),
            decals_drawn: DecalsDrawn::default(),
            clouds: None,
            weather: None,
            tracks: None,
            size: PICTURE,
            gpu,
        }
    }

    pub(crate) fn seen_at(self, size: Size) -> Self {
        Self { size, ..self }
    }

    pub(crate) fn shot(
        &mut self,
        lamps: &[Lamp],
        sky: Sky,
        view: View,
        frames: u32,
    ) -> Vec<[f32; 4]> {
        self.filmed(
            lamps,
            sky,
            Effort::REFERENCE,
            repeat_n(view, frames as usize),
        )
    }

    pub(crate) fn filmed(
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
        let shots = looks
            .into_iter()
            .enumerate()
            .map(|(frame, (view, effort))| Shot {
                scene: Scene {
                    placings: &self.placings,
                    lamps,
                    sky,
                    fog: self.fog,
                    murks: &self.murks,
                    patches: &self.patches,
                    emitters: self
                        .emitters
                        .get(frame)
                        .or(self.emitters.last())
                        .map_or(&[], Vec::as_slice),
                    decals: &self.decals,
                    clouds: self.clouds,
                    weather: self.weather.map(|weather| Weather {
                        seconds: weather.seconds + self.seconds_a_frame * frame as f64,
                        blown: weather.blown + self.blown_a_frame * frame as f64,
                        ..weather
                    }),
                    tracks: self.tracks.as_ref(),
                    wind: self.wind.map(|wind| Wind {
                        seconds: wind.seconds + self.seconds_a_frame * frame as f64,
                        blown: wind.blown + self.blown_a_frame * frame as f64,
                        ..wind
                    }),
                    stirring: (!self.stirred.is_empty()).then(|| Stirring {
                        past: &self.stirred,
                        seconds_a_step: 1.0 / 60.0,
                        share_of_a_step: 1.0,
                    }),
                    ..Scene::default()
                },
                view,
                effort,
                size: self.size,
                since_the_last: Duration::MAX,
                reveals: None,
            });
        let filmed = self
            .studio
            .filmed(&self.world, shots, &ImageDescription::UNDESCRIBED)
            .expect("frames that ran");
        let light = filmed.light;

        self.particles = filmed.spent.particles;
        self.decals_drawn = filmed.spent.decals;

        assert!(light.iter().flatten().all(|part| part.is_finite()));

        light
    }

    pub(crate) fn nits(&mut self, lamps: &[Lamp], sky: Sky, view: View, frames: u32) -> Vec3 {
        mean_nits(&self.shot(lamps, sky, view, frames))
    }

    pub(crate) fn heard_nothing(&self) {
        let complaints = self.gpu.complaints();

        assert_eq!(complaints.heard, 0, "{:?}", complaints.kept);
    }
}

pub(crate) fn mean_nits(light: &[[f32; 4]]) -> Vec3 {
    let together = light
        .iter()
        .map(|[red, green, blue, _]| Vec3::new(*red, *green, *blue))
        .sum::<Vec3>();

    together / light.len() as f32 * NITS_AT_ONE
}

pub(crate) fn near(found: Vec3, wanted: f32, share: f32) -> bool {
    (found - Vec3::splat(wanted)).abs().max_element() <= wanted * share
}

pub(crate) fn floor(reflects: f32) -> Square {
    Square {
        centre: Vec3::ZERO,
        right: Vec3::X * 20.0,
        up: Vec3::NEG_Z * 20.0,
        material: matt(reflects, 0.0),
    }
}

pub(crate) fn down_at_the_floor(exposure: Exposure) -> View {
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
fn an_outfit_changes_what_one_wears_and_leaves_the_others_as_they_are() {
    if gpu_is_skipped() {
        return;
    }

    let glowing = Chamber {
        half: 2.0,
        material: matt(0.0, 3.0),
    }
    .squares();
    let view = held(DVec3::ZERO, Vec3::NEG_Z, Vec3::Y, NO_STOPS);
    let every_side = |nits| -> Vec<(usize, Material)> {
        (0..glowing.len())
            .map(|side| (side, matt(0.0, nits)))
            .collect()
    };

    let mut lit = Lit::of(&[floor(0.5)]);

    let mut loader = lit.world.loader();

    let own: Vec<MeshId> = glowing
        .iter()
        .map(|square| loaded(&mut loader, square))
        .collect();
    let parcel = loader.parcel().expect("a parcel");
    let parcel = lit.world.take_in(parcel).expect("it is taken in");

    let stood = |instead: &BTreeMap<MeshId, MeshId>| -> Placings {
        (0..)
            .zip(own.iter().zip(&glowing))
            .map(|(whose, (mesh, square))| Placing {
                whose,
                mesh: *instead.get(mesh).unwrap_or(mesh),
                turned: Mat3::IDENTITY,
                at: square.centre.as_dvec3(),
                pose: None,
                stillness: Stillness::Moves,
            })
            .collect()
    };

    let fitted = lit
        .world
        .puts_on(parcel, &every_side(6.0))
        .expect("an outfit");

    assert_eq!(fitted.instead.len(), own.len());

    lit.placings = stood(&fitted.instead);

    let put_on = lit.nits(&[], NIGHT, view, 4);

    lit.world
        .alters(fitted.id, &every_side(1.0))
        .expect("it is altered");

    let altered = lit.nits(&[], NIGHT, view, 4);

    lit.world
        .alters(fitted.id, &every_side(0.0))
        .expect("it is put out");

    let put_out = lit.nits(&[], NIGHT, view, 4);

    lit.placings = stood(&BTreeMap::new());

    let of_the_others = lit.nits(&[], NIGHT, view, 4);

    lit.world.takes_off(fitted.id);

    let after_it = lit.nits(&[], NIGHT, view, 4);
    let no_longer = lit.world.alters(fitted.id, &every_side(1.0));
    let of_no_such_material = lit.world.puts_on(parcel, &[(99, matt(0.0, 1.0))]);

    assert!(near(put_on, 6.0, 0.01), "{put_on}");
    assert!(near(altered, 1.0, 0.01), "{altered}");
    assert_eq!(put_out, Vec3::ZERO);
    assert!(near(of_the_others, 3.0, 0.01), "{of_the_others}");
    assert!(near(after_it, 3.0, 0.01), "{after_it}");
    assert!(matches!(no_longer, Err(Error::NotOfThisWorld { .. })));
    assert!(matches!(
        of_no_such_material,
        Err(Error::NotOfThisWorld { index: 99 })
    ));

    lit.world.let_go(parcel);
    lit.heard_nothing();
}

#[test]
fn a_world_takes_in_redresses_and_lets_go_of_what_is_loaded_while_it_is_seen() {
    if gpu_is_skipped() {
        return;
    }

    let glowing = |nits: f32| {
        Chamber {
            half: 2.0,
            material: matt(0.0, nits),
        }
        .squares()
    };
    let view = held(DVec3::ZERO, Vec3::NEG_Z, Vec3::Y, NO_STOPS);

    let mut lit = Lit::of(&[floor(0.5)]);

    lit.placings = Placings::new();

    let dark = lit.nits(&[], NIGHT, view, 2);
    let mut loader = lit.world.loader();
    let squares = glowing(3.0);

    lit.placings = (0..)
        .zip(&squares)
        .map(|(whose, square)| Placing {
            whose,
            mesh: loaded(&mut loader, square),
            turned: Mat3::IDENTITY,
            at: square.centre.as_dvec3(),
            pose: None,
            stillness: Stillness::Moves,
        })
        .collect();

    let parcel = loader.parcel().expect("a parcel");
    let parcel = lit.world.take_in(parcel).expect("it is taken in");
    let lit_up = lit.nits(&[], NIGHT, view, 4);

    lit.world
        .redress(parcel, &glowing(6.0).map(|square| square.material))
        .expect("it is redressed");

    let twice = lit.nits(&[], NIGHT, view, 4);
    let too_few = lit.world.redress(parcel, &[]);

    assert_eq!(dark, Vec3::ZERO);
    assert!(near(lit_up, 3.0, 0.01), "{lit_up}");
    assert!(near(twice, 6.0, 0.01), "{twice}");
    assert!(matches!(too_few, Err(Error::NotSoManyMaterials { .. })));

    lit.world.let_go(parcel);

    let gone = lit
        .studio
        .filmed(
            &lit.world,
            [Shot {
                scene: Scene {
                    placings: &lit.placings,
                    lamps: &[],
                    sky: NIGHT,
                    fog: None,
                    ..Scene::default()
                },
                view,
                effort: Effort::REFERENCE,
                size: PICTURE,
                since_the_last: Duration::MAX,
                reveals: None,
            }],
            &ImageDescription::UNDESCRIBED,
        )
        .err();

    assert!(matches!(gone, Some(Error::NotOfThisWorld { .. })));

    lit.placings = Placings::new();
    lit.nits(&[], NIGHT, view, 4);

    let left = lit.world.heap_free();

    for _ in 0..3 {
        let mut loader = lit.world.loader();

        for square in &squares {
            loaded(&mut loader, square);
        }

        let parcel = loader.parcel().expect("a parcel");
        let parcel = lit.world.take_in(parcel).expect("it is taken in");

        assert!(lit.world.heap_free() < left);

        lit.world.let_go(parcel);
        lit.nits(&[], NIGHT, view, 4);
    }

    assert_eq!(lit.world.heap_free(), left);

    let elsewhere = Loader::new(&lit.gpu).expect("a loader").parcel();

    assert!(matches!(
        lit.world.take_in(elsewhere.expect("a parcel")),
        Err(Error::OfAnotherWorld)
    ));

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
        pattern: None,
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

pub(crate) fn walked(view: View, step: DVec3, frames: u32) -> impl Iterator<Item = View> {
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
        pattern: None,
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
fn a_room_lit_by_a_bounce_is_as_bright_live_as_traced_to_the_end() {
    if gpu_is_skipped() {
        return;
    }

    let walls = Chamber {
        half: 2.0,
        material: matt(0.6, 0.0),
    }
    .squares();
    let pillars = (-3..=3).flat_map(|along| {
        [Vec3::X, Vec3::Z].map(|right| Square {
            centre: Vec3::new(along as f32 * 0.5, 0.0, -1.2),
            right: right * 0.06,
            up: Vec3::Y * 2.0,
            material: matt(0.6, 0.0),
        })
    });

    let mut lit = Lit::of(&walls.into_iter().chain(pillars).collect::<Vec<_>>()).seen_at(ROOM);

    let lamp = Lamp {
        at: DVec3::new(0.0, 1.0, 0.0),
        toward: Vec3::new(0.2, 1.0, 0.3).normalize(),
        candela: Vec3::splat(30.0),
        radius: 0.01,
        cone: Some(Cone {
            inner: 0.45,
            outer: 0.5,
        }),
        pattern: None,
    };
    let view = View {
        vertical_field: 1.2,
        ..held(DVec3::new(0.0, -0.3, 1.8), Vec3::NEG_Z, Vec3::Y, NO_STOPS)
    };
    let deep_enough = Effort {
        bounces: Effort::LIVE.bounces,
        ..Effort::REFERENCE
    };

    let wanted = mean_nits(&lit.filmed(&[lamp], NIGHT, deep_enough, repeat_n(view, 512)));

    for step in [DVec3::ZERO, DVec3::X * 0.004] {
        let found = mean_nits(&lit.filmed(&[lamp], NIGHT, Effort::LIVE, walked(view, step, 40)));

        assert!(
            near(found, wanted.y, 0.05),
            "{step}: {found} against {wanted}"
        );
    }

    lit.heard_nothing();
}

fn cloth_beside_a_lit_wall(finish: Finish) -> (Lit, Lamp) {
    let weave = (0..64)
        .flat_map(|texel| {
            let [along, across] =
                [[70, 128], [128, 186], [186, 128], [128, 70]][(texel ^ (texel / 8)) % 4];

            [along, across, 230, 255]
        })
        .collect::<Vec<_>>();
    let lit = Lit::with(|loader| {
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
        woven.finish = finish;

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
        pattern: None,
    };

    (lit, lamp)
}

#[test]
fn cloth_lit_by_what_a_wall_returns_does_not_sparkle_at_first_sight_or_stared_at() {
    if gpu_is_skipped() {
        return;
    }

    let (mut lit, lamp) = cloth_beside_a_lit_wall(matt(0.5, 0.0).finish);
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

fn brightest_about(light: &[[f32; 4]], size: Size, pixel: usize) -> f32 {
    let (width, height) = (size.width as usize, size.height as usize);
    let (x, y) = (pixel % width, pixel / width);

    (y.saturating_sub(2)..(y + 3).min(height))
        .flat_map(|row| {
            (x.saturating_sub(2)..(x + 3).min(width)).map(move |at| light[row * width + at][1])
        })
        .fold(0.0, f32::max)
}

#[test]
fn woven_cloth_played_live_has_no_pixel_far_brighter_than_any_the_truth_has_about_it() {
    if gpu_is_skipped() {
        return;
    }

    let view = down_at_the_floor(NO_STOPS);
    let deep_enough = Effort {
        bounces: Effort::LIVE.bounces,
        ..Effort::REFERENCE
    };

    for (specular, gloss) in [(0.0, 0.0), (0.6, 0.5)] {
        let (mut lit, lamp) = cloth_beside_a_lit_wall(Finish::SpecularAndGloss {
            specular: Vec3::splat(specular),
            gloss,
            texture: None,
        });

        let truth = lit.filmed(&[lamp], NIGHT, deep_enough, repeat_n(view, 512));

        for frames in [4, 16] {
            let found = lit.filmed(&[lamp], NIGHT, Effort::LIVE, repeat_n(view, frames));
            let specks = found
                .iter()
                .enumerate()
                .filter(|(pixel, light)| {
                    light[1] > FAR_BRIGHTER * brightest_about(&truth, PICTURE, *pixel)
                })
                .count();

            assert_eq!(specks, 0, "{gloss} after {frames} frames");
        }

        lit.heard_nothing();
    }
}

#[test]
fn what_is_remembered_outlives_a_change_of_how_much_is_traced() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[
        floor(0.5),
        Square {
            centre: Vec3::Y * 2.0,
            right: Vec3::X * 0.3,
            up: Vec3::Z * 0.3,
            material: matt(0.5, 10.0),
        },
    ]);
    let view = down_at_the_floor(NO_STOPS);
    let hurried = Effort {
        turns: Turns::OneInFour,
        traced: Traced::percent_of_each_side(50),
        ..Effort::LIVE
    };
    let deep_enough = Effort {
        bounces: Effort::LIVE.bounces,
        ..Effort::REFERENCE
    };

    let truth = lit.filmed(&[], NIGHT, deep_enough, repeat_n(view, 512));
    let off_the_truth = |light: &[[f32; 4]]| {
        let square = light
            .iter()
            .zip(&truth)
            .map(|(pixel, true_one)| (pixel[1] / true_one[1] - 1.0).powi(2))
            .sum::<f32>();

        (square / light.len() as f32).sqrt()
    };

    let after_a_change = lit.filmed_by(
        &[],
        NIGHT,
        repeat_n(view, 33)
            .zip((0..33).map(|frame| if frame < 32 { Effort::LIVE } else { hurried })),
    );
    let at_first = lit.filmed(&[], NIGHT, hurried, [view]);

    let [after_a_change, at_first] = [&after_a_change, &at_first].map(|light| off_the_truth(light));

    assert!(
        after_a_change * 1.25 < at_first,
        "{after_a_change} against {at_first}"
    );

    lit.heard_nothing();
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
        pattern: None,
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
                        fog: None,
                        ..Scene::default()
                    },
                    view,
                    effort: Effort::REFERENCE,
                    size: PICTURE,
                    since_the_last: Duration::MAX,
                    reveals: None,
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

const MIST: Fog = Fog {
    lost_a_metre: 0.7,
    reflects: Vec3::ZERO,
    forward: 0.0,
    level: 0.0,
    thins_over: f32::INFINITY,
};

#[test]
fn what_is_seen_through_fog_is_dimmed_by_as_much_of_it_as_lies_between() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[Square {
        material: matt(0.0, 10.0),
        ..floor(0.0)
    }]);
    let layered = |level: f64| Fog {
        level,
        thins_over: 0.5,
        ..MIST
    };

    let above_its_level = 0.5 * (1.0 - (-2.0_f32).exp());
    let across_its_level = 0.4 + 0.5 * (1.0 - (-1.2_f32).exp());

    for (fog, metres) in [
        (MIST, 1.0),
        (layered(0.0), above_its_level),
        (layered(0.4), across_its_level),
        (layered(3.0), 1.0),
    ] {
        lit.fog = Some(fog);

        let wanted = 10.0 * (-0.7 * metres).exp();

        for effort in [Effort::REFERENCE, Effort::LIVE] {
            let views = repeat_n(down_at_the_floor(NO_STOPS), 4);
            let found = mean_nits(&lit.filmed(&[], NIGHT, effort, views));

            assert!(
                near(found, wanted, 0.01),
                "{found} against {wanted}, {fog:?}"
            );
        }
    }

    lit.heard_nothing();
}

#[test]
fn fog_that_takes_nothing_leaves_a_room_as_bright_as_its_walls() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(
        &Chamber {
            half: 2.0,
            material: matt(0.0, 5.0),
        }
        .squares(),
    );

    for (forward, thins_over) in [(0.0, f32::INFINITY), (0.7, 1.0), (-0.4, f32::INFINITY)] {
        let fog = Fog {
            lost_a_metre: 0.3,
            reflects: Vec3::ONE,
            forward,
            level: -1.0,
            thins_over,
        };
        let thin_enough_for_few_bounces = Fog {
            lost_a_metre: 0.1,
            ..fog
        };

        for (effort, fog) in [
            (Effort::REFERENCE, fog),
            (Effort::LIVE, thin_enough_for_few_bounces),
        ] {
            lit.fog = Some(fog);

            let view = held(DVec3::ZERO, Vec3::NEG_Z, Vec3::Y, NO_STOPS);
            let found = mean_nits(&lit.filmed(&[], NIGHT, effort, repeat_n(view, 48)));

            assert!(near(found, 5.0, 0.02), "{found}, forward {forward}");
        }
    }

    lit.heard_nothing();
}

#[test]
fn light_through_a_gap_hangs_in_the_fog_alike_live_and_traced_to_the_end() {
    if gpu_is_skipped() {
        return;
    }

    let lid = |x: f32| Square {
        centre: Vec3::new(x, 3.0, 0.0),
        right: Vec3::X * 10.0,
        up: Vec3::Z * 20.0,
        material: matt(0.0, 0.0),
    };
    let mut lit = Lit::of(&[floor(0.5), lid(-10.5), lid(10.5)]);

    lit.size = WIDER_THAN_THE_FOG_IS_SMOOTHED;
    lit.fog = Some(Fog {
        lost_a_metre: 0.08,
        reflects: Vec3::new(0.9, 0.95, 1.0),
        forward: 0.5,
        level: 0.0,
        thins_over: 4.0,
    });

    let lamp = Lamp {
        at: DVec3::new(2.0, 1.0, -6.0),
        toward: Vec3::NEG_Y,
        candela: Vec3::splat(100.0),
        radius: 0.05,
        cone: None,
        pattern: None,
    };
    let sky = Sky {
        toward_the_sun: Vec3::new(0.1, 1.0, 0.2).normalize(),
        lux_above_the_air: 2000.0,
        ..NIGHT
    };
    let view = View {
        vertical_field: 0.9,
        ..held(
            DVec3::new(0.0, 1.5, 6.0),
            Vec3::NEG_Z,
            Vec3::Y,
            Exposure::Held { stops: 12.0 },
        )
    };
    let effort = Effort {
        bounces: Effort::LIVE.bounces,
        brightest: f32::INFINITY,
        ..Effort::REFERENCE
    };

    let truth = lit.filmed(&[lamp], sky, effort, repeat_n(view, 400));
    let live = lit.filmed(&[lamp], sky, Effort::LIVE, repeat_n(view, 40));

    let together = mean_nits(&live) / mean_nits(&truth);

    assert!(
        (together - Vec3::ONE).abs().max_element() < 0.05,
        "{together} of the light"
    );

    let across = lit.size.width as usize;
    let block = 16;

    for top in (0..across).step_by(block) {
        for left in (0..across).step_by(block) {
            let of = |picture: &[[f32; 4]]| {
                let pixels: Vec<_> = (0..block * block)
                    .map(|at| picture[(top + at / block) * across + left + at % block])
                    .collect();

                mean_nits(&pixels)
            };
            let [wanted, found] = [of(&truth), of(&live)];

            assert!(
                (found - wanted).abs().max_element() <= wanted.max_element() * 0.25,
                "{found} against {wanted} at {left}, {top}"
            );
        }
    }

    lit.heard_nothing();
}

#[test]
fn what_is_revealed_is_what_the_surface_holds_and_the_picture_stays_beside_it() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[floor(0.5)]);

    let view = down_at_the_floor(NO_STOPS);
    let middle = PICTURE.width as usize / 2;

    let mut shown = |effort, reveals| {
        let shot = Shot {
            scene: Scene {
                placings: &lit.placings,
                lamps: &[],
                sky: Sky {
                    lux_above_the_air: 120_000.0,
                    ..NIGHT
                },
                fog: None,
                ..Scene::default()
            },
            view,
            effort,
            size: PICTURE,
            since_the_last: Duration::MAX,
            reveals,
        };

        lit.studio
            .filmed(
                &lit.world,
                repeat_n(shot, 4),
                &ImageDescription::UNDESCRIBED,
            )
            .expect("frames that ran")
            .developed
    };
    let is = |found: [f32; 4], wanted: [f32; 3]| {
        found
            .iter()
            .zip(wanted)
            .all(|(found, wanted)| (found - wanted).abs() < 0.01)
    };

    let plain = shown(Effort::REFERENCE, None);

    let grey = 0.5_f32.powf(1.0 / 2.2);
    let from_the_middle = Reveal {
        aspect: Aspect::Colour,
        from: 0.5,
    };
    let beside = shown(Effort::REFERENCE, Some(from_the_middle));

    assert_eq!(beside[..middle - 1], plain[..middle - 1]);
    assert!(
        is(beside[middle + 1], [grey; 3]),
        "{:?}",
        beside[middle + 1]
    );
    assert!(!is(plain[middle + 1], [grey; 3]));

    for (aspect, wanted) in [
        (Aspect::Roughness, [1.0; 3]),
        (Aspect::MirroredColour, [0.0; 3]),
        (Aspect::Normals, [0.5, 1.0, 0.5]),
        (Aspect::Facing, [0.5, 1.0, 0.5]),
        (Aspect::Motion, [0.5; 3]),
        (Aspect::Sun, [1.0; 3]),
    ] {
        let found = shown(Effort::LIVE, Some(Reveal::of(aspect)))[middle];

        assert!(is(found, wanted), "{aspect:?}: {found:?}");
    }

    let untold = shown(Effort::REFERENCE, Some(Reveal::of(Aspect::Memory)));

    assert_eq!(untold, plain);

    lit.heard_nothing();
}

#[test]
fn textures_that_shed_their_finest_levels_show_the_coarser_ones_and_give_room() {
    if gpu_is_skipped() {
        return;
    }

    let levels: Vec<Vec<u8>> = [(512, 255), (256, 128), (128, 64)]
        .map(|(across, grey)| [grey, grey, grey, 255].repeat(across * across))
        .into();
    let finest = levels[0].len() as u64;
    let seen_from_so_near = down_at_the_floor(NO_STOPS);

    let lit_by = |may_be_as_large: u64| {
        Lit::with(|loader| {
            loader.keeps_no_texture_over(may_be_as_large);

            let texture = loader
                .texture(&Texels {
                    coding: Coding::FourBytes,
                    size: Size {
                        width: 512,
                        height: 512,
                    },
                    levels: &levels,
                })
                .expect("a texture");
            let mut glowing = matt(0.0, 100.0);

            glowing.nits.texture = Some(texture);

            let square = Square {
                material: glowing,
                ..floor(0.0)
            };

            vec![(loaded(loader, &square), square.centre)]
        })
    };
    let mut whole = lit_by(u64::MAX);
    let mut brought_coarser = lit_by(finest);

    let before = whole.nits(&[], NIGHT, seen_from_so_near, 1);
    let nothing = whole
        .world
        .sheds_textures_over(finest * 2)
        .expect("nothing to shed");
    let used = whole.gpu.memory().used;
    let freed = whole
        .world
        .sheds_textures_over(finest / 2)
        .expect("coarser textures");
    let after = whole.nits(&[], NIGHT, seen_from_so_near, 1);
    let as_brought = brought_coarser.nits(&[], NIGHT, seen_from_so_near, 1);

    whole.nits(&[], NIGHT, seen_from_so_near, 1);

    assert!(near(before, 100.0, 0.02), "{before}");
    assert_eq!(nothing, 0);
    assert!(freed > finest / 2 && used > whole.gpu.memory().used);
    assert!(near(after, 100.0 * 128.0 / 255.0, 0.02), "{after}");
    assert!(
        near(as_brought, 100.0 * 128.0 / 255.0, 0.02),
        "{as_brought}"
    );

    whole.heard_nothing();
    brought_coarser.heard_nothing();
}

#[test]
fn a_texture_moved_out_of_a_block_mostly_empty_is_still_what_its_material_shows() {
    if gpu_is_skipped() {
        return;
    }

    let square_of = |across: u32| Size {
        width: across,
        height: across,
    };
    let filling = [vec![
        0;
        (FILLS_MOST_OF_A_BLOCK * FILLS_MOST_OF_A_BLOCK * 4)
            as usize
    ]];
    let shown = [[128, 128, 128, 255]
        .repeat((UNDER_A_QUARTER_OF_A_BLOCK * UNDER_A_QUARTER_OF_A_BLOCK) as usize)];
    let seen_from_so_near = down_at_the_floor(NO_STOPS);

    let mut lit = Lit::with(|_| Vec::new());

    let mut loader = lit.world.loader();

    loader
        .texture(&Texels {
            coding: Coding::FourBytes,
            size: square_of(FILLS_MOST_OF_A_BLOCK),
            levels: &filling,
        })
        .expect("a texture filling most of a block");

    let filled = lit
        .world
        .take_in(loader.parcel().expect("a parcel"))
        .expect("a parcel taken in");

    let mut loader = lit.world.loader();

    let mut glowing = matt(0.0, 100.0);

    glowing.nits.texture = Some(
        loader
            .texture(&Texels {
                coding: Coding::FourBytes,
                size: square_of(UNDER_A_QUARTER_OF_A_BLOCK),
                levels: &shown,
            })
            .expect("a texture in a block of its own"),
    );

    let square = Square {
        material: glowing,
        ..floor(0.0)
    };
    let mesh = loaded(&mut loader, &square);

    lit.world
        .take_in(loader.parcel().expect("a parcel"))
        .expect("a parcel taken in");
    lit.placings.stand(Placing {
        whose: 0,
        mesh,
        turned: Mat3::IDENTITY,
        at: square.centre.as_dvec3(),
        pose: None,
        stillness: Stillness::Moves,
    });

    let before = lit.nits(&[], NIGHT, seen_from_so_near, 1);

    lit.world.let_go(filled);
    lit.nits(&[], NIGHT, seen_from_so_near, 1);

    let with_the_hole = lit.gpu.memory();
    let freed = lit
        .world
        .closes_holes_and_sheds_textures_over(u64::MAX)
        .expect("a texture moved");

    lit.nits(&[], NIGHT, seen_from_so_near, 1);

    let after = lit.nits(&[], NIGHT, seen_from_so_near, 1);
    let closed = lit.gpu.memory();

    assert!(near(before, 100.0 * 128.0 / 255.0, 0.02), "{before}");
    assert_eq!(freed, 0);
    assert!(
        closed.reserved < with_the_hole.reserved,
        "{with_the_hole:?} {closed:?}"
    );
    assert!(near(after, 100.0 * 128.0 / 255.0, 0.02), "{after}");

    lit.heard_nothing();
}
