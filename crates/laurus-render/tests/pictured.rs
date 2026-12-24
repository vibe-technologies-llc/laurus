use std::{f32::consts::PI, iter::repeat_n};

use glam::{DVec3, Vec3};
use laurus_core::{Besides, Coding, Corner, Grid};
use laurus_platform::Size;
use laurus_render::{
    Clouds, Effort, Exposure, Finish, Fog, Lit as Lighting, Loader, Material, MeshId, Moon,
    PicturedSky, PicturedSun, Shape, Sky, SkyPicture, Stars, Texels, TextureId, View,
};

use crate::{
    gpu_is_skipped,
    lighting::{Lit, NIGHT, NO_STOPS, Square, floor, held, loaded, matt, mean_nits, near},
};

const HEIGHT: u32 = 64;
const NITS: f32 = 3.0;
const FRAMES: usize = 48;
const ROWS_OF_A_BALL: u32 = 24;
const FACES_OF_A_BALL: u32 = 48;
const SIDE: usize = 48;
const PIXELS_OF_A_RING: f32 = 4.0;
const RED: Vec3 = Vec3::new(1.0, 0.125, 0.125);
const GREEN: Vec3 = Vec3::new(0.125, 1.0, 0.125);
const BLUE: Vec3 = Vec3::new(0.125, 0.125, 1.0);
const GREY: Vec3 = Vec3::splat(0.5);
const TRACED: Effort = Effort {
    bounces: 2,
    ..Effort::REFERENCE
};
const RASTERIZED: Effort = Effort {
    lit: Lighting::Rasterized,
    bounces: 0,
    ..Effort::REFERENCE
};
const PROBED: Effort = Effort {
    lit: Lighting::Rasterized,
    bounces: 1,
    ..Effort::REFERENCE
};

fn packed(light: Vec3) -> [u8; 4] {
    const BIAS: i32 = 15 + 9;

    let exponent = (light.max_element().log2().floor() as i32 + 16).clamp(0, 31);
    let [red, green, blue] = light
        .to_array()
        .map(|part| (part * 2.0_f32.powi(BIAS - exponent)).round().min(511.0) as u32);

    (red | green << 9 | blue << 18 | (exponent as u32) << 27).to_le_bytes()
}

fn toward(x: f32, y: f32, [width, height]: [u32; 2]) -> Vec3 {
    let (east, north) = ((x + 0.5) / width as f32 * 2.0 * PI - PI).sin_cos();
    let (away, up) = ((y + 0.5) / height as f32 * PI).sin_cos();

    Vec3::new(east * away, up, -north * away)
}

fn painted(loader: &mut Loader, paint: impl Fn(Vec3) -> Vec3) -> TextureId {
    let levels: Vec<Vec<u8>> = (0..=HEIGHT.ilog2() + 1)
        .map(|level| {
            let sides = [(HEIGHT * 2) >> level, (HEIGHT >> level).max(1)];

            (0..sides[1])
                .flat_map(|y| (0..sides[0]).map(move |x| (x, y)))
                .flat_map(|(x, y)| packed(paint(toward(x as f32, y as f32, sides))))
                .collect()
        })
        .collect();

    loader
        .texture(&Texels {
            coding: Coding::SharedExponent,
            size: Size {
                width: HEIGHT * 2,
                height: HEIGHT,
            },
            levels: &levels,
        })
        .expect("a texture")
}

fn sky_of_both(
    lit: &mut Lit,
    seen: impl Fn(Vec3) -> Vec3,
    from_afar: impl Fn(Vec3) -> Vec3,
) -> Sky {
    let mut loader = lit.world.loader();

    let seen = painted(&mut loader, seen);
    let from_afar = painted(&mut loader, from_afar);
    let parcel = loader.parcel().expect("a parcel");
    let parcel = lit.world.take_in(parcel).expect("room for a picture");

    under(
        lit.world
            .sky_picture(parcel, seen, from_afar)
            .expect("a picture of the sky"),
    )
}

pub(crate) fn sky_of(lit: &mut Lit, paint: impl Fn(Vec3) -> Vec3) -> Sky {
    sky_of_both(lit, &paint, &paint)
}

const fn under(picture: SkyPicture) -> Sky {
    Sky {
        picture: Some(PicturedSky {
            picture,
            nits: NITS,
            turned: 0.0,
            sun: None,
        }),
        ..NIGHT
    }
}

fn turned(sky: Sky, degrees: f32) -> Sky {
    Sky {
        picture: sky.picture.map(|shown| PicturedSky {
            turned: degrees.to_radians(),
            ..shown
        }),
        ..sky
    }
}

fn lit_by(sky: Sky, sun: PicturedSun) -> Sky {
    Sky {
        picture: sky.picture.map(|shown| PicturedSky {
            sun: Some(sun),
            ..shown
        }),
        ..sky
    }
}

fn metal(roughness: f32) -> Material {
    Material {
        finish: Finish::SpecularAndGloss {
            specular: Vec3::ONE,
            gloss: 1.0 - roughness,
            texture: None,
        },
        ..matt(0.0, 0.0)
    }
}

pub(crate) fn ball(loader: &mut Loader, material: Material) -> MeshId {
    let corners: Vec<Corner> = (0..=ROWS_OF_A_BALL)
        .flat_map(|row| (0..=FACES_OF_A_BALL).map(move |face| (row, face)))
        .map(|(row, face)| {
            let (away, up) = (row as f32 / ROWS_OF_A_BALL as f32 * PI).sin_cos();
            let (sine, cosine) = (face as f32 / FACES_OF_A_BALL as f32 * 2.0 * PI).sin_cos();

            let outward = [cosine * away, up, sine * away];

            Corner {
                position: outward,
                normal: outward,
                tangent: [-sine, 0.0, cosine, 1.0],
                at: [0.0; 2],
            }
        })
        .collect();
    let indices: Vec<u32> = (0..ROWS_OF_A_BALL)
        .flat_map(|row| (0..FACES_OF_A_BALL).map(move |face| (row, face)))
        .flat_map(|(row, face)| {
            let first = row * (FACES_OF_A_BALL + 1) + face;
            let below = first + FACES_OF_A_BALL + 1;

            [first, first + 1, below, first + 1, below + 1, below]
        })
        .collect();
    let grid = Grid::around(corners.iter().map(|corner| corner.position)).expect("a grid");

    let packed: Vec<u8> = corners
        .iter()
        .flat_map(|corner| grid.packed(corner))
        .collect();
    let material = loader.material(&material).expect("a material");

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
        .expect("a ball")
}

fn balls(all: &[(Material, Vec3)]) -> Lit {
    Lit::with(|loader| {
        all.iter()
            .map(|(material, at)| (ball(loader, *material), *at))
            .collect()
    })
}

fn wide(position: DVec3, toward: Vec3, up: Vec3, exposure: Exposure) -> View {
    View {
        vertical_field: 0.9,
        ..held(position, toward, up, exposure)
    }
}

fn looked(lit: &mut Lit, sky: Sky, effort: Effort, view: View) -> Vec<[f32; 4]> {
    lit.filmed(&[], sky, effort, repeat_n(view, FRAMES))
}

fn in_rings(light: &[[f32; 4]]) -> Vec<Vec<[f32; 4]>> {
    let middle = (SIDE as f32 - 1.0) / 2.0;
    let mut rings = Vec::new();

    for (at, pixel) in light.iter().enumerate() {
        let from_the_middle =
            ((at % SIDE) as f32 - middle).hypot((at / SIDE) as f32 - middle) / PIXELS_OF_A_RING;
        let ring = from_the_middle as usize;

        if rings.len() <= ring {
            rings.resize(ring + 1, Vec::new());
        }

        rings[ring].push(*pixel);
    }

    rings
}

#[test]
fn a_white_ball_under_an_even_sky_is_as_bright_as_the_sky_traced_and_rasterized() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = balls(&[(matt(1.0, 0.0), Vec3::NEG_Z * 4.0)]);

    let sky = sky_of(&mut lit, |_| Vec3::ONE);
    let view = wide(DVec3::ZERO, Vec3::NEG_Z, Vec3::Y, NO_STOPS);

    for effort in [TRACED, RASTERIZED, PROBED] {
        let light = looked(&mut lit, sky, effort, view);

        for (ring, pixels) in in_rings(&light).into_iter().enumerate() {
            let found = mean_nits(&pixels);

            assert!(
                near(found, NITS, 0.01),
                "{found} in ring {ring}, and not {NITS}, by {effort:?}"
            );
        }

        if effort.lit == Lighting::Rasterized {
            for pixel in light {
                let found = mean_nits(&[pixel]);

                assert!(near(found, NITS, 0.002), "{found} by {effort:?}");
            }
        }
    }

    lit.heard_nothing();
}

#[test]
fn metal_under_an_even_sky_mirrors_as_much_of_it_as_there_is() {
    if gpu_is_skipped() {
        return;
    }

    for (roughness, effort) in [
        (0.0, TRACED),
        (0.0, RASTERIZED),
        (0.2, RASTERIZED),
        (0.5, RASTERIZED),
    ] {
        let mut lit = balls(&[(metal(roughness), Vec3::NEG_Z * 4.0)]);

        let sky = sky_of(&mut lit, |_| Vec3::ONE);
        let view = held(DVec3::ZERO, Vec3::NEG_Z, Vec3::Y, NO_STOPS);

        let found = mean_nits(&looked(&mut lit, sky, effort, view));

        assert!(
            near(found, NITS, 0.01),
            "{found} of {NITS} at {roughness}, by {effort:?}"
        );
    }
}

#[test]
fn what_gathers_the_sky_over_a_wide_angle_reads_what_is_kept_to_be_read_from_afar() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = balls(&[(metal(0.2), Vec3::NEG_Z * 4.0)]);

    let sky = sky_of_both(&mut lit, |_| RED, |_| BLUE);

    let [seen, mirrored] = [Vec3::Z, Vec3::NEG_Z].map(|along| {
        let view = held(DVec3::ZERO, along, Vec3::Y, NO_STOPS);

        mean_nits(&looked(&mut lit, sky, RASTERIZED, view)) / NITS
    });

    assert!((seen - RED).abs().max_element() < 0.01, "{seen}");
    assert!((mirrored - BLUE).abs().max_element() < 0.02, "{mirrored}");
}

fn by_the_quarters(along: Vec3) -> Vec3 {
    if along.x.abs() > along.z.abs() {
        if along.x > 0.0 { GREEN } else { GREY }
    } else if along.z < 0.0 {
        RED
    } else {
        BLUE
    }
}

#[test]
fn the_middle_of_a_picture_is_north_its_right_is_east_and_it_turns_clockwise() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[Square {
        centre: Vec3::Y * -50.0,
        ..floor(0.0)
    }]);

    let sky = sky_of(&mut lit, by_the_quarters);
    let sides = [Vec3::NEG_Z, Vec3::X, Vec3::Z, Vec3::NEG_X];
    let as_painted = [RED, GREEN, BLUE, GREY];

    for effort in [TRACED, RASTERIZED] {
        for quarters in 0..4 {
            let sky = turned(sky, 90.0 * quarters as f32);

            for (side, along) in sides.into_iter().enumerate() {
                let light = looked(
                    &mut lit,
                    sky,
                    effort,
                    held(DVec3::ZERO, along, Vec3::Y, NO_STOPS),
                );
                let found = mean_nits(&light) / NITS;
                let wanted = as_painted[(side + 4 - quarters) % 4];

                assert!(
                    (found - wanted).abs().max_element() < 0.01,
                    "{found} toward {along}, and not {wanted}, turned by {quarters} quarters"
                );
            }
        }
    }

    lit.heard_nothing();
}

#[test]
fn what_stands_under_a_picture_is_lit_and_mirrors_from_the_side_the_picture_is_bright_on() {
    if gpu_is_skipped() {
        return;
    }

    let from_the_east = |along: Vec3| Vec3::splat(if along.x > 0.0 { 1.0 } else { 0.0 });
    let wall = |facing: Vec3, material| Square {
        centre: facing * -2.0,
        right: Vec3::Y.cross(facing),
        up: Vec3::Y,
        material,
    };

    for effort in [TRACED, RASTERIZED] {
        for material in [matt(1.0, 0.0), metal(0.0)] {
            for (facing, wanted) in [(Vec3::X, 1.0), (Vec3::NEG_X, 0.0)] {
                let mut lit = Lit::of(&[wall(facing, material)]);

                let sky = sky_of(&mut lit, from_the_east);
                let view = held(DVec3::ZERO, -facing, Vec3::Y, NO_STOPS);

                let found = mean_nits(&looked(&mut lit, sky, effort, view)).x / NITS;

                assert!(
                    (found - wanted).abs() < 0.02,
                    "{found} of a wall that faces {facing}, and not {wanted}, by {effort:?}"
                );
            }
        }
    }
}

const FROM_ABOVE: DVec3 = DVec3::new(0.0, 10.0, 0.0);

fn about(light: &[[f32; 4]], view: &View, place: DVec3) -> f32 {
    let size = Size {
        width: SIDE as u32,
        height: SIDE as u32,
    };
    let [x, y] = view
        .on_screen(place, size)
        .expect("a place in view")
        .at
        .map(|part| part as usize);
    let around: Vec<[f32; 4]> = (y - 1..=y + 1)
        .flat_map(|y| (x - 1..=x + 1).map(move |x| (x, y)))
        .map(|(x, y)| light[y * SIDE + x])
        .collect();

    mean_nits(&around).y
}

#[test]
fn the_sun_of_a_picture_lights_by_its_own_lux_and_casts_a_shadow_away_from_where_it_stands() {
    if gpu_is_skipped() {
        return;
    }

    let lux = 40.0;
    let in_the_east = PicturedSun {
        toward: Vec3::new(1.0, 1.0, 0.0).normalize(),
        lux: Vec3::splat(lux),
        angle_across: 0.01,
    };
    let roof = Square {
        centre: Vec3::Y * 2.0,
        right: Vec3::X,
        up: Vec3::NEG_Z,
        material: matt(0.0, 0.0),
    };
    let mut lit = Lit::of(&[floor(0.5), roof]);

    let sky = lit_by(sky_of(&mut lit, |_| Vec3::splat(0.001)), in_the_east);
    let view = wide(FROM_ABOVE, Vec3::NEG_Y, Vec3::NEG_Z, NO_STOPS);

    let to_the_west = DVec3::new(-2.0, 0.0, 0.0);
    let to_the_east = DVec3::new(2.0, 0.0, 0.0);
    let sunlit = 0.5 / PI * lux * 0.5_f32.sqrt();

    for effort in [TRACED, RASTERIZED] {
        let light = looked(&mut lit, sky, effort, view);
        let [west, east] = [to_the_west, to_the_east].map(|place| about(&light, &view, place));

        assert!(west < sunlit * 0.01, "{west} in the shadow, by {effort:?}");
        assert!(
            (east / sunlit - 1.0).abs() < 0.02,
            "{east} in the sun, and not {sunlit}, by {effort:?}"
        );
    }

    lit.heard_nothing();
}

#[test]
fn what_stands_far_off_melts_into_the_picture_behind_it() {
    if gpu_is_skipped() {
        return;
    }

    let far = |metres: f32| Square {
        centre: Vec3::NEG_Z * metres,
        right: Vec3::X * metres,
        up: Vec3::Y * metres,
        material: matt(0.0, 0.0),
    };
    let view = held(DVec3::ZERO, Vec3::NEG_Z, Vec3::Y, NO_STOPS);

    for effort in [TRACED, RASTERIZED] {
        let mut seen = |metres| {
            let mut lit = Lit::of(&[far(metres)]);

            let sky = sky_of(&mut lit, |_| Vec3::ONE);

            mean_nits(&looked(&mut lit, sky, effort, view)).x / NITS
        };

        let [near, far, farther] = [10.0, 20_000.0, 400_000.0].map(&mut seen);

        assert!(near < 0.01, "{near}");
        assert!((0.1..0.9).contains(&far), "{far}");
        assert!((0.95..=1.001).contains(&farther), "{farther}");
    }
}

#[test]
fn a_moon_stars_and_clouds_are_passed_over_with_a_picture_and_fog_is_not() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[Square {
        centre: Vec3::Y * -50.0,
        ..floor(0.0)
    }]);

    let plain = sky_of(&mut lit, |_| Vec3::splat(0.01));
    let toward = Vec3::new(0.0, 0.6, -0.8);
    let view = held(DVec3::ZERO, toward, Vec3::Y, NO_STOPS);

    let beset = Sky {
        moon: Some(Moon {
            toward,
            ..Moon::default()
        }),
        stars: Some(Stars::default()),
        ..plain
    };

    let alone = looked(&mut lit, plain, TRACED, view);

    lit.clouds = Some(Clouds {
        covers: 1.0,
        base: 1500.0,
        thick: 800.0,
        lost_a_metre: 0.05,
        across: 2500.0,
        number: 0,
    });

    let beset = looked(&mut lit, beset, TRACED, view);

    lit.fog = Some(Fog {
        lost_a_metre: 1.0,
        reflects: Vec3::ZERO,
        forward: 0.0,
        level: 1e4,
        thins_over: 1.0,
    });

    let fogged = looked(&mut lit, plain, TRACED, view);

    assert_eq!(alone, beset);
    assert!(mean_nits(&fogged).x < mean_nits(&alone).x * 0.01);
}

#[test]
fn a_picture_taken_in_later_and_let_go_leaves_the_sky_worked_out_as_it_was() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::with(|loader| vec![(loaded(loader, &floor(0.5)), Vec3::ZERO)]);
    let view = held(
        DVec3::Y,
        Vec3::new(0.0, 0.3, -1.0).normalize(),
        Vec3::Y,
        Exposure::Held { stops: 12.0 },
    );

    let before = looked(&mut lit, Sky::default(), TRACED, view);
    let pictured = sky_of(&mut lit, |_| Vec3::ONE);
    let between = looked(&mut lit, pictured, TRACED, view);
    let after = looked(&mut lit, Sky::default(), TRACED, view);

    assert_ne!(before, between);
    assert_eq!(before, after);
}
