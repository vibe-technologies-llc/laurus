use std::time::Duration;

use glam::{DVec3, Vec3};
use laurus_color::{ImageDescription, Luminances, Primaries, Transfer};
use laurus_platform::Size;
use laurus_render::{
    Area, Corner, Cover, Effort, Error, Exposure, Gpu, Outlined, Outlines, Overlay, Piece,
    Placings, Scene, SheetId, Sheets, Shot, Sky, Standing, Studio, Validation, View, World,
};

use crate::{
    gpu_is_skipped,
    lighting::{Lit, NIGHT, NO_STOPS, Square, held, matt},
};

const WHOLE: Size = Size {
    width: 64,
    height: 32,
};
const WORLD_IN: Area = Area {
    at: [32, 8],
    size: Size {
        width: 24,
        height: 16,
    },
};
const PLAIN: SheetId = SheetId(1);
const SRGB: ImageDescription = ImageDescription {
    transfer: Transfer::Srgb,
    ..ImageDescription::UNDESCRIBED
};
const WIDE: ImageDescription = ImageDescription {
    primaries: Primaries::BT2020,
    transfer: Transfer::Pq,
    luminances: Luminances {
        minimum: 0.005,
        maximum: 1000.0,
        reference: 200.0,
    },
    target: None,
};

fn square(from: [f32; 2], to: [f32; 2], colour: [f32; 4]) -> [Corner; 4] {
    [from, [to[0], from[1]], to, [from[0], to[1]]].map(|at| Corner {
        at,
        within: [0.5, 0.5],
        colour,
    })
}

fn pixel(of: &[[f32; 4]], x: u32, y: u32) -> [f32; 3] {
    let [red, green, blue, _] = of[(y * WHOLE.width + x) as usize];

    [red, green, blue]
}

fn near(found: [f32; 3], wanted: [f32; 3]) -> bool {
    found
        .iter()
        .zip(wanted)
        .all(|(found, wanted)| (found - wanted).abs() < 0.004)
}

#[test]
fn what_is_laid_over_the_world_covers_it_and_the_world_keeps_to_its_place() {
    if gpu_is_skipped() {
        return;
    }

    let gpu = Gpu::without_a_window(c"laurus tests", Validation::Required).expect("a device");

    let world = World::new(&gpu).expect("a world");
    let mut studio = Studio::new(&gpu).expect("a studio");
    let mut sheets = Sheets::new(&gpu);
    let one = Size {
        width: 1,
        height: 1,
    };

    sheets.put(PLAIN, one, &[[255; 4]]).expect("a sheet");

    let corners = [
        square([0.0, 0.0], [16.0, 32.0], [1.0, 0.0, 0.0, 1.0]),
        square(
            [32.0, 0.0],
            [40.0, 32.0],
            [64.0, 64.0, 64.0, 128.0].map(|part| part / 255.0),
        ),
        square([48.0, 0.0], [64.0, 32.0], [0.0, 0.0, 1.0, 1.0]),
    ];
    let indices: Vec<u32> = (0..3)
        .flat_map(|of| [0, 1, 2, 0, 2, 3].map(|corner| of * 4 + corner))
        .collect();
    let pieces = [
        Piece {
            first_index: 0,
            indices: 12,
            sheet: PLAIN,
            within: Area::whole(WHOLE),
            stands: None,
        },
        Piece {
            first_index: 12,
            indices: 6,
            sheet: PLAIN,
            within: Area {
                at: [48, 0],
                size: Size {
                    width: 1000,
                    height: 4,
                },
            },
            stands: None,
        },
    ];

    let overlay = Overlay {
        corners: corners.as_flattened(),
        indices: &indices,
        pieces: &pieces,
        sheets: &sheets,
    };
    let looking_up = Shot {
        scene: Scene {
            placings: &Placings::new(),
            lamps: &[],
            sky: Sky::default(),
            fog: None,
            ..Scene::default()
        },
        view: View {
            position: DVec3::ZERO,
            toward: Vec3::Y,
            up: Vec3::NEG_Z,
            vertical_field: 1.0,
            exposure: Exposure::Held { stops: -9.0 },
            white: None,
            flat: None,
        },
        effort: Effort::REFERENCE,
        size: WORLD_IN.size,
        since_the_last: Duration::MAX,
        reveals: None,
    };

    let mut laid = |overlays: &[Overlay<'_>], pixels: &ImageDescription| {
        let cover = Cover {
            world_in: WORLD_IN,
            overlays,
            outlines: Outlines::default(),
        };

        studio
            .filmed_under(&world, [looking_up], pixels, Some((&cover, WHOLE)))
            .map(|filmed| filmed.developed)
    };

    let first_two = Overlay {
        pieces: &pieces[..2],
        ..overlay
    };
    let last = Overlay {
        pieces: &pieces[2..],
        ..overlay
    };

    let shown_at_once = laid(&[overlay], &SRGB).expect("a picture");
    let shown_one_by_one = laid(&[first_two, last], &SRGB).expect("a picture");

    assert_eq!(shown_at_once, shown_one_by_one);

    let mut seen = |overlay: &Overlay<'_>, pixels: &ImageDescription| laid(&[*overlay], pixels);

    let shown = seen(&overlay, &SRGB).expect("a picture");
    let bare = pixel(&shown, 44, 20);
    let veiled = pixel(&shown, 36, 20);

    assert!(near(pixel(&shown, 8, 20), [1.0, 0.0, 0.0]));
    assert!(near(pixel(&shown, 20, 20), [0.0; 3]));
    assert!(near(pixel(&shown, 50, 2), [0.0, 0.0, 1.0]));
    assert!(near(pixel(&shown, 60, 20), [0.0; 3]));
    assert!(near(pixel(&shown, 44, 2), [0.0; 3]));
    assert!(near(pixel(&shown, 36, 2), [64.0 / 255.0; 3]));
    assert!(bare[2] > 0.1, "{bare:?}");
    assert!(
        near(
            veiled,
            bare.map(|under| 64.0 / 255.0 + under * (1.0 - 128.0 / 255.0))
        ),
        "{bare:?} {veiled:?}"
    );

    let wide = seen(&overlay, &WIDE).expect("a picture");
    let [red, green, blue] = pixel(&wide, 8, 20);

    assert!(red > green && green > blue && blue > 0.05, "{red} {green}");

    let of_nothing = [Piece {
        sheet: SheetId(2),
        ..pieces[0]
    }];
    let too_far = [Piece {
        first_index: 12,
        indices: 9,
        ..pieces[0]
    }];

    assert!(matches!(
        seen(
            &Overlay {
                pieces: &of_nothing,
                ..overlay
            },
            &SRGB
        ),
        Err(Error::NoSuchSheet { sheet: SheetId(2) })
    ));
    assert!(matches!(
        seen(
            &Overlay {
                pieces: &too_far,
                ..overlay
            },
            &SRGB
        ),
        Err(Error::PieceOutOfItsIndices { held: 18, .. })
    ));

    let empty = seen(
        &Overlay {
            pieces: &[],
            ..overlay
        },
        &SRGB,
    )
    .expect("a picture");

    assert!(near(pixel(&empty, 44, 20), bare));
    assert!(near(pixel(&empty, 8, 20), [0.0; 3]));
    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}

#[test]
fn a_colour_brighter_than_white_or_wider_than_bt709_is_shown_as_far_as_the_display_goes() {
    if gpu_is_skipped() {
        return;
    }

    let lit = Lit::of(&[]);

    let mut sheets = Sheets::new(&lit.gpu);
    let mut studio = Studio::new(&lit.gpu).expect("a studio");
    let one = Size {
        width: 1,
        height: 1,
    };

    sheets.put(PLAIN, one, &[[255; 4]]).expect("a sheet");

    let shot = Shot {
        scene: Scene {
            placings: &Placings::new(),
            lamps: &[],
            sky: NIGHT,
            fog: None,
            ..Scene::default()
        },
        view: held(DVec3::ZERO, Vec3::NEG_Z, Vec3::Y, NO_STOPS),
        effort: Effort::REFERENCE,
        size: WORLD_IN.size,
        since_the_last: Duration::MAX,
        reveals: None,
    };

    let mut shown = |light: [f64; 3], pixels: &ImageDescription| {
        let [red, green, blue] = light.map(|part| Transfer::Srgb.encoded(part) as f32);

        let overlay = Overlay {
            corners: &square([0.0, 0.0], [64.0, 32.0], [red, green, blue, 1.0]),
            indices: &[0, 1, 2, 0, 2, 3],
            pieces: &[Piece {
                first_index: 0,
                indices: 6,
                sheet: PLAIN,
                within: Area::whole(WHOLE),
                stands: None,
            }],
            sheets: &sheets,
        };
        let cover = Cover {
            world_in: WORLD_IN,
            overlays: &[overlay],
            outlines: Outlines::default(),
        };
        let filmed = studio
            .filmed_under(&lit.world, [shot], pixels, Some((&cover, WHOLE)))
            .expect("a picture");

        pixel(&filmed.developed, 8, 16)
    };
    let signalled = |light: [f64; 3], pixels: &ImageDescription| {
        light.map(|part| {
            let nits = part * pixels.luminances.reference / 10_000.0;

            pixels.transfer.encoded(match pixels.transfer {
                Transfer::Pq => nits,
                _ => part,
            }) as f32
        })
    };

    let orange = [3.0, 1.5, 0.75];
    let in_bt2020 = Primaries::BT709
        .to(Primaries::BT2020)
        .expect("primaries that can be told apart");
    let green_of_bt2020 = Primaries::BT2020
        .to(Primaries::BT709)
        .expect("primaries that can be told apart")
        * [0.0, 1.0, 0.0];

    assert!(green_of_bt2020[0] < -0.1);
    assert!(near(
        shown(orange, &SRGB),
        signalled([1.0, 0.5, 0.25], &SRGB)
    ));
    assert!(near(
        shown(orange, &WIDE),
        signalled(in_bt2020 * orange, &WIDE)
    ));

    let [red, green, blue] = shown(green_of_bt2020, &WIDE);
    let [black, full, _] = signalled([0.001, 1.0, 0.0], &WIDE);

    assert!((green - full).abs() < 0.004, "{green} {full}");
    assert!(red.max(blue) < black, "{red} {blue}");

    let [red, green, blue] = shown(green_of_bt2020, &SRGB);

    assert!(near([red, green, blue], [0.0, 1.0, blue]), "{red} {green}");
    assert!((0.2..0.7).contains(&blue), "{blue}");

    lit.heard_nothing();
}

#[test]
fn what_stands_in_the_world_hides_behind_what_is_nearer() {
    if gpu_is_skipped() {
        return;
    }

    let wall = Square {
        centre: Vec3::new(-1.0, 0.0, -3.0),
        right: Vec3::X,
        up: Vec3::Y * 4.0,
        material: matt(0.0, 0.0),
    };
    let mut lit = Lit::of(&[wall]);

    let mut sheets = Sheets::new(&lit.gpu);
    let one = Size {
        width: 1,
        height: 1,
    };

    sheets.put(PLAIN, one, &[[255; 4]]).expect("a sheet");

    let shot = Shot {
        scene: Scene {
            placings: &lit.placings,
            lamps: &[],
            sky: NIGHT,
            fog: None,
            ..Scene::default()
        },
        view: held(DVec3::ZERO, Vec3::NEG_Z, Vec3::Y, NO_STOPS),
        effort: Effort::REFERENCE,
        size: WORLD_IN.size,
        since_the_last: Duration::MAX,
        reveals: None,
    };

    let stands = |ahead, left_behind| Some(Standing { ahead, left_behind });

    for (stands, left, right) in [
        (None, 1.0, 1.0),
        (stands(2.0, 0.0), 1.0, 1.0),
        (stands(4.0, 0.0), 0.0, 1.0),
        (stands(4.0, 1.0), 1.0, 1.0),
    ] {
        let overlay = Overlay {
            corners: &square([0.0, 0.0], [64.0, 32.0], [1.0; 4]),
            indices: &[0, 1, 2, 0, 2, 3],
            pieces: &[Piece {
                first_index: 0,
                indices: 6,
                sheet: PLAIN,
                within: WORLD_IN,
                stands,
            }],
            sheets: &sheets,
        };
        let cover = Cover {
            world_in: WORLD_IN,
            overlays: &[overlay],
            outlines: Outlines::default(),
        };

        let shown = lit
            .studio
            .filmed_under(&lit.world, [shot], &SRGB, Some((&cover, WHOLE)))
            .expect("a picture")
            .developed;

        assert!(near(pixel(&shown, 36, 16), [left; 3]), "{stands:?}");
        assert!(near(pixel(&shown, 52, 16), [right; 3]), "{stands:?}");
    }

    lit.heard_nothing();
}

#[test]
fn what_is_outlined_has_a_line_around_all_of_it_and_a_fainter_one_where_it_is_hidden() {
    if gpu_is_skipped() {
        return;
    }

    let upright = |x: f32, z: f32, half: f32| Square {
        centre: Vec3::new(x, 0.0, z),
        right: Vec3::X * half,
        up: Vec3::Y * half,
        material: matt(0.0, 0.0),
    };
    let mut lit = Lit::of(&[upright(0.0, -4.0, 1.0), upright(1.6, -2.0, 1.5)]);

    let shot = Shot {
        scene: Scene {
            placings: &lit.placings,
            lamps: &[],
            sky: NIGHT,
            fog: None,
            ..Scene::default()
        },
        view: View {
            vertical_field: 1.0,
            ..held(DVec3::ZERO, Vec3::NEG_Z, Vec3::Y, NO_STOPS)
        },
        effort: Effort::REFERENCE,
        size: WHOLE,
        since_the_last: Duration::MAX,
        reveals: None,
    };
    let mut lined = |of: &[Outlined], colours: &[[u8; 4]]| {
        let cover = Cover {
            world_in: Area::whole(WHOLE),
            overlays: &[],
            outlines: Outlines {
                colours,
                of,
                wide: 1.0,
            },
        };

        lit.studio
            .filmed_under(&lit.world, [shot], &SRGB, Some((&cover, WHOLE)))
            .expect("a picture")
            .developed
    };
    let along_the_middle = |shown: &[[f32; 4]]| -> Vec<u32> {
        (0..WHOLE.width)
            .filter(|x| pixel(shown, *x, WHOLE.height / 2)[1] > 0.02)
            .collect()
    };

    let first = Outlined {
        placing: 0,
        outline: 0,
    };
    let alone = lined(&[first], &[[0, 255, 0, 255]]);
    let lines = along_the_middle(&alone);
    let [left, right] = [lines[0], lines[lines.len() - 1]];

    assert!(
        left < WHOLE.width / 2 && right > WHOLE.width / 2,
        "{lines:?}"
    );
    assert!(near(pixel(&alone, (left + right) / 2, 16), [0.0; 3]));
    assert!(near(pixel(&alone, left, 16), [0.0, 0.5, 0.0]), "{lines:?}");
    assert!(
        near(pixel(&alone, right, 16), [0.0, 0.15, 0.0]),
        "{lines:?}"
    );

    let nothing = lined(
        &[Outlined {
            placing: 7,
            outline: 0,
        }],
        &[[0, 255, 0, 255]],
    );
    let of_no_colour = lined(
        &[Outlined {
            placing: 0,
            outline: 3,
        }],
        &[[0, 255, 0, 255]],
    );

    assert!(along_the_middle(&nothing).is_empty());
    assert!(along_the_middle(&of_no_colour).is_empty());

    lit.heard_nothing();
}
