use glam::{DVec3, Vec3};
use laurus_platform::Size;
use laurus_render::{
    Cone, Effort, Exposure, Finish, Fog, Grading, Lamp, Lens, Lit as Lighting, Material, Shutter,
    Sky, View,
};

use crate::{
    gpu_is_skipped,
    lighting::{Lit, NIGHT, Square, floor, matt, mean_nits},
    probed::{Differs, UNTIL_IT_SCATTERS_NO_MORE, compared, compared_by, compared_in},
    shafted::DUSTY,
};

const MIRRORED: Differs = Differs {
    together: 0.03,
    a_block: 0.1,
    a_block_by_the_mean: 0.02,
};
const FOLLOWED: Differs = Differs {
    together: 0.03,
    a_block: 0.08,
    a_block_by_the_mean: 0.02,
};
const OPEN_SKY: Differs = Differs {
    together: 0.01,
    a_block: 0.03,
    a_block_by_the_mean: 0.0,
};
const SKY_IN_HAZE: Differs = Differs {
    together: 0.02,
    a_block: 0.05,
    a_block_by_the_mean: 0.0,
};
const SKY_IN_FOG: Differs = Differs {
    together: 0.1,
    a_block: 0.2,
    a_block_by_the_mean: 0.0,
};
const FOG_OF_A_LAMP: Differs = Differs {
    together: 0.07,
    a_block: 0.15,
    a_block_by_the_mean: 0.05,
};
const THICK_FOG: Differs = Differs {
    together: 0.08,
    a_block: 0.15,
    a_block_by_the_mean: 0.0,
};
const THICK_FOG_THAT_TAKES_NO_LIGHT: Differs = Differs {
    together: 0.12,
    a_block: 0.17,
    a_block_by_the_mean: 0.0,
};
const THICK_FOG_THAT_SENDS_LIGHT_AHEAD: Differs = Differs {
    together: 0.14,
    a_block: 0.22,
    a_block_by_the_mean: 0.0,
};
const NOON: Vec3 = Vec3::new(0.0, 1.0, 0.3);
const LOW_SUN: Vec3 = Vec3::new(0.3, 0.15, 1.0);
const CANDELA_THAT_REACHES_NOT_FAR: f32 = 0.5;
const PICTURE: Size = Size {
    width: 192,
    height: 192,
};
const FRAMES_STILL: usize = 16;
const FRAMES_LOOKING_DOWN: usize = 24;
const MOST_OF_A_JUMP: f32 = 0.03;
const PLAYED: Effort = Effort {
    lit: Lighting::Rasterized,
    ..Effort::LIVE
};

fn polished(gloss: f32) -> Square {
    Square {
        material: Material {
            finish: Finish::SpecularAndGloss {
                specular: Vec3::splat(0.9),
                gloss,
                texture: None,
            },
            ..matt(0.0, 0.0)
        },
        ..floor(0.0)
    }
}

fn bright(centre: Vec3, half: Vec3) -> Square {
    Square {
        centre,
        right: Vec3::X * half.x,
        up: Vec3::Y * half.y + Vec3::Z * half.z,
        material: matt(0.0, 100.0),
    }
}

fn above_the_picture(material: Material) -> Square {
    Square {
        material,
        ..bright(Vec3::new(0.3, 3.5, -2.0), Vec3::new(1.7, 0.7, 0.0))
    }
}

fn lamp(at: DVec3, candela: f32) -> Lamp {
    Lamp {
        at,
        toward: Vec3::NEG_Y,
        candela: Vec3::splat(candela),
        radius: 0.05,
        cone: None,
        pattern: None,
    }
}

fn toward(position: Vec3, at: Vec3) -> View {
    View {
        position: position.as_dvec3(),
        toward: (at - position).normalize(),
        up: Vec3::Y,
        vertical_field: 1.0,
        exposure: Exposure::Held { stops: 6.0 },
        white: None,
        flat: None,
        grade: Grading::NONE,
        lens: Lens::NONE,
        shutter: Shutter::NONE,
    }
}

fn under(toward_the_sun: Vec3) -> Sky {
    Sky {
        toward_the_sun: toward_the_sun.normalize(),
        ..Sky::default()
    }
}

fn across_the_open(stops: f32) -> View {
    View {
        exposure: Exposure::Held { stops },
        ..toward(Vec3::new(0.0, 1.5, 3.0), Vec3::new(0.0, 0.0, -1.0))
    }
}

#[test]
fn what_is_on_the_screen_is_mirrored_as_traced() {
    if gpu_is_skipped() {
        return;
    }

    for gloss in [1.0, 0.7, 0.45] {
        let seen = compared(
            &[
                polished(gloss),
                bright(Vec3::new(0.3, 1.0, -2.0), Vec3::new(0.7, 0.5, 0.0)),
            ],
            (&[], NIGHT),
            toward(Vec3::new(0.0, 1.5, 3.0), Vec3::new(0.0, 0.2, -1.0)),
        );

        seen.is_within(&MIRRORED);
    }
}

#[test]
fn what_is_past_the_edge_of_the_screen_is_mirrored_as_traced() {
    if gpu_is_skipped() {
        return;
    }

    for gloss in [1.0, 0.7, 0.45, 0.35] {
        let seen = compared(
            &[polished(gloss), above_the_picture(matt(0.0, 100.0))],
            (&[], NIGHT),
            toward(Vec3::new(0.0, 1.5, 3.0), Vec3::ZERO),
        );

        seen.is_within(&FOLLOWED);
    }
}

#[test]
fn what_a_lamp_lights_past_the_edge_of_the_screen_is_mirrored_as_traced() {
    if gpu_is_skipped() {
        return;
    }

    for gloss in [0.7, 0.45] {
        let seen = compared(
            &[polished(gloss), above_the_picture(matt(0.6, 0.0))],
            (&[lamp(DVec3::new(0.5, 3.2, -0.8), 100.0)], NIGHT),
            toward(Vec3::new(0.0, 1.5, 3.0), Vec3::ZERO),
        );

        seen.is_within(&FOLLOWED);
    }
}

#[test]
fn a_pane_mirrors_what_is_behind_the_eye_as_traced() {
    if gpu_is_skipped() {
        return;
    }

    let pane = Square {
        centre: Vec3::new(0.0, 1.0, -1.0),
        right: Vec3::X,
        up: Vec3::Y,
        material: Material {
            finish: Finish::MetalAndRoughness {
                metalness: 0.0,
                roughness: 0.1,
                texture: None,
            },
            transmission: 1.0,
            ..matt(1.0, 0.0)
        },
    };
    let behind_the_eye = Square {
        centre: Vec3::new(0.3, 1.2, 3.0),
        right: Vec3::NEG_X * 0.8,
        up: Vec3::Y * 0.5,
        material: matt(0.0, 1000.0),
    };

    let seen = compared(
        &[pane, behind_the_eye],
        (&[], NIGHT),
        toward(Vec3::new(0.0, 1.0, 1.0), Vec3::new(0.0, 1.0, -1.0)),
    );

    seen.is_within(&FOLLOWED);
}

#[test]
fn a_mirror_shows_the_open_sky_behind_its_fog_as_traced() {
    if gpu_is_skipped() {
        return;
    }

    for (toward_the_sun, stops) in [(NOON, 14.0), (LOW_SUN, 12.0)] {
        for (lost_a_metre, most) in [(0.0, OPEN_SKY), (0.0005, SKY_IN_HAZE), (0.003, SKY_IN_FOG)] {
            for gloss in [1.0, 0.7] {
                let mut lit = Lit::of(&[polished(gloss)]);

                lit.fog = (lost_a_metre > 0.0).then_some(Fog {
                    lost_a_metre,
                    reflects: Vec3::splat(0.95),
                    forward: 0.6,
                    level: 0.0,
                    thins_over: 60.0,
                });

                compared_in(lit, (&[], under(toward_the_sun)), across_the_open(stops))
                    .is_within(&most);
            }
        }
    }
}

#[test]
fn a_mirror_shows_the_fog_a_lamp_lights_as_traced() {
    if gpu_is_skipped() {
        return;
    }

    let beam = Lamp {
        toward: Vec3::Y,
        cone: Some(Cone {
            inner: 0.5,
            outer: 0.6,
        }),
        ..lamp(DVec3::new(1.0, 0.5, 0.0), 1000.0)
    };
    let across_the_floor = toward(Vec3::new(0.0, 2.0, 9.0), Vec3::new(0.0, 1.0, 0.0));
    let down_at_the_floor = toward(Vec3::new(0.0, 2.0, 6.0), Vec3::new(0.0, 0.0, 3.0));

    for view in [across_the_floor, down_at_the_floor] {
        for gloss in [1.0, 0.7, 0.45] {
            let mut lit = Lit::of(&[polished(gloss)]);

            lit.fog = Some(DUSTY);

            compared_in(lit, (&[beam], NIGHT), view).is_within(&FOG_OF_A_LAMP);
        }
    }
}

#[test]
fn thick_fog_under_the_open_sky_is_as_bright_as_traced_until_it_scatters_no_more() {
    if gpu_is_skipped() {
        return;
    }

    for (toward_the_sun, stops) in [(NOON, 14.0), (LOW_SUN, 12.0)] {
        for (lost_a_metre, reflects, forward, most) in [
            (0.003, 0.95, 0.6, THICK_FOG),
            (0.01, 0.95, 0.6, THICK_FOG),
            (0.03, 0.95, 0.6, THICK_FOG),
            (0.03, 1.0, 0.0, THICK_FOG_THAT_TAKES_NO_LIGHT),
            (0.01, 0.95, 0.7, THICK_FOG_THAT_SENDS_LIGHT_AHEAD),
            (0.03, 0.95, 0.7, THICK_FOG_THAT_SENDS_LIGHT_AHEAD),
        ] {
            for ground in [floor(0.3), polished(1.0)] {
                let mut lit = Lit::of(&[ground]);

                lit.fog = Some(Fog {
                    lost_a_metre,
                    reflects: Vec3::splat(reflects),
                    forward,
                    level: 0.0,
                    thins_over: 60.0,
                });

                compared_by(
                    lit,
                    (&[], under(toward_the_sun)),
                    across_the_open(stops),
                    UNTIL_IT_SCATTERS_NO_MORE,
                )
                .is_within(&most);
            }
        }
    }
}

#[test]
fn the_glint_of_a_lamp_goes_on_past_where_it_lights_what_is_dull() {
    if gpu_is_skipped() {
        return;
    }

    let seen = compared(
        &[polished(0.6)],
        (
            &[lamp(
                DVec3::new(0.0, 1.0, -6.0),
                CANDELA_THAT_REACHES_NOT_FAR,
            )],
            NIGHT,
        ),
        toward(Vec3::new(0.0, 1.0, 3.0), Vec3::new(0.0, 0.0, -1.0)),
    );

    seen.is_within(&FOLLOWED);
}

#[test]
fn a_mirrored_light_does_not_jump_as_it_leaves_the_screen_while_one_looks_down() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[
        polished(1.0),
        bright(Vec3::new(0.0, 1.5, -2.0), Vec3::new(1.5, 0.5, 0.0)),
    ])
    .seen_at(PICTURE);
    let looks_down = |frame: usize| {
        let part = frame.saturating_sub(FRAMES_STILL) as f32 / FRAMES_LOOKING_DOWN as f32;

        toward(
            Vec3::new(0.0, 1.5, 3.0),
            Vec3::new(0.0, 0.3 - 2.0 * part, -2.0),
        )
    };

    let lower_parts: Vec<f32> = (FRAMES_STILL..FRAMES_STILL + FRAMES_LOOKING_DOWN)
        .map(|last| {
            let picture = lit.filmed(&[], NIGHT, PLAYED, (0..=last).map(looks_down));

            mean_nits(&picture[picture.len() * 3 / 8..]).x
        })
        .collect();

    let mean = lower_parts.iter().sum::<f32>() / lower_parts.len() as f32;
    let furthest = lower_parts
        .windows(3)
        .map(|three| (three[1] - (three[0] + three[2]) * 0.5).abs() / mean)
        .fold(0.0, f32::max);

    assert!(furthest <= MOST_OF_A_JUMP, "{furthest} of the mean at once");
}
