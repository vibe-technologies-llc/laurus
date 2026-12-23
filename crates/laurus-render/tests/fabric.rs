use std::{f64::consts::PI, iter::repeat_n};

use glam::{DVec3, Mat3, Vec3};
use laurus_render::{
    Effort, Exposure, Finish, Lamp, Lit as Lighting, Material, PicturedSky, PicturedSun, Placing,
    Placings, Sheen, Sky, Stillness, Textured, View,
};

use self::lobe::{KEPT, Seen};
use crate::{
    gpu_is_skipped,
    lighting::{
        Chamber, Lit, NIGHT, NO_STOPS, Square, floor, held, loaded, matt, mean_nits, near, walked,
    },
    pictured::sky_of,
};

#[path = "../src/sheen/fit.rs"]
mod fit;
#[path = "../src/sheen/lobe.rs"]
mod lobe;

const NITS: f32 = 3.0;
const METRES_BETWEEN_SHEETS: f32 = 6.0;
const SETTLED: usize = 24;
const NARROW: f32 = 0.02;
const HEIGHTS: [f32; 3] = [1.0, 0.4, 0.1];
const MOST_A_CLOTH_IS_OFF_AS_PLAYED: f32 = 0.015;
const MOST_SMOOTH_PAINT_IS_OFF_AS_PLAYED: f32 = 0.045;
const MOST_ANOTHER_PROGRAM_ROUNDS: f32 = 1e-6;
const HOW_FAR_THE_LIGHT_IS: f64 = 40.0;
const ROUGHNESSES: [f32; 4] = [0.3, 0.5, 0.75, 1.0];
const RASTERIZED: Effort = Effort {
    lit: Lighting::Rasterized,
    ..Effort::REFERENCE
};
const PLAYED_AND_RASTERIZED: Effort = Effort {
    lit: Lighting::Rasterized,
    ..Effort::LIVE
};

fn sheen(colour: Vec3, roughness: f32) -> Option<Sheen> {
    Some(Sheen {
        colour: Textured {
            factor: colour,
            texture: None,
        },
        roughness: Textured {
            factor: roughness,
            texture: None,
        },
        ..Sheen::default()
    })
}

fn cloth(reflects: f32, roughness: f32) -> Material {
    Material {
        sheen: sheen(Vec3::ONE, roughness),
        ..matt(reflects, 0.0)
    }
}

fn paint(roughness: f32) -> Material {
    Material {
        finish: Finish::MetalAndRoughness {
            metalness: 0.0,
            roughness,
            texture: None,
        },
        ..cloth(1.0, 0.5)
    }
}

fn cloths_and_paints() -> [(Material, f32); 6] {
    let [a, b, c, d] =
        ROUGHNESSES.map(|roughness| (cloth(1.0, roughness), MOST_A_CLOTH_IS_OFF_AS_PLAYED));

    [
        a,
        b,
        c,
        d,
        (paint(0.2), MOST_SMOOTH_PAINT_IS_OFF_AS_PLAYED),
        (paint(0.75), MOST_A_CLOTH_IS_OFF_AS_PLAYED),
    ]
}

fn sheet(centre: Vec3, material: Material) -> Square {
    Square {
        centre,
        right: Vec3::X * (METRES_BETWEEN_SHEETS * 0.4),
        up: Vec3::NEG_Z * (METRES_BETWEEN_SHEETS * 0.4),
        material,
    }
}

fn middle_of(sheet: usize, sheets: usize) -> Vec3 {
    Vec3::X * ((sheet as f32 - (sheets - 1) as f32 * 0.5) * METRES_BETWEEN_SHEETS)
}

fn sheets(materials: &[Material]) -> impl Iterator<Item = Square> {
    materials
        .iter()
        .enumerate()
        .map(|(one, material)| sheet(middle_of(one, materials.len()), *material))
}

fn in_an_even_glow(materials: &[Material]) -> Lit {
    let room = Chamber {
        half: 40.0,
        material: matt(0.0, NITS),
    };

    Lit::of(
        &room
            .squares()
            .into_iter()
            .chain(sheets(materials))
            .collect::<Vec<_>>(),
    )
}

fn slanted(middle: Vec3, height: f32, exposure: Exposure) -> View {
    let from = Vec3::new(0.0, height, (1.0 - height * height).sqrt());

    View {
        vertical_field: NARROW,
        ..held(
            (middle + from).as_dvec3(),
            -from,
            Vec3::new(0.0, from.z, -from.y),
            exposure,
        )
    }
}

#[test]
fn a_white_sheen_over_white_cannot_be_told_from_an_even_glow_however_rough_or_slanted() {
    if gpu_is_skipped() {
        return;
    }

    let every = cloths_and_paints();
    let materials = every.map(|(material, _)| material);
    let mut lit = in_an_even_glow(&materials);

    let strays = every
        .into_iter()
        .enumerate()
        .flat_map(|sheet| HEIGHTS.map(|height| (sheet, height)))
        .flat_map(|((sheet, (_, within)), height)| {
            let view = slanted(middle_of(sheet, materials.len()), height, NO_STOPS);

            [
                ("traced to the end", Effort::REFERENCE, 0.0, 0.005),
                ("played still", Effort::LIVE, 0.0, within),
                ("played walked", Effort::LIVE, 0.005, within),
            ]
            .map(|(how, effort, step, within)| {
                let views = walked(view, DVec3::X * step, SETTLED as u32);
                let found = mean_nits(&lit.filmed(&[], NIGHT, effort, views));

                (how, found, within)
            })
            .into_iter()
            .filter(|(_, found, within)| !near(*found, NITS, *within))
            .map(|(how, found, _)| {
                format!("sheet {sheet}, height {height}, {how}: {}", found / NITS)
            })
            .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();

    assert!(strays.is_empty(), "{}", strays.join("\n"));

    lit.heard_nothing();
}

#[test]
fn a_white_sheen_over_white_is_as_bright_by_raster_as_the_even_sky_it_lies_under() {
    if gpu_is_skipped() {
        return;
    }

    let materials = cloths_and_paints().map(|(material, _)| material);
    let mut lit = Lit::of(&sheets(&materials).collect::<Vec<_>>());

    let sky = sky_of(&mut lit, |_| Vec3::ONE);

    let strays = (0..materials.len())
        .flat_map(|sheet| HEIGHTS.map(|height| (sheet, height)))
        .flat_map(|(sheet, height)| {
            let view = slanted(middle_of(sheet, materials.len()), height, NO_STOPS);

            [
                ("still", RASTERIZED),
                ("played", PLAYED_AND_RASTERIZED),
                ("traced", Effort::REFERENCE),
            ]
            .map(|(how, effort)| {
                let views = repeat_n(view, SETTLED);

                (how, mean_nits(&lit.filmed(&[], sky, effort, views)))
            })
            .into_iter()
            .filter(|(_, found)| !near(*found, NITS, 0.005))
            .map(|(how, found)| format!("sheet {sheet}, height {height}, {how}: {}", found / NITS))
            .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();

    assert!(strays.is_empty(), "{}", strays.join("\n"));

    lit.heard_nothing();
}

fn lamp_toward(lit: Vec3, light: DVec3) -> Lamp {
    Lamp {
        at: lit.as_dvec3() + light * HOW_FAR_THE_LIGHT_IS,
        toward: Vec3::NEG_Y,
        candela: Vec3::splat(60_000.0),
        radius: 0.01,
        cone: None,
        pattern: None,
    }
}

fn given_toward(height: f32, roughness: f32, light: DVec3) -> f64 {
    let seen = Seen {
        roughness: f64::from(roughness),
        cosine: f64::from(height),
    };
    let lobe = KEPT.lobe(seen);
    let toward = DVec3::new(light.z, light.x, light.y);

    lobe.given * lobe.density(toward)
}

#[test]
fn a_sheen_in_the_sun_and_under_a_lamp_is_as_bright_as_worked_out() {
    if gpu_is_skipped() {
        return;
    }

    let roughness = 0.6;
    let white = matt(1.0, 0.0);

    let mut lit = Lit::of(&sheets(&[cloth(0.0, roughness), white]).collect::<Vec<_>>());

    let unlit = sky_of(&mut lit, |_| Vec3::ZERO);
    let lights = [
        DVec3::new(0.0, 1.0, 0.0),
        DVec3::new(0.0, 0.3, 1.0),
        DVec3::new(0.0, 0.3, -1.0),
        DVec3::new(1.0, 0.5, 0.2),
    ]
    .map(DVec3::normalize);

    let strays = lights
        .into_iter()
        .flat_map(|light| [0.9, 0.3].map(|height| (light, height)))
        .flat_map(|(light, height)| {
            let wanted = given_toward(height, roughness, light) * PI / light.y;
            let sunlit = Sky {
                picture: unlit.picture.map(|shown| PicturedSky {
                    sun: Some(PicturedSun {
                        toward: light.as_vec3(),
                        lux: Vec3::splat(40.0),
                        angle_across: 0.001,
                    }),
                    ..shown
                }),
                ..unlit
            };
            let lit = &mut lit;

            [Effort::REFERENCE, Effort::LIVE, RASTERIZED]
                .into_iter()
                .flat_map(move |effort| [(effort, true), (effort, false)])
                .filter_map(|(effort, is_by_the_sun)| {
                    let [cloth, white] = [0, 1].map(|sheet| {
                        let middle = middle_of(sheet, 2);
                        let lamp = lamp_toward(middle, light);
                        let (lamps, sky) = if is_by_the_sun {
                            (&[][..], sunlit)
                        } else {
                            (&[lamp][..], NIGHT)
                        };

                        let views = repeat_n(slanted(middle, height, NO_STOPS), SETTLED);

                        mean_nits(&lit.filmed(lamps, sky, effort, views)).y
                    });

                    let found = f64::from(cloth / white);
                    let is_near = (found - wanted).abs() <= wanted * 0.03;

                    (!is_near).then(|| {
                        format!(
                            "light {light}, height {height}, sun {is_by_the_sun}, {effort:?}: \
                             {found} against {wanted}"
                        )
                    })
                })
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();

    assert!(strays.is_empty(), "{}", strays.join("\n"));

    lit.heard_nothing();
}

#[test]
fn a_sheen_seen_in_a_mirror_is_the_one_seen_straight() {
    if gpu_is_skipped() {
        return;
    }

    let height = 0.3_f32;
    let away = 4.0;
    let from = Vec3::new(0.0, height, (1.0 - height * height).sqrt());

    let mirror_at = from * (away * 0.5);

    let mirror = Square {
        centre: mirror_at,
        right: Vec3::NEG_X * 0.2,
        up: Vec3::Y * 0.2,
        material: Material {
            finish: Finish::MetalAndRoughness {
                metalness: 1.0,
                roughness: 0.0,
                texture: None,
            },
            ..matt(1.0, 0.0)
        },
    };
    let lamp = lamp_toward(Vec3::ZERO, DVec3::new(1.0, 0.6, -0.4).normalize());

    let straight = View {
        vertical_field: NARROW,
        ..held(
            (from * away).as_dvec3(),
            -from,
            Vec3::new(0.0, from.z, -from.y),
            NO_STOPS,
        )
    };
    let toward_the_mirror = Vec3::new(0.0, -from.y, from.z);

    let by_the_mirror = View {
        position: (mirror_at - toward_the_mirror * (away * 0.5)).as_dvec3(),
        toward: toward_the_mirror,
        up: Vec3::new(0.0, from.z, from.y),
        ..straight
    };

    let blue = Vec3::new(0.2, 0.4, 0.9);
    let velvet = Material {
        sheen: sheen(blue, 0.4),
        ..matt(0.05, 0.0)
    };
    let seen = |squares: &[Square], view, effort| {
        let mut lit = Lit::of(squares);

        let light = mean_nits(&lit.filmed(&[lamp], NIGHT, effort, repeat_n(view, SETTLED)));

        lit.heard_nothing();

        light
    };

    for effort in [Effort::REFERENCE, Effort::LIVE] {
        let cloth = sheet(Vec3::ZERO, velvet);
        let bare = sheet(Vec3::ZERO, matt(0.05, 0.0));

        let straight = [cloth, bare].map(|square| seen(&[square], straight, effort));
        let mirrored = [cloth, bare].map(|square| seen(&[square, mirror], by_the_mirror, effort));

        for (straight, mirrored) in straight.into_iter().zip(mirrored) {
            let apart = (straight - mirrored).abs().max_element();

            assert!(
                apart <= straight.max_element() * 0.02,
                "{mirrored} in a mirror against {straight}, {effort:?}"
            );
        }

        let [cloth, bare] = straight;

        assert!(
            cloth.z > bare.z * 1.5,
            "{cloth} is no more than {bare} without a sheen"
        );
    }
}

#[test]
fn what_has_no_sheen_is_the_same_to_the_bit_and_to_a_rounding_where_another_has_one() {
    if gpu_is_skipped() {
        return;
    }

    let far_below = Vec3::NEG_Y * 200.0;
    let seen_with = |below: Material, before: Option<Sheen>, effort: Effort| {
        let before = |material: Material| Material {
            sheen: before,
            ..material
        };

        let floor = Square {
            material: before(matt(0.6, 0.0)),
            ..floor(0.6)
        };
        let painted = Square {
            centre: Vec3::new(0.1, 0.4, 0.0),
            right: Vec3::X * 0.3,
            up: Vec3::new(0.0, 0.3, -0.3),
            material: before(Material {
                sheen: None,
                ..paint(0.3)
            }),
        };

        let mut lit = Lit::of(&[floor, painted, sheet(far_below, below)]);
        let lamp = lamp_toward(Vec3::ZERO, DVec3::new(0.3, 0.8, 0.5).normalize());
        let view = View {
            vertical_field: 0.8,
            ..held(
                DVec3::new(0.0, 1.0, 2.0),
                Vec3::new(0.0, -0.4, -1.0),
                Vec3::Y,
                NO_STOPS,
            )
        };

        let light = lit.filmed(&[lamp], NIGHT, effort, repeat_n(view, SETTLED));

        lit.heard_nothing();

        light
    };
    let to_the_bit = |light: &[[f32; 4]]| {
        light
            .iter()
            .map(|pixel| pixel.map(f32::to_bits))
            .collect::<Vec<_>>()
    };

    for effort in [
        Effort::REFERENCE,
        Effort::LIVE,
        RASTERIZED,
        PLAYED_AND_RASTERIZED,
    ] {
        let without = seen_with(matt(1.0, 0.0), None, effort);
        let of_one_that_is_black = seen_with(matt(1.0, 0.0), sheen(Vec3::ZERO, 0.5), effort);
        let beside_a_cloth = seen_with(cloth(1.0, 0.5), None, effort);

        let off = without
            .iter()
            .flatten()
            .zip(beside_a_cloth.iter().flatten())
            .map(|(without, beside)| (without - beside).abs() / without.max(NITS * 1e-3))
            .fold(0.0, f32::max);

        assert!(
            to_the_bit(&without) == to_the_bit(&of_one_that_is_black),
            "by {effort:?}"
        );
        assert!(off < MOST_ANOTHER_PROGRAM_ROUNDS, "{off} by {effort:?}");
    }
}

fn lit_by_a_lamp(lit: &mut Lit) -> Vec3 {
    let lamp = lamp_toward(Vec3::ZERO, DVec3::new(0.0, 0.4, -1.0).normalize());

    lit.nits(&[lamp], NIGHT, slanted(Vec3::ZERO, 0.3, NO_STOPS), 1)
}

#[test]
fn a_sheen_is_put_on_and_taken_off_with_the_materials_that_say_it() {
    if gpu_is_skipped() {
        return;
    }

    let [plain, soft, softer] = [
        matt(0.1, 0.0),
        Material {
            sheen: sheen(Vec3::splat(0.5), 0.5),
            ..matt(0.1, 0.0)
        },
        cloth(0.1, 0.8),
    ];

    let wanted = [plain, soft, softer]
        .map(|material| lit_by_a_lamp(&mut Lit::of(&[sheet(Vec3::ZERO, material)])));

    let mut lit = Lit::of(&[]);

    let mut loader = lit.world.loader();

    let own = loaded(&mut loader, &sheet(Vec3::ZERO, plain));
    let parcel = loader.parcel().expect("a parcel");
    let parcel = lit.world.take_in(parcel).expect("it is taken in");
    let stood = |mesh| -> Placings {
        [Placing {
            whose: 0,
            mesh,
            turned: Mat3::IDENTITY,
            at: DVec3::ZERO,
            pose: None,
            stillness: Stillness::Moves,
        }]
        .into_iter()
        .collect()
    };

    lit.placings = stood(own);

    let redressed = [plain, soft, softer, plain, softer, plain].map(|material| {
        lit.world
            .redress(parcel, &[material])
            .expect("it is redressed");

        lit_by_a_lamp(&mut lit)
    });

    assert_eq!(redressed, [0, 1, 2, 0, 2, 0].map(|worn| wanted[worn]));

    let fitted = lit.world.puts_on(parcel, &[(0, soft)]).expect("an outfit");
    let worn = fitted.instead[&own];

    let put_on = [soft, plain, softer].map(|material| {
        lit.world
            .alters(fitted.id, &[(0, material)])
            .expect("it is altered");

        lit.placings = stood(worn);

        let altered = lit_by_a_lamp(&mut lit);

        lit.placings = stood(own);

        [altered, lit_by_a_lamp(&mut lit)]
    });

    assert_eq!(put_on, [1, 0, 2].map(|of_it| [wanted[of_it], wanted[0]]));

    lit.world.takes_off(fitted.id);
    lit.world.let_go(parcel);
    lit.heard_nothing();
}
