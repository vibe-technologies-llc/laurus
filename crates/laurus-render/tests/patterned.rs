use std::{
    f32::consts::{FRAC_1_SQRT_2, FRAC_PI_4, PI, TAU},
    iter::{repeat_n, successors},
};

use glam::{DVec3, Vec3};
use laurus_core::Coding;
use laurus_platform::Size;
use laurus_render::{
    ColoursIn, Cone, Effort, Error, Exposure, Lamp, LampProfile, ParcelId, Pattern, Texels,
    TextureId, ThrownPicture, Throws, View, World,
};

use crate::{
    gpu_is_skipped,
    lighting::{Lit, NIGHT, floor, mean_nits},
    probed::compared_in,
    rasterized::{LIVE_AND_RASTERIZED, PICTURE_OF_LAMPS, RASTERIZED, SUN_ALONE, at_night, wall},
    shafted::{AS_TRACED, DUSTY, aside, roof},
};

const HIGH: f64 = 4.0;
const CANDELA: f32 = 1000.0;
const REFLECTS: f32 = 0.5;
const FRAMES: usize = 16;
const PIXELS_ABOUT: i32 = 1;
const SHARE_THE_LIGHT_MAY_DIFFER_BY: f32 = 0.03;
const SHARE_A_FINE_PATTERN_MAY_SHIMMER_BY: f32 = 0.04;
const ACROSS_THE_BARS: u32 = 1024;
const LAMPS_A_SIDE: i32 = 12;

type Pixel = [u8; 4];

const WHITE: Pixel = [255; 4];
const BLACK: Pixel = [0, 0, 0, 255];
const RED: Pixel = [255, 0, 0, 255];
const HALF: Pixel = [128, 128, 128, 255];
const HALF_CLEAR: Pixel = [255, 255, 255, 128];

struct Plain<'a> {
    width: u32,
    pixels: &'a [Pixel],
}

fn from_the_ceiling() -> View {
    View {
        exposure: Exposure::Held { stops: 0.0 },
        ..at_night()
    }
}

fn above() -> Lamp {
    Lamp {
        at: DVec3::new(0.0, HIGH, 0.0),
        toward: Vec3::NEG_Y,
        candela: Vec3::splat(CANDELA),
        radius: 0.02,
        cone: Some(Cone {
            inner: FRAC_PI_4 * 0.98,
            outer: FRAC_PI_4,
        }),
        pattern: None,
    }
}

fn coarser((width, pixels): &(u32, Vec<Pixel>)) -> Option<(u32, Vec<Pixel>)> {
    let height = pixels.len() as u32 / width;

    if (*width, height) == (1, 1) {
        return None;
    }

    let [beside, below] = [*width, height].map(|side| side.min(2));

    let mean = |x: u32, y: u32| {
        [0, 1, 2, 3].map(|part| {
            let sum: u32 = (0..beside * below)
                .map(|step| (x * beside + step % beside, y * below + step / beside))
                .map(|(x, y)| u32::from(pixels[(y * width + x) as usize][part]))
                .sum();

            (sum / (beside * below)) as u8
        })
    };
    let [across, down] = [width / beside, height / below];

    let taken = (0..down)
        .flat_map(|y| (0..across).map(move |x| (x, y)))
        .map(|(x, y)| mean(x, y))
        .collect();

    Some((across, taken))
}

fn size_of(plain: &Plain<'_>) -> Size {
    Size {
        width: plain.width,
        height: plain.pixels.len() as u32 / plain.width,
    }
}

fn brought<T>(
    lit: &mut Lit,
    plain: &Plain<'_>,
    named: impl FnOnce(&World, ParcelId, TextureId) -> Result<T, Error>,
) -> T {
    let levels: Vec<Vec<u8>> = successors(Some((plain.width, plain.pixels.to_vec())), coarser)
        .map(|(_, pixels)| pixels.concat())
        .collect();
    let mut loader = lit.world.loader();

    let texture = loader
        .texture(&Texels {
            coding: Coding::FourBytes,
            size: size_of(plain),
            levels: &levels,
        })
        .expect("a texture");
    let parcel = loader.parcel().expect("a parcel");
    let parcel = lit.world.take_in(parcel).expect("it is taken in");

    named(&lit.world, parcel, texture).expect("what a lamp throws")
}

fn thrown(lit: &mut Lit, plain: &Plain<'_>) -> ThrownPicture {
    brought(lit, plain, |world, parcel, texture| {
        world.thrown_picture(parcel, texture, size_of(plain), ColoursIn::Working)
    })
}

fn spread(lit: &mut Lit, plain: &Plain<'_>, throws: Throws) -> LampProfile {
    brought(lit, plain, |world, parcel, texture| {
        world.lamp_profile(parcel, texture, throws)
    })
}

fn through(picture: ThrownPicture, right: Vec3) -> Lamp {
    Lamp {
        pattern: Some(Pattern {
            right,
            picture: Some(picture),
            profile: None,
        }),
        ..above()
    }
}

fn measured(profile: LampProfile, right: Vec3) -> Lamp {
    Lamp {
        cone: None,
        pattern: Some(Pattern {
            right,
            picture: None,
            profile: Some(profile),
        }),
        ..above()
    }
}

fn at(light: &[[f32; 4]], view: &View, place: DVec3) -> Vec3 {
    let at = view
        .on_screen(place, PICTURE_OF_LAMPS)
        .expect("a place in view")
        .at
        .map(|part| part as i32);
    let around = -PIXELS_ABOUT..=PIXELS_ABOUT;

    let pixels: Vec<[f32; 4]> = around
        .clone()
        .flat_map(|down| {
            around
                .clone()
                .map(move |across| [at[0] + across, at[1] + down])
        })
        .map(|[x, y]| light[(y * PICTURE_OF_LAMPS.width as i32 + x) as usize])
        .collect();

    mean_nits(&pixels)
}

fn under(right: Vec3, [aside, upward]: [f32; 2]) -> DVec3 {
    (right * aside + right.cross(Vec3::NEG_Y) * upward).as_dvec3()
}

fn by_hand(place: DVec3) -> f32 {
    let far = (place - DVec3::Y * HIGH).length();

    CANDELA * (HIGH / far.powi(3)) as f32 * REFLECTS / PI
}

fn is_near(found: Vec3, wanted: Vec3, most: f32) -> bool {
    (found - wanted).abs().max_element() <= most * SHARE_THE_LIGHT_MAY_DIFFER_BY
}

#[test]
fn a_floor_lit_through_a_stencil_is_lit_as_worked_out_by_hand_and_turns_with_its_lamp() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[floor(REFLECTS)]).seen_at(PICTURE_OF_LAMPS);
    let quarters: Vec<Pixel> = (0..64 * 64)
        .map(|pixel| match (pixel % 64 < 32, pixel / 64 < 32) {
            (true, true) => WHITE,
            (false, true) => RED,
            (true, false) => HALF_CLEAR,
            (false, false) => BLACK,
        })
        .collect();

    let picture = thrown(
        &mut lit,
        &Plain {
            width: 64,
            pixels: &quarters,
        },
    );

    let halved = 128.0 / 255.0;
    let falls = [
        ([-1.0, 1.0], Vec3::ONE),
        ([1.0, 1.0], Vec3::X),
        ([-1.0, -1.0], Vec3::splat(halved)),
        ([1.0, -1.0], Vec3::ZERO),
    ];

    for right in [
        Vec3::X,
        Vec3::Z,
        Vec3::new(FRAC_1_SQRT_2, 0.0, FRAC_1_SQRT_2),
    ] {
        for effort in [SUN_ALONE, RASTERIZED, LIVE_AND_RASTERIZED] {
            let light = lit.filmed(
                &[through(picture, right)],
                NIGHT,
                effort,
                repeat_n(from_the_ceiling(), FRAMES),
            );

            for (aside, passes) in falls {
                let place = under(right, aside);
                let found = at(&light, &from_the_ceiling(), place);
                let bare = by_hand(place);

                assert!(
                    is_near(found, passes * bare, bare),
                    "{found} against {passes} of {bare} at {place} turned to {right} by {effort:?}"
                );
            }
        }
    }

    lit.heard_nothing();
}

#[test]
fn a_white_picture_leaves_a_lamp_as_it_is_without_one_to_the_bit() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[floor(REFLECTS), wall()]).seen_at(PICTURE_OF_LAMPS);

    let picture = thrown(
        &mut lit,
        &Plain {
            width: 16,
            pixels: &[WHITE; 256],
        },
    );

    for effort in [Effort::REFERENCE, RASTERIZED] {
        let [bare, white] = [above(), through(picture, Vec3::X)]
            .map(|lamp| lit.filmed(&[lamp], NIGHT, effort, repeat_n(from_the_ceiling(), 4)));

        assert!(mean_nits(&bare).y > 0.0);
        assert!(bare == white, "{effort:?}");
    }

    lit.heard_nothing();
}

#[test]
fn a_floor_is_lit_by_a_profile_as_worked_out_by_hand_by_what_it_gives_each_way() {
    const ROWS: u32 = 64;

    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[floor(REFLECTS)]).seen_at(PICTURE_OF_LAMPS);
    let quarters = [1.0, 0.5, 0.25, 0.75];
    let given = |quarter: usize, down: f32| quarters[quarter] * (1.0 - down / PI);
    let table: Vec<Pixel> = (0..ROWS)
        .flat_map(|row| (0..4).map(move |quarter| (quarter, row)))
        .map(|(quarter, row)| given(quarter, (row as f32 + 0.5) / ROWS as f32 * PI))
        .map(|part| (part * 255.0).round() as u8)
        .map(|part| [part, part, part, 255])
        .collect();

    let profile = spread(
        &mut lit,
        &Plain {
            width: 4,
            pixels: &table,
        },
        Throws {
            ahead: 0.0,
            radius: 1.0,
            within: PI,
        },
    );

    for right in [Vec3::X, Vec3::Z] {
        for effort in [SUN_ALONE, RASTERIZED, LIVE_AND_RASTERIZED] {
            let light = lit.filmed(
                &[measured(profile, right)],
                NIGHT,
                effort,
                repeat_n(from_the_ceiling(), FRAMES),
            );

            for (quarter, far) in (0..4).flat_map(|quarter| [(quarter, 1.0_f32), (quarter, 3.0)]) {
                let around = (quarter as f32 + 0.5) / 4.0 * TAU;
                let place = under(right, [far * around.cos(), far * around.sin()]);
                let wanted = by_hand(place) * given(quarter, (far / HIGH as f32).atan());
                let found = at(&light, &from_the_ceiling(), place);

                assert!(
                    is_near(found, Vec3::splat(wanted), by_hand(place)),
                    "{found} against {wanted} in quarter {quarter} at {far} by {effort:?}"
                );
            }
        }
    }

    lit.heard_nothing();
}

#[test]
fn a_narrow_profile_lights_and_is_shadowed_by_raster_as_it_is_traced() {
    const ROWS: usize = 128;
    const LIT_ROWS: usize = 20;

    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[floor(REFLECTS), wall()]).seen_at(PICTURE_OF_LAMPS);
    let table: Vec<Pixel> = repeat_n(WHITE, LIT_ROWS)
        .chain(repeat_n(BLACK, ROWS - LIT_ROWS))
        .collect();
    let within = (LIT_ROWS + 2) as f32 / ROWS as f32 * PI;

    let profile = spread(
        &mut lit,
        &Plain {
            width: 1,
            pixels: &table,
        },
        Throws {
            ahead: 0.5 / within.cos(),
            radius: 0.5 / within.cos(),
            within,
        },
    );
    let lamp = Lamp {
        at: DVec3::new(3.0, 3.0, 0.0),
        toward: Vec3::new(-1.0, -0.8, 0.0).normalize(),
        ..measured(profile, Vec3::Z)
    };
    let places = [
        DVec3::new(1.4, 0.0, 0.0),
        DVec3::new(-2.0, 0.0, 0.0),
        DVec3::new(-4.0, 0.0, 0.0),
        DVec3::new(4.0, 0.0, 0.0),
    ];

    let [traced, rasterized] = [SUN_ALONE, RASTERIZED].map(|effort| {
        let light = lit.filmed(&[lamp], NIGHT, effort, repeat_n(from_the_ceiling(), FRAMES));

        places.map(|place| at(&light, &from_the_ceiling(), place).y)
    });

    assert!(traced[0] > 0.0 && traced[2] > 0.0, "{traced:?}");
    assert_eq!([traced[1], traced[3]], [0.0; 2]);

    for (found, wanted) in rasterized.into_iter().zip(traced) {
        assert!(
            (found - wanted).abs() <= wanted * SHARE_THE_LIGHT_MAY_DIFFER_BY,
            "{rasterized:?} against {traced:?}"
        );
    }

    lit.heard_nothing();
}

#[test]
fn bars_too_fine_for_a_pixel_dim_a_floor_evenly_straight_on_and_aslant() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[floor(REFLECTS)]).seen_at(PICTURE_OF_LAMPS);
    let bars: Vec<Pixel> = (0..ACROSS_THE_BARS * ACROSS_THE_BARS)
        .map(|pixel| {
            if pixel % ACROSS_THE_BARS % 4 < 2 {
                WHITE
            } else {
                BLACK
            }
        })
        .collect();

    let picture = thrown(
        &mut lit,
        &Plain {
            width: ACROSS_THE_BARS,
            pixels: &bars,
        },
    );
    let far = View {
        position: DVec3::new(0.0, 24.0, 0.0),
        vertical_field: 0.5,
        ..from_the_ceiling()
    };
    let aslant = View {
        position: DVec3::new(0.0, 3.5, -22.0),
        toward: Vec3::new(0.0, -3.5, 22.0).normalize(),
        up: Vec3::Y,
        vertical_field: 0.1,
        ..from_the_ceiling()
    };

    for (view, right) in [(far, Vec3::X), (aslant, Vec3::Z)] {
        for effort in [SUN_ALONE, RASTERIZED] {
            let [bare, barred] = [above(), through(picture, right)]
                .map(|lamp| lit.filmed(&[lamp], NIGHT, effort, [view]));
            let shares: Vec<f32> = [-1.0, -0.5, 0.0, 0.5, 1.0]
                .into_iter()
                .flat_map(|x| [-0.8, 0.0, 0.8].map(|z| DVec3::new(x, 0.0, z)))
                .map(|place| {
                    let [bare, barred] = [&bare, &barred].map(|light| at(light, &view, place).y);

                    barred / bare
                })
                .collect();

            for share in &shares {
                assert!(
                    (share - 0.5).abs() <= SHARE_A_FINE_PATTERN_MAY_SHIMMER_BY,
                    "{shares:?} by {effort:?}"
                );
            }
        }
    }

    lit.heard_nothing();
}

#[test]
fn a_stencil_and_a_profile_hang_in_dust_and_are_given_back_by_raster_as_traced() {
    if gpu_is_skipped() {
        return;
    }

    let squares = [floor(0.3), roof()];
    let halves: Vec<Pixel> = (0..64 * 64)
        .map(|pixel| if pixel % 32 < 16 { WHITE } else { BLACK })
        .collect();
    let rows: Vec<Pixel> = (0..64)
        .map(|row| if row < 16 { HALF } else { WHITE })
        .collect();

    for is_a_picture in [true, false] {
        let mut lit = Lit::of(&squares);

        lit.fog = Some(DUSTY);

        let lamp = if is_a_picture {
            let picture = thrown(
                &mut lit,
                &Plain {
                    width: 64,
                    pixels: &halves,
                },
            );

            through(picture, Vec3::X)
        } else {
            let profile = spread(
                &mut lit,
                &Plain {
                    width: 1,
                    pixels: &rows,
                },
                Throws {
                    ahead: 0.0,
                    radius: 1.0,
                    within: PI,
                },
            );

            measured(profile, Vec3::X)
        };
        let lamp = Lamp {
            at: DVec3::new(1.0, 5.5, 0.0),
            ..lamp
        };

        compared_in(lit, (&[lamp], NIGHT), aside(4.0)).is_within(&AS_TRACED);
    }
}

#[test]
fn many_lamps_that_throw_stencils_light_a_floor_together_as_each_of_them_does_alone() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[floor(REFLECTS)]);
    let bars: Vec<Pixel> = (0..64 * 64)
        .map(|pixel| if pixel % 32 < 8 { WHITE } else { BLACK })
        .collect();

    let picture = thrown(
        &mut lit,
        &Plain {
            width: 64,
            pixels: &bars,
        },
    );
    let lamps: Vec<Lamp> = (0..LAMPS_A_SIDE * LAMPS_A_SIDE)
        .map(|number| [number % LAMPS_A_SIDE, number / LAMPS_A_SIDE])
        .map(|place| {
            let [x, z] = place.map(|step| f64::from(step) - f64::from(LAMPS_A_SIDE - 1) * 0.5);

            Lamp {
                at: DVec3::new(x, HIGH, z),
                candela: Vec3::splat(CANDELA / 50.0),
                ..through(picture, Vec3::X)
            }
        })
        .collect();

    compared_in(lit, (&lamps, NIGHT), aside(4.0)).is_within(&AS_TRACED);
}
