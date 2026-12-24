use std::{f64::consts::TAU, fs, iter::repeat_n, path::Path};

use glam::{DVec3, Mat3, Vec3};
use laurus_core::{Besides, Coding, Corner, Grid};
use laurus_platform::Size;
use laurus_render::{
    Coat, CodeId, ColoursIn, Effort, Finish, Fog, Grain, Inside, Lamp, Loader, Material,
    MaterialId, MeshId, ParcelId, PictureHolds, Placing, Reworded, RoughnessIn, Seeping, Shape,
    Sheen, Stillness, SurfaceCode, Texels, TextureId, Textured, VOCABULARY, Value, View, Weather,
    Works,
};
use laurus_shader::{Desk, Sources, Vocabulary, worked_out};

use crate::{
    gpu_is_skipped,
    lighting::{
        CORNERS, Lit, NIGHT, NO_STOPS, Shaders, Square, checks_too, floor, held, loaded, matt,
        mean_nits,
    },
    particles::{RASTERIZED, alike, one_at, solid},
    scratch,
};

const PLAIN: &str = include_str!("slang/plain.slang");
const VIEWED: &str = include_str!("../shaders/shared/viewed.slang");
const ENDLESS: &str = include_str!("slang/endless.slang");
const LAYERED: &str = include_str!("slang/layered.slang");
const MOST_LAYERS: f32 = 256.0;
const WAYS_TO_HAVE_NO_END: [f32; 3] = [0.0, 1.0, 2.0];
const HARDLY_ANY: Size = Size {
    width: 32,
    height: 24,
};
pub(crate) const TEXELS: u32 = 64;
pub(crate) const SIZE: Size = Size {
    width: 160,
    height: 120,
};
const TINT: Vec3 = Vec3::new(0.9, 0.6, 0.3);
const OTHER_TINT: Vec3 = Vec3::new(0.2, 0.9, 0.5);
const COLOUR_OF_THE_SHEEN: Vec3 = Vec3::new(0.8, 0.5, 0.9);
const COLOUR_OF_THE_PANE: Vec3 = Vec3::new(0.9, 0.5, 0.2);
const METAL: f32 = 0.6;
const ROUGHNESS: f32 = 0.7;
const NO_GLOW: Vec3 = Vec3::ZERO;
const MUCH_GLOW: Vec3 = Vec3::new(0.02, 0.0, 0.1);
pub(crate) const MIST: Fog = Fog {
    lost_a_metre: 0.1,
    reflects: Vec3::splat(0.9),
    forward: 0.5,
    level: 0.0,
    thins_over: 5.0,
};
const FRAMES: usize = 8;
const FRAMES_FOR_A_MEAN: usize = 96;
const SHARE_A_GLOW_MAY_DIFFER_BY: f32 = 0.05;
const SHARE_A_LAMP_MAY_DIFFER_FROM_THE_PROBES_BY: f32 = 0.12;
pub(crate) const SLIGHTLY_APART: f32 = 1e-3;
pub(crate) const FARTHER_ONCE_RECONSTRUCTED: f32 = 5e-3;
const ROUNDED_TO_ANOTHER_TURN: usize = 100;

pub(crate) fn code_of(text: &str) -> SurfaceCode {
    let scratch = scratch();
    let text = text.to_owned();
    let sources = Sources::gathered(Path::new("of-a-test.slang"), &move |_| {
        Some(text.clone().into_bytes())
    })
    .expect("a text that brings nothing in");
    let vocabulary = Vocabulary {
        module: VOCABULARY.module,
        worked: VOCABULARY.worked,
    };

    let worked = worked_out(&Desk::new(vocabulary, &scratch), &sources)
        .unwrap_or_else(|why| panic!("{why}: {why:?}"));

    fs::remove_dir_all(&scratch).ok();

    SurfaceCode::read(&worked.words).expect("code that may be taken")
}

pub(crate) fn picture(loader: &mut Loader, of: impl Fn(u32, u32) -> [u8; 4]) -> TextureId {
    let levels: Vec<Vec<u8>> = (0..)
        .map_while(|level| Some(TEXELS >> level).filter(|across| *across > 0))
        .enumerate()
        .map(|(level, across)| {
            let step = 1 << level;

            (0..across * across)
                .flat_map(|at| of(at % across * step, at / across * step))
                .collect()
        })
        .collect();

    loader
        .texture(&Texels {
            coding: Coding::FourBytes,
            size: Size {
                width: TEXELS,
                height: TEXELS,
            },
            levels: &levels,
        })
        .expect("a texture")
}

struct Pictures {
    colours: TextureId,
    finish: TextureId,
    bumps: TextureId,
    open: TextureId,
}

fn pictures(loader: &mut Loader) -> Pictures {
    Pictures {
        colours: picture(loader, |x, y| {
            [(x * 4) as u8, (y * 4) as u8, ((x ^ y) * 4) as u8, 255]
        }),
        finish: picture(loader, |x, y| {
            [
                255,
                80 + (y * 2) as u8,
                if x / 8 % 2 == 0 { 255 } else { 0 },
                255,
            ]
        }),
        bumps: picture(loader, |x, y| {
            let leans = |at: u32| 128.0 + 60.0 * (f64::from(at) / 16.0 * TAU).sin();

            [leans(x) as u8, leans(y) as u8, 255, 255]
        }),
        open: picture(loader, |x, _| [200 + (x / 2) as u8; 4]),
    }
}

fn plainly(loader: &mut Loader, glow: Vec3) -> MaterialId {
    said_plainly(loader, glow, |_| {})
}

fn said_plainly(loader: &mut Loader, glow: Vec3, says: impl Fn(&mut Material)) -> MaterialId {
    let Pictures {
        colours,
        finish,
        bumps,
        open,
    } = pictures(loader);

    let mut material = Material {
        colour: Textured {
            factor: TINT.extend(1.0).to_array(),
            texture: Some(colours),
        },
        finish: Finish::MetalAndRoughness {
            metalness: METAL,
            roughness: ROUGHNESS,
            texture: Some((finish, RoughnessIn::Green)),
        },
        nits: Textured {
            factor: glow,
            texture: None,
        },
        relief: Textured {
            factor: 0.8,
            texture: Some(bumps),
        },
        occlusion: Textured {
            factor: 1.0,
            texture: Some(open),
        },
        colours_in: ColoursIn::Bt709,
        ..Material::default()
    };

    says(&mut material);

    loader.material(&material).expect("a material")
}

pub(crate) fn words(numbers: &[f32]) -> impl Iterator<Item = Value> {
    numbers.iter().map(|number| Value::Word(number.to_bits()))
}

fn values_of(pictures: &Pictures, tint: Vec3, glow: Vec3) -> Vec<Value> {
    let Pictures {
        colours,
        finish,
        bumps,
        open,
    } = *pictures;
    let held = |texture, holds| Value::Picture {
        texture: Some(texture),
        holds,
    };
    words(&tint.to_array())
        .chain([held(colours, PictureHolds::Colour(ColoursIn::Bt709))])
        .chain(words(&[METAL, ROUGHNESS]))
        .chain([held(finish, PictureHolds::Finish(RoughnessIn::Green))])
        .chain(words(&[0.8]))
        .chain([
            held(bumps, PictureHolds::Relief),
            held(open, PictureHolds::Data),
        ])
        .chain(words(&glow.to_array()))
        .collect()
}

fn in_code(loader: &mut Loader, code: &CodeId, glow: Vec3) -> MaterialId {
    let values = values_of(&pictures(loader), TINT, glow);

    loader
        .coded(
            &matt(1.0, 0.0),
            Works {
                code,
                values: &values,
            },
        )
        .expect("a material")
}

pub(crate) fn laid_in(loader: &mut Loader, square: &Square, material: MaterialId) -> MeshId {
    let corners = CORNERS.map(|[x, y]| Corner {
        position: (square.right * x + square.up * y).to_array(),
        normal: square.right.cross(square.up).normalize().to_array(),
        tangent: square.right.normalize().extend(1.0).to_array(),
        at: [x * 1.5, y * 1.5],
    });
    let grid = Grid::around(corners.map(|corner| corner.position)).expect("a grid");

    let packed: Vec<u8> = corners
        .iter()
        .flat_map(|corner| grid.packed(corner))
        .collect();

    loader
        .mesh(&Shape {
            grid,
            corners: &packed,
            indices: &[0, 1, 2, 0, 2, 3],
            material,
            holds: &[],
            besides: Besides::NOTHING,
            morphs: &[],
        })
        .expect("a mesh")
}

fn room(dressed: impl FnOnce(&mut Loader) -> MaterialId) -> Lit {
    let floor = Square {
        centre: Vec3::ZERO,
        right: Vec3::X * 3.0,
        up: Vec3::NEG_Z * 3.0,
        material: matt(0.0, 0.0),
    };
    let mirror = Square {
        centre: Vec3::new(-3.0, 1.5, 0.0),
        right: Vec3::NEG_Z * 3.0,
        up: Vec3::Y * 1.5,
        material: Material {
            finish: Finish::MetalAndRoughness {
                metalness: 1.0,
                roughness: 0.0,
                texture: None,
            },
            ..matt(0.95, 0.0)
        },
    };
    let wall = Square {
        centre: Vec3::new(0.0, 1.5, -3.0),
        right: Vec3::X * 3.0,
        up: Vec3::Y * 1.5,
        material: matt(0.7, 0.0),
    };
    let pane = Square {
        centre: Vec3::new(1.5, 0.8, 1.0),
        right: Vec3::X * 0.8,
        up: Vec3::Y * 0.8,
        material: Material {
            colour: Textured {
                factor: COLOUR_OF_THE_PANE.extend(1.0).to_array(),
                texture: None,
            },
            transmission: 1.0,
            inside: Inside::Nothing,
            ..matt(1.0, 0.0)
        },
    };

    Lit::with(|loader| {
        let material = dressed(loader);

        vec![
            (laid_in(loader, &floor, material), floor.centre),
            (loaded(loader, &mirror), mirror.centre),
            (loaded(loader, &wall), wall.centre),
            (loaded(loader, &pane), pane.centre),
        ]
    })
    .seen_at(SIZE)
}

fn into_the_room() -> View {
    View {
        vertical_field: 1.1,
        ..held(
            DVec3::new(0.4, 1.6, 3.4),
            Vec3::new(-0.15, -0.45, -1.0),
            Vec3::Y,
            NO_STOPS,
        )
    }
}

pub(crate) fn a_lamp() -> [Lamp; 1] {
    [Lamp {
        at: DVec3::new(0.5, 2.6, 0.5),
        toward: Vec3::NEG_Y,
        candela: Vec3::splat(3.0),
        radius: 0.2,
        cone: None,
        pattern: None,
    }]
}

fn seen(lit: &mut Lit, effort: Effort, frames: usize) -> Vec<[f32; 4]> {
    lit.filmed(&a_lamp(), NIGHT, effort, repeat_n(into_the_room(), frames))
}

fn each_apart(one: &[[f32; 4]], other: &[[f32; 4]]) -> impl Iterator<Item = f32> {
    one.as_flattened()
        .iter()
        .zip(other.as_flattened())
        .map(|(one, other)| (one - other).abs() / one.abs().max(other.abs()).max(1e-3))
}

pub(crate) fn farthest_apart(one: &[[f32; 4]], other: &[[f32; 4]]) -> f32 {
    each_apart(one, other).fold(0.0, f32::max)
}

fn how_many_are_apart(one: &[[f32; 4]], other: &[[f32; 4]], most: f32) -> usize {
    each_apart(one, other)
        .filter(|apart| apart.is_nan() || *apart > most)
        .count()
}

fn are_alike(one: Vec3, other: Vec3, share: f32) -> bool {
    (one - other).abs().max_element() <= share * other.abs().max_element()
}

#[test]
fn what_codes_ask_is_the_last_that_a_frame_says() {
    let (_, frame) = VIEWED
        .split_once("public struct Frame\n{")
        .expect("a frame");
    let (fields, _) = frame.split_once("};").expect("an end of it");

    assert_eq!(
        fields.trim().lines().last().map(str::trim),
        Some("public ForCodes forCodes;")
    );
}

fn is_the_picture_of_the_plain_one_in(weather: Option<Weather>) {
    let code = CodeId::of(&code_of(PLAIN));

    let plain = room(|loader| plainly(loader, NO_GLOW));
    let coded = room(|loader| in_code(loader, &code, NO_GLOW));

    are_one_picture_in(plain, coded, weather);
}

fn are_one_picture_in(plain: Lit, coded: Lit, weather: Option<Weather>) {
    are_one_picture_but_for(0, plain, coded, weather);
}

fn are_one_picture_but_for(
    most_strays: usize,
    mut plain: Lit,
    mut coded: Lit,
    weather: Option<Weather>,
) {
    let straight = Effort {
        bounces: 0,
        ..Effort::REFERENCE
    };

    coded.world.finishes_its_codes().expect("code that joins");
    plain.weather = weather;
    coded.weather = weather;

    for (effort, most_apart) in [
        (straight, SLIGHTLY_APART),
        (Effort::REFERENCE, SLIGHTLY_APART),
        (Effort::LIVE, FARTHER_ONCE_RECONSTRUCTED),
        (RASTERIZED, FARTHER_ONCE_RECONSTRUCTED),
    ] {
        let [one, other] = [&mut plain, &mut coded].map(|lit| seen(lit, effort, FRAMES));

        let apart = farthest_apart(&one, &other);
        let strays = how_many_are_apart(&one, &other, most_apart);

        assert!(mean_nits(&one).min_element() > 0.0);
        assert!(
            strays <= most_strays,
            "{strays} apart, {apart} at most, by {effort:?}"
        );
    }

    plain.heard_nothing();
    coded.heard_nothing();
}

#[test]
fn a_material_in_code_is_the_picture_of_the_plain_one_wherever_it_is_met() {
    if gpu_is_skipped() {
        return;
    }

    is_the_picture_of_the_plain_one_in(None);
}

#[test]
fn a_sheen_given_by_code_is_the_one_a_material_says() {
    if gpu_is_skipped() {
        return;
    }

    let text = PLAIN.replace(
        "    surface.glow = my.glow;\n",
        "    surface.glow = my.glow;\n\
         \x20   surface.sheen = float3(0.8, 0.5, 0.9);\n\
         \x20   surface.sheenRoughness = 0.4;\n",
    );
    let sheen = Sheen {
        colour: Textured {
            factor: COLOUR_OF_THE_SHEEN,
            texture: None,
        },
        roughness: Textured {
            factor: 0.4,
            texture: None,
        },
        ..Sheen::default()
    };
    let soaked = Weather {
        wet: 0.5,
        ..Weather::default()
    };
    let code = CodeId::of(&code_of(&text));

    assert_ne!(text, PLAIN);

    for weather in [None, Some(soaked)] {
        let plain =
            room(|loader| said_plainly(loader, NO_GLOW, |material| material.sheen = Some(sheen)));
        let coded = room(|loader| in_code(loader, &code, NO_GLOW));

        are_one_picture_in(plain, coded, weather);
    }

    let mut plain = room(|loader| plainly(loader, NO_GLOW));
    let mut cloth =
        room(|loader| said_plainly(loader, NO_GLOW, |material| material.sheen = Some(sheen)));

    let [one, other] = [&mut plain, &mut cloth].map(|lit| seen(lit, Effort::REFERENCE, FRAMES));

    assert!(farthest_apart(&one, &other) > 0.1);
}

#[test]
fn a_coat_and_a_grain_given_by_code_are_those_a_material_says() {
    if gpu_is_skipped() {
        return;
    }

    let text = PLAIN.replace(
        "    surface.glow = my.glow;\n",
        "    surface.glow = my.glow;\n\
         \x20   surface.coat = 0.8;\n\
         \x20   surface.coatRoughness = 0.2;\n\
         \x20   surface.grain = 0.75;\n\
         \x20   surface.grainAlong = place.alongTurned(30.0);\n",
    );
    let alone = |factor| Textured {
        factor,
        texture: None,
    };
    let coat = Coat {
        strength: alone(0.8),
        roughness: alone(0.2),
        ..Coat::default()
    };
    let grain = Grain {
        strength: alone(0.75),
        turned: 30.0_f32.to_radians(),
        ..Grain::default()
    };

    let polished = |material: &mut Material| {
        material.coat = Some(coat);
        material.grain = Some(grain);
    };
    let soaked = Weather {
        wet: 0.5,
        ..Weather::default()
    };
    let code = CodeId::of(&code_of(&text));

    assert_ne!(text, PLAIN);

    for weather in [None, Some(soaked)] {
        let plain = room(|loader| said_plainly(loader, NO_GLOW, polished));
        let coded = room(|loader| in_code(loader, &code, NO_GLOW));

        are_one_picture_but_for(ROUNDED_TO_ANOTHER_TURN, plain, coded, weather);
    }

    let mut plain = room(|loader| plainly(loader, NO_GLOW));
    let mut shining = room(|loader| said_plainly(loader, NO_GLOW, polished));

    let [one, other] = [&mut plain, &mut shining].map(|lit| seen(lit, Effort::REFERENCE, FRAMES));

    assert!(farthest_apart(&one, &other) > 0.1);
}

#[test]
fn what_code_lets_light_seep_through_is_what_a_material_says_of_it() {
    if gpu_is_skipped() {
        return;
    }

    let text = PLAIN.replace(
        "    surface.glow = my.glow;\n",
        "    surface.glow = my.glow;\n\
         \x20   surface.seeps = 0.75;\n\
         \x20   surface.seepsMillimetres = float3(300.0, 100.0, 50.0);\n\
         \x20   surface.seepsForward = 0.5;\n",
    );
    let text = text.replace("my.bumps.isGiven()", "false");
    let alone = |factor| Textured {
        factor,
        texture: None,
    };
    let seeping = Seeping {
        metres: Textured {
            factor: Vec3::new(0.3, 0.1, 0.05),
            texture: None,
        },
        share: alone(0.75),
        forward: alone(0.5),
        ..Seeping::default()
    };
    let code = CodeId::of(&code_of(&text));
    let seeps = |material: &mut Material| {
        material.seeps = Some(seeping);
        material.relief.texture = None;
    };

    assert_ne!(text, PLAIN);

    let plain = room(|loader| said_plainly(loader, NO_GLOW, seeps));
    let coded = room(|loader| in_code(loader, &code, NO_GLOW));

    are_one_picture_in(plain, coded, None);

    let mut plain = room(|loader| plainly(loader, NO_GLOW));
    let mut seeping = room(|loader| said_plainly(loader, NO_GLOW, seeps));

    let [one, other] = [&mut plain, &mut seeping].map(|lit| seen(lit, Effort::REFERENCE, FRAMES));

    assert!(farthest_apart(&one, &other) > 0.1);
}

#[test]
fn a_material_in_code_is_wetted_and_snowed_on_as_the_plain_one_is() {
    if gpu_is_skipped() {
        return;
    }

    let soaked = Weather {
        wet: 1.0,
        pools: 0.5,
        puddles: 0.5,
        ..Weather::default()
    };
    let white = Weather {
        lies: 0.02,
        ..Weather::default()
    };

    is_the_picture_of_the_plain_one_in(Some(soaked));
    is_the_picture_of_the_plain_one_in(Some(white));
}

#[test]
fn what_code_makes_glow_lights_what_is_around_it_in_the_air_too() {
    if gpu_is_skipped() {
        return;
    }

    let code = CodeId::of(&code_of(PLAIN));

    let mut plain = room(|loader| plainly(loader, MUCH_GLOW * 20.0));
    let mut coded = room(|loader| in_code(loader, &code, MUCH_GLOW * 20.0));

    coded.world.finishes_its_codes().expect("code that joins");

    for lit in [&mut plain, &mut coded] {
        lit.fog = Some(MIST);
        lit.emitters = vec![vec![one_at(
            1,
            DVec3::new(0.0, 1.0, -1.0),
            alike(solid(0.6, 0.8)),
            1.0,
        )]];
    }

    for (effort, share) in [
        (Effort::REFERENCE, SHARE_A_GLOW_MAY_DIFFER_BY),
        (Effort::LIVE, SHARE_A_GLOW_MAY_DIFFER_BY),
        (RASTERIZED, SHARE_A_LAMP_MAY_DIFFER_FROM_THE_PROBES_BY),
    ] {
        let [one, other] = [&mut plain, &mut coded].map(|lit| {
            mean_nits(&lit.filmed(
                &[],
                NIGHT,
                effort,
                repeat_n(into_the_room(), FRAMES_FOR_A_MEAN),
            ))
        });

        assert!(one.max_element() > 0.0);
        assert!(
            are_alike(other, one, share),
            "{other} for {one} by {effort:?}"
        );
    }

    plain.heard_nothing();
    coded.heard_nothing();
}

#[test]
fn until_its_code_is_ready_a_material_looks_as_it_was_told_to() {
    if gpu_is_skipped() {
        return;
    }

    checks_too(Shaders::All);

    let code = CodeId::of(&code_of(PLAIN));

    let mut waiting = room(|loader| in_code(loader, &code, NO_GLOW));
    let mut white = room(|loader| loader.material(&matt(1.0, 0.0)).expect("a material"));

    let [found, wanted] =
        [&mut waiting, &mut white].map(|lit| seen(lit, Effort::REFERENCE, FRAMES));

    assert!(!waiting.world.shows_the_code(&code));
    assert_eq!(found, wanted);

    while !waiting.world.follows_its_codes().expect("code that joins") {}

    let coded = seen(&mut waiting, Effort::REFERENCE, FRAMES);

    assert!(waiting.world.shows_the_code(&code));
    assert!(farthest_apart(&coded, &wanted) > 0.1);

    waiting.heard_nothing();
}

fn white_but_for(code: &CodeId, value: f32) -> Lit {
    let values: Vec<Value> = words(&[value]).collect();
    let mut lit = room(|loader| {
        loader
            .coded(
                &matt(1.0, 0.0),
                Works {
                    code,
                    values: &values,
                },
            )
            .expect("a material")
    })
    .seen_at(HARDLY_ANY);

    lit.world.finishes_its_codes().expect("code that joins");

    assert!(lit.world.shows_the_code(code));

    lit
}

#[test]
fn code_that_looks_through_many_layers_is_done_before_it_is_left() {
    if gpu_is_skipped() {
        return;
    }

    let code = CodeId::of(&code_of(LAYERED));

    let mut layered = white_but_for(&code, MOST_LAYERS);
    let mut white =
        room(|loader| loader.material(&matt(1.0, 0.0)).expect("a material")).seen_at(HARDLY_ANY);

    let [found, wanted] = [&mut layered, &mut white].map(|lit| seen(lit, RASTERIZED, 1));
    let the_floor = found.len() / 3 * 2..;

    for (found, wanted) in found[the_floor.clone()].iter().zip(&wanted[the_floor]) {
        assert!(
            found[1] < wanted[1] * 0.5,
            "{found:?} where white is {wanted:?}"
        );
    }

    layered.heard_nothing();
}

#[test]
fn code_that_has_no_end_is_left_and_seen_as_a_material_whose_code_does_not_work() {
    if gpu_is_skipped() {
        return;
    }

    let code = CodeId::of(&code_of(ENDLESS));

    let mut white =
        room(|loader| loader.material(&matt(1.0, 0.0)).expect("a material")).seen_at(HARDLY_ANY);

    for way in WAYS_TO_HAVE_NO_END {
        let mut endless = white_but_for(&code, way);

        for effort in [RASTERIZED, Effort::REFERENCE] {
            let [found, wanted] = [&mut endless, &mut white].map(|lit| seen(lit, effort, 1));

            let apart = farthest_apart(&found, &wanted);

            assert!(
                apart <= SLIGHTLY_APART,
                "{apart} apart by {effort:?} and way {way}"
            );
        }

        endless.heard_nothing();
    }
}

struct Worn {
    lit: Lit,
    parcel: ParcelId,
    material: MaterialId,
    pictures: Pictures,
}

impl Worn {
    fn on_a_floor(code: &CodeId, tint: Vec3) -> Self {
        let mut lit = Lit::of(&[]).seen_at(SIZE);

        let mut loader = lit.world.loader();

        let pictures = pictures(&mut loader);
        let material = loader
            .coded(
                &matt(1.0, 0.0),
                Works {
                    code,
                    values: &values_of(&pictures, tint, NO_GLOW),
                },
            )
            .expect("a material");
        let mesh = laid_in(&mut loader, &floor(0.0), material);
        let parcel = lit
            .world
            .take_in(loader.parcel().expect("a parcel"))
            .expect("what was loaded");

        lit.placings = [Placing {
            whose: 0,
            mesh,
            turned: Mat3::IDENTITY,
            at: DVec3::ZERO,
            pose: None,
            stillness: Stillness::Moves,
        }]
        .into_iter()
        .collect();

        Self {
            lit,
            parcel,
            material,
            pictures,
        }
    }

    fn recoded(&mut self, code: &CodeId, tint: Vec3) {
        self.lit
            .world
            .recodes(
                self.parcel,
                self.material,
                Works {
                    code,
                    values: &values_of(&self.pictures, tint, NO_GLOW),
                },
            )
            .expect("other values");
    }

    fn seen(&mut self) -> Vec<[f32; 4]> {
        seen(&mut self.lit, Effort::REFERENCE, FRAMES)
    }

    fn afresh(code: &CodeId, tint: Vec3) -> Vec<[f32; 4]> {
        let mut worn = Self::on_a_floor(code, tint);

        worn.lit
            .world
            .finishes_its_codes()
            .expect("code that joins");

        worn.seen()
    }
}

#[test]
fn values_are_set_anew_with_nothing_joined_and_other_code_once_it_is_ready() {
    if gpu_is_skipped() {
        return;
    }

    let [first, second] = [PLAIN, &PLAIN.replace("my.colour *", "my.colour.brg *")]
        .map(|text| CodeId::of(&code_of(text)));

    let mut worn = Worn::on_a_floor(&first, TINT);

    worn.lit
        .world
        .finishes_its_codes()
        .expect("code that joins");

    let before = worn.seen();

    worn.recoded(&first, OTHER_TINT);

    let after = worn.seen();

    assert!(farthest_apart(&after, &before) > 0.1);
    assert!(farthest_apart(&after, &Worn::afresh(&first, OTHER_TINT)) <= SLIGHTLY_APART);

    worn.lit.world.awaits_the_code(&second);

    while !worn.lit.world.follows_its_codes().expect("code that joins") {
        assert!(!worn.lit.world.shows_the_code(&second));
    }

    assert!(farthest_apart(&worn.seen(), &after) <= SLIGHTLY_APART);

    worn.recoded(&second, OTHER_TINT);

    let turned = worn.seen();

    assert!(farthest_apart(&turned, &after) > 0.1);
    assert!(farthest_apart(&turned, &Worn::afresh(&second, OTHER_TINT)) <= SLIGHTLY_APART);

    worn.lit.heard_nothing();
}

#[test]
fn a_few_words_of_a_material_are_set_anew_where_they_lie_and_the_rest_stay() {
    if gpu_is_skipped() {
        return;
    }

    let code = CodeId::of(&code_of(PLAIN));
    let words: Vec<(u32, u32)> = (0..).zip(OTHER_TINT.to_array().map(f32::to_bits)).collect();

    let mut worn = Worn::on_a_floor(&code, TINT);

    worn.lit
        .world
        .finishes_its_codes()
        .expect("code that joins");

    let reworded = |words| Reworded {
        by: worn.parcel,
        material: worn.material,
        words,
    };
    let [anew, past_its_rows] = [&words[..], &[(1 << 12, 0)]].map(reworded);

    let before = worn.seen();
    let expected = Worn::afresh(&code, OTHER_TINT);

    assert!(worn.lit.world.rewords(&[past_its_rows], true).is_err());
    assert!(farthest_apart(&worn.seen(), &before) <= SLIGHTLY_APART);

    for are_lit_otherwise in [false, true] {
        worn.recoded(&code, TINT);

        worn.lit
            .world
            .rewords(&[anew], are_lit_otherwise)
            .expect("words that are there");

        assert!(farthest_apart(&worn.seen(), &expected) <= SLIGHTLY_APART);
    }

    worn.lit.heard_nothing();
}
