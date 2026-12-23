use std::{iter::repeat_n, time::Duration};

use glam::{DVec3, Vec3};
use laurus_color::ImageDescription;
use laurus_platform::Size;
use laurus_render::{Aspect, Effort, Filmed, Lamp, Rays, Reveal, Scene, Shot, Sky, Traced};

use crate::{
    gpu_is_skipped,
    lighting::{
        Chamber, Lit, NIGHT, NO_STOPS, Shaders, checks_too, down_at_the_floor, floor, held, matt,
    },
};

const PICTURE: Size = Size {
    width: 48,
    height: 48,
};
const PIXELS: u32 = PICTURE.width * PICTURE.height;
const FRAMES: usize = 4;
const NOON: Sky = Sky {
    lux_above_the_air: 120_000.0,
    ..NIGHT
};
const LAMP: Lamp = Lamp {
    at: DVec3::new(0.0, 4.0, 0.0),
    toward: Vec3::NEG_Y,
    candela: Vec3::splat(160.0),
    radius: 0.01,
    cone: None,
    pattern: None,
};

fn filmed(
    lit: &mut Lit,
    lamps: &[Lamp],
    sky: Sky,
    effort: Effort,
    (counts, reveals): (bool, Option<Reveal>),
) -> Filmed {
    let Lit {
        studio,
        world,
        placings,
        ..
    } = lit;

    let shot = Shot {
        scene: Scene {
            placings,
            lamps,
            sky,
            ..Scene::default()
        },
        view: down_at_the_floor(NO_STOPS),
        effort,
        size: PICTURE,
        since_the_last: Duration::MAX,
        reveals,
    };

    studio.counts_rays(counts);
    studio
        .filmed(
            world,
            repeat_n(shot, FRAMES),
            &ImageDescription::UNDESCRIBED,
        )
        .expect("frames that ran")
}

fn traced_to_the_end(bounces: u32) -> Effort {
    Effort {
        bounces,
        ..Effort::REFERENCE
    }
}

fn rays_of(filmed: &Filmed) -> Rays {
    filmed.spent.rays.expect("rays counted")
}

#[test]
fn a_pixel_lit_by_the_sun_alone_casts_one_ray_and_one_lit_by_the_sun_and_a_lamp_two() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[floor(0.5)]);

    let by_the_sun = rays_of(&filmed(
        &mut lit,
        &[],
        NOON,
        traced_to_the_end(0),
        (true, None),
    ));
    let by_both = rays_of(&filmed(
        &mut lit,
        &[LAMP],
        NOON,
        traced_to_the_end(0),
        (true, None),
    ));

    assert_eq!(
        by_the_sun,
        Rays {
            total: PIXELS,
            most: 1,
            pixels: PIXELS
        }
    );
    assert_eq!(
        by_both,
        Rays {
            total: 2 * PIXELS,
            most: 2,
            pixels: PIXELS
        }
    );
    assert_eq!(by_both.mean(), 2.0);

    lit.heard_nothing();
}

#[test]
fn a_bounce_that_leaves_the_floor_for_the_sky_casts_about_one_ray_more_a_pixel() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[floor(0.5)]);

    let none = rays_of(&filmed(
        &mut lit,
        &[LAMP],
        NOON,
        traced_to_the_end(0),
        (true, None),
    ));
    let one = rays_of(&filmed(
        &mut lit,
        &[LAMP],
        NOON,
        traced_to_the_end(1),
        (true, None),
    ));

    let most_it_may_add = PIXELS;
    let least_it_adds = PIXELS - PIXELS / 10;

    assert!(
        (none.total + least_it_adds..=none.total + most_it_may_add).contains(&one.total),
        "{none:?} then {one:?}"
    );
    assert_eq!(one.most, none.most + 1);

    lit.heard_nothing();
}

#[test]
fn what_is_played_casts_as_many_rays_as_the_settings_allow_and_no_more() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[floor(0.5)]);

    let lamps = [LAMP];
    let played = rays_of(&filmed(&mut lit, &lamps, NOON, Effort::LIVE, (true, None)));

    let at_most_a_pixel = 2 + 2 * (Effort::LIVE.bounces + 1);

    assert!(played.mean() >= 1.0, "{played:?}");
    assert!(played.most <= at_most_a_pixel, "{played:?}");
    assert_eq!(played.pixels, PIXELS);

    lit.heard_nothing();
}

#[test]
fn nothing_is_counted_and_no_pass_for_counting_runs_unless_rays_are_asked_for() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[floor(0.5)]);

    let not_asked = filmed(&mut lit, &[LAMP], NOON, Effort::LIVE, (false, None));
    let asked = filmed(&mut lit, &[LAMP], NOON, Effort::LIVE, (true, None));

    let passes = |filmed: &Filmed| -> Vec<&'static str> {
        filmed.spent.timed.iter().map(|timed| timed.pass).collect()
    };

    assert_eq!(not_asked.spent.rays, None);
    assert!(asked.spent.rays.is_some());
    assert!(!passes(&not_asked).contains(&"rayed"));
    assert!(passes(&asked).contains(&"rayed"));
    assert_eq!(not_asked.light.len(), asked.light.len());

    lit.heard_nothing();
}

#[test]
fn the_picture_of_rays_is_a_heat_and_asking_for_it_counts_by_itself() {
    if gpu_is_skipped() {
        return;
    }

    checks_too(Shaders::ThoseUsed);

    let mut lit = Lit::of(&[floor(0.5)]);

    let plain = filmed(&mut lit, &[LAMP], NOON, Effort::REFERENCE, (false, None));
    let heat = filmed(
        &mut lit,
        &[LAMP],
        NOON,
        Effort::REFERENCE,
        (false, Some(Reveal::of(Aspect::Rays))),
    );

    let middle = (PICTURE.width * PICTURE.height / 2 + PICTURE.width / 2) as usize;

    assert_ne!(heat.developed[middle], plain.developed[middle]);
    assert!(heat.spent.rays.is_some());

    lit.heard_nothing();
}

fn heat_after(lit: &mut Lit, plan: &[(Effort, usize)]) -> Vec<[f32; 4]> {
    let Lit {
        studio,
        world,
        placings,
        ..
    } = lit;

    let shots: Vec<Shot<'_>> = plan
        .iter()
        .flat_map(|(effort, frames)| {
            repeat_n(
                Shot {
                    scene: Scene {
                        placings,
                        sky: NIGHT,
                        ..Scene::default()
                    },
                    view: held(DVec3::ZERO, Vec3::NEG_Z, Vec3::Y, NO_STOPS),
                    effort: *effort,
                    size: PICTURE,
                    since_the_last: Duration::MAX,
                    reveals: Some(Reveal::of(Aspect::Rays)),
                },
                *frames,
            )
        })
        .collect();

    studio.counts_rays(false);
    studio
        .filmed(world, shots, &ImageDescription::UNDESCRIBED)
        .expect("frames that ran")
        .developed
}

fn how_far_apart(one: &[[f32; 4]], other: &[[f32; 4]]) -> f32 {
    let total: f32 = one
        .iter()
        .zip(other)
        .map(|(one, other)| {
            (0..3)
                .map(|channel| (one[channel] - other[channel]).abs())
                .sum::<f32>()
        })
        .sum();

    total / one.len() as f32
}

#[test]
fn the_picture_of_rays_of_a_still_view_changes_far_less_once_frames_are_counted() {
    if gpu_is_skipped() {
        return;
    }

    checks_too(Shaders::ThoseUsed);

    let mut lit = Lit::of(
        &Chamber {
            half: 2.0,
            material: matt(0.5, 3.0),
        }
        .squares(),
    );

    let early = how_far_apart(
        &heat_after(&mut lit, &[(Effort::LIVE, 1)]),
        &heat_after(&mut lit, &[(Effort::LIVE, 2)]),
    );
    let late = how_far_apart(
        &heat_after(&mut lit, &[(Effort::LIVE, 40)]),
        &heat_after(&mut lit, &[(Effort::LIVE, 41)]),
    );

    assert!(late * 3.0 < early, "{early} then {late}");

    lit.heard_nothing();
}

#[test]
fn a_change_of_traced_size_starts_the_count_of_frames_over_and_nothing_leaks_across() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(
        &Chamber {
            half: 2.0,
            material: matt(0.5, 3.0),
        }
        .squares(),
    );

    let deep = traced_to_the_end(3);
    let shallow = traced_to_the_end(0);
    let halved = Effort {
        traced: Traced::percent_of_each_side(50),
        ..shallow
    };

    let fresh = heat_after(&mut lit, &[(halved, 1)]);
    let resized = heat_after(&mut lit, &[(deep, 12), (halved, 1)]);
    let same_size = heat_after(&mut lit, &[(deep, 12), (shallow, 1)]);
    let fresh_same_size = heat_after(&mut lit, &[(shallow, 1)]);

    let leaked = how_far_apart(&same_size, &fresh_same_size);
    let carried_over = how_far_apart(&resized, &fresh);

    assert!(leaked > 0.1, "{leaked}");
    assert!(
        carried_over < leaked / 10.0,
        "{carried_over} against {leaked}"
    );

    lit.heard_nothing();
}
