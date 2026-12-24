use std::time::Duration;

use glam::{DQuat, DVec3, Vec3};
use laurus_color::ImageDescription;
use laurus_platform::Size;
use laurus_render::{Effort, Lens, Placing, Placings, Scene, Shot, Shutter, Strip, Until, View};

use crate::{
    gpu_is_skipped,
    lensed::{card, filmed},
    lighting::{Lit, NIGHT, NO_STOPS, held},
};

const PICTURE: Size = Size {
    width: 480,
    height: 320,
};
const FRAMES: u32 = 16;
const PICTURES_A_SECOND: u32 = 24;
const FAR: f32 = 8.0;
const AWAY: f32 = 4.0;
const HALF: f32 = 0.6;
const METRES_A_SECOND: f64 = 6.0;
const PIXELS_A_METRE: f32 = 331.2 / AWAY;
const TURNED_A_SECOND: f64 = 1.5;

const fn open_for(seconds: f32) -> Shutter {
    Shutter {
        seconds,
        turning: 0.0,
    }
}

fn eyes(shutter: Shutter) -> View {
    View {
        vertical_field: 0.9,
        lens: Lens::NONE,
        shutter,
        ..held(DVec3::ZERO, Vec3::NEG_Z, Vec3::Y, NO_STOPS)
    }
}

fn a_card_before_a_striped_wall() -> Lit {
    let wall = card([0.0, 0.0, FAR], [12.0, 8.0], Vec3::new(0.0, 0.2, 0.0));
    let stripes = (-10..=10).map(|number| {
        card(
            [number as f32 * 0.8, 0.0, FAR - 0.02],
            [0.2, 8.0],
            Vec3::new(0.0, 1.0, 0.0),
        )
    });
    let passing = card([0.0, 0.0, AWAY], [HALF, 0.8], Vec3::new(2.0, 0.0, 0.0));

    Lit::of(
        &[passing, wall]
            .into_iter()
            .chain(stripes)
            .collect::<Vec<_>>(),
    )
    .seen_at(PICTURE)
}

fn moved_to(placings: &mut Placings, across: f64) {
    let stood = placings.get(0).expect("the card").clone();
    let at = DVec3 {
        x: across,
        ..stood.at
    };

    placings.change(0, Placing { at, ..stood });
}

fn a_frame_of(frames_a_second: u32) -> Duration {
    Duration::from_secs(1) / frames_a_second
}

fn passed_by(lit: &mut Lit, frames_a_second: u32, looks: impl Fn(f64) -> View) -> Vec<[f32; 4]> {
    let mut placings = lit.placings.clone();

    let shown: Vec<_> = (0..FRAMES)
        .rev()
        .map(|left| {
            let seconds = -f64::from(left) / f64::from(frames_a_second);

            moved_to(&mut placings, METRES_A_SECOND * seconds);

            (looks(seconds), placings.clone())
        })
        .collect();

    filmed(lit, shown, (Effort::LIVE, a_frame_of(frames_a_second)))
}

fn row_of(light: &[[f32; 4]], part: usize) -> Vec<f32> {
    let [across, middle] = [PICTURE.width, PICTURE.height / 2].map(|side| side as usize);

    (0..across)
        .map(|column| {
            (middle - 16..middle + 16)
                .map(|row| light[row * across + column][part])
                .sum::<f32>()
                / 32.0
        })
        .collect()
}

fn passes(row: &[f32], over: f32) -> [f32; 2] {
    let most = row.iter().copied().fold(0.0, f32::max);
    let is_over = |red: &f32| *red > over * most;
    let up = row.iter().position(is_over).expect("a card");
    let down = row.iter().rposition(is_over).expect("a card");

    let between = |under: usize, above: usize| {
        let share = (over * most - row[under]) / (row[above] - row[under]);

        under as f32 + (above as f32 - under as f32) * share
    };

    [between(up - 1, up), between(down + 1, down)]
}

fn length_of_the_edges(light: &[[f32; 4]]) -> [f32; 2] {
    let row = row_of(light, 0);
    let [[low_up, low_down], [high_up, high_down]] = [passes(&row, 0.1), passes(&row, 0.9)];

    [high_up - low_up, low_down - high_down].map(|long| long / 0.8)
}

fn changes_along(row: &[f32]) -> f32 {
    row.windows(2).map(|two| (two[1] - two[0]).abs()).sum()
}

fn pixels_midway(row: &[f32]) -> usize {
    let [least, most] = [f32::min, f32::max].map(|of| row.iter().copied().reduce(of));

    let (least, most) = least.zip(most).expect("a row");

    let quarter = (most - least) / 4.0;

    row.iter()
        .filter(|light| (least + quarter..most - quarter).contains(light))
        .count()
}

fn turning(shutter: Shutter) -> impl Fn(f64) -> View {
    move |seconds| View {
        toward: (DQuat::from_rotation_y(TURNED_A_SECOND * seconds) * DVec3::NEG_Z).as_vec3(),
        ..eyes(shutter)
    }
}

#[test]
fn what_passes_is_smeared_for_as_long_as_the_shutter_is_open_at_any_frame_rate() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = a_card_before_a_striped_wall();

    let sharp = passed_by(&mut lit, 60, |_| eyes(Shutter::NONE));
    let [starts, ends] = passes(&row_of(&sharp, 0), 0.5);

    for seconds in [0.01, 0.02, 0.04] {
        let wanted = seconds * METRES_A_SECOND as f32 * PIXELS_A_METRE;

        for frames_a_second in [30, 60, 144] {
            let light = passed_by(&mut lit, frames_a_second, |_| eyes(open_for(seconds)));

            let long = length_of_the_edges(&light);
            let [from, to] = passes(&row_of(&light, 0), 0.5);

            assert!(
                long.iter().all(|long| (long - wanted).abs() < 0.75),
                "{long:?} at {frames_a_second}, wanted {wanted}"
            );
            assert!((from - starts).abs() < 0.5 && (to - ends).abs() < 0.5);
        }
    }

    lit.heard_nothing();
}

#[test]
fn what_passes_leaves_the_still_ground_sharp_and_what_is_followed_stays_sharp_over_it() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = a_card_before_a_striped_wall();
    let follows = |shutter| {
        move |seconds| View {
            position: DVec3::X * METRES_A_SECOND * seconds,
            ..eyes(shutter)
        }
    };

    let ground = |light: &[[f32; 4]]| changes_along(&row_of(light, 1)[330..]);

    let closed = passed_by(&mut lit, 60, |_| eyes(Shutter::NONE));
    let passing = passed_by(&mut lit, 60, |_| eyes(open_for(0.04)));

    assert!(ground(&passing) > 0.98 * ground(&closed));
    assert!(length_of_the_edges(&passing)[0] > 15.0);

    let closed = passed_by(&mut lit, 60, follows(Shutter::NONE));
    let followed = passed_by(&mut lit, 60, follows(open_for(0.08)));

    let [was, is] = [&closed, &followed].map(|light| length_of_the_edges(light));

    assert!(ground(&followed) < 0.8 * ground(&closed));
    assert!((is[0] - was[0]).abs() < 0.5 && (is[1] - was[1]).abs() < 0.5);

    lit.heard_nothing();
}

#[test]
fn the_turning_of_an_eye_smears_nothing_unless_it_is_heeded() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = a_card_before_a_striped_wall();
    let heeds = Shutter {
        turning: 1.0,
        ..open_for(0.04)
    };

    let [closed, unheeded, heeded] = [Shutter::NONE, open_for(0.04), heeds].map(|shutter| {
        changes_along(&row_of(&passed_by(&mut lit, 60, turning(shutter)), 1)[330..])
    });

    assert!(unheeded > 0.98 * closed, "{unheeded} of {closed}");
    assert!(heeded < 0.6 * closed, "{heeded} of {closed}");

    lit.heard_nothing();
}

fn filmed_onto_a_strip(
    lit: &mut Lit,
    shutter: Shutter,
    (places, cut_before): (&[[f64; 2]], Option<usize>),
) -> Vec<Vec<[f32; 4]>> {
    let mut strip = Strip::new();
    let mut placings = lit.placings.clone();

    places
        .iter()
        .enumerate()
        .map(|(number, [card, eye])| {
            moved_to(&mut placings, *card);

            if cut_before == Some(number) {
                strip.cuts();
            }

            let shot = Shot {
                scene: Scene {
                    placings: &placings,
                    sky: NIGHT,
                    ..Scene::default()
                },
                view: View {
                    position: DVec3::X * *eye,
                    ..eyes(shutter)
                },
                effort: Effort::REFERENCE,
                size: PICTURE,
                since_the_last: a_frame_of(PICTURES_A_SECOND),
                reveals: None,
            };

            lit.studio
                .filmed_onto(
                    &lit.world,
                    &mut strip,
                    &shot,
                    Until::after(FRAMES),
                    (&ImageDescription::UNDESCRIBED, None),
                )
                .expect("a picture of a film")
                .light
        })
        .collect()
}

#[test]
fn a_picture_of_a_film_is_smeared_as_it_would_be_played_and_no_eye_is_smeared_by_a_cut() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = a_card_before_a_striped_wall();
    let a_picture = METRES_A_SECOND / f64::from(PICTURES_A_SECOND);
    let passing = [-2.0, -1.0, 0.0].map(|pictures| [pictures * a_picture, 0.0]);

    let sharp = filmed_onto_a_strip(&mut lit, Shutter::NONE, (&passing, None));
    let [starts, ends] = passes(&row_of(&sharp[2], 0), 0.5);

    for seconds in [0.01, 0.02, 0.04] {
        let light = filmed_onto_a_strip(&mut lit, open_for(seconds), (&passing, None));

        let wanted = seconds * METRES_A_SECOND as f32 * PIXELS_A_METRE;
        let long = length_of_the_edges(&light[2]);
        let [from, to] = passes(&row_of(&light[2], 0), 0.5);
        let at_first = length_of_the_edges(&light[0]);

        assert!(
            long.iter().all(|long| (long - wanted).abs() < 0.75),
            "{long:?}, wanted {wanted}"
        );
        assert!((from - starts).abs() < 0.5 && (to - ends).abs() < 0.5);
        assert!(at_first.iter().all(|long| *long < 2.0), "{at_first:?}");
    }

    let looks_from_elsewhere = [[0.0; 2], [0.0; 2], [0.0, 0.3]];

    let [closed, carried, cut] =
        [(0.0, None), (0.04, None), (0.04, Some(2))].map(|(seconds, cut_before)| {
            let light = filmed_onto_a_strip(
                &mut lit,
                open_for(seconds),
                (&looks_from_elsewhere, cut_before),
            );

            pixels_midway(&row_of(&light[2], 1)[330..])
        });

    assert!(carried > 4 * closed, "{carried} of {closed}");
    assert_eq!(cut, closed);

    lit.heard_nothing();
}

#[test]
fn a_film_made_twice_has_the_same_light_in_every_picture() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = a_card_before_a_striped_wall();
    let passing = [-0.2, 0.0, 0.2].map(|across| [across, 0.0]);

    let [one, other] =
        [(), ()].map(|()| filmed_onto_a_strip(&mut lit, open_for(0.02), (&passing, None)));

    assert!(one == other);

    lit.heard_nothing();
}
