use std::f64::consts::TAU;

use glam::{DVec2, DVec3};
use laurus_runtime::Minded;

use crate::felt::{Line, Lines, arc, ring};

const ALL_ROUND: f32 = 360.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kept {
    SeenAt,
    HeardAt,
    GoesTo,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Remembered {
    pub kept: Kept,
    pub at: DVec3,
    pub is_now: bool,
}

pub fn lines_of_a_mind(minded: &Minded) -> Lines {
    let mut lines = Lines::default();
    let ahead = DVec2::new(minded.ahead.x, minded.ahead.z).normalize_or(DVec2::NEG_Y);
    let sight = f64::from(minded.mind.sight);
    let hearing = f64::from(minded.mind.hearing);

    let at = |turn: f64| {
        let toward = DVec2::from_angle(turn).rotate(ahead) * sight;

        minded.eyes + DVec3::new(toward.x, 0.0, toward.y)
    };

    if minded.mind.view >= ALL_ROUND {
        arc(at, [0.0, TAU], &mut lines.plain);
    } else if sight > 0.0 {
        let half = f64::from(minded.mind.view).to_radians() * 0.5;

        arc(at, [-half, half], &mut lines.plain);
        lines
            .plain
            .extend([-half, half].map(|side| [minded.eyes, at(side)]));
    }

    if hearing > 0.0 {
        ring(minded.eyes, DVec3::Y, hearing, &mut lines.faint);
    }

    lines
}

pub fn lines_of_what_it_senses(minded: &Minded) -> Vec<Line> {
    let sees = minded.watched.filter(|_| minded.senses.sees);
    let hears = minded
        .mind
        .heard_at
        .filter(|_| minded.senses.hears)
        .map(DVec3::from);

    sees.into_iter()
        .chain(hears)
        .map(|sensed| [minded.eyes, sensed])
        .collect()
}

pub fn lines_to_where_it_was_last(minded: &Minded) -> Vec<Line> {
    let kept = [
        (minded.mind.seen_at, minded.senses.sees),
        (minded.mind.heard_at, minded.senses.hears),
    ];

    kept.into_iter()
        .filter(|(_, is_now)| !is_now)
        .filter_map(|(at, _)| at)
        .map(|at| [minded.eyes, DVec3::from(at)])
        .collect()
}

pub fn remembered(minded: &Minded) -> Vec<Remembered> {
    let mind = &minded.mind;
    let senses = &minded.senses;

    [
        (Kept::GoesTo, minded.goes_to.map(|to| to.to_array()), false),
        (Kept::SeenAt, mind.seen_at, senses.sees),
        (Kept::HeardAt, mind.heard_at, senses.hears),
    ]
    .into_iter()
    .filter_map(|(kept, at, is_now)| {
        Some(Remembered {
            kept,
            at: DVec3::from(at?),
            is_now,
        })
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use glam::DVec3;
    use laurus_runtime::{Mind, Minded, Senses};

    use super::{
        Kept, lines_of_a_mind, lines_of_what_it_senses, lines_to_where_it_was_last, remembered,
    };

    const EYES: DVec3 = DVec3::new(100.0, 1.6, -40.0);

    fn minded(mind: Mind, senses: Senses) -> Minded {
        Minded {
            mind,
            senses,
            took: None,
            eyes: EYES,
            feet: EYES.with_y(0.0),
            ahead: DVec3::NEG_Z,
            watched: Some(EYES + DVec3::NEG_Z * 4.0),
            goes_to: None,
        }
    }

    #[test]
    fn what_a_mind_sees_is_drawn_as_far_and_as_wide_as_it_sees_and_what_it_hears_all_round() {
        let of = minded(
            Mind {
                sight: 10.0,
                view: 90.0,
                hearing: 6.0,
                ..Mind::default()
            },
            Senses::default(),
        );
        let lines = lines_of_a_mind(&of);
        let away = |lines: &[[DVec3; 2]]| {
            lines
                .iter()
                .flatten()
                .map(|at| *at - EYES)
                .filter(|off| off.length() > 1e-6)
                .collect::<Vec<_>>()
        };

        for off in away(&lines.plain) {
            assert!((off.length() - 10.0).abs() < 1e-6);
            assert!(off.normalize().dot(DVec3::NEG_Z) >= 45.0_f64.to_radians().cos() - 1e-6);
        }

        assert!(
            away(&lines.faint)
                .iter()
                .all(|off| (off.length() - 6.0).abs() < 1e-6)
        );
        assert!(!lines.faint.is_empty());

        let deaf = lines_of_a_mind(&minded(Mind::default(), Senses::default()));

        assert!(deaf.faint.is_empty());
    }

    #[test]
    fn what_is_sensed_now_is_led_to_and_what_was_is_only_remembered() {
        let mind = Mind {
            seen_at: Some([90.0, 0.0, -40.0]),
            unseen: 3.0,
            heard_at: Some([100.0, 1.0, -30.0]),
            ..Mind::default()
        };
        let hears = minded(
            mind.clone(),
            Senses {
                hears: true,
                ..Senses::default()
            },
        );
        let sees = minded(
            mind,
            Senses {
                sees: true,
                ..Senses::default()
            },
        );

        assert_eq!(
            lines_of_what_it_senses(&hears),
            [[EYES, DVec3::new(100.0, 1.0, -30.0)]]
        );
        assert_eq!(
            lines_to_where_it_was_last(&hears),
            [[EYES, DVec3::new(90.0, 0.0, -40.0)]]
        );
        assert_eq!(
            lines_of_what_it_senses(&sees),
            [[EYES, EYES + DVec3::NEG_Z * 4.0]]
        );

        let kept: Vec<(Kept, bool)> = remembered(&hears)
            .iter()
            .map(|one| (one.kept, one.is_now))
            .collect();

        assert_eq!(kept, [(Kept::SeenAt, false), (Kept::HeardAt, true)]);
    }
}
