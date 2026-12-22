use std::{hint::black_box, time::Instant};

use glam::Vec2;
use laurus_asset::{
    Ahead, Drawn, MOMENTS_AHEAD, Moments, Plain, Rig, SECONDS_AHEAD, Sought, Weights, imported,
};

use crate::importing::Bench;

const SEARCHES: u32 = 20_000;

fn rover() -> Rig {
    let bench = Bench::set_up();
    let path = bench.scratch.write("rover.glb", &Plain::Rover.as_glb());

    (*imported(&path, &bench.library).expect("a model").it.rig).clone()
}

fn sought(rig: &Rig) -> Sought {
    Sought {
        clips: (0..rig.clips.len()).collect(),
        feet: ["left foot", "right foot"]
            .map(|foot| rig.joint_named(foot).expect("a foot"))
            .to_vec(),
        root: rig.joint_named("hips").expect("hips"),
        drawn: Vec::new(),
    }
}

fn going(pace: f32, turning: f32) -> [Ahead; MOMENTS_AHEAD] {
    SECONDS_AHEAD.map(|seconds| {
        let turned = turning * seconds;
        let at = if turning == 0.0 {
            Vec2::new(0.0, pace * seconds)
        } else {
            Vec2::new(1.0 - turned.cos(), turned.sin()) * pace / turning
        };

        Ahead { at, turned }
    })
}

fn scattered(seed: u32) -> f32 {
    let mixed = seed.wrapping_mul(0x9e37_79b9).rotate_left(13) ^ seed.wrapping_mul(0x85eb_ca6b);

    (mixed >> 8) as f32 / 16_777_216.0 - 0.5
}

fn named<'a>(rig: &'a Rig, moments: &Moments, moment: usize) -> &'a str {
    let (clip, _) = moments.clip_at(moment).expect("a clip");

    &rig.clips[clip].name
}

#[test]
fn a_moment_asked_for_as_it_is_finds_itself_or_one_that_is_the_same() {
    let rig = rover();
    let moments = Moments::of(&rig, &sought(&rig));
    let weights = moments.weighed(&Weights::default());

    for (clip, played) in rig.clips.iter().enumerate() {
        let moment = moments
            .moment_at(clip, played.seconds / 2.0)
            .expect("a moment");
        let (back, seconds) = moments.clip_at(moment).expect("a clip");

        assert_eq!(back, clip);
        assert!((seconds - played.seconds / 2.0).abs() < 0.02, "{seconds}");
    }

    let walk = rig.clip_named("walk").expect("a walk");
    let moment = moments.moment_at(walk, 0.4).expect("a moment");

    let asked = moments.asks(&going(1.4, 0.0), &moments.body_at(moment));
    let found = moments
        .nearest(&asked, &weights, f32::INFINITY)
        .expect("a moment");

    assert!(found.costs < 1e-3, "{found:?}");
    assert_eq!(named(&rig, &moments, found.moment), "walk");
}

#[test]
fn what_is_skipped_by_its_bounds_is_never_what_would_have_been_nearest() {
    let rig = rover();
    let moments = Moments::of(&rig, &sought(&rig));
    let weights = moments.weighed(&Weights {
        way: 2.0,
        steps: 0.5,
        ..Weights::default()
    });

    for seed in 0..200 {
        let from = |at: u32| scattered(seed * 64 + at);
        let ahead = going(from(0) * 6.0, from(1) * 4.0);

        let body: Vec<f32> = (0..15).map(|at| from(at + 2) * 5.0).collect();
        let asked = moments.asks(&ahead, &body);

        let found = moments
            .nearest(&asked, &weights, f32::INFINITY)
            .expect("a moment");
        let least = (0..moments.count())
            .map(|moment| moments.likeness(moment, &asked, &weights).whole())
            .fold(f32::INFINITY, f32::min);

        assert!(
            (found.costs - least).abs() < 1e-3 * least,
            "{found:?} {least}"
        );
        assert_eq!(moments.nearest(&asked, &weights, least * 0.99), None);
    }
}

#[test]
fn a_way_that_turns_or_comes_to_rest_finds_a_clip_that_does() {
    let rig = rover();
    let moments = Moments::of(&rig, &sought(&rig));
    let weights = moments.weighed(&Weights::default());

    let walk = rig.clip_named("walk").expect("a walk");
    let walking = moments.body_at(moments.moment_at(walk, 0.3).expect("a moment"));
    let found_going = |ahead: [Ahead; MOMENTS_AHEAD]| {
        let asked = moments.asks(&ahead, &walking);
        let found = moments
            .nearest(&asked, &weights, f32::INFINITY)
            .expect("a moment");

        named(&rig, &moments, found.moment).to_owned()
    };
    let halting = SECONDS_AHEAD.map(|seconds| Ahead {
        at: Vec2::new(0.0, 0.35 * (seconds / 0.5_f32).min(1.0)),
        turned: 0.0,
    });

    assert!(found_going(going(1.4, 1.9)).ends_with("left"));
    assert!(found_going(going(1.4, -1.9)).ends_with("right"));
    assert!(found_going(halting).starts_with("halt"));
    assert!(found_going(going(3.0, 0.0)).contains("jog"));
}

#[test]
fn what_is_never_to_be_entered_is_not_and_what_is_drawn_to_is_rather() {
    let rig = rover();
    let walk = rig.clip_named("walk").expect("a walk");

    let round = |drawn: Vec<Drawn>| {
        let moments = Moments::of(
            &rig,
            &Sought {
                drawn,
                ..sought(&rig)
            },
        );
        let weights = moments.weighed(&Weights::default());
        let moment = moments.moment_at(walk, 0.4).expect("a moment");

        let asked = moments.asks(&going(1.4, 0.0), &moments.body_at(moment));
        let found = moments
            .nearest(&asked, &weights, f32::INFINITY)
            .expect("a moment");

        moments.clip_at(found.moment).expect("a clip")
    };
    let throughout = |costs: f32| Drawn {
        clip: walk,
        from: 0.0,
        lasts: 10.0,
        costs,
    };

    let (as_it_is, seconds) = round(Vec::new());
    let (kept_out, _) = round(vec![throughout(f32::INFINITY)]);
    let (_, drawn_to) = round(vec![Drawn {
        from: 1.0,
        lasts: 0.1,
        ..throughout(-100.0)
    }]);

    assert_eq!(as_it_is, walk);
    assert!(
        (seconds - 0.4).abs() < 0.04 || (seconds - 1.29).abs() < 0.04,
        "{seconds}"
    );
    assert_ne!(kept_out, walk);
    assert!((0.96..=1.12).contains(&drawn_to), "{drawn_to}");
}

#[test]
#[ignore = "it measures and proves nothing"]
fn what_a_search_and_a_minute_of_clips_cost() {
    let rig = rover();

    for times in [1, 4, 16] {
        let mut longer = rig.clone();

        for _ in 1..times {
            longer.clips.extend(rig.clips.iter().cloned());
        }

        let begun = Instant::now();
        let moments = Moments::of(&longer, &sought(&longer));
        let made_in = begun.elapsed();

        let minutes = longer.clips.iter().map(|clip| clip.seconds).sum::<f32>() / 60.0;
        let weights = moments.weighed(&Weights::default());
        let asked: Vec<Vec<f32>> = (0..64)
            .map(|seed| {
                let moment = (seed as usize * 911) % moments.count();

                moments.asks(
                    &going(1.5 + scattered(seed) * 3.0, scattered(seed + 99) * 4.0),
                    &moments.body_at(moment),
                )
            })
            .collect();
        let begun = Instant::now();

        for search in 0..SEARCHES {
            black_box(moments.nearest(
                &asked[search as usize % asked.len()],
                &weights,
                f32::INFINITY,
            ));
        }

        println!(
            "{minutes:.2} minutes, {} moments: made in {made_in:?}, {:.0} KiB a minute, {:?} a search",
            moments.count(),
            moments.bytes() as f32 / 1024.0 / minutes,
            begun.elapsed() / SEARCHES,
        );
    }
}
