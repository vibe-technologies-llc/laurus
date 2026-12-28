use std::{array::from_fn, iter::repeat_n, time::Duration};

use glam::{DVec3, Vec3};
use laurus_color::{
    Expects, Grade, GradingTable, ImageDescription, Luminances, Primaries, Runs, Transfer,
    Vignette, developing,
};
use laurus_platform::Size;
use laurus_render::{
    Area, Aspect, Corner, Cover, Effort, EyeId, Eyes, Filmed, Glance, Grading, Outlines, Overlay,
    ParcelId, Piece, Reveal, Scene, SheetId, Sheets, Shot, Shows, TableId, Tables, View,
};

use crate::{
    gpu_is_skipped,
    lighting::{Lit, NIGHT, NO_STOPS, Square, held, matt},
};

const PICTURE: Size = Size {
    width: 32,
    height: 24,
};
const WIDE: Size = Size {
    width: 96,
    height: 32,
};
const SDR: ImageDescription = ImageDescription {
    transfer: Transfer::Srgb,
    ..ImageDescription::UNDESCRIBED
};
const HDR: ImageDescription = ImageDescription {
    primaries: Primaries::BT709,
    transfer: Transfer::Pq,
    luminances: Luminances {
        minimum: 0.005,
        maximum: 1000.0,
        reference: 200.0,
    },
    target: None,
};
const PATCHES: [Vec3; 6] = [
    Vec3::splat(0.004),
    Vec3::splat(0.1),
    Vec3::new(0.24, 0.15, 0.1),
    Vec3::new(0.09, 0.13, 0.2),
    Vec3::new(0.09, 0.14, 0.06),
    Vec3::splat(0.3),
];
const BRIGHT_PATCHES: [Vec3; 3] = [
    Vec3::splat(0.55),
    Vec3::new(1.1, 0.8, 0.5),
    Vec3::splat(8.0),
];
const APART: f32 = 20.0;
const ONE: TableId = TableId(1);
const OTHER: TableId = TableId(2);
const PLAIN: SheetId = SheetId(1);
const BESIDE: EyeId = EyeId(1);
const OFF_BY: f64 = 2e-3;
const HELD_BACK_ABOVE: f64 = 0.5;
const DRAWN_IN_BELOW: f64 = 0.16;
const NOTHING_SAID: Grade = Grade::NEUTRAL;

fn of_patches(patches: &[Vec3]) -> Lit {
    let squares: Vec<Square> = patches
        .iter()
        .zip(0..)
        .map(|(nits, number)| {
            let mut material = matt(0.0, 0.0);

            material.nits.factor = *nits;

            Square {
                centre: Vec3::X * number as f32 * APART,
                right: Vec3::X * 3.0,
                up: Vec3::Y * 3.0,
                material,
            }
        })
        .collect();

    Lit::of(&squares).seen_at(PICTURE)
}

fn before(patch: usize) -> View {
    let across = f64::from(patch as f32 * APART);

    held(DVec3::new(across, 0.0, 2.0), Vec3::NEG_Z, Vec3::Y, NO_STOPS)
}

fn wearing(grading: Grading, view: View) -> View {
    View {
        grade: grading,
        ..view
    }
}

const fn made(grade: Grade) -> Grading {
    Grading {
        grade,
        ..Grading::NONE
    }
}

fn led_by(table: TableId) -> Grading {
    Grading {
        tables: Tables::of(table, 1.0),
        ..Grading::NONE
    }
}

fn filmed(
    lit: &mut Lit,
    views: impl IntoIterator<Item = View>,
    size: Size,
    pixels: &ImageDescription,
) -> Filmed {
    let shots = views.into_iter().map(|view| Shot {
        scene: Scene {
            placings: &lit.placings,
            sky: NIGHT,
            ..Scene::default()
        },
        view,
        effort: Effort::REFERENCE,
        size,
        since_the_last: Duration::MAX,
        reveals: None,
    });

    lit.studio
        .filmed(&lit.world, shots, pixels)
        .expect("frames that ran")
}

fn shown_at(
    lit: &mut Lit,
    view: View,
    (size, [across, down]): (Size, [u32; 2]),
    pixels: &ImageDescription,
) -> [f64; 3] {
    let found = filmed(lit, [view], size, pixels).developed;
    let [red, green, blue, _] = found[(down * size.width + across) as usize];

    let of_reference = match pixels.transfer {
        Transfer::Pq => Transfer::PQ_PEAK_NITS / pixels.luminances.reference,
        _ => 1.0,
    };

    [red, green, blue].map(|part| pixels.transfer.decoded(f64::from(part)) * of_reference)
}

fn shown(lit: &mut Lit, view: View, pixels: &ImageDescription) -> [f64; 3] {
    let middle = [PICTURE.width / 2, PICTURE.height / 2];

    shown_at(lit, view, (PICTURE, middle), pixels)
}

fn with_a_contrast(light: [f64; 3], by: f64) -> [f64; 3] {
    let brightest = light.into_iter().fold(0.0, f64::max);

    if brightest <= 0.0 {
        return light.map(|part| part.max(0.0));
    }

    let times = (brightest / developing::MIDDLE_GREY).powf(by - 1.0);

    light.map(|part| part * times)
}

fn as_developed(light: [f64; 3]) -> [f64; 3] {
    let there = Primaries::WORKING.to(Primaries::BT709).expect("a matrix");

    with_a_contrast(
        there * light.map(|part| part.max(0.0)),
        developing::CONTRAST,
    )
}

fn before_it_is_developed(shown: [f64; 3]) -> [f64; 3] {
    let back = Primaries::BT709.to(Primaries::WORKING).expect("a matrix");

    back * with_a_contrast(shown, 1.0 / developing::CONTRAST)
}

fn is_close(found: [f64; 3], wanted: [f64; 3], off_by: f64) -> bool {
    (0..3).all(|part| (found[part] - wanted[part]).abs() < off_by)
}

fn is_shown_as_it_is(light: [f64; 3]) -> bool {
    let brightest = light.into_iter().fold(0.0, f64::max);
    let least = light.into_iter().fold(f64::INFINITY, f64::min);

    brightest <= HELD_BACK_ABOVE && least >= brightest * DRAWN_IN_BELOW
}

fn holds_to(lit: &mut Lit, grading: Grading, wanted: impl Fn([f64; 3]) -> [f64; 3]) {
    let mut held_to_it = 0;

    for patch in 0..PATCHES.len() {
        let light = before_it_is_developed(shown(lit, before(patch), &SDR));
        let wanted = as_developed(wanted(light));

        if !is_shown_as_it_is(wanted) {
            continue;
        }

        let found = shown(lit, wearing(grading, before(patch)), &SDR);

        assert!(
            is_close(found, wanted, OFF_BY),
            "{patch}: {found:?} for {wanted:?}"
        );

        held_to_it += 1;
    }

    assert!(held_to_it >= 2, "{held_to_it} patches could be compared");
}

fn a_table(runs: Runs, across: u32, gives: impl Fn([f32; 3]) -> [f32; 3]) -> GradingTable {
    let share = |step: u32| step as f32 / (across - 1) as f32;

    let nodes = match runs {
        Runs::AlongEachChannel => (0..across).map(|step| gives([share(step); 3])).collect(),
        Runs::ThroughACube => (0..across.pow(3))
            .map(|at| {
                gives([
                    share(at % across),
                    share(at / across % across),
                    share(at / across.pow(2)),
                ])
            })
            .collect(),
    };

    GradingTable::of(runs, across, [[0.0; 3], [1.0; 3]], nodes).expect("a table")
}

fn takes_in(lit: &mut Lit, id: TableId, table: &GradingTable, expects: Expects) -> ParcelId {
    let mut loader = lit.world.loader();

    loader.table(id, table, expects).expect("a table put up");

    let parcel = loader.parcel().expect("a parcel");

    lit.world.take_in(parcel).expect("a parcel taken in")
}

fn bent([red, green, blue]: [f32; 3]) -> [f32; 3] {
    [
        red * 0.9 + green * 0.1,
        green * green * 0.4 + green * 0.6,
        blue * 0.8 + red * 0.05 + 0.02,
    ]
}

#[test]
fn a_neutral_grade_and_a_table_that_is_not_there_leave_the_picture_as_it_is_to_the_bit() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = of_patches(&PATCHES);
    let asks_for_nothing = Grading {
        vignette: Vignette {
            strength: 0.0,
            reach: 0.2,
        },
        tables: Tables::of(ONE, 1.0),
        ..Grading::NONE
    };

    for pixels in [SDR, HDR] {
        let [plain, neutral, moved] = [
            Grading::NONE,
            asks_for_nothing,
            made(Grade {
                contrast: 1.1,
                ..NOTHING_SAID
            }),
        ]
        .map(|grading| filmed(&mut lit, [wearing(grading, before(2))], PICTURE, &pixels).developed);

        assert_eq!(plain, neutral);
        assert_ne!(plain, moved);
    }

    lit.heard_nothing();
}

#[test]
fn each_control_leads_known_patches_to_where_it_is_worked_out_to_lead_them() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = of_patches(&PATCHES);
    let grades = [
        Grade {
            lift: [0.1, 0.05, 0.0],
            ..NOTHING_SAID
        },
        Grade {
            gamma: [1.2, 0.8, 1.0],
            ..NOTHING_SAID
        },
        Grade {
            gain: [1.3, 0.9, 0.6],
            ..NOTHING_SAID
        },
        Grade {
            contrast: 1.4,
            ..NOTHING_SAID
        },
        Grade {
            saturation: 0.2,
            ..NOTHING_SAID
        },
        Grade {
            warmth: 0.6,
            ..NOTHING_SAID
        },
        Grade {
            tint: -0.4,
            ..NOTHING_SAID
        },
        Grade {
            lift: [0.02, 0.0, 0.04],
            gamma: [1.05, 1.0, 0.95],
            gain: [1.0, 0.95, 0.9],
            contrast: 1.1,
            saturation: 0.8,
            warmth: -0.3,
            tint: 0.1,
        },
    ];

    for grade in grades {
        holds_to(&mut lit, made(grade), |light| {
            grade.graded(light).expect("a grade")
        });
    }

    lit.heard_nothing();
}

#[test]
fn without_saturation_what_is_seen_under_the_white_of_a_lamp_is_grey_all_the_same() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = of_patches(&PATCHES);
    let under_a_lamp = View {
        white: Some(3200.0),
        ..before(2)
    };
    let grey = made(Grade {
        saturation: 0.0,
        ..NOTHING_SAID
    });
    let barely = made(Grade {
        saturation: 1.0001,
        ..NOTHING_SAID
    });

    let [red, green, blue] = shown(&mut lit, wearing(grey, under_a_lamp), &SDR);
    let plain = shown(&mut lit, under_a_lamp, &SDR);
    let graded = shown(&mut lit, wearing(barely, under_a_lamp), &SDR);

    assert!((red - green).abs() < 1e-4 && (blue - green).abs() < 1e-4);
    assert!(green > 0.05);
    assert!(is_close(plain, graded, OFF_BY), "{plain:?} {graded:?}");

    lit.heard_nothing();
}

#[test]
fn a_table_of_either_kind_is_laid_as_it_is_worked_out_whatever_it_expects() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = of_patches(&PATCHES);

    for expects in Expects::ALL {
        let grey = expects.encoded(developing::MIDDLE_GREY) as f32;
        let flatter = move |code: [f32; 3]| code.map(|part| grey + (part - grey) * 0.5);

        for (runs, across) in [(Runs::AlongEachChannel, 33), (Runs::ThroughACube, 9)] {
            let table = a_table(runs, across, flatter);

            takes_in(&mut lit, ONE, &table, expects);

            holds_to(&mut lit, led_by(ONE), |light| {
                table.led(expects, light).expect("a matrix")
            });
        }
    }

    lit.heard_nothing();
}

#[test]
fn a_table_with_a_curve_before_its_cube_is_laid_as_it_is_worked_out() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = of_patches(&PATCHES);
    let shaper = [[-0.25; 3], [1.25; 3]];
    let nodes = (0..33)
        .map(|step| {
            let code = step as f32 / 32.0 * 1.5 - 0.25;

            [
                code * 0.8 + code * code * 0.2,
                code,
                code * 1.1 - code * code * 0.1,
            ]
        })
        .collect();

    let curve = GradingTable::of(Runs::AlongEachChannel, 33, shaper, nodes).expect("a curve");
    let table = a_table(Runs::ThroughACube, 9, bent)
        .after(curve)
        .expect("a curve before a cube");

    for expects in Expects::ALL {
        takes_in(&mut lit, ONE, &table, expects);

        holds_to(&mut lit, led_by(ONE), |light| {
            table.led(expects, light).expect("a matrix")
        });
    }

    lit.heard_nothing();
}

#[test]
fn two_tables_half_way_give_the_mean_of_what_each_gives() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = of_patches(&PATCHES);
    let dim = a_table(Runs::ThroughACube, 5, |code| code.map(|part| part * 0.7));
    let turned = a_table(Runs::ThroughACube, 5, bent);

    takes_in(&mut lit, ONE, &dim, Expects::FinishedPicture);
    takes_in(&mut lit, OTHER, &turned, Expects::AcesCct);

    holds_to(&mut lit, led_by(ONE).between(led_by(OTHER), 0.5), |light| {
        let [dim, turned] = [
            dim.led(Expects::FinishedPicture, light),
            turned.led(Expects::AcesCct, light),
        ]
        .map(|led| led.expect("a matrix"));

        from_fn(|part| (dim[part] + turned[part]) * 0.5)
    });

    lit.heard_nothing();
}

#[test]
fn a_table_stands_in_for_one_that_is_coming_and_is_gone_once_it_is_let_go() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = of_patches(&PATCHES);
    let [dim, dimmer] =
        [0.7, 0.4].map(|by| a_table(Runs::ThroughACube, 2, |code| code.map(|part| part * by)));
    let seen = |lit: &mut Lit, table| shown(lit, wearing(led_by(table), before(1)), &SDR)[1];

    let plain = seen(&mut lit, ONE);
    let had = takes_in(&mut lit, ONE, &dim, Expects::FinishedPicture);
    let dimmed = seen(&mut lit, ONE);

    lit.world.stands_in_for(OTHER, ONE);

    let meanwhile = seen(&mut lit, OTHER);

    takes_in(&mut lit, OTHER, &dimmer, Expects::FinishedPicture);

    let come = seen(&mut lit, OTHER);
    let replaced = takes_in(&mut lit, ONE, &dimmer, Expects::FinishedPicture);

    lit.world.let_go(had);

    let written_again = seen(&mut lit, ONE);

    lit.world.let_go(replaced);

    let gone = seen(&mut lit, ONE);

    assert!(dimmed < plain * 0.7);
    assert_eq!(meanwhile, dimmed);
    assert!(come < dimmed * 0.7);
    assert_eq!(written_again, come);
    assert_eq!(gone, plain);

    lit.heard_nothing();
}

#[test]
fn a_grade_holds_in_hdr_as_it_does_in_sdr_and_only_what_is_near_white_parts() {
    if gpu_is_skipped() {
        return;
    }

    let patches: Vec<Vec3> = PATCHES.into_iter().chain(BRIGHT_PATCHES).collect();
    let mut lit = of_patches(&patches);
    let table = a_table(Runs::ThroughACube, 17, bent);

    takes_in(&mut lit, ONE, &table, Expects::FinishedPicture);

    let grading = Grading {
        grade: Grade {
            lift: [0.02, 0.0, 0.03],
            gain: [1.1, 1.0, 0.9],
            contrast: 1.15,
            saturation: 0.85,
            warmth: 0.2,
            ..NOTHING_SAID
        },
        tables: Tables::of(ONE, 0.6),
        ..Grading::NONE
    };
    let mut below = 0;

    for patch in 0..patches.len() {
        let view = wearing(grading, before(patch));
        let [narrow, wide] = [SDR, HDR].map(|pixels| shown(&mut lit, view, &pixels));

        let brightest = wide.into_iter().fold(0.0, f64::max);

        if brightest <= 0.5 {
            assert!(is_close(narrow, wide, 1e-3), "{narrow:?} {wide:?}");

            below += 1;
        } else if brightest <= 1.0 {
            assert!(is_close(narrow, wide, 0.18), "{narrow:?} {wide:?}");
        } else {
            assert!(narrow.iter().all(|part| *part <= 1.0 + 1e-6));
        }
    }

    assert!(below >= 4, "{below} patches lie under half of white");

    let brightest = shown(&mut lit, wearing(grading, before(patches.len() - 1)), &HDR);

    assert!(brightest[0] > 2.0, "{brightest:?}");

    lit.heard_nothing();
}

#[test]
fn a_vignette_follows_the_shape_of_the_picture_and_leaves_its_middle() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = of_patches(&PATCHES);
    let vignette = Vignette {
        strength: 0.7,
        reach: 0.8,
    };
    let view = wearing(
        Grading {
            vignette,
            ..Grading::NONE
        },
        before(1),
    );

    let light = before_it_is_developed(shown(&mut lit, before(1), &SDR));

    for at in [
        [0, 0],
        [WIDE.width - 1, 0],
        [WIDE.width - 1, WIDE.height - 1],
        [WIDE.width / 2, 0],
        [0, WIDE.height / 2],
        [WIDE.width / 2, WIDE.height / 2],
        [20, 9],
    ] {
        let left = vignette.left_at([
            (f64::from(at[0]) + 0.5) / f64::from(WIDE.width),
            (f64::from(at[1]) + 0.5) / f64::from(WIDE.height),
        ]);
        let found = shown_at(&mut lit, view, (WIDE, at), &SDR);
        let wanted = as_developed(light.map(|part| part * left));

        assert!(
            is_close(found, wanted, OFF_BY),
            "{at:?} {found:?} {wanted:?}"
        );
    }

    lit.heard_nothing();
}

#[test]
fn a_change_of_grade_starts_no_light_over_and_the_meter_never_sees_it() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = of_patches(&PATCHES);
    let eased = (0..6).map(|frame| {
        wearing(
            made(Grade {
                gain: [1.0 + frame as f32 * 0.2; 3],
                ..NOTHING_SAID
            }),
            before(2),
        )
    });

    let plain = filmed(&mut lit, repeat_n(before(2), 6), PICTURE, &SDR);
    let graded = filmed(&mut lit, eased, PICTURE, &SDR);

    assert_eq!(plain.light, graded.light);
    assert_ne!(plain.developed, graded.developed);

    lit.heard_nothing();
}

#[test]
fn what_is_laid_over_the_world_and_a_part_of_the_picture_shown_alone_are_not_graded() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = of_patches(&PATCHES);

    let mut sheets = Sheets::new(&lit.gpu);
    let a_texel = Size {
        width: 1,
        height: 1,
    };

    sheets.put(PLAIN, a_texel, &[[255; 4]]).expect("a sheet");

    let [half, foot] = [PICTURE.width as f32 / 2.0, PICTURE.height as f32];

    let corners = [[0.0, 0.0], [half, 0.0], [half, foot], [0.0, foot]].map(|at| Corner {
        at,
        within: [0.5, 0.5],
        colour: [0.4, 0.3, 0.2, 1.0],
    });
    let pieces = [Piece {
        first_index: 0,
        indices: 6,
        shows: Shows::Sheet(PLAIN),
        within: Area::whole(PICTURE),
        stands: None,
    }];

    let cover = Cover {
        world_in: Area::whole(PICTURE),
        overlays: &[Overlay {
            corners: &corners,
            indices: &[0, 1, 2, 0, 2, 3],
            pieces: &pieces,
            sheets: &sheets,
        }],
        outlines: Outlines::default(),
        helped: None,
        glances: &[],
    };

    let mut seen = |grading, reveals: Option<Reveal>| {
        let shot = Shot {
            scene: Scene {
                placings: &lit.placings,
                sky: NIGHT,
                ..Scene::default()
            },
            view: wearing(grading, before(2)),
            effort: Effort::REFERENCE,
            size: PICTURE,
            since_the_last: Duration::MAX,
            reveals,
        };

        lit.studio
            .filmed_under(&lit.world, [shot], &SDR, Some((&cover, PICTURE)))
            .expect("a picture")
            .developed
    };
    let grading = Grading {
        grade: Grade {
            gain: [0.2, 1.0, 2.0],
            ..NOTHING_SAID
        },
        vignette: Vignette {
            strength: 1.0,
            reach: 1.0,
        },
        ..Grading::NONE
    };

    let [plain, graded] = [Grading::NONE, grading].map(|grading| seen(grading, None));
    let [bare, bare_graded] =
        [Grading::NONE, grading].map(|grading| seen(grading, Some(Reveal::of(Aspect::Normals))));

    let halves = |found: &[[f32; 4]]| -> [Vec<[f32; 4]>; 2] {
        let across = PICTURE.width as usize;

        [0, across / 2].map(|from| {
            found
                .chunks(across)
                .flat_map(|line| &line[from..from + across / 2])
                .copied()
                .collect()
        })
    };

    let [[under_it, beside_it], [graded_under_it, graded_beside_it]] =
        [&plain, &graded].map(|found| halves(found));

    assert_eq!(under_it, graded_under_it);
    assert_ne!(beside_it, graded_beside_it);
    assert_eq!(bare, bare_graded);

    lit.heard_nothing();
}

#[test]
fn another_eye_wears_the_grade_of_its_own_view_and_is_drawn_anew_when_that_changes() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = of_patches(&PATCHES);
    let mut others = Eyes::new();
    let grading = made(Grade {
        gain: [2.0, 1.0, 0.5],
        ..NOTHING_SAID
    });

    let mut seen = |grading| {
        let glances = [Glance {
            eye: BESIDE,
            world: None,
            shot: Shot {
                scene: Scene {
                    placings: &lit.placings,
                    sky: NIGHT,
                    ..Scene::default()
                },
                view: wearing(grading, before(1)),
                effort: Effort::REFERENCE,
                size: PICTURE,
                since_the_last: Duration::MAX,
                reveals: None,
            },
            one_frame_in: 1,
            rests_after: Some(1),
        }];

        for _ in 0..3 {
            lit.studio
                .sees_beside(&lit.world, &mut others, &glances, &SDR)
                .expect("what another sees");
        }

        let picture = lit
            .studio
            .seen_in_halves_by(&others, BESIDE)
            .expect("a graph that ran")
            .expect("a picture");

        (picture, others.drawn())
    };

    let (plain, at_rest) = seen(Grading::NONE);
    let (graded, _) = seen(grading);
    let (again, _) = seen(Grading::NONE);

    let [red, green, blue, _] = graded[graded.len() / 2];

    assert_eq!(at_rest, 0);
    assert!(red > green && green > blue);
    assert_ne!(plain, graded);
    assert_eq!(plain, again);

    lit.heard_nothing();
}

#[test]
fn a_wider_display_shows_a_picture_within_a_twentieth_of_a_narrow_one_graded_or_not() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = of_patches(&PATCHES);
    let wide = ImageDescription {
        primaries: Primaries::BT2020,
        ..HDR
    };
    let into_narrow = Primaries::BT2020.to(Primaries::BT709).expect("a matrix");
    let grading = made(Grade {
        lift: [0.02, 0.0, 0.03],
        gain: [1.1, 1.0, 0.9],
        contrast: 1.15,
        saturation: 0.85,
        warmth: 0.2,
        ..NOTHING_SAID
    });

    for patch in 0..PATCHES.len() {
        let parted = [Grading::NONE, grading].map(|grading| {
            let view = wearing(grading, before(patch));
            let narrow = shown(&mut lit, view, &SDR);
            let wide = into_narrow * shown(&mut lit, view, &wide);

            (0..3)
                .map(|part| (narrow[part] / wide[part] - 1.0).abs())
                .fold(0.0, f64::max)
        });

        assert!(parted.iter().all(|by| *by < 0.05), "{patch}: {parted:?}");
    }

    lit.heard_nothing();
}
