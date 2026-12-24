use std::f32::consts::PI;

use glam::{DVec3, Vec3};
use laurus_core::{Beside, Besides, Coding, Sets, packed_spot, packed_tint};
use laurus_platform::Size;
use laurus_render::{
    Coat, Cut, Effort, Error, Finish, Grain, Lamp, Loader, Material, Reflects, RoughnessIn,
    Seeping, Sheen, Texels, TextureId, Textured, View,
};

use crate::{
    gpu_is_skipped,
    lighting::{
        CORNERS, Chamber, Dressing, Lit, NIGHT, NO_STOPS, Square, down_at_the_floor, dressed,
        floor, held, loaded, matt, near,
    },
};

const TINT: Vec3 = Vec3::new(0.5, 0.25, 0.125);
const NITS: f32 = 20.0;
const WHERE_THE_MIRROR_STANDS: Vec3 = Vec3::new(3.0, 1.0, 0.0);
const ONE_SET: Beside = Beside {
    is_tinted: false,
    sets: 1,
};

const ALL_TINTED: Beside = Beside {
    is_tinted: true,
    sets: 0,
};

fn tints(of: impl Fn([f32; 2]) -> [f32; 4]) -> Vec<u8> {
    CORNERS
        .into_iter()
        .flat_map(|at| packed_tint(of(at)))
        .collect()
}

fn spots(of: impl Fn([f32; 2]) -> [f32; 2]) -> Vec<u8> {
    CORNERS
        .into_iter()
        .flat_map(|[x, y]| packed_spot(of([x * 0.5 + 0.5, y * 0.5 + 0.5])))
        .collect()
}

const fn tinted_by(bytes: &[u8]) -> Dressing<'_> {
    Dressing {
        laid: |across| across,
        besides: Besides {
            what: ALL_TINTED,
            bytes,
        },
    }
}

fn mirror() -> Square {
    let material = Material {
        finish: Finish::MetalAndRoughness {
            metalness: 1.0,
            roughness: 0.0,
            texture: None,
        },
        ..matt(1.0, 0.0)
    };

    Square {
        centre: WHERE_THE_MIRROR_STANDS,
        right: Vec3::Z * 0.17,
        up: Vec3::new(0.17, -0.17, 0.0),
        material,
    }
}

fn down_by_the_mirror() -> View {
    held(DVec3::Y, Vec3::X, Vec3::Y, NO_STOPS)
}

fn over_the_floor(x: f64) -> Lamp {
    Lamp {
        at: DVec3::new(x, 3.0, 4.0),
        toward: Vec3::NEG_Y,
        candela: Vec3::splat(1000.0),
        radius: 0.01,
        cone: None,
        pattern: None,
    }
}

fn is_by_share(found: Vec3, wanted: Vec3, share: f32) -> bool {
    (found - wanted).abs().cmple(wanted * share).all()
}

#[test]
fn the_colours_of_corners_multiply_what_is_scattered_seen_straight_and_in_a_mirror() {
    if gpu_is_skipped() {
        return;
    }

    let tint = tints(|_| TINT.extend(1.0).to_array());
    let mut lit = Lit::with(|loader| {
        let ground = floor(0.8);
        let mirror = mirror();

        vec![
            (
                dressed(loader, &ground, &tinted_by(&tint)).expect("a floor"),
                ground.centre,
            ),
            (loaded(loader, &mirror), mirror.centre),
        ]
    });

    let scattered = 1000.0 * 3.0 / 5.0_f32.powi(3) * 0.8 / PI;
    let straight = lit.nits(
        &[over_the_floor(0.0)],
        NIGHT,
        down_at_the_floor(NO_STOPS),
        4,
    );
    let mirrored = lit.nits(&[over_the_floor(3.0)], NIGHT, down_by_the_mirror(), 4);

    for found in [straight, mirrored] {
        assert!(
            is_by_share(found, TINT * scattered, 0.01),
            "{found} against {}",
            TINT * scattered
        );
    }

    lit.heard_nothing();
}

#[test]
fn the_colours_of_corners_count_again_at_every_bounce() {
    if gpu_is_skipped() {
        return;
    }

    let tint = tints(|_| TINT.extend(1.0).to_array());
    let mut lit = Lit::with(|loader| {
        Chamber {
            half: 2.0,
            material: matt(1.0, 3.0),
        }
        .squares()
        .iter()
        .map(|square| {
            (
                dressed(loader, square, &tinted_by(&tint)).expect("a wall"),
                square.centre,
            )
        })
        .collect()
    });

    let found = lit.nits(
        &[],
        NIGHT,
        held(DVec3::ZERO, Vec3::NEG_Z, Vec3::Y, NO_STOPS),
        64,
    );
    let wanted = (0..=Effort::REFERENCE.bounces as i32)
        .map(|bounce| TINT.map(|part| part.powi(bounce)) * 3.0)
        .sum::<Vec3>();

    assert!(is_by_share(found, wanted, 0.01), "{found} against {wanted}");

    lit.heard_nothing();
}

#[test]
fn between_corners_of_two_colours_lies_every_colour_between() {
    if gpu_is_skipped() {
        return;
    }

    let from_black_to_white = tints(|[x, _]| {
        let grey = x * 0.5 + 0.5;

        [grey, grey, grey, 1.0]
    });
    let mut lit = Lit::with(|loader| {
        let just_in_sight = (0.05_f32).tan();
        let ground = Square {
            right: Vec3::X * just_in_sight,
            up: Vec3::NEG_Z * just_in_sight,
            ..floor(0.8)
        };

        vec![(
            dressed(loader, &ground, &tinted_by(&from_black_to_white)).expect("a floor"),
            ground.centre,
        )]
    });

    let light = lit.shot(
        &[over_the_floor(0.0)],
        NIGHT,
        held(DVec3::Y, Vec3::NEG_Y, Vec3::NEG_Z, NO_STOPS),
        1,
    );
    let across = 48;

    let row = &light[across * 24..][..across];
    let whole = row[across - 1][1] / (1.0 - 0.5 / across as f32);

    for (column, pixel) in row.iter().enumerate() {
        let wanted = (column as f32 + 0.5) / across as f32;

        assert!(
            (pixel[1] / whole - wanted).abs() < 0.01,
            "{column}: {} against {wanted}",
            pixel[1] / whole
        );
    }

    lit.heard_nothing();
}

#[test]
fn a_corner_lets_through_by_its_alpha_what_a_texture_would() {
    if gpu_is_skipped() {
        return;
    }

    let half_of_it = tints(|[x, _]| [1.0, 1.0, 1.0, x * 0.5 + 0.5]);
    let mut lit = Lit::with(|loader| {
        let leaf = Square {
            centre: Vec3::Y * 2.0,
            right: Vec3::X * 2.0,
            up: Vec3::Z * 2.0,
            material: Material {
                cut: Cut::Below(0.5),
                ..matt(0.0, 0.0)
            },
        };
        let ground = floor(0.5);

        vec![
            (
                dressed(loader, &leaf, &tinted_by(&half_of_it)).expect("a leaf"),
                leaf.centre,
            ),
            (loaded(loader, &ground), ground.centre),
        ]
    });
    let lamp = Lamp {
        at: DVec3::new(0.0, 4.0, 0.0),
        ..over_the_floor(0.0)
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
fn light_through_a_pane_takes_on_the_colour_of_its_corners() {
    if gpu_is_skipped() {
        return;
    }

    let tint = tints(|_| TINT.extend(1.0).to_array());
    let mut lit = Lit::with(|loader| {
        let pane = Square {
            centre: Vec3::Y * 2.0,
            right: Vec3::X * 2.0,
            up: Vec3::Z * 2.0,
            material: Material {
                transmission: 1.0,
                ..matt(1.0, 0.0)
            },
        };
        let ground = floor(0.5);

        vec![
            (
                dressed(loader, &pane, &tinted_by(&tint)).expect("a pane"),
                pane.centre,
            ),
            (loaded(loader, &ground), ground.centre),
        ]
    });
    let lamp = Lamp {
        at: DVec3::new(0.0, 4.0, 0.0),
        candela: Vec3::splat(1600.0),
        ..over_the_floor(0.0)
    };

    let found = lit.nits(&[lamp], NIGHT, down_at_the_floor(NO_STOPS), 8);
    let wanted = TINT * (1600.0 / 16.0 * 0.5 / PI);

    assert!(is_by_share(found, wanted, 0.03), "{found} against {wanted}");

    lit.heard_nothing();
}

fn of_two_greys(loader: &mut Loader) -> TextureId {
    loader
        .texture(&Texels {
            coding: Coding::FourBytes,
            size: Size {
                width: 2,
                height: 1,
            },
            levels: &[[[51, 51, 51, 255], [204, 204, 204, 255]].concat()],
        })
        .expect("a texture")
}

fn glowing_by(texture: TextureId, set: u8) -> Material {
    Material {
        nits: Textured {
            factor: Vec3::splat(NITS),
            texture: Some(texture),
        },
        sets: Sets {
            glow: set,
            ..Sets::THE_CORNERS_OWN
        },
        ..matt(0.0, 0.0)
    }
}

#[test]
fn what_glows_by_coordinates_beside_its_corners_does_so_straight_in_a_mirror_and_upon_others() {
    if gpu_is_skipped() {
        return;
    }

    let bright = spots(|_| [0.75, 0.5]);
    let dressing = Dressing {
        laid: |_| [0.25, 0.5],
        besides: Besides {
            what: ONE_SET,
            bytes: &bright,
        },
    };

    for (set, share) in [(0, 0.2), (1, 0.8)] {
        let mut lit = Lit::with(|loader| {
            let texture = of_two_greys(loader);
            let ground = Square {
                material: glowing_by(texture, set),
                ..floor(0.0)
            };
            let mirror = mirror();

            vec![
                (
                    dressed(loader, &ground, &dressing).expect("a floor"),
                    ground.centre,
                ),
                (loaded(loader, &mirror), mirror.centre),
            ]
        });

        for view in [down_at_the_floor(NO_STOPS), down_by_the_mirror()] {
            let found = lit.nits(&[], NIGHT, view, 2);

            assert!(near(found, NITS * share, 0.01), "{found} by set {set}");
        }

        lit.heard_nothing();

        let half = 0.5_f32;
        let away = 4.0_f32;

        let mut upon_another = Lit::with(|loader| {
            let texture = of_two_greys(loader);
            let panel = Square {
                centre: Vec3::Y * away,
                right: Vec3::X * half,
                up: Vec3::Z * half,
                material: glowing_by(texture, set),
            };
            let ground = floor(0.5);

            vec![
                (
                    dressed(loader, &panel, &dressing).expect("a panel"),
                    panel.centre,
                ),
                (loaded(loader, &ground), ground.centre),
            ]
        });

        let found = upon_another.nits(&[], NIGHT, down_at_the_floor(NO_STOPS), 64);
        let wanted = NITS * share * 0.5 * from_the_middle_of_a_square(half, away);

        assert!(near(found, wanted, 0.02), "{found} against {wanted}");

        upon_another.heard_nothing();
    }
}

fn from_the_middle_of_a_square(half: f32, away: f32) -> f32 {
    let slant = (half * half + away * away).sqrt();

    4.0 / PI * half / slant * (half / slant).atan()
}

#[test]
fn a_mesh_is_refused_where_not_every_corner_has_what_stands_beside_it() {
    if gpu_is_skipped() {
        return;
    }

    let of_three_corners = vec![0; 24];
    let mut refused = None;

    Lit::with(|loader| {
        refused = dressed(loader, &floor(0.5), &tinted_by(&of_three_corners)).err();

        vec![(loaded(loader, &floor(0.5)), Vec3::ZERO)]
    });

    assert!(matches!(
        refused,
        Some(Error::NotBesideEveryCorner {
            bytes: 24,
            wanted: 32
        })
    ));
}

const SIDE: usize = 64;
const USES_OF_A_TEXTURE: usize = 14;
const FIRST_USE_BY_WHAT_SEEPS: usize = 7;
const FIRST_USE_BY_A_SHEEN: usize = 5;
const FIRST_USE_BY_A_COAT: usize = 10;
const USE_BY_A_GRAIN: usize = 13;

fn woven(loader: &mut Loader) -> TextureId {
    let levels: Vec<Vec<u8>> = (0..=SIDE.ilog2())
        .map(|level| {
            let across = SIDE >> level;

            (0..across * across)
                .flat_map(|texel| {
                    let [x, y] = [texel % across, texel / across];
                    let deeper = level as usize * 24;

                    let grey = |by: usize| (64 + deeper + (x * 7 + y * by) % 40) as u8;

                    [grey(3), grey(5), grey(11), grey(13)]
                })
                .collect()
        })
        .collect();

    loader
        .texture(&Texels {
            coding: Coding::FourBytes,
            size: Size {
                width: SIDE as u32,
                height: SIDE as u32,
            },
            levels: &levels,
        })
        .expect("a texture")
}

fn wearing(use_of_it: usize, texture: TextureId, set: u8) -> Material {
    let mut sets = [0; 5];
    let reflects_of_itself = match use_of_it {
        0..3 => 0.5,
        3..FIRST_USE_BY_WHAT_SEEPS | FIRST_USE_BY_A_COAT..USE_BY_A_GRAIN => 0.0,
        _ => 0.9,
    };
    let mut material = matt(reflects_of_itself, 0.0);
    let mut reflects = Reflects::AS_ITS_INDEX_SAYS;

    if let Some(kept) = sets.get_mut(use_of_it) {
        *kept = set;
    }

    let roughness = match use_of_it {
        0 => Some((texture, RoughnessIn::Green)),

        1 => {
            material.nits = Textured {
                factor: Vec3::splat(NITS),
                texture: Some(texture),
            };

            None
        }

        2 => {
            material.relief.texture = Some(texture);

            None
        }

        3 => {
            reflects.strength.texture = Some(texture);

            None
        }

        4 => {
            reflects.colour.texture = Some(texture);

            None
        }

        5 => {
            material.sheen = Some(Sheen {
                colour: Textured {
                    factor: Vec3::ONE,
                    texture: Some(texture),
                },
                colour_set: set,
                roughness: Textured {
                    factor: 0.6,
                    texture: None,
                },
                roughness_set: 0,
            });

            None
        }

        6 => {
            material.sheen = Some(Sheen {
                colour: Textured {
                    factor: Vec3::ONE,
                    texture: None,
                },
                colour_set: 0,
                roughness: Textured {
                    factor: 1.0,
                    texture: Some(texture),
                },
                roughness_set: set,
            });

            None
        }

        USE_BY_A_GRAIN => {
            material.grain = Some(Grain {
                strength: Textured {
                    factor: 1.0,
                    texture: Some(texture),
                },
                set,
                turned: 0.0,
            });

            None
        }

        FIRST_USE_BY_A_COAT.. => {
            let by_the = |use_by_it: usize, factor| {
                let is_this = use_of_it == FIRST_USE_BY_A_COAT + use_by_it;
                let held = Textured {
                    factor,
                    texture: is_this.then_some(texture),
                };

                (held, if is_this { set } else { 0 })
            };
            let (strength, strength_set) = by_the(0, 1.0);
            let (roughness, roughness_set) = by_the(1, 1.0);
            let (relief, relief_set) = by_the(2, 1.0);

            material.coat = Some(Coat {
                strength,
                strength_set,
                roughness,
                roughness_set,
                relief,
                relief_set,
            });

            None
        }

        _ => {
            let by_the = |use_by_it: usize| {
                if use_of_it == FIRST_USE_BY_WHAT_SEEPS + use_by_it {
                    (Some(texture), set)
                } else {
                    (None, 0)
                }
            };
            let (metres, metres_set) = by_the(0);
            let (share, share_set) = by_the(1);
            let (forward, forward_set) = by_the(2);

            material.seeps = Some(Seeping {
                metres: Textured {
                    factor: Vec3::splat(0.3),
                    texture: metres,
                },
                metres_set,
                share: Textured {
                    factor: 1.0,
                    texture: share,
                },
                share_set,
                forward: Textured {
                    factor: 0.9,
                    texture: forward,
                },
                forward_set,
            });

            None
        }
    };

    Material {
        finish: Finish::MetalAndRoughness {
            metalness: if matches!(use_of_it, 0 | USE_BY_A_GRAIN) {
                1.0
            } else {
                0.0
            },
            roughness: 0.6,
            texture: roughness,
        },
        index: if use_of_it < FIRST_USE_BY_A_SHEEN {
            4.0
        } else {
            1.0
        },
        reflects,
        sets: Sets::of_each(sets),
        ..material
    }
}

#[test]
fn every_use_of_a_texture_is_read_by_its_own_set_at_the_level_that_set_asks_for() {
    if gpu_is_skipped() {
        return;
    }

    const WHERE_IT_IS_READ: fn([f32; 2]) -> [f32; 2] =
        |[x, y]| [x * 60.0 + y * 9.0, y * 35.0 - x * 4.0];

    let two_sets = Beside {
        is_tinted: false,
        sets: 2,
    };
    let beside: Vec<u8> = CORNERS
        .into_iter()
        .flat_map(|[x, y]| {
            let across = [x * 0.5 + 0.5, y * 0.5 + 0.5];
            let another = across.map(|part| part * 3.0);

            [another, WHERE_IT_IS_READ(across)]
                .into_iter()
                .flat_map(packed_spot)
        })
        .collect();

    for use_of_it in 0..USES_OF_A_TEXTURE {
        let told_apart = if use_of_it < FIRST_USE_BY_WHAT_SEEPS {
            0.02
        } else {
            0.005
        };
        let seen_by = |laid, set, what, bytes| {
            let dressing = Dressing {
                laid,
                besides: Besides { what, bytes },
            };
            let mut lit = Lit::with(|loader| {
                let texture = woven(loader);
                let ground = Square {
                    material: wearing(use_of_it, texture, set),
                    ..floor(0.5)
                };
                let mirror = mirror();

                vec![
                    (
                        dressed(loader, &ground, &dressing).expect("a floor"),
                        ground.centre,
                    ),
                    (loaded(loader, &mirror), mirror.centre),
                ]
            });

            let straight = lit.shot(
                &[over_the_floor(0.0)],
                NIGHT,
                down_at_the_floor(NO_STOPS),
                1,
            );
            let mirrored = lit.shot(&[over_the_floor(3.0)], NIGHT, down_by_the_mirror(), 1);

            lit.heard_nothing();

            [straight, mirrored]
        };

        let wanted = seen_by(WHERE_IT_IS_READ, 0, Beside::NOTHING, &[][..]);
        let found = seen_by(|across| across, 2, two_sets, &beside[..]);
        let by_another = seen_by(|across| across, 1, two_sets, &beside[..]);

        for ((wanted, found), by_another) in wanted.iter().zip(&found).zip(&by_another) {
            let [found, by_another] = [found, by_another].map(|picture| apart(wanted, picture));

            assert!(found < 1e-3, "use {use_of_it}: {found}");
            assert!(by_another > told_apart, "use {use_of_it}: {by_another}");
        }
    }
}

fn apart(one: &[[f32; 4]], other: &[[f32; 4]]) -> f32 {
    let part = |pixel: &[f32; 4]| pixel[1];
    let between: f32 = one
        .iter()
        .zip(other)
        .map(|(one, other)| (part(one) - part(other)).abs())
        .sum();

    between / one.iter().map(part).sum::<f32>()
}

#[test]
fn a_surface_reflects_by_its_index_its_strength_and_its_colour_and_no_more_than_all() {
    if gpu_is_skipped() {
        return;
    }

    let by_index = (3.0_f32 / 5.0).powi(2);
    let colour = Vec3::new(1.0, 0.5, 4.0);
    let wanted = Vec3::new(by_index, by_index * 0.5, 1.0) * 0.5;

    let plain = |strength, colour| Reflects {
        strength: Textured {
            factor: strength,
            texture: None,
        },
        colour: Textured {
            factor: colour,
            texture: None,
        },
    };

    for (is_by_textures, reflects, wanted) in [
        (false, plain(1.0, Vec3::ONE), Vec3::splat(by_index)),
        (false, plain(0.5, Vec3::ONE), Vec3::splat(by_index * 0.5)),
        (false, plain(0.0, Vec3::ONE), Vec3::ZERO),
        (false, plain(0.5, colour), wanted),
        (
            true,
            plain(0.5, colour),
            wanted * Vec3::new(0.2, 0.2, 0.72) * 0.4,
        ),
    ] {
        let mut lit = Lit::with(|loader| {
            let held = |loader: &mut Loader, texel: [u8; 4]| {
                loader
                    .texture(&Texels {
                        coding: Coding::FourBytes,
                        size: Size {
                            width: 1,
                            height: 1,
                        },
                        levels: &[texel.to_vec()],
                    })
                    .expect("a texture")
            };
            let mut reflects = reflects;

            if is_by_textures {
                reflects.colour.texture = Some(held(loader, [51, 51, 128, 0]));
                reflects.strength.texture = Some(held(loader, [255, 255, 255, 102]));
            }

            let ground = Square {
                material: Material {
                    finish: Finish::MetalAndRoughness {
                        metalness: 0.0,
                        roughness: 0.0,
                        texture: None,
                    },
                    index: 4.0,
                    reflects,
                    ..matt(0.0, 0.0)
                },
                ..floor(0.0)
            };
            let sky = Square {
                centre: Vec3::Y * 3.0,
                material: matt(0.0, NITS),
                ..floor(0.0)
            };

            vec![
                (loaded(loader, &ground), ground.centre),
                (loaded(loader, &sky), sky.centre),
            ]
        });

        let found = lit.nits(&[], NIGHT, down_at_the_floor(NO_STOPS), 4);

        assert!(
            (found - wanted * NITS).abs().max_element() < 0.1,
            "{found} against {}",
            wanted * NITS
        );

        lit.heard_nothing();
    }
}
