use std::{array::from_fn, iter::repeat_n, time::Duration};

use glam::{DVec3, Vec3};
use laurus_color::ImageDescription;
use laurus_platform::Size;
use laurus_render::{Effort, Lens, Lit as Lighting, Placings, Scene, Shot, Shutter, Traced, View};

use crate::{
    gpu_is_skipped,
    lighting::{Lit, NIGHT, NO_STOPS, Square, held, matt},
};

const PICTURE: Size = Size {
    width: 480,
    height: 320,
};
const FRAMES_OF_THE_TRUTH: usize = 256;
const RASTERIZED: Effort = Effort {
    lit: Lighting::Rasterized,
    ..Effort::LIVE
};
const RASTERIZED_STILL: Effort = Effort {
    lit: Lighting::Rasterized,
    ..Effort::REFERENCE
};
const A_SIXTIETH: Duration = Duration::from_nanos(1_000_000_000 / 60);
const FRAMES_PLAYED: usize = 48;
const IN_FOCUS: f32 = 3.0;
const FAR: f32 = 12.0;
const NEAR: f32 = 1.2;
const OFF_BY_AT_MOST: f32 = 0.11;
const PIXELS_OF_A_SLOPE: f32 = 331.2;
const BESIDE: [i32; 2] = [3, 8];
const AT_MOST_OF_A_BLEED: f32 = 0.02;
const LENS: Lens = Lens {
    radius: 0.05,
    focused_at: IN_FOCUS,
    blades: 0,
};

pub(crate) fn card([x, y, away]: [f32; 3], half: [f32; 2], nits: Vec3) -> Square {
    let mut material = matt(0.0, 0.0);

    material.nits.factor = nits;

    Square {
        centre: Vec3::new(x, y, -away),
        right: Vec3::X * half[0],
        up: Vec3::Y * half[1],
        material,
    }
}

fn eyes(lens: Lens) -> View {
    View {
        vertical_field: 0.9,
        lens,
        ..held(DVec3::ZERO, Vec3::NEG_Z, Vec3::Y, NO_STOPS)
    }
}

fn a_street() -> Vec<Square> {
    let wall = card([0.0, 0.0, FAR], [12.0, 8.0], Vec3::new(0.05, 0.1, 0.2));
    let windows = (0..9).map(|number| {
        let across = number as f32 * 1.7 - 6.8;
        let high = if number % 2 == 0 { 2.0 } else { -1.5 };

        card(
            [across, high, FAR - 0.1],
            [0.08; 2],
            Vec3::new(60.0, 40.0, 15.0),
        )
    });
    let stripes = (0..6).map(|number| {
        let across = number as f32 * 0.12 - 0.3;
        let nits = if number % 2 == 0 { 1.5 } else { 0.1 };

        card([across, 0.0, IN_FOCUS], [0.06, 0.6], Vec3::splat(nits))
    });
    let post = card([-0.55, 0.0, NEAR], [0.05, 2.0], Vec3::new(1.2, 0.2, 0.1));

    [wall, post]
        .into_iter()
        .chain(windows)
        .chain(stripes)
        .collect()
}

pub(crate) fn filmed(
    lit: &mut Lit,
    shown: impl IntoIterator<Item = (View, Placings)>,
    (effort, since_the_last): (Effort, Duration),
) -> Vec<[f32; 4]> {
    let shown: Vec<(View, Placings)> = shown.into_iter().collect();
    let size = lit.size;

    let shots = shown.iter().map(|(view, placings)| Shot {
        scene: Scene {
            placings,
            sky: NIGHT,
            ..Scene::default()
        },
        view: *view,
        effort,
        size,
        since_the_last,
        reveals: None,
    });

    lit.studio
        .filmed(&lit.world, shots, &ImageDescription::UNDESCRIBED)
        .expect("frames that ran")
        .light
}

fn stared_at(lit: &mut Lit, view: View, (effort, frames): (Effort, usize)) -> Vec<[f32; 4]> {
    let placings = lit.placings.clone();

    filmed(
        lit,
        repeat_n((view, placings), frames),
        (effort, Duration::MAX),
    )
}

fn walked_up_to(lit: &mut Lit, view: View, step: DVec3) -> Vec<[f32; 4]> {
    let placings = lit.placings.clone();
    let steps = (0..FRAMES_PLAYED).rev().map(|left| {
        let position = view.position - step * left as f64;

        (View { position, ..view }, placings.clone())
    });

    filmed(lit, steps, (Effort::LIVE, A_SIXTIETH))
}

fn mean_of(light: &[[f32; 4]]) -> f32 {
    light.iter().flat_map(|pixel| &pixel[..3]).sum::<f32>() / (light.len() * 3) as f32
}

fn off_by(found: &[[f32; 4]], truth: &[[f32; 4]]) -> f32 {
    let differ: f32 = found
        .iter()
        .zip(truth)
        .flat_map(|(found, truth)| (0..3).map(|part| (found[part] - truth[part]).abs()))
        .sum();

    differ / (truth.len() * 3) as f32 / mean_of(truth)
}

fn beside_a_card(light: &[[f32; 4]], half: f32) -> f32 {
    let row = PICTURE.height as i32 / 2;
    let edge = PICTURE.width as i32 / 2 + (half / IN_FOCUS * PIXELS_OF_A_SLOPE).round() as i32;

    let mean = |from: i32, to: i32| {
        let sum: f32 = (row - 8..row + 8)
            .flat_map(|row| (from..to).map(move |column| [row, column]))
            .map(|[row, column]| light[(row * PICTURE.width as i32 + column) as usize][1])
            .sum();

        sum / (16 * (to - from)) as f32
    };

    mean(edge + BESIDE[0], edge + BESIDE[1]) / mean(edge + 60, edge + 80)
}

fn blurred_all_alike(light: &[[f32; 4]], radius: i32) -> Vec<[f32; 4]> {
    let [across, down] = [PICTURE.width, PICTURE.height].map(|side| side as i32);
    let disc: Vec<[i32; 2]> = (-radius..=radius)
        .flat_map(|y| (-radius..=radius).map(move |x| [x, y]))
        .filter(|[x, y]| x * x + y * y <= radius * radius)
        .collect();

    (0..down)
        .flat_map(|y| (0..across).map(move |x| [x, y]))
        .map(|[x, y]| {
            let sum = disc.iter().fold([0.0; 4], |sum, [aside, below]| {
                let column = (x + aside).clamp(0, across - 1);
                let row = (y + below).clamp(0, down - 1);

                let found = light[(row * across + column) as usize];

                from_fn(|part| sum[part] + found[part])
            });

            sum.map(|part| part / disc.len() as f32)
        })
        .collect()
}

#[test]
fn what_is_played_through_a_lens_is_near_what_is_traced_through_it_still_and_walked() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&a_street()).seen_at(PICTURE);

    let sharp = stared_at(&mut lit, eyes(Lens::NONE), (Effort::LIVE, FRAMES_PLAYED));

    for lens in [
        LENS,
        Lens {
            radius: 0.12,
            ..LENS
        },
        Lens {
            focused_at: NEAR,
            ..LENS
        },
    ] {
        let truth = stared_at(
            &mut lit,
            eyes(lens),
            (Effort::REFERENCE, FRAMES_OF_THE_TRUTH),
        );
        let still = stared_at(&mut lit, eyes(lens), (Effort::LIVE, FRAMES_PLAYED));
        let walked = walked_up_to(&mut lit, eyes(lens), DVec3::X / 60.0);

        let sharp = off_by(&sharp, &truth);

        for played in [still, walked] {
            let played = off_by(&played, &truth);

            assert!(played < OFF_BY_AT_MOST, "{lens:?}: {played}");
            assert!(played < sharp * 0.5, "{lens:?}: {played}, sharp {sharp}");
        }
    }

    lit.heard_nothing();
}

#[test]
fn a_view_lit_by_raster_is_seen_through_a_lens_as_one_lit_by_paths_is() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&a_street()).seen_at(PICTURE);

    let truth = stared_at(
        &mut lit,
        eyes(LENS),
        (Effort::REFERENCE, FRAMES_OF_THE_TRUTH),
    );
    let still = stared_at(
        &mut lit,
        eyes(LENS),
        (RASTERIZED_STILL, FRAMES_OF_THE_TRUTH),
    );
    let played = stared_at(&mut lit, eyes(LENS), (RASTERIZED, FRAMES_PLAYED));

    let [still, played] = [still, played].map(|light| off_by(&light, &truth));

    assert!(still < 0.01, "{still}");
    assert!(played < OFF_BY_AT_MOST, "{played}");

    lit.heard_nothing();
}

#[test]
fn as_many_blades_as_a_lens_has_shape_what_is_out_of_its_focus() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&a_street()).seen_at(PICTURE);
    let of_three = Lens {
        blades: 3,
        focused_at: NEAR,
        ..LENS
    };
    let round = Lens {
        blades: 0,
        ..of_three
    };

    let [three_traced, round_traced] = [of_three, round].map(|lens| {
        stared_at(
            &mut lit,
            eyes(lens),
            (Effort::REFERENCE, FRAMES_OF_THE_TRUTH),
        )
    });
    let [three_played, round_played] = [of_three, round]
        .map(|lens| stared_at(&mut lit, eyes(lens), (Effort::LIVE, FRAMES_PLAYED)));

    assert!(
        off_by(&three_played, &three_traced) < off_by(&three_played, &round_traced) * 0.75,
        "{} against {}",
        off_by(&three_played, &three_traced),
        off_by(&three_played, &round_traced)
    );
    assert!(off_by(&round_played, &round_traced) < off_by(&round_played, &three_traced) * 0.75);

    lit.heard_nothing();
}

#[test]
fn what_is_in_focus_neither_bleeds_into_what_is_blurred_behind_it_nor_leaves_a_halo_there() {
    if gpu_is_skipped() {
        return;
    }

    let half = 0.3;
    let lens = Lens {
        radius: 0.12,
        ..LENS
    };
    let blurs = lens.radius * PIXELS_OF_A_SLOPE * (IN_FOCUS.recip() - FAR.recip());

    for (card_nits, wall_nits) in [(5.0, 0.1), (0.01, 1.0)] {
        let mut lit = Lit::of(&[
            card([0.0, 0.0, FAR], [12.0, 8.0], Vec3::splat(wall_nits)),
            card([0.0, 0.0, IN_FOCUS], [half, 0.6], Vec3::splat(card_nits)),
        ])
        .seen_at(PICTURE);

        let sharp = stared_at(&mut lit, eyes(Lens::NONE), (Effort::LIVE, FRAMES_PLAYED));
        let played = stared_at(&mut lit, eyes(lens), (Effort::LIVE, FRAMES_PLAYED));
        let blindly = blurred_all_alike(&sharp, blurs.round() as i32);

        let [played, blindly] = [played, blindly].map(|light| beside_a_card(&light, half) - 1.0);

        assert!(played.abs() < AT_MOST_OF_A_BLEED, "{card_nits}: {played}");
        assert!(
            blindly.abs() > AT_MOST_OF_A_BLEED * 5.0,
            "{card_nits}: {blindly}"
        );

        lit.heard_nothing();
    }
}

fn half_as_bright_at(light: &[[f32; 4]], toward: [f32; 2]) -> f32 {
    let at = |away: f32| {
        let column = PICTURE.width as f32 * 0.5 + toward[0] * away;
        let row = PICTURE.height as f32 * 0.5 + toward[1] * away;

        light[row as usize * PICTURE.width as usize + column as usize][0]
    };
    let middle = at(0.0);

    (0..200)
        .map(|step| step as f32 * 0.25)
        .find(|away| at(*away) < middle * 0.5)
        .expect("an edge")
}

#[test]
fn a_bright_small_thing_out_of_focus_is_as_round_and_as_wide_as_the_lens_says() {
    if gpu_is_skipped() {
        return;
    }

    let slant = 0.5_f32.sqrt();
    let mut lit = Lit::of(&[card([0.0, 0.0, FAR], [0.05; 2], Vec3::splat(100.0))]).seen_at(PICTURE);

    for wide in [6.0, 9.0, 11.0, 15.0] {
        let lens = Lens {
            radius: wide / PIXELS_OF_A_SLOPE / (NEAR.recip() - FAR.recip()),
            focused_at: NEAR,
            blades: 0,
        };
        let light = stared_at(&mut lit, eyes(lens), (Effort::LIVE, FRAMES_PLAYED));

        for toward in [[1.0, 0.0], [0.0, 1.0], [-slant, slant], [slant, -slant]] {
            let edge = half_as_bright_at(&light, toward);

            assert!((edge - wide).abs() < 1.5, "{edge} of {wide} {toward:?}");
        }
    }

    lit.heard_nothing();
}

#[test]
fn a_view_that_asks_for_neither_a_lens_nor_a_shutter_is_the_same_picture_to_the_bit() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&a_street()).seen_at(PICTURE);
    let asks_for_nothing = View {
        lens: Lens {
            radius: 0.0,
            ..LENS
        },
        shutter: Shutter {
            seconds: 0.0,
            turning: 1.0,
        },
        ..eyes(Lens::NONE)
    };
    let asks_of_a_still = View {
        shutter: Shutter {
            seconds: 0.1,
            turning: 1.0,
        },
        ..eyes(Lens::NONE)
    };
    let mut seen = |view, effort| stared_at(&mut lit, view, (effort, 12));

    for effort in [Effort::LIVE, Effort::REFERENCE, RASTERIZED] {
        assert!(seen(eyes(Lens::NONE), effort) == seen(asks_for_nothing, effort));
        assert!(seen(eyes(Lens::NONE), effort) != seen(eyes(LENS), effort));
    }

    assert!(
        seen(eyes(Lens::NONE), Effort::REFERENCE) == seen(asks_of_a_still, Effort::REFERENCE),
        "a still was smeared"
    );

    lit.heard_nothing();
}

#[test]
fn a_view_traced_at_half_its_size_is_seen_through_a_lens_as_one_traced_whole_is() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&a_street()).seen_at(PICTURE);
    let halved = Effort {
        traced: Traced::percent_of_each_side(50),
        ..Effort::LIVE
    };

    let truth = stared_at(
        &mut lit,
        eyes(LENS),
        (Effort::REFERENCE, FRAMES_OF_THE_TRUTH),
    );
    let [sharp, played] = [Lens::NONE, LENS].map(|lens| {
        off_by(
            &stared_at(&mut lit, eyes(lens), (halved, FRAMES_PLAYED)),
            &truth,
        )
    });

    assert!(played < sharp * 0.7, "{played}, sharp {sharp}");

    lit.heard_nothing();
}

#[test]
fn a_view_of_any_size_is_seen_through_a_lens_and_while_a_shutter_is_open() {
    if gpu_is_skipped() {
        return;
    }

    let through_both = View {
        shutter: Shutter {
            seconds: 0.05,
            turning: 1.0,
        },
        ..eyes(Lens {
            radius: 0.5,
            ..LENS
        })
    };

    for size in [[1, 1], [3, 2], [33, 17], [257, 131]] {
        let [width, height] = size;

        let mut lit = Lit::of(&a_street()).seen_at(Size { width, height });

        let light = walked_up_to(&mut lit, through_both, DVec3::X / 60.0);

        assert_eq!(light.len() as u32, width * height);
        assert!(light.iter().flatten().all(|part| part.is_finite()));
        assert!(mean_of(&light) > 0.0, "{size:?}");

        lit.heard_nothing();
    }
}
