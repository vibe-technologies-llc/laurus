use std::{
    f32::consts::{FRAC_PI_2, FRAC_PI_4},
    f64::consts::PI,
    iter::repeat_n,
};

use glam::{DVec3, Mat3, Vec3};
use laurus_core::Coding;
use laurus_platform::Size;
use laurus_render::{
    Coat, Effort, Finish, Grain, Lamp, Lit as Lighting, Loader, Material, PicturedSky, PicturedSun,
    Placing, Sky, Stillness, Texels, Textured, View, Weather,
};

use self::facets::{Facets, at_an_edge};
use crate::{
    gpu_is_skipped,
    lighting::{
        Chamber, Lit, NIGHT, NO_STOPS, Square, floor, held, loaded, matt, mean_nits, near, walked,
    },
    pictured::sky_of,
};

#[path = "../src/brushed/facets.rs"]
mod facets;

const NITS: f32 = 3.0;
const METRES_BETWEEN_SHEETS: f32 = 6.0;
const SETTLED: usize = 24;
const MOST_AN_EVEN_SKY_IS_OFF_BY_RASTER: f32 = 0.04;
const NARROW: f32 = 0.02;
const A_HAIR: f32 = 0.001_75;
const WELL_APART: Vec3 = Vec3::new(200.0, 0.0, 0.0);
const HEIGHTS: [f32; 3] = [1.0, 0.4, 0.1];
const HOW_FAR_THE_LIGHT_IS: f64 = 40.0;
const MOST_ANOTHER_PROGRAM_ROUNDS: f32 = 1e-6;
const REFLECTED_BY_A_COAT: f64 = 0.04;
const MEAN_SHARE_OF_AN_EDGE: f64 = 1.0 / 21.0;
const MOST_A_HIGHLIGHT_IS_OFF: f64 = 0.03;
const MOST_PROBES_ADD: f64 = 0.04;
const MOST_A_SKY_BY_RASTER_IS_OFF: f32 = 0.15;
const RASTERIZED: Effort = Effort {
    lit: Lighting::Rasterized,
    ..Effort::REFERENCE
};
const PLAYED_AND_RASTERIZED: Effort = Effort {
    lit: Lighting::Rasterized,
    ..Effort::LIVE
};

fn of(factor: f32) -> Textured<f32> {
    Textured {
        factor,
        texture: None,
    }
}

fn coat(strength: f32, roughness: f32) -> Option<Coat> {
    Some(Coat {
        strength: of(strength),
        roughness: of(roughness),
        ..Coat::default()
    })
}

fn grain(strength: f32, turned: f32) -> Option<Grain> {
    Some(Grain {
        strength: of(strength),
        turned,
        ..Grain::default()
    })
}

fn finished(reflects: f32, metalness: f32, roughness: f32) -> Material {
    Material {
        finish: Finish::MetalAndRoughness {
            metalness,
            roughness,
            texture: None,
        },
        ..matt(reflects, 0.0)
    }
}

fn brushed(roughness: f32, strength: f32, turned: f32) -> Material {
    Material {
        grain: grain(strength, turned),
        ..finished(1.0, 1.0, roughness)
    }
}

fn coated(under: Material, strength: f32, roughness: f32) -> Material {
    Material {
        coat: coat(strength, roughness),
        ..under
    }
}

fn coats() -> [Material; 6] {
    [
        coated(matt(1.0, 0.0), 1.0, 0.05),
        coated(matt(1.0, 0.0), 1.0, 0.6),
        coated(matt(1.0, 0.0), 0.5, 0.2),
        coated(finished(1.0, 1.0, 0.5), 1.0, 0.1),
        coated(finished(1.0, 1.0, 0.2), 1.0, 0.8),
        coated(brushed(0.4, 0.8, 0.0), 1.0, 0.1),
    ]
}

fn grains() -> [Material; 7] {
    [
        brushed(0.2, 0.5, 0.0),
        brushed(0.2, 1.0, FRAC_PI_4),
        brushed(0.35, 0.8, 0.0),
        brushed(0.35, 0.8, FRAC_PI_2),
        brushed(0.6, 1.0, 0.0),
        brushed(0.6, 1.0, FRAC_PI_2),
        Material {
            grain: grain(1.0, 0.0),
            ..finished(1.0, 0.0, 0.3)
        },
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

fn slanted(middle: Vec3, height: f32) -> View {
    let from = seen_from(height);

    View {
        vertical_field: NARROW,
        ..held(
            (middle + from).as_dvec3(),
            -from,
            Vec3::new(0.0, from.z, -from.y),
            NO_STOPS,
        )
    }
}

fn seen_from(height: f32) -> Vec3 {
    Vec3::new(0.0, height, (1.0 - height * height).sqrt())
}

struct Strays {
    settled: f32,
    played: f32,
}

impl Strays {
    fn in_an_even_glow(&self, materials: &[Material]) -> Vec<String> {
        let room = Chamber {
            half: 40.0,
            material: matt(0.0, NITS),
        };
        let mut lit = Lit::of(
            &room
                .squares()
                .into_iter()
                .chain(sheets(materials))
                .collect::<Vec<_>>(),
        );

        let strays = (0..materials.len())
            .flat_map(|sheet| HEIGHTS.map(|height| (sheet, height)))
            .flat_map(|(sheet, height)| {
                let view = slanted(middle_of(sheet, materials.len()), height);

                [
                    ("traced to the end", Effort::REFERENCE, 0.0, self.settled),
                    ("played still", Effort::LIVE, 0.0, self.played),
                    ("played walked", Effort::LIVE, 0.005, self.played),
                ]
                .map(|(how, effort, step, within)| {
                    let views = walked(view, DVec3::X * step, SETTLED as u32);

                    (
                        how,
                        mean_nits(&lit.filmed(&[], NIGHT, effort, views)),
                        within,
                    )
                })
                .into_iter()
                .filter(|(_, found, within)| !near(*found, NITS, *within))
                .map(|(how, found, _)| {
                    format!("sheet {sheet}, height {height}, {how}: {}", found / NITS)
                })
                .collect::<Vec<_>>()
            })
            .collect();

        lit.heard_nothing();

        strays
    }
}

fn strays_by_raster_from_an_even_sky(materials: &[Material]) -> Vec<String> {
    let mut lit = Lit::of(&sheets(materials).collect::<Vec<_>>());

    let sky = sky_of(&mut lit, |_| Vec3::ONE);

    let strays = (0..materials.len())
        .flat_map(|sheet| HEIGHTS.map(|height| (sheet, height)))
        .flat_map(|(sheet, height)| {
            let view = slanted(middle_of(sheet, materials.len()), height);

            [("still", RASTERIZED), ("played", PLAYED_AND_RASTERIZED)]
                .map(|(how, effort)| {
                    let views = repeat_n(view, SETTLED);

                    (how, mean_nits(&lit.filmed(&[], sky, effort, views)))
                })
                .into_iter()
                .filter(|(_, found)| !near(*found, NITS, MOST_AN_EVEN_SKY_IS_OFF_BY_RASTER))
                .map(|(how, found)| {
                    format!("sheet {sheet}, height {height}, {how}: {}", found / NITS)
                })
                .collect::<Vec<_>>()
        })
        .collect();

    lit.heard_nothing();

    strays
}

#[test]
fn a_coat_over_white_cannot_be_told_from_an_even_glow_however_rough_or_slanted() {
    if gpu_is_skipped() {
        return;
    }

    let strays = Strays {
        settled: 0.02,
        played: 0.055,
    }
    .in_an_even_glow(&coats());

    assert!(strays.is_empty(), "{}", strays.join("\n"));
}

#[test]
fn a_white_metal_with_a_grain_cannot_be_told_from_an_even_glow_however_it_is_turned() {
    if gpu_is_skipped() {
        return;
    }

    let strays = Strays {
        settled: 0.025,
        played: 0.045,
    }
    .in_an_even_glow(&grains());

    assert!(strays.is_empty(), "{}", strays.join("\n"));
}

#[test]
fn what_is_coated_or_has_a_grain_is_as_bright_by_raster_as_the_even_sky_it_lies_under() {
    if gpu_is_skipped() {
        return;
    }

    let every = [&coats()[..], &grains()[..]].concat();
    let strays = strays_by_raster_from_an_even_sky(&every);

    assert!(strays.is_empty(), "{}", strays.join("\n"));
}

struct Mirror {
    facets: Facets,
    reflects: f64,
    turned: f64,
    normal: DVec3,
}

impl Mirror {
    fn about(&self, way: DVec3) -> DVec3 {
        let level = DVec3::X - self.normal * self.normal.x;
        let first = level.normalize();
        let second = self.normal.cross(first);
        let (sine, cosine) = self.turned.sin_cos();

        let along = first * cosine + second * sine;

        DVec3::new(
            way.dot(along),
            way.dot(self.normal.cross(along)),
            way.dot(self.normal),
        )
    }

    fn once(&self, share: f64, of_an_edge: f64) -> f64 {
        self.reflects * (share - of_an_edge) + of_an_edge
    }

    fn brightened(&self, from: DVec3) -> f64 {
        let lost = self.facets.given(self.about(from)).lost;
        let leaves = (1.0 - lost).sqrt();
        let any = self.once(1.0, MEAN_SHARE_OF_AN_EDGE);

        1.0 + any * (lost / leaves) / (1.0 - any * (1.0 - leaves))
    }

    fn whole(&self, from: DVec3) -> f64 {
        let given = self.facets.given(self.about(from));

        self.once(1.0 - given.lost, given.of_an_edge) * self.brightened(from)
    }

    fn given_toward(&self, from: DVec3, toward: DVec3) -> f64 {
        let [seen, lit] = [from, toward].map(|way| self.about(way));

        let between = (seen + lit).normalize();

        if lit.z <= 0.0 {
            return 0.0;
        }

        self.once(1.0, at_an_edge(between.dot(lit)))
            * self.facets.spread(between)
            * self.facets.passes(seen, lit)
            / (4.0 * seen.z)
            * self.brightened(from)
    }
}

fn clear(roughness: f64, normal: DVec3) -> Mirror {
    Mirror {
        facets: Facets::with_a_grain(roughness, 0.0),
        reflects: REFLECTED_BY_A_COAT,
        turned: 0.0,
        normal,
    }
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

const LEANS: [DVec3; 4] = [
    DVec3::new(0.0, 1.0, 0.0),
    DVec3::new(0.25, 1.0, 0.0),
    DVec3::new(0.0, 1.0, 0.12),
    DVec3::new(-0.4, 1.0, -0.1),
];

fn beside_white(material: Material) -> [Square; 2] {
    [
        sheet(Vec3::ZERO, material),
        sheet(WELL_APART, matt(1.0, 0.0)),
    ]
}

struct Highlights<'a> {
    wanted: &'a dyn Fn(DVec3, DVec3) -> f64,
}

impl Highlights<'_> {
    fn strays(&self, lit: &mut Lit) -> Vec<String> {
        let unlit = sky_of(lit, |_| Vec3::ZERO);

        let strays = LEANS
            .into_iter()
            .flat_map(|lean| [0.9, 0.5].map(|height| (lean.normalize(), height)))
            .filter_map(|(lean, height)| {
                let from = seen_from(height).as_dvec3();
                let light = lean * (2.0 * lean.dot(from)) - from;

                (light.y > 0.05).then_some((from, light, height))
            })
            .flat_map(|(from, light, height)| {
                let wanted = (self.wanted)(from, light) * PI / light.y;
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

                [Effort::REFERENCE, Effort::LIVE, RASTERIZED]
                    .into_iter()
                    .flat_map(|effort| [(effort, true), (effort, false)])
                    .filter_map(|(effort, is_by_the_sun)| {
                        let [polished, white] = [Vec3::ZERO, WELL_APART].map(|middle| {
                            let lamp = lamp_toward(middle, light);
                            let (lamps, sky) = if is_by_the_sun {
                                (&[][..], sunlit)
                            } else {
                                (&[lamp][..], NIGHT)
                            };

                            let views = repeat_n(slanted(middle, height), SETTLED);

                            mean_nits(&lit.filmed(lamps, sky, effort, views)).y
                        });

                        let found = f64::from(polished / white);
                        let off = wanted * MOST_A_HIGHLIGHT_IS_OFF
                            + if effort == RASTERIZED {
                                MOST_PROBES_ADD
                            } else {
                                0.0
                            };

                        let is_near = (found - wanted).abs() <= off;

                        (!is_near).then(|| {
                            format!(
                                "light {light}, height {height}, sun {is_by_the_sun}, \
                                 {effort:?}: {found} against {wanted}"
                            )
                        })
                    })
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();

        lit.heard_nothing();

        strays
    }
}

#[test]
fn a_highlight_drawn_out_along_a_grain_is_as_bright_as_worked_out() {
    if gpu_is_skipped() {
        return;
    }

    let strays = [
        (0.35_f32, 0.6_f32, 0.0_f32),
        (0.35, 0.6, FRAC_PI_4),
        (0.5, 1.0, FRAC_PI_2),
    ]
    .into_iter()
    .flat_map(|(roughness, strength, turned)| {
        let brushed = brushed(roughness, strength, turned);
        let mirror = Mirror {
            facets: Facets::with_a_grain(f64::from(roughness), f64::from(strength)),
            reflects: 1.0,
            turned: f64::from(turned),
            normal: DVec3::Y,
        };

        let mut lit = Lit::of(&beside_white(brushed));

        Highlights {
            wanted: &|from, toward| mirror.given_toward(from, toward),
        }
        .strays(&mut lit)
    })
    .collect::<Vec<_>>();

    assert!(strays.is_empty(), "{}", strays.join("\n"));
}

#[test]
fn a_grain_turned_by_a_hair_turns_its_highlight_by_a_hair() {
    if gpu_is_skipped() {
        return;
    }

    let turned = |hairs: usize| FRAC_PI_4 + A_HAIR * hairs as f32;
    let bare = |hairs| brushed(0.24, 0.8, turned(hairs));

    for is_coated in [false, true] {
        let shown = [0, 1, 2, 3, 4, 5, 6].map(|hairs| {
            let material = if is_coated {
                coated(bare(hairs), 0.5, 0.1)
            } else {
                bare(hairs)
            };

            lit_by_a_lamp(&mut Lit::of(&[sheet(Vec3::ZERO, material)])).y
        });

        let turns = shown
            .windows(2)
            .map(|pair| pair[1] - pair[0])
            .collect::<Vec<_>>();
        let mean = turns.iter().sum::<f32>() / turns.len() as f32;

        assert!(mean.abs() > 1e-3 * shown[0], "{shown:?}");
        assert!(
            turns.iter().all(|turn| (0.5..1.5).contains(&(turn / mean))),
            "{shown:?}"
        );
    }
}

#[test]
fn a_highlight_on_a_coat_is_as_bright_as_worked_out_and_is_taken_from_what_lies_beneath() {
    if gpu_is_skipped() {
        return;
    }

    let strays = [(1.0_f32, 0.35_f32), (0.6, 0.5)]
        .into_iter()
        .flat_map(|(strength, roughness)| {
            let paint = coated(matt(0.3, 0.0), strength, roughness);
            let coat = clear(f64::from(roughness), DVec3::Y);
            let strength = f64::from(strength);

            let mut lit = Lit::of(&beside_white(paint));

            Highlights {
                wanted: &|from, toward| {
                    coat.given_toward(from, toward) * strength
                        + (1.0 - coat.whole(from) * strength) * 0.3 * toward.y / PI
                },
            }
            .strays(&mut lit)
        })
        .collect::<Vec<_>>();

    assert!(strays.is_empty(), "{}", strays.join("\n"));
}

#[test]
fn a_coat_with_a_relief_of_its_own_mirrors_by_it_and_leaves_what_lies_beneath_level() {
    if gpu_is_skipped() {
        return;
    }

    let leaning = |loader: &mut Loader| {
        loader
            .texture(&Texels {
                coding: Coding::FourBytes,
                size: Size {
                    width: 1,
                    height: 1,
                },
                levels: &[vec![153_u8, 128, 255, 255]],
            })
            .expect("a texture")
    };
    let slope = DVec3::new(153.0 / 127.5 - 1.0, 128.0 / 127.5 - 1.0, 0.0);
    let normal = DVec3::new(slope.x, (1.0 - slope.length_squared()).sqrt(), -slope.y);

    let coat = clear(0.35, normal);

    let mut lit = Lit::with(|loader| {
        let paint = Material {
            coat: Some(Coat {
                strength: of(1.0),
                roughness: of(0.35),
                relief: Textured {
                    factor: 1.0,
                    texture: Some(leaning(loader)),
                },
                ..Coat::default()
            }),
            ..matt(0.3, 0.0)
        };

        beside_white(paint)
            .into_iter()
            .map(|square| (loaded(loader, &square), square.centre))
            .collect()
    });

    let strays = Highlights {
        wanted: &|from, toward| {
            coat.given_toward(from, toward) + (1.0 - coat.whole(from)) * 0.3 * toward.y / PI
        },
    }
    .strays(&mut lit);

    assert!(strays.is_empty(), "{}", strays.join("\n"));
}

#[test]
fn what_is_coated_or_brushed_mirrors_a_sky_by_raster_much_as_it_does_traced() {
    if gpu_is_skipped() {
        return;
    }

    let materials = [
        coated(matt(0.2, 0.0), 1.0, 0.05),
        coated(finished(0.6, 1.0, 0.6), 1.0, 0.05),
        coated(matt(0.2, 0.0), 1.0, 0.5),
        brushed(0.3, 0.7, 0.0),
        brushed(0.3, 0.7, FRAC_PI_2),
        brushed(0.2, 0.4, 0.0),
    ];
    let mut lit = Lit::of(&sheets(&materials).collect::<Vec<_>>());

    let sky = sky_of(&mut lit, |toward| {
        Vec3::splat(0.2 + 0.8 * toward.x * toward.x + 0.6 * (1.0 - toward.z))
    });

    let strays = (0..materials.len())
        .flat_map(|sheet| [0.9, 0.5, 0.25].map(|height| (sheet, height)))
        .filter_map(|(sheet, height)| {
            let view = slanted(middle_of(sheet, materials.len()), height);
            let [traced, rasterized] = [Effort::REFERENCE, RASTERIZED].map(|effort| {
                mean_nits(&lit.filmed(&[], sky, effort, repeat_n(view, SETTLED * 2))).y
            });

            let apart = rasterized / traced - 1.0;

            (apart.abs() > MOST_A_SKY_BY_RASTER_IS_OFF).then(|| {
                format!("sheet {sheet}, height {height}: {rasterized} against {traced}, {apart}")
            })
        })
        .collect::<Vec<_>>();

    assert!(strays.is_empty(), "{}", strays.join("\n"));

    lit.heard_nothing();
}

#[test]
fn what_is_coated_or_brushed_is_in_a_mirror_as_it_is_seen_straight() {
    if gpu_is_skipped() {
        return;
    }

    let height = 0.4_f32;
    let away = 4.0;
    let from = seen_from(height);

    let mirror_at = from * (away * 0.5);

    let mirror = Square {
        centre: mirror_at,
        right: Vec3::NEG_X * 0.2,
        up: Vec3::Y * 0.2,
        material: finished(1.0, 1.0, 0.0),
    };
    let lean = DVec3::new(0.2, 1.0, 0.05).normalize();
    let seen = from.as_dvec3();

    let lamp = Lamp {
        candela: Vec3::splat(3_000.0),
        ..lamp_toward(Vec3::ZERO, lean * (2.0 * lean.dot(seen)) - seen)
    };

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

    let lit_by_the_lamp = |squares: &[Square], view, effort| {
        let mut lit = Lit::of(squares);

        let light = mean_nits(&lit.filmed(&[lamp], NIGHT, effort, repeat_n(view, SETTLED)));

        lit.heard_nothing();

        light
    };

    let bare = [matt(0.05, 0.0), finished(1.0, 1.0, 0.3)];
    let polished = [
        coated(bare[0], 1.0, 0.45),
        Material {
            grain: grain(0.7, 0.0),
            ..bare[1]
        },
    ];

    for effort in [Effort::REFERENCE, Effort::LIVE] {
        for (bare, polished) in bare.into_iter().zip(polished) {
            let square = sheet(Vec3::ZERO, polished);

            let straight_at = lit_by_the_lamp(&[square], straight, effort);
            let mirrored = lit_by_the_lamp(&[square, mirror], by_the_mirror, effort);
            let without = lit_by_the_lamp(&[sheet(Vec3::ZERO, bare)], straight, effort);

            let apart = (straight_at - mirrored).abs().max_element();

            assert!(
                apart <= straight_at.max_element() * 0.02,
                "{mirrored} in a mirror against {straight_at}, {effort:?}"
            );
            assert!(
                straight_at.y > without.y * 1.5,
                "{straight_at} is no more than {without} without a polish"
            );
        }
    }
}

#[test]
fn what_is_not_polished_is_the_same_to_the_bit_and_to_a_rounding_where_another_is() {
    if gpu_is_skipped() {
        return;
    }

    let far_below = Vec3::NEG_Y * 200.0;
    let seen_with = |below: Material, polish: (Option<Coat>, Option<Grain>), effort: Effort| {
        let with_it = |material: Material| Material {
            coat: polish.0,
            grain: polish.1,
            ..material
        };

        let floor = Square {
            material: with_it(matt(0.6, 0.0)),
            ..floor(0.6)
        };
        let painted = Square {
            centre: Vec3::new(0.1, 0.4, 0.0),
            right: Vec3::X * 0.3,
            up: Vec3::new(0.0, 0.3, -0.3),
            material: with_it(finished(1.0, 0.0, 0.3)),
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
        let bare = matt(1.0, 0.0);

        let without = seen_with(bare, (None, None), effort);
        let of_no_strength = seen_with(bare, (coat(0.0, 0.1), grain(0.0, 0.3)), effort);
        let beside_one = seen_with(
            coated(brushed(0.3, 0.8, 0.0), 1.0, 0.1),
            (None, None),
            effort,
        );

        let off = without
            .iter()
            .flatten()
            .zip(beside_one.iter().flatten())
            .map(|(without, beside)| (without - beside).abs() / without.max(NITS * 1e-3))
            .fold(0.0, f32::max);

        assert!(
            to_the_bit(&without) == to_the_bit(&of_no_strength),
            "by {effort:?}"
        );
        assert!(off < MOST_ANOTHER_PROGRAM_ROUNDS, "{off} by {effort:?}");
    }
}

#[test]
fn snow_hides_a_coat_and_a_grain_and_what_is_wet_keeps_its_coat_and_loses_its_grain() {
    if gpu_is_skipped() {
        return;
    }

    let bare = finished(0.4, 1.0, 0.45);
    let lean = DVec3::new(0.3, 1.0, 0.0).normalize();
    let from = seen_from(0.6).as_dvec3();

    let lamp = lamp_toward(Vec3::ZERO, lean * (2.0 * lean.dot(from)) - from);

    let under = |weather: Weather, material: Material, effort: Effort| {
        let mut lit = Lit::of(&[sheet(Vec3::ZERO, material)]);

        lit.weather = Some(weather);

        let views = repeat_n(slanted(Vec3::ZERO, 0.6), SETTLED);
        let light = mean_nits(&lit.filmed(&[lamp], NIGHT, effort, views)).y;

        lit.heard_nothing();

        light
    };
    let snowed = Weather {
        lies: 0.5,
        ..Weather::default()
    };
    let soaked = Weather {
        wet: 1.0,
        ..Weather::default()
    };

    for effort in [Effort::REFERENCE, RASTERIZED] {
        let [dry, wet, white] = [Weather::default(), soaked, snowed].map(|weather| {
            [
                bare,
                coated(bare, 1.0, 0.5),
                Material {
                    grain: grain(0.8, 0.0),
                    ..bare
                },
            ]
            .map(|material| under(weather, material, effort))
        });
        let more = |[bare, coated, brushed]: [f32; 3]| [coated / bare, brushed / bare];

        let [by_a_coat, by_a_grain] = more(dry);

        assert!(by_a_coat > 1.02 && by_a_grain > 1.5, "{dry:?} {effort:?}");

        let [by_a_coat, by_a_grain] = more(wet);

        assert!(
            (by_a_coat - 1.0).abs() > 0.02 && (by_a_grain - 1.0).abs() < 0.01,
            "{wet:?} {effort:?}"
        );

        for by_it in more(white) {
            assert!((by_it - 1.0).abs() < 0.01, "{white:?} {effort:?}");
        }
    }
}

fn lit_by_a_lamp(lit: &mut Lit) -> Vec3 {
    let lean = DVec3::new(0.2, 1.0, 0.05).normalize();
    let from = seen_from(0.5).as_dvec3();

    let lamp = lamp_toward(Vec3::ZERO, lean * (2.0 * lean.dot(from)) - from);

    lit.nits(&[lamp], NIGHT, slanted(Vec3::ZERO, 0.5), 1)
}

#[test]
fn a_coat_and_a_grain_are_put_on_and_taken_off_with_the_materials_that_say_them() {
    if gpu_is_skipped() {
        return;
    }

    let plain = finished(0.5, 1.0, 0.4);
    let every = [
        plain,
        coated(plain, 1.0, 0.5),
        Material {
            grain: grain(0.8, 0.0),
            ..plain
        },
    ];

    let wanted = every.map(|material| lit_by_a_lamp(&mut Lit::of(&[sheet(Vec3::ZERO, material)])));

    assert_ne!(wanted[0], wanted[1]);
    assert_ne!(wanted[0], wanted[2]);

    let mut lit = Lit::of(&[]);

    let mut loader = lit.world.loader();

    let own = loaded(&mut loader, &sheet(Vec3::ZERO, plain));
    let parcel = loader.parcel().expect("a parcel");
    let parcel = lit.world.take_in(parcel).expect("it is taken in");

    lit.placings = [Placing {
        whose: 0,
        mesh: own,
        turned: Mat3::IDENTITY,
        at: DVec3::ZERO,
        pose: None,
        stillness: Stillness::Moves,
    }]
    .into_iter()
    .collect();

    let redressed = [0, 1, 2, 0, 2, 1, 0].map(|worn| {
        lit.world
            .redress(parcel, &[every[worn]])
            .expect("it is redressed");

        (worn, lit_by_a_lamp(&mut lit))
    });

    for (worn, found) in redressed {
        assert_eq!(found, wanted[worn]);
    }

    lit.world.let_go(parcel);
    lit.heard_nothing();
}
