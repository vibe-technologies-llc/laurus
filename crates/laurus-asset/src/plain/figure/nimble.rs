use std::f32::consts::{PI, TAU};

use glam::{Quat, Vec3};

use super::{Foot, HIPS, LEGS, SIDEWAYS, Stands, moving, rest, smooth};
use crate::plain::Swings;

#[derive(Clone, Copy)]
struct Run {
    metres: f32,
    seconds: f32,
    on_the_ground: f32,
    lands_ahead: f32,
    lifts: f32,
    sinks: f32,
    bounces: f32,
    leans: f32,
    swings: f32,
    elbows: f32,
}

const JOG: Run = Run {
    metres: 1.9,
    seconds: 0.76,
    on_the_ground: 0.42,
    lands_ahead: 0.34,
    lifts: 0.2,
    sinks: 0.08,
    bounces: 0.025,
    leans: 0.1,
    swings: 0.55,
    elbows: 1.0,
};
const RUN: Run = Run {
    metres: 3.5,
    seconds: 0.54,
    on_the_ground: 0.27,
    lands_ahead: 0.34,
    lifts: 0.42,
    sinks: 0.1,
    bounces: 0.045,
    leans: 0.24,
    swings: 0.95,
    elbows: 1.4,
};
const SPRINT: Run = Run {
    metres: 4.6,
    seconds: 0.48,
    on_the_ground: 0.22,
    lands_ahead: 0.36,
    lifts: 0.5,
    sinks: 0.11,
    bounces: 0.05,
    leans: 0.36,
    swings: 1.2,
    elbows: 1.5,
};
const CREEP: Run = Run {
    metres: 1.3,
    seconds: 0.7,
    on_the_ground: 0.55,
    lands_ahead: 0.36,
    lifts: 0.1,
    sinks: 0.46,
    bounces: 0.01,
    leans: 0.95,
    swings: 0.35,
    elbows: 0.9,
};

const ROLLS_OFF_A_WALL: f32 = 0.42;

fn from_the_hips(hips: Vec3, turned: Quat, at: Vec3) -> Vec3 {
    hips + turned * at
}

fn runs(run: Run, share: f32) -> Stands {
    let foot = |leg: usize| {
        let since_it_came_down = (share + 0.5 * leg as f32).fract();
        let in_the_air =
            ((since_it_came_down - run.on_the_ground) / (1.0 - run.on_the_ground)).max(0.0);
        let leaves_at = run.lands_ahead - run.on_the_ground * run.metres;

        let along = if in_the_air > 0.0 {
            leaves_at + (run.lands_ahead - leaves_at) * smooth(in_the_air)
        } else {
            run.lands_ahead - since_it_came_down * run.metres
        };
        let lifted = (in_the_air.powf(0.75) * PI).sin().max(0.0);
        let on_its_toes = (since_it_came_down / run.on_the_ground).min(1.0).powi(2)
            * (1.0 - in_the_air * 3.0).max(0.0);

        Foot {
            ankle: rest(LEGS[leg][2])
                + Vec3::new(
                    -0.02 * SIDEWAYS[leg],
                    run.lifts * lifted + 0.07 * on_its_toes,
                    along,
                ),
            turned: 0.0,
            tipped: 0.6 * on_its_toes + 1.1 * run.lifts * (in_the_air * TAU).sin(),
        }
    };
    let swing = run.swings * ((share - 0.1) * TAU).cos();
    let bounce = run.bounces * ((share * 2.0 + 0.6 - run.on_the_ground) * TAU).cos();

    Stands {
        sinks: run.sinks + bounce,
        feet: [foot(0), foot(1)],
        swing: [-swing - 0.1, swing - 0.1],
        elbows: [run.elbows; 2],
        leans: run.leans,
        nods: run.leans * 0.2,
        raised: [0.1; 2],
        ..Stands::default()
    }
}

fn along_a_wall(side: usize, share: f32) -> Stands {
    let ran = runs(RUN, share);
    let rolls = ROLLS_OFF_A_WALL * SIDEWAYS[side];
    let hips = rest(HIPS) - Vec3::Y * ran.sinks;
    let turned = Quat::from_rotation_z(rolls);

    let foot = |leg: usize| {
        let Foot {
            ankle,
            turned: about,
            tipped,
        } = ran.feet[leg];

        Foot {
            ankle: from_the_hips(hips, turned, ankle - hips),
            turned: about,
            tipped,
        }
    };

    let mut raised = [0.25; 2];
    let mut swing = ran.swing;
    let mut elbows = ran.elbows;

    raised[side] = 0.75;
    swing[side] = 0.5;
    elbows[side] = 0.2;
    raised[1 - side] = 0.8;

    Stands {
        rolls,
        feet: [foot(0), foot(1)],
        raised,
        swing,
        elbows,
        leans: 0.12,
        nods: 0.0,
        ..ran
    }
}

const fn hung(leg: usize, up: f32, along: f32, tipped: f32) -> Foot {
    Foot {
        ankle: Vec3::new(rest(LEGS[leg][2]).x, 0.08 + up, along),
        turned: 0.0,
        tipped,
    }
}

fn between(from: Stands, to: Stands, share: f32) -> Stands {
    let by = share.clamp(0.0, 1.0);
    let mix = |from: f32, to: f32| from + (to - from) * by;
    let both = |from: [f32; 2], to: [f32; 2]| [mix(from[0], to[0]), mix(from[1], to[1])];

    let foot = |leg: usize| {
        let [from, to] = [from.feet[leg], to.feet[leg]];

        Foot {
            ankle: from.ankle.lerp(to.ankle, by),
            turned: mix(from.turned, to.turned),
            tipped: mix(from.tipped, to.tipped),
        }
    };

    Stands {
        sinks: mix(from.sinks, to.sinks),
        along: mix(from.along, to.along),
        aside: mix(from.aside, to.aside),
        turned: mix(from.turned, to.turned),
        feet: [foot(0), foot(1)],
        swing: both(from.swing, to.swing),
        leans: mix(from.leans, to.leans),
        rolls: mix(from.rolls, to.rolls),
        nods: mix(from.nods, to.nods),
        raised: both(from.raised, to.raised),
        elbows: both(from.elbows, to.elbows),
        knees: mix(from.knees, to.knees),
        holds: to.holds,
    }
}

fn through(poses: &[(f32, Stands)], share: f32) -> Stands {
    let after = poses
        .iter()
        .position(|(at, _)| *at > share)
        .unwrap_or(poses.len() - 1)
        .max(1);
    let [(began, from), (ends, to)] = [poses[after - 1], poses[after]];

    between(
        from,
        to,
        smooth(((share - began) / (ends - began)).clamp(0.0, 1.0)),
    )
}

fn pushes_off() -> Stands {
    Stands {
        sinks: 0.02,
        feet: [hung(0, 0.32, 0.3, 0.1), hung(1, 0.06, -0.42, 0.9)],
        swing: [-0.9, 1.5],
        elbows: [0.7, 0.6],
        raised: [0.25; 2],
        leans: 0.12,
        ..Stands::default()
    }
}

fn flies() -> Stands {
    Stands {
        sinks: 0.0,
        feet: [hung(0, 0.4, 0.42, -0.1), hung(1, 0.42, -0.4, 1.2)],
        swing: [-0.7, 1.2],
        elbows: [0.6, 0.5],
        raised: [0.75, 0.6],
        leans: 0.22,
        nods: 0.1,
        ..Stands::default()
    }
}

fn leaps(share: f32) -> Stands {
    through(&[(0.0, pushes_off()), (1.0, flies())], share)
}

fn falls(share: f32) -> Stands {
    let (sways, across) = (share * TAU).sin_cos();

    Stands {
        sinks: -0.02,
        feet: [
            hung(0, 0.2 + 0.05 * sways, 0.2 + 0.04 * across, 0.35),
            hung(1, 0.14 - 0.05 * sways, -0.16 - 0.04 * across, 0.6),
        ],
        swing: [0.25 + 0.15 * sways, 0.25 - 0.15 * sways],
        elbows: [0.35; 2],
        raised: [1.35 + 0.12 * across, 1.35 - 0.12 * across],
        leans: 0.16,
        nods: 0.3,
        ..Stands::default()
    }
}

fn slides(share: f32) -> Stands {
    let shakes = (share * TAU).sin();

    Stands {
        sinks: 0.68 + 0.006 * shakes,
        along: -0.1,
        feet: [
            hung(0, 0.03, 0.66, -0.5),
            Foot {
                ankle: Vec3::new(-0.13, 0.12, 0.28),
                turned: -0.5,
                tipped: 0.0,
            },
        ],
        swing: [0.75 + 0.05 * shakes, -0.95],
        elbows: [0.5, 0.1],
        raised: [0.7, 0.35],
        leans: -0.62,
        nods: -0.05,
        ..Stands::default()
    }
}

fn vaults(share: f32) -> Stands {
    let tucked = |up: f32, along: f32| Stands {
        sinks: 0.24,
        rolls: 0.42,
        feet: [
            Foot {
                ankle: Vec3::new(-0.26, 0.46 + up, 0.12 + along),
                turned: 0.0,
                tipped: 0.5,
            },
            Foot {
                ankle: Vec3::new(-0.46, 0.52 + up, 0.28 + along),
                turned: 0.0,
                tipped: 0.2,
            },
        ],
        swing: [0.15, 0.9],
        elbows: [-0.2, 0.5],
        raised: [0.75, 1.0],
        leans: 0.5,
        nods: 0.1,
        ..Stands::default()
    };

    through(
        &[
            (0.0, pushes_off()),
            (0.4, tucked(0.0, -0.12)),
            (0.7, tucked(0.02, 0.2)),
            (1.0, flies()),
        ],
        share,
    )
}

fn hangs(share: f32) -> Stands {
    let (sways, _) = (share * TAU).sin_cos();

    Stands {
        sinks: -0.17,
        along: -0.03,
        feet: [
            hung(0, 0.26 + 0.02 * sways, 0.07 + 0.03 * sways, 0.4),
            hung(1, 0.2 - 0.02 * sways, 0.0 + 0.04 * sways, 0.6),
        ],
        swing: [2.8, 2.8],
        elbows: [-0.2; 2],
        raised: [0.12; 2],
        leans: 0.03,
        nods: -0.35,
        ..Stands::default()
    }
}

fn pulls_up(share: f32) -> Stands {
    let draws = Stands {
        sinks: -0.06,
        feet: [hung(0, 0.42, 0.13, 0.5), hung(1, 0.22, 0.05, 0.6)],
        swing: [1.7, 1.7],
        elbows: [1.1; 2],
        raised: [0.3; 2],
        leans: 0.12,
        nods: -0.15,
        ..Stands::default()
    };
    let presses = Stands {
        sinks: 0.12,
        along: 0.06,
        feet: [hung(0, 0.36, 0.22, 0.2), hung(1, 0.1, -0.12, 0.8)],
        swing: [0.55, 0.55],
        elbows: [0.1; 2],
        raised: [0.2; 2],
        leans: 0.6,
        nods: 0.1,
        ..Stands::default()
    };
    let rises = Stands {
        sinks: 0.34,
        along: 0.05,
        feet: [hung(0, 0.04, 0.24, 0.0), hung(1, 0.03, -0.2, 0.6)],
        swing: [0.3, 0.4],
        elbows: [0.5; 2],
        raised: [0.2; 2],
        leans: 0.75,
        nods: 0.1,
        ..Stands::default()
    };

    through(
        &[
            (0.0, hangs(0.0)),
            (0.35, draws),
            (0.7, presses),
            (1.0, rises),
        ],
        share,
    )
}

fn cheers(share: f32) -> Stands {
    let hop = (share * PI).sin().max(0.0);
    let waves = (share * TAU).sin();
    let foot = |leg: usize| Foot {
        ankle: rest(LEGS[leg][2]) + Vec3::new(0.04 * SIDEWAYS[leg], 0.16 * hop, 0.0),
        turned: 0.0,
        tipped: 0.5 * hop,
    };

    Stands {
        sinks: 0.1 - 0.24 * hop,
        feet: [foot(0), foot(1)],
        swing: [2.7 + 0.15 * waves, 2.7 - 0.15 * waves],
        elbows: [0.25; 2],
        raised: [0.45; 2],
        nods: -0.25,
        ..Stands::default()
    }
}

pub fn clips() -> Vec<Swings> {
    let [jog, run, sprint, creep] =
        [JOG, RUN, SPRINT, CREEP].map(|run| move |share: f32| runs(run, share));

    vec![
        moving("jog", JOG.seconds, jog),
        moving("run", RUN.seconds, run),
        moving("sprint", SPRINT.seconds, sprint),
        moving("creep", CREEP.seconds, creep),
        moving("leap", 0.3, leaps),
        moving("fall", 1.2, falls),
        moving("slide", 0.8, slides),
        moving("vault", 0.42, vaults),
        moving("hang", 2.6, hangs),
        moving("pull up", 0.8, pulls_up),
        moving("wall at the left", RUN.seconds, |share| {
            along_a_wall(0, share)
        }),
        moving("wall at the right", RUN.seconds, |share| {
            along_a_wall(1, share)
        }),
        moving("cheer", 0.7, cheers),
    ]
}
