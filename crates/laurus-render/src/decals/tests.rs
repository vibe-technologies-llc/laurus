use std::f32::consts::FRAC_PI_4;

use glam::{DVec3, Mat3, Vec3};

use super::{
    BITS_OF_A_LAYER, Boxed, Decal, Decals, FallsOn, Leaning, MOST_DECALS, SeenFrom, Strengths,
    grown,
};
use crate::{ground::Look, shaders};

const FROM_THE_MIDDLE: SeenFrom = SeenFrom {
    eye: DVec3::ZERO,
    radians_of_a_pixel: 1e-3,
};

fn laid(at: DVec3, half: f32) -> Decal {
    Decal {
        at,
        turned: Mat3::from_rotation_y(at.x as f32) * Mat3::from_rotation_x(at.z as f32),
        half: Vec3::new(half, half * 0.5, half * 0.25),
        look: Look(0),
        colour: [1.0; 4],
        strengths: Strengths::WHOLE,
        roughness: 1.0,
        metalness: 0.0,
        leaning: Leaning {
            whole_to: FRAC_PI_4,
            gone_at: 1.0,
        },
        fades_over: 0.1,
        falls_on: FallsOn::Everything,
    }
}

fn strewn(count: usize) -> Vec<Decal> {
    (0..count)
        .map(|number| {
            let along = number as f64;

            laid(
                DVec3::new(
                    (along * 0.37).sin() * 6.0,
                    (along * 0.73).cos() * 2.0,
                    (along * 1.31).sin() * 6.0,
                ),
                0.3 + (number % 7) as f32 * 0.2,
            )
        })
        .collect()
}

fn holds(boxed: &Boxed, place: Vec3) -> bool {
    place.cmpge(boxed.least).all() && place.cmple(boxed.most).all()
}

fn found_in(tree: &[shaders::Twig], above: u32, place: Vec3) -> Option<u32> {
    let mut found = None;
    let mut at = 0;

    while let Some(twig) = tree.get(at) {
        let lowest = twig.layers & ((1 << BITS_OF_A_LAYER) - 1);
        let uppermost = twig.layers >> BITS_OF_A_LAYER;

        let is_within =
            place.cmpge(Vec3::from(twig.least)).all() && place.cmple(Vec3::from(twig.most)).all();

        if lowest >= above || found.is_some_and(|found| uppermost <= found) || !is_within {
            assert!(twig.after as usize > at);

            at = twig.after as usize;

            continue;
        }

        if lowest == uppermost {
            found = Some(lowest);
        }

        at += 1;
    }

    found
}

#[test]
fn the_tree_finds_at_every_place_what_looking_at_each_would_from_the_uppermost_down() {
    let decals = strewn(300);
    let boxes: Vec<Boxed> = decals
        .iter()
        .enumerate()
        .map(|(layer, decal)| decal.boxed(layer, DVec3::ZERO))
        .collect();
    let mut tree = Vec::new();

    grown(&mut boxes.clone(), &mut tree);

    assert_eq!(tree.len(), boxes.len() * 2 - 1);
    assert_eq!(tree[0].after as usize, tree.len());

    let mut deepest = 0;

    for number in 0..4000_u32 {
        let along = number as f32;
        let place = Vec3::new(
            (along * 0.77).sin() * 7.0,
            (along * 0.31).cos() * 3.0,
            (along * 0.13).sin() * 7.0,
        );
        let mut wanted: Vec<u32> = boxes
            .iter()
            .filter(|boxed| holds(boxed, place))
            .map(|boxed| boxed.layer)
            .collect();
        let mut found = Vec::new();
        let mut above = u32::MAX;

        while let Some(layer) = found_in(&tree, above, place) {
            found.push(layer);
            above = layer;
        }

        wanted.reverse();
        deepest = deepest.max(found.len());

        assert_eq!(found, wanted, "{place}");
    }

    assert!(deepest > 3, "{deepest}");
}

#[test]
fn past_the_most_there_may_be_those_that_look_smallest_are_left_out_and_the_rest_keep_their_order()
{
    let near = (0..MOST_DECALS).map(|number| laid(DVec3::new(number as f64 * 0.01, 0.0, 9.0), 1.0));
    let far = (0..40).map(|number| laid(DVec3::new(0.0, number as f64, 400.0), 1.0));

    let decals: Vec<Decal> = far.chain(near).collect();

    let (said, told) = Decals::default().said(&decals, &FROM_THE_MIDDLE);

    assert_eq!((told.drawn, told.left_out), (MOST_DECALS as u32, 40));
    assert_eq!(*said.shown, decals[40..]);
}

#[test]
fn what_is_narrower_than_a_pixel_or_of_nothing_is_not_sent() {
    let speck = laid(DVec3::new(0.0, 0.0, 3000.0), 1.0);
    let flat = Decal {
        half: Vec3::new(1.0, 1.0, 0.0),
        ..laid(DVec3::Z, 1.0)
    };
    let clear = Decal {
        colour: [1.0, 1.0, 1.0, 0.0],
        ..laid(DVec3::Z, 1.0)
    };
    let nowhere = laid(DVec3::NAN, 1.0);

    let (said, told) = Decals::default().said(&[speck, flat, clear, nowhere], &FROM_THE_MIDDLE);

    assert_eq!((told.drawn, told.left_out, said.twigs), (0, 0, 0));
}

#[test]
fn nothing_is_said_again_while_the_eye_stays_about_and_nothing_changes() {
    let decals = strewn(20);
    let mut kept = Decals::default();
    let from = |x: f64| SeenFrom {
        eye: DVec3::X * x,
        ..FROM_THE_MIDDLE
    };

    let (first, _) = kept.said(&decals, &from(0.0));
    let (near, _) = kept.said(&decals, &from(20.0));
    let (far, _) = kept.said(&decals, &from(50.0));
    let (fewer, _) = kept.said(&decals[1..], &from(50.0));

    assert_eq!(near.from, first.from);
    assert_eq!(far.from, DVec3::X * 50.0);
    assert_eq!((far.twigs, fewer.twigs), (39, 37));
}
