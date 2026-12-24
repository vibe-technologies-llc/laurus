use std::f32::consts::{FRAC_PI_2, FRAC_PI_3, FRAC_PI_4, PI};

use glam::{DVec3, Mat3, Vec3};
use laurus_color::ImageDescription;
use laurus_core::{Coding, Edge, Edges};
use laurus_platform::Size;
use laurus_render::{
    Aspect, Cut, Decal, Effort, FallsOn, Finish, Lamp, Leaning, Lit as LitBy, Loader, Look,
    MOST_DECALS, Material, Placing, Reveal, Scene, Shot, Stillness, Strengths, Texels, Textured,
    View,
};

use crate::{
    gpu_is_skipped,
    lighting::{Lit, NIGHT, NO_STOPS, Square, floor, held, loaded, matt},
};

const ACROSS: usize = 48;
const METRES_ACROSS: f32 = 0.1;
const HIGH: f32 = 1.0;
const CANDELA: f32 = 1000.0;
const LAMP_ABOVE: f32 = 10.0;
const RED: [f32; 4] = [1.0, 0.0, 0.0, 1.0];
const GREEN: [f32; 4] = [0.0, 1.0, 0.0, 1.0];
const BLUE: [f32; 4] = [0.0, 0.0, 1.0, 1.0];

const HELD_AT_ITS_EDGES: Edges = Edges {
    across: Edge::Held,
    down: Edge::Held,
};

fn from_above() -> View {
    View {
        vertical_field: 2.0 * (METRES_ACROSS * 0.5 / HIGH).atan(),
        ..held(
            DVec3::Y * f64::from(HIGH),
            Vec3::NEG_Y,
            Vec3::NEG_Z,
            NO_STOPS,
        )
    }
}

fn overhead() -> Lamp {
    Lamp {
        at: DVec3::Y * f64::from(LAMP_ABOVE),
        toward: Vec3::NEG_Y,
        candela: Vec3::splat(CANDELA),
        radius: 0.01,
        cone: None,
        pattern: None,
    }
}

fn as_bright_as(reflects: f32) -> f32 {
    CANDELA / (LAMP_ABOVE * LAMP_ABOVE) * reflects / PI / 1.2
}

fn looking_down() -> Mat3 {
    Mat3::from_rotation_x(-FRAC_PI_2)
}

fn facing(outward: Vec3, up: Vec3) -> Mat3 {
    Mat3::from_cols(up.cross(outward), up, outward)
}

fn plain(look: Look, colour: [f32; 4]) -> Decal {
    Decal {
        at: DVec3::ZERO,
        turned: looking_down(),
        half: Vec3::new(0.02, 0.01, 0.01),
        look,
        colour,
        strengths: Strengths::WHOLE,
        roughness: 1.0,
        metalness: 0.0,
        leaning: Leaning {
            whole_to: FRAC_PI_3,
            gone_at: 1.4,
        },
        fades_over: 0.1,
        falls_on: FallsOn::Everything,
    }
}

fn white() -> Material {
    matt(1.0, 0.0)
}

fn looked(lit: &mut Lit, material: impl FnOnce(&mut Loader) -> Material) -> Look {
    let mut loader = lit.world.loader();

    let material = material(&mut loader);
    let number = loader.material(&material).expect("a material");
    let parcel = loader.parcel().expect("a parcel");
    let parcel = lit.world.take_in(parcel).expect("it is taken in");

    lit.world.look(parcel, number).expect("a look")
}

fn seen_from_above(lit: &mut Lit, decals: &[Decal]) -> Vec<[f32; 4]> {
    lit.decals = decals.to_vec();

    lit.shot(&[overhead()], NIGHT, from_above(), 1)
}

fn metres_of(column: usize, row: usize) -> [f32; 2] {
    [column, row].map(|at| ((at as f32 + 0.5) / ACROSS as f32 - 0.5) * METRES_ACROSS)
}

fn pixel_at(light: &[[f32; 4]], [x, z]: [f32; 2]) -> [f32; 3] {
    let [column, row] = [x, z].map(|metres| {
        ((metres / METRES_ACROSS + 0.5) * ACROSS as f32)
            .floor()
            .clamp(0.0, ACROSS as f32 - 1.0) as usize
    });

    let [red, green, blue, _] = light[row * ACROSS + column];

    [red, green, blue]
}

fn is_about(found: [f32; 3], wanted: [f32; 3]) -> bool {
    found
        .into_iter()
        .zip(wanted)
        .all(|(found, wanted)| (found - wanted).abs() < 0.03 * as_bright_as(1.0))
}

fn bright(colour: [f32; 3]) -> [f32; 3] {
    colour.map(as_bright_as)
}

#[test]
fn a_decal_lies_where_its_box_says_to_a_pixel_and_changes_nothing_outside_it_by_a_bit() {
    if gpu_is_skipped() {
        return;
    }

    for effort in [
        Effort {
            reconstructed: false,
            ..Effort::REFERENCE
        },
        Effort {
            lit: LitBy::Rasterized,
            reconstructed: false,
            ..Effort::LIVE
        },
    ] {
        let mut lit = Lit::of(&[floor(0.5)]);

        let look = looked(&mut lit, |_| white());
        let mut shown = |decals: &[Decal]| {
            lit.decals = decals.to_vec();

            lit.filmed(&[overhead()], NIGHT, effort, [from_above()])
        };

        let decal = Decal {
            at: DVec3::new(0.01, 0.0, -0.005),
            ..plain(look, RED)
        };
        let bare = shown(&[]);
        let laid = shown(&[decal]);
        let a_pixel = METRES_ACROSS / ACROSS as f32;

        for (number, (bare, laid)) in bare.iter().zip(&laid).enumerate() {
            let [x, z] = metres_of(number % ACROSS, number / ACROSS);

            let past = ((x - 0.01).abs() - 0.02).max((z + 0.005).abs() - 0.01);

            if past > a_pixel {
                assert_eq!(bare, laid, "{x} {z}");
            } else if past < -a_pixel {
                assert!(
                    is_about([laid[0], laid[1], laid[2]], bright([1.0, 0.0, 0.0])),
                    "{x} {z}: {laid:?}"
                );
            }
        }

        lit.heard_nothing();
    }
}

fn four_corners(loader: &mut Loader) -> Material {
    let [red, green, blue, clear] = [
        [255, 0, 0, 255],
        [0, 255, 0, 255],
        [0, 0, 255, 255],
        [255, 255, 255, 0],
    ];

    let texture = loader
        .texture(&Texels {
            coding: Coding::FourBytes,
            size: Size {
                width: 4,
                height: 4,
            },
            levels: &[[
                [red, red, green, green],
                [red, red, green, green],
                [blue, blue, clear, clear],
                [blue, blue, clear, clear],
            ]
            .concat()
            .concat()],
        })
        .expect("a texture");

    Material {
        colour: Textured {
            factor: [1.0; 4],
            texture: Some(texture.past_its_edges(HELD_AT_ITS_EDGES)),
        },
        ..white()
    }
}

#[test]
fn a_picture_lies_the_right_way_up_and_shows_what_is_under_it_where_it_is_clear() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[floor(0.5)]);

    let look = looked(&mut lit, four_corners);
    let light = seen_from_above(&mut lit, &[plain(look, [1.0; 4])]);

    for (at, wanted) in [
        ([-0.015, -0.0075], [1.0, 0.0, 0.0]),
        ([0.015, -0.0075], [0.0, 1.0, 0.0]),
        ([-0.015, 0.0075], [0.0, 0.0, 1.0]),
        ([0.015, 0.0075], [0.5, 0.5, 0.5]),
    ] {
        let found = pixel_at(&light, at);

        assert!(is_about(found, bright(wanted)), "{at:?}: {found:?}");
    }

    lit.heard_nothing();
}

#[test]
fn of_several_the_later_lies_over_the_earlier_by_how_much_it_covers() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[floor(0.5)]);

    let look = looked(&mut lit, |_| white());
    let wide = |colour: [f32; 4]| Decal {
        half: Vec3::new(0.04, 0.04, 0.01),
        ..plain(look, colour)
    };
    let half_of = |colour: [f32; 4]| [colour[0], colour[1], colour[2], 0.5];

    let mut middle = |decals: &[Decal]| pixel_at(&seen_from_above(&mut lit, decals), [0.001; 2]);

    let covered = middle(&[wide(RED), wide(GREEN)]);
    let the_other_way = middle(&[wide(GREEN), wide(RED)]);
    let through = middle(&[wide(RED), wide(half_of(GREEN)), wide(half_of(BLUE))]);
    let thin = middle(&[wide(half_of(RED))]);
    let deep: Vec<Decal> = [RED]
        .into_iter()
        .chain([half_of(GREEN); 7])
        .map(wide)
        .collect();
    let eight = middle(&deep);

    assert!(is_about(covered, bright([0.0, 1.0, 0.0])), "{covered:?}");
    assert!(
        is_about(the_other_way, bright([1.0, 0.0, 0.0])),
        "{the_other_way:?}"
    );
    assert!(is_about(through, bright([0.25, 0.25, 0.5])), "{through:?}");
    assert!(is_about(thin, bright([0.75, 0.25, 0.25])), "{thin:?}");
    assert!(is_about(eight, bright([0.0, 1.0, 0.0])), "{eight:?}");

    lit.heard_nothing();
}

fn leant(degrees: f32) -> Square {
    let up = Mat3::from_rotation_x(degrees.to_radians()) * Vec3::NEG_Z;

    Square {
        up: up * 20.0,
        ..floor(0.5)
    }
}

#[test]
fn it_goes_as_the_surface_leans_from_it_and_never_lies_on_the_other_side() {
    if gpu_is_skipped() {
        return;
    }

    let share_at = |degrees: f32, turned: Mat3| {
        let mut lit = Lit::of(&[leant(degrees)]);

        let look = looked(&mut lit, |_| white());
        let decal = Decal {
            turned,
            half: Vec3::splat(0.04),
            leaning: Leaning {
                whole_to: 40.0_f32.to_radians(),
                gone_at: 60.0_f32.to_radians(),
            },
            ..plain(look, [0.0, 0.0, 0.0, 1.0])
        };

        let bare = pixel_at(&seen_from_above(&mut lit, &[]), [0.001; 2])[1];
        let laid = pixel_at(&seen_from_above(&mut lit, &[decal]), [0.001; 2])[1];

        lit.heard_nothing();

        (bare > 0.0)
            .then_some(1.0 - laid / bare)
            .expect("it is lit")
    };

    let straight = share_at(0.0, looking_down());
    let leaning = share_at(35.0, looking_down());
    let halfway = share_at(50.0, looking_down());
    let past = share_at(65.0, looking_down());
    let from_beneath = share_at(0.0, Mat3::from_rotation_x(FRAC_PI_2));

    assert!(straight > 0.97 && leaning > 0.97, "{straight} {leaning}");
    assert!((0.3..0.7).contains(&halfway), "{halfway}");
    assert_eq!((past, from_beneath), (0.0, 0.0));
}

#[test]
fn it_fades_toward_the_ends_of_its_depth() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[floor(0.5)]);

    let look = looked(&mut lit, |_| white());
    let mut share_at = |above: f64| {
        let decal = Decal {
            at: DVec3::Y * above,
            half: Vec3::new(0.04, 0.04, 0.1),
            fades_over: 0.5,
            ..plain(look, [0.0, 0.0, 0.0, 1.0])
        };
        let laid = pixel_at(&seen_from_above(&mut lit, &[decal]), [0.001; 2])[1];

        1.0 - laid / as_bright_as(0.5)
    };

    let shares = [0.0, 0.04, 0.075, -0.075, 0.11].map(&mut share_at);

    for (found, wanted) in shares.into_iter().zip([1.0, 1.0, 0.5, 0.5, 0.0]) {
        assert!((found - wanted).abs() < 0.03, "{shares:?}");
    }

    lit.heard_nothing();
}

#[test]
fn it_falls_on_what_it_is_told_to_and_on_nothing_that_lets_light_through() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[floor(0.5)]);

    let look = looked(&mut lit, |_| white());
    let first = lit.placings.get(0).expect("a floor").clone();
    let stood = |thing: u64, stillness: Stillness| {
        [Placing {
            whose: thing << 32 | 7,
            stillness,
            ..first.clone()
        }]
        .into_iter()
        .collect()
    };

    let mut is_laid = |thing: u64, stillness: Stillness, falls_on: FallsOn| {
        lit.placings = stood(thing, stillness);

        let decal = Decal {
            half: Vec3::splat(0.04),
            falls_on,
            ..plain(look, RED)
        };
        let [red, green, _] = pixel_at(&seen_from_above(&mut lit, &[decal]), [0.001; 2]);

        red > green * 4.0
    };

    for (stillness, falls_on, wanted) in [
        (Stillness::Moves, FallsOn::Everything, true),
        (Stillness::Moves, FallsOn::Scenery { and: None }, false),
        (Stillness::Moves, FallsOn::Scenery { and: Some(6) }, false),
        (Stillness::Moves, FallsOn::Scenery { and: Some(5) }, true),
        (Stillness::Stands, FallsOn::Scenery { and: None }, true),
        (Stillness::Still, FallsOn::Scenery { and: Some(6) }, true),
        (Stillness::Moves, FallsOn::OneThing(5), true),
        (Stillness::Still, FallsOn::OneThing(6), false),
    ] {
        assert_eq!(
            is_laid(5, stillness, falls_on),
            wanted,
            "{stillness:?} {falls_on:?}"
        );
    }

    lit.heard_nothing();

    let pane = Material {
        transmission: 1.0,
        ..matt(1.0, 0.0)
    };
    let mut lit = Lit::of(&[
        floor(0.5),
        Square {
            centre: Vec3::Y * 0.5,
            material: pane,
            ..floor(0.5)
        },
    ]);

    let look = looked(&mut lit, |_| white());
    let over_the_pane = Decal {
        at: DVec3::Y * 0.5,
        half: Vec3::splat(0.04),
        ..plain(look, RED)
    };
    let bare = seen_from_above(&mut lit, &[]);
    let laid = seen_from_above(&mut lit, &[over_the_pane]);

    assert_eq!(bare, laid);

    lit.heard_nothing();
}

#[test]
fn what_glows_under_one_glows_as_it_did() {
    if gpu_is_skipped() {
        return;
    }

    let glowing = Square {
        material: matt(0.0, 6.0),
        ..floor(0.0)
    };
    let mut lit = Lit::of(&[glowing]);

    let look = looked(&mut lit, |_| white());
    let black = Decal {
        half: Vec3::splat(0.04),
        ..plain(look, [0.0, 0.0, 0.0, 1.0])
    };
    let view = from_above();

    lit.decals = vec![black];

    let found = lit.nits(&[], NIGHT, view, 1);

    assert!(
        (found - Vec3::splat(6.0)).abs().max_element() < 0.01,
        "{found}"
    );

    lit.heard_nothing();
}

#[test]
fn a_leaf_cut_out_by_its_picture_takes_one_and_keeps_its_cut() {
    if gpu_is_skipped() {
        return;
    }

    let half_of_it = [[255, 255, 255, 0], [255, 255, 255, 255]]
        .concat()
        .repeat(2);
    let up_at = Vec3::Y * 0.05;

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
        let mut leaf = matt(0.5, 0.0);

        leaf.colour.texture = Some(texture);
        leaf.cut = Cut::Below(0.5);

        let leaf = Square {
            centre: up_at,
            right: Vec3::X * 0.04,
            up: Vec3::NEG_Z * 0.04,
            material: leaf,
        };
        let ground = floor(0.2);

        vec![
            (loaded(loader, &leaf), leaf.centre),
            (loaded(loader, &ground), ground.centre),
        ]
    });

    let look = looked(&mut lit, |_| white());
    let laid = Decal {
        at: up_at.as_dvec3(),
        half: Vec3::new(0.04, 0.04, 0.01),
        ..plain(look, RED)
    };
    let bare = seen_from_above(&mut lit, &[]);
    let seen = seen_from_above(&mut lit, &[laid]);
    let [cut, left] = [[-0.02, 0.0], [0.02, 0.0]];

    assert_eq!(pixel_at(&seen, cut), pixel_at(&bare, cut));

    let [red, green, _] = pixel_at(&seen, left);

    assert!(red > as_bright_as(0.9) && green < as_bright_as(0.05));

    lit.heard_nothing();
}

#[test]
fn a_mirror_shows_it_as_the_eye_sees_it() {
    if gpu_is_skipped() {
        return;
    }

    let mirror = Square {
        centre: Vec3::new(3.0, 1.0, 0.0),
        right: Vec3::Z * 0.17,
        up: Vec3::new(0.17, -0.17, 0.0),
        material: Material {
            finish: Finish::MetalAndRoughness {
                metalness: 1.0,
                roughness: 0.0,
                texture: None,
            },
            ..matt(1.0, 0.0)
        },
    };
    let mut lit = Lit::of(&[floor(0.5), mirror]);

    let look = looked(&mut lit, |_| white());
    let under_the_mirror = Lamp {
        at: DVec3::new(3.0, 3.0, 4.0),
        ..overhead()
    };

    let seen = |lit: &mut Lit, at: DVec3, view: View| {
        lit.decals = vec![Decal {
            at,
            half: Vec3::new(0.3, 0.1, 0.05),
            ..plain(look, RED)
        }];

        let lamp = Lamp {
            at: at + DVec3::new(0.0, 3.0, 4.0),
            ..under_the_mirror
        };

        lit.nits(&[lamp], NIGHT, view, 32)
    };

    let straight = seen(
        &mut lit,
        DVec3::ZERO,
        held(DVec3::Y * 4.0, Vec3::NEG_Y, Vec3::Z, NO_STOPS),
    );
    let mirrored = seen(
        &mut lit,
        DVec3::X * 3.0,
        held(DVec3::Y, Vec3::X, Vec3::Y, NO_STOPS),
    );

    assert!(
        (straight - mirrored).abs().max_element() < straight.max_element() * 0.02,
        "{straight} against {mirrored}"
    );
    assert!(straight.x > straight.y * 1.5, "{straight}");

    lit.heard_nothing();
}

fn revealed(lit: &mut Lit, decals: &[Decal], aspect: Aspect) -> [f32; 3] {
    let shot = Shot {
        scene: Scene {
            placings: &lit.placings,
            decals,
            sky: NIGHT,
            ..Scene::default()
        },
        view: from_above(),
        effort: Effort::LIVE,
        size: Size {
            width: ACROSS as u32,
            height: ACROSS as u32,
        },
        since_the_last: std::time::Duration::MAX,
        reveals: Some(Reveal::of(aspect)),
    };
    let shown = lit
        .studio
        .filmed(&lit.world, [shot], &ImageDescription::UNDESCRIBED)
        .expect("frames that ran")
        .developed;
    let [red, green, blue, _] = shown[ACROSS * ACROSS / 2 + ACROSS / 2];

    [red, green, blue]
}

#[test]
fn colour_relief_roughness_and_metal_are_each_laid_by_a_strength_of_their_own() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[floor(0.5)]);

    let look = looked(&mut lit, |loader| {
        let leaning = loader
            .texture(&Texels {
                coding: Coding::FourBytes,
                size: Size {
                    width: 1,
                    height: 1,
                },
                levels: &[vec![204_u8, 128, 230, 255]],
            })
            .expect("a texture");

        Material {
            relief: Textured {
                factor: 1.0,
                texture: Some(leaning),
            },
            ..white()
        }
    });
    let nothing = Strengths {
        colour: 0.0,
        relief: 0.0,
        roughness: 0.0,
        metalness: 0.0,
    };
    let laid = |strengths: Strengths| {
        [Decal {
            half: Vec3::splat(0.04),
            roughness: 0.2,
            metalness: 1.0,
            strengths,
            ..plain(look, [1.0, 0.0, 0.0, 1.0])
        }]
    };
    let gamma = |part: f32| part.powf(1.0 / 2.2);
    let mut finds = |strengths: Strengths, aspect: Aspect, wanted: [f32; 3]| {
        let found = revealed(&mut lit, &laid(strengths), aspect);

        assert!(
            found
                .iter()
                .zip(wanted)
                .all(|(found, wanted)| (found - wanted).abs() < 0.012),
            "{strengths:?} {aspect:?}: {found:?} against {wanted:?}"
        );
    };

    let up = [0.5, 1.0, 0.5];

    finds(nothing, Aspect::Colour, [gamma(0.5); 3]);
    finds(nothing, Aspect::Roughness, [1.0; 3]);
    finds(nothing, Aspect::Normals, up);
    finds(
        Strengths {
            colour: 1.0,
            ..nothing
        },
        Aspect::Colour,
        [1.0, 0.0, 0.0],
    );
    finds(
        Strengths {
            roughness: 1.0,
            ..nothing
        },
        Aspect::Roughness,
        [0.2; 3],
    );
    finds(
        Strengths {
            roughness: 0.5,
            ..nothing
        },
        Aspect::Roughness,
        [0.6; 3],
    );
    finds(
        Strengths {
            metalness: 1.0,
            ..nothing
        },
        Aspect::MirroredColour,
        [gamma(0.5); 3],
    );
    finds(
        Strengths {
            colour: 1.0,
            metalness: 1.0,
            ..nothing
        },
        Aspect::MirroredColour,
        [1.0, 0.0, 0.0],
    );
    finds(
        Strengths {
            relief: 1.0,
            ..nothing
        },
        Aspect::Normals,
        [0.8, 0.9, 0.5],
    );

    lit.heard_nothing();
}

#[test]
fn a_picture_finer_than_a_pixel_is_as_grey_as_it_is_on_the_whole_far_off_and_at_a_slant() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[floor(0.5)]);
    let look = looked(&mut lit, |loader| {
        let checks: Vec<u8> = (0..64 * 64)
            .flat_map(|at| {
                let lit = if (at % 64 + at / 64) % 2 == 0 { 255 } else { 0 };

                [lit, lit, lit, 255]
            })
            .collect();
        let mut levels = vec![checks];
        let mut across = 32;

        while across > 0 {
            levels.push([128, 128, 128, 255].repeat(across * across));
            across /= 2;
        }

        let texture = loader
            .texture(&Texels {
                coding: Coding::FourBytes,
                size: Size {
                    width: 64,
                    height: 64,
                },
                levels: &levels,
            })
            .expect("a texture");

        Material {
            colour: Textured {
                factor: [1.0; 4],
                texture: Some(texture.past_its_edges(HELD_AT_ITS_EDGES)),
            },
            ..white()
        }
    });

    lit.decals = vec![Decal {
        half: Vec3::new(1.0, 1.0, 0.05),
        ..plain(look, [1.0; 4])
    }];

    let slanted = {
        let from = DVec3::new(0.0, 2.0, 6.0);
        let toward = (-from).as_vec3().normalize();

        View {
            vertical_field: 0.5,
            ..held(from, toward, Vec3::Y, NO_STOPS)
        }
    };
    let light = lit.shot(&[overhead()], NIGHT, slanted, 1);

    let middle: Vec<f32> = (0..ACROSS)
        .flat_map(|row| (0..ACROSS).map(move |column| (column, row)))
        .filter(|(column, row)| (14..34).contains(column) && (22..27).contains(row))
        .map(|(column, row)| light[row * ACROSS + column][1])
        .collect();

    for found in &middle {
        assert!(
            (found - as_bright_as(0.5)).abs() < as_bright_as(0.5) * 0.06,
            "{middle:?}"
        );
    }

    lit.heard_nothing();
}

#[test]
fn no_more_are_drawn_than_there_may_be_and_a_wall_shows_none_of_its_other_side() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[floor(0.5)]);

    let look = looked(&mut lit, |_| white());
    let many: Vec<Decal> = (0..MOST_DECALS + 30)
        .map(|number| Decal {
            at: DVec3::new(number as f64 * 0.01, 0.0, 0.0),
            half: Vec3::splat(0.4),
            ..plain(look, RED)
        })
        .collect();

    seen_from_above(&mut lit, &many);

    assert_eq!(lit.decals_drawn.drawn, MOST_DECALS as u32);
    assert_eq!(lit.decals_drawn.left_out, 30);

    lit.heard_nothing();

    let sheet = Square {
        centre: Vec3::ZERO,
        right: Vec3::X,
        up: Vec3::Y,
        material: matt(0.5, 0.0),
    };
    let mut lit = Lit::of(&[sheet]);

    let look = looked(&mut lit, |_| white());

    lit.decals = vec![Decal {
        turned: facing(Vec3::Z, Vec3::Y),
        half: Vec3::splat(0.2),
        leaning: Leaning {
            whole_to: FRAC_PI_4,
            gone_at: FRAC_PI_2,
        },
        ..plain(look, RED)
    }];

    let mut seen = |side: f64| {
        let lamp = Lamp {
            at: DVec3::Z * side * 10.0,
            ..overhead()
        };

        lit.nits(
            &[lamp],
            NIGHT,
            held(
                DVec3::Z * side,
                Vec3::NEG_Z * side as f32,
                Vec3::Y,
                NO_STOPS,
            ),
            1,
        )
    };

    let [before, behind] = [seen(1.0), seen(-1.0)];

    assert!(before.x > 1.0 && before.y < 0.05, "{before}");
    assert!(
        (behind.x - behind.y).abs() < 1e-4 && behind.y > 1.0,
        "{behind}"
    );

    lit.heard_nothing();
}
