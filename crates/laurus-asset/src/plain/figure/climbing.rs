use std::f32::consts::{PI, TAU};

use glam::Vec3;

use super::{Foot, LEGS, SIDEWAYS, Stands, moving, rest, smooth};
use crate::plain::Swings;

const METRES_A_ROUND: f32 = 0.6;
const METRES_A_SECOND: f32 = 0.7;
const SHARE_OF_A_ROUND_HELD: f32 = 0.62;
const BOTH_FEET_AND_HANDS_HOLD_AT: f32 = 0.06;

const HIGHEST_FOOT: f32 = 0.47;
const HIGHEST_HAND: f32 = 1.74;
const FEET_ARE_AHEAD: f32 = 0.11;
const HANDS_ARE_AHEAD: f32 = 0.17;
const FEET_ARE_APART: f32 = 0.02;
const HANDS_ARE_APART: f32 = 0.17;
const DRAWN_BACK_OFF_A_RUNG: f32 = 0.07;
const KNEES_ARE_TURNED_OUT: f32 = 0.55;
const HIPS_ARE_BACK: f32 = 0.13;
const HIPS_ARE_LOW: f32 = 0.02;
const HIPS_SWAY: f32 = 0.025;
const LEANS_IN: f32 = 0.16;
const LOOKS_UP: f32 = -0.3;
const LOOKS_DOWN: f32 = 0.45;
const LOOKS_AHEAD: f32 = -0.05;

fn reached(round: f32, highest: f32) -> (f32, f32) {
    let since_it_took_hold = round.fract();
    let lifted =
        ((since_it_took_hold - SHARE_OF_A_ROUND_HELD) / (1.0 - SHARE_OF_A_ROUND_HELD)).max(0.0);

    let up = highest + (smooth(lifted) - since_it_took_hold) * METRES_A_ROUND;
    let back = DRAWN_BACK_OFF_A_RUNG * (lifted * PI).sin().powi(2);

    (up, back)
}

fn climbs(share: f32, looks: f32) -> Stands {
    let foot = |leg: usize| {
        let (up, back) = reached(share + 0.5 * leg as f32, HIGHEST_FOOT);

        Foot {
            ankle: Vec3::new(
                rest(LEGS[leg][2]).x + FEET_ARE_APART * SIDEWAYS[leg],
                up,
                FEET_ARE_AHEAD - back,
            ),
            turned: KNEES_ARE_TURNED_OUT / 2.0 * SIDEWAYS[leg],
            tipped: 0.0,
        }
    };
    let hand = |arm: usize| {
        let (up, back) = reached(share + 0.5 * (1 - arm) as f32, HIGHEST_HAND);

        Vec3::new(HANDS_ARE_APART * SIDEWAYS[arm], up, HANDS_ARE_AHEAD - back)
    };

    Stands {
        sinks: HIPS_ARE_LOW,
        along: -HIPS_ARE_BACK,
        aside: HIPS_SWAY * ((share - SHARE_OF_A_ROUND_HELD / 2.0) * TAU).cos(),
        feet: [foot(0), foot(1)],
        holds: Some([hand(0), hand(1)]),
        knees: KNEES_ARE_TURNED_OUT,
        leans: LEANS_IN,
        nods: looks,
        ..Stands::default()
    }
}

pub fn clips() -> Vec<Swings> {
    let seconds = METRES_A_ROUND / METRES_A_SECOND;

    vec![
        moving("climb up", seconds, |share| climbs(share, LOOKS_UP)),
        moving("climb down", seconds, |share| {
            climbs(1.0 - share, LOOKS_DOWN)
        }),
        moving("climb still", seconds, |_| {
            climbs(BOTH_FEET_AND_HANDS_HOLD_AT, LOOKS_AHEAD)
        }),
    ]
}
