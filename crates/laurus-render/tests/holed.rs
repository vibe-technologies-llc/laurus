use std::{iter::repeat_n, time::Duration};

use glam::{DVec3, Mat3, Vec3};
use laurus_color::ImageDescription;
use laurus_render::{
    Area, CodeId, ColoursIn, Cover, Cut, Effort, Eye, Finish, Lamp, Lined, Loader, Material,
    MaterialId, Met, Outlined, Outlines, ParcelId, PictureHolds, Placing, Plumb, Plumbs, Reflects,
    Reworded, Scene, Shot, Sky, Stillness, TextureId, Textured, Value, View, Works,
};

use crate::{
    coded::{
        FARTHER_ONCE_RECONSTRUCTED, MIST, SIZE, SLIGHTLY_APART, a_lamp, code_of, farthest_apart,
        laid_in, picture, words,
    },
    gpu_is_skipped,
    lighting::{Lit, NIGHT, NO_STOPS, Shaders, Square, checks_too, held, loaded, matt, mean_nits},
    particles::{RASTERIZED, alike, one_at, solid},
};

const HOLED: &str = include_str!("slang/holed.slang");
const BY_A_VALUE: &str = "import laurus;\nstruct Properties { [Number(1.0, 0.0, 1.0)] float whole; };\nSurface \
                          surfaceAt(Place place, Properties my) { Surface surface = Surface(place); surface.colour = 0.8; \
                          surface.alpha = my.whole; return surface; }";
const BY_THE_CLOCK: &str = "import laurus;\nstruct Properties { [Number(1.0, 0.0, 1.0)] float whole; };\nSurface \
                            surfaceAt(Place place, Properties my) { Surface surface = Surface(place); surface.colour = 0.8; \
                            surface.alpha = place.seconds < 5.0 ? my.whole : 0.0; return surface; }";
const TEXELS_OF_A_BLOCK: u32 = 8;
const SHARE_LET_THROUGH: f32 = 0.6;
const FRAMES: usize = 8;
const FRAMES_TO_SETTLE: usize = 24;
const LATE: f64 = 9.0;

const DAY: Sky = Sky {
    toward_the_sun: Vec3::new(0.3, 0.9, 0.2),
    lux_above_the_air: 3.0,
    ..NIGHT
};

fn holes(loader: &mut Loader) -> TextureId {
    picture(loader, |x, y| {
        let is_a_hole = (x / TEXELS_OF_A_BLOCK + y / TEXELS_OF_A_BLOCK).is_multiple_of(2);

        [255, 255, 255, if is_a_hole { 0 } else { 255 }]
    })
}

fn plainly(loader: &mut Loader, lets_through: f32) -> MaterialId {
    let holes = holes(loader);

    loader
        .material(&Material {
            colour: Textured {
                factor: [0.8, 0.8, 0.8, 1.0],
                texture: Some(holes),
            },
            finish: Finish::MetalAndRoughness {
                metalness: 0.0,
                roughness: 1.0,
                texture: None,
            },
            reflects: Reflects {
                strength: Textured {
                    factor: 0.0,
                    texture: None,
                },
                ..Reflects::AS_ITS_INDEX_SAYS
            },
            cut: Cut::Below(0.5),
            lets_through,
            colours_in: ColoursIn::Bt709,
            ..matt(0.8, 0.0)
        })
        .expect("a material")
}

fn in_code(loader: &mut Loader, code: &CodeId, values: &[Value]) -> MaterialId {
    loader
        .coded(&matt(1.0, 0.0), Works { code, values })
        .expect("a material")
}

fn held_by_holes(loader: &mut Loader, lets_through: f32) -> Vec<Value> {
    let holes = holes(loader);

    [Value::Picture {
        texture: Some(holes),
        holds: PictureHolds::Colour(ColoursIn::Bt709),
    }]
    .into_iter()
    .chain(words(&[lets_through]))
    .collect()
}

fn under_a_screen(dressed: impl FnOnce(&mut Loader) -> MaterialId) -> (Lit, ParcelId, MaterialId) {
    let screen = Square {
        centre: Vec3::new(0.0, 1.2, 0.0),
        right: Vec3::X * 1.2,
        up: Vec3::new(0.0, 0.3, -1.2),
        material: matt(0.0, 0.0),
    };
    let ground = Square {
        centre: Vec3::ZERO,
        right: Vec3::X * 3.0,
        up: Vec3::NEG_Z * 3.0,
        material: matt(0.7, 0.0),
    };
    let mirror = Square {
        centre: Vec3::new(0.0, 1.5, -2.0),
        right: Vec3::X * 3.0,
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

    let mut lit = Lit::of(&[]).seen_at(SIZE);

    let mut loader = lit.world.loader();

    let material = dressed(&mut loader);
    let laid = [
        (laid_in(&mut loader, &screen, material), screen.centre),
        (loaded(&mut loader, &ground), ground.centre),
        (loaded(&mut loader, &mirror), mirror.centre),
    ];
    let parcel = lit
        .world
        .take_in(loader.parcel().expect("a parcel"))
        .expect("what was loaded");

    lit.placings = laid
        .into_iter()
        .map(|(mesh, centre)| Placing {
            whose: 0,
            mesh,
            turned: Mat3::IDENTITY,
            at: centre.as_dvec3(),
            pose: None,
            stillness: Stillness::Still,
        })
        .collect();
    lit.world.finishes_its_codes().expect("code that joins");

    (lit, parcel, material)
}

fn from_beside_it() -> View {
    View {
        vertical_field: 0.9,
        ..held(
            DVec3::new(0.6, 2.4, 3.4),
            Vec3::new(-0.15, -0.5, -1.0),
            Vec3::Y,
            NO_STOPS,
        )
    }
}

fn seen(
    lit: &mut Lit,
    (lamps, sky): (&[Lamp], Sky),
    effort: Effort,
    frames: usize,
) -> Vec<[f32; 4]> {
    lit.filmed(lamps, sky, effort, repeat_n(from_beside_it(), frames))
}

fn is_the_picture_of_the_plain_one(lets_through: f32) {
    let code = CodeId::of(&code_of(HOLED));
    let straight = Effort {
        bounces: 0,
        ..Effort::REFERENCE
    };

    let (mut plain, ..) = under_a_screen(|loader| plainly(loader, lets_through));
    let (mut coded, ..) = under_a_screen(|loader| {
        let values = held_by_holes(loader, lets_through);

        in_code(loader, &code, &values)
    });

    for lit in [&mut plain, &mut coded] {
        lit.fog = Some(MIST);
        lit.emitters = vec![vec![one_at(
            1,
            DVec3::new(0.0, 0.5, 0.4),
            alike(solid(0.3, 0.8)),
            1.0,
        )]];
    }

    let lamp = a_lamp();

    for (effort, most_apart) in [
        (straight, SLIGHTLY_APART),
        (Effort::REFERENCE, SLIGHTLY_APART),
        (Effort::LIVE, FARTHER_ONCE_RECONSTRUCTED),
        (RASTERIZED, FARTHER_ONCE_RECONSTRUCTED),
    ] {
        for light in [(&lamp[..], NIGHT), (&[], DAY)] {
            let [one, other] = [&mut plain, &mut coded].map(|lit| seen(lit, light, effort, FRAMES));

            let apart = farthest_apart(&one, &other);

            assert!(mean_nits(&one).min_element() > 0.0);
            assert!(apart <= most_apart, "{apart} apart by {effort:?}");
        }
    }

    plain.heard_nothing();
    coded.heard_nothing();
}

#[test]
fn a_surface_cut_by_its_code_is_the_picture_of_the_one_cut_by_its_texture_wherever_it_is_met() {
    if gpu_is_skipped() {
        return;
    }

    is_the_picture_of_the_plain_one(0.0);
}

#[test]
fn a_surface_whose_code_lets_light_through_is_the_picture_of_the_one_that_says_as_much() {
    if gpu_is_skipped() {
        return;
    }

    checks_too(Shaders::ThoseUsed);

    is_the_picture_of_the_plain_one(SHARE_LET_THROUGH);
}

fn light_on_the_ground(lit: &mut Lit, effort: Effort) -> f32 {
    let beneath = View {
        vertical_field: 0.3,
        ..held(
            DVec3::new(0.0, 0.8, 1.9),
            Vec3::new(0.0, -0.8, -1.9),
            Vec3::Y,
            NO_STOPS,
        )
    };

    mean_nits(&lit.filmed(
        &a_lamp(),
        NIGHT,
        effort,
        repeat_n(beneath, FRAMES_TO_SETTLE),
    ))
    .max_element()
}

#[test]
fn holes_that_come_by_a_value_or_by_the_clock_let_the_light_in_however_it_is_lit() {
    if gpu_is_skipped() {
        return;
    }

    for text in [BY_A_VALUE, BY_THE_CLOCK] {
        let code = CodeId::of(&code_of(text));

        for effort in [Effort::REFERENCE, Effort::LIVE, RASTERIZED] {
            let (mut lit, parcel, material) = under_a_screen(|loader| {
                let whole: Vec<Value> = words(&[1.0]).collect();

                in_code(loader, &code, &whole)
            });

            let shut = light_on_the_ground(&mut lit, effort);
            let tells = |lit: &mut Lit, whole: f32| {
                lit.world
                    .rewords(
                        &[Reworded {
                            by: parcel,
                            material,
                            words: &[(0, whole.to_bits())],
                        }],
                        false,
                    )
                    .expect("a word that is there");
            };

            tells(&mut lit, 0.5);

            let half = light_on_the_ground(&mut lit, effort);

            if code.code().cuts_in_time() {
                lit.world.tells_the_seconds(LATE);
            } else {
                tells(&mut lit, 0.0);
            }

            let open = light_on_the_ground(&mut lit, effort);

            assert!(
                open > shut * 3.0 && open > 0.0,
                "{open} after {shut} by {effort:?}"
            );
            assert!(
                half > shut + (open - shut) * 0.2 && half < shut + (open - shut) * 0.8,
                "{half} between {shut} and {open} by {effort:?}"
            );

            lit.heard_nothing();
        }
    }
}

#[test]
fn a_line_let_down_and_the_line_drawn_around_a_thing_go_by_the_holes_its_code_cuts() {
    const NOT_THE_SCREEN: usize = 0;

    if gpu_is_skipped() {
        return;
    }

    checks_too(Shaders::ThoseUsed);

    let code = CodeId::of(&code_of(BY_A_VALUE));

    let met_and_drawn = |whole: f32| {
        let (mut lit, ..) = under_a_screen(|loader| {
            let whole: Vec<Value> = words(&[whole]).collect();

            in_code(loader, &code, &whole)
        });
        let shot = Shot {
            scene: Scene {
                placings: &lit.placings,
                sky: NIGHT,
                ..Scene::default()
            },
            view: from_beside_it(),
            effort: Effort::REFERENCE,
            size: SIZE,
            since_the_last: Duration::MAX,
            reveals: None,
        };
        let cover = Cover {
            world_in: Area::whole(SIZE),
            overlays: &[],
            outlines: Outlines {
                lines: &[Lined {
                    colour: [0, 255, 0, 255],
                    behind: 0.3,
                }],
                of: &[Outlined {
                    placing: 0,
                    outline: 0,
                }],
                wide: 1.0,
            },
            helped: None,
            glances: &[],
        };
        let plumbs = Plumbs {
            number: 1,
            things: vec![vec![]],
            lines: vec![Plumb {
                from: DVec3::new(0.1, 2.0, 0.1),
                toward: Vec3::NEG_Y,
                farthest: 10.0,
                climbs: 0.0,
                itself: None,
                passes: NOT_THE_SCREEN,
            }],
        };

        let sounded = lit
            .studio
            .sounds(&lit.world, &mut Eye::new(), &shot, &plumbs)
            .expect("a line let down");
        let drawn = lit
            .studio
            .filmed_under(
                &lit.world,
                [shot],
                &ImageDescription::UNDESCRIBED,
                Some((&cover, SIZE)),
            )
            .expect("a picture")
            .developed
            .iter()
            .filter(|pixel| pixel[1] > 0.02)
            .count();

        lit.heard_nothing();

        let Met::Something { gap, .. } = sounded.met[0] else {
            panic!("{sounded:?}");
        };

        (gap, drawn)
    };

    let (to_the_screen, around_it) = met_and_drawn(1.0);
    let (to_the_ground, around_nothing) = met_and_drawn(0.0);

    assert!(to_the_screen < 1.0, "{to_the_screen}");
    assert!((to_the_ground - 2.0).abs() < 0.01, "{to_the_ground}");
    assert!(around_it > 100, "{around_it}");
    assert_eq!(around_nothing, 0);
}

#[test]
fn only_code_that_speaks_of_them_cuts_lets_light_through_seep_or_has_a_sheen_a_coat_or_a_grain() {
    let plain = include_str!("slang/plain.slang");
    let soft = plain.replace("surface.glow = my.glow;", "surface.sheen = my.glow;");
    let seeping = plain.replace("surface.glow = my.glow;", "surface.seeps = my.glow.x;");
    let coated = plain.replace("surface.glow = my.glow;", "surface.coat = my.glow.x;");
    let grained = plain.replace("surface.glow = my.glow;", "surface.grain = my.glow.x;");
    let is = |text: &str| {
        let code = code_of(text);

        [
            code.cuts(),
            code.cuts_in_time(),
            code.lets_through(),
            code.sheens(),
            code.seeps(),
            code.coats(),
            code.grains(),
        ]
    };

    assert_eq!(is(HOLED), [true, false, true, false, false, false, false]);
    assert_eq!(
        is(BY_A_VALUE),
        [true, false, false, false, false, false, false]
    );
    assert_eq!(
        is(BY_THE_CLOCK),
        [true, true, false, false, false, false, false]
    );
    assert_eq!(is(&soft), [false, false, false, true, false, false, false]);
    assert_eq!(
        is(&seeping),
        [false, false, false, false, true, false, false]
    );
    assert_eq!(
        is(&coated),
        [false, false, false, false, false, true, false]
    );
    assert_eq!(
        is(&grained),
        [false, false, false, false, false, false, true]
    );
    assert_eq!(is(plain), [false; 7]);
}
