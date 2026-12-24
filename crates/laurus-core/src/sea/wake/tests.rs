use std::f64::consts::{PI, TAU};

use glam::DVec2;

use super::{
    ANSWERS, LONGEST_FELT, MOMENTS, MOMENTS_BETWEEN_TWO, PLACES, Press, Pressing,
    SPREADS_BETWEEN_TWO_PLACES, Wake,
};

const BETWEEN: f64 = 0.1;
const HALF: DVec2 = DVec2::new(1.2, 1.2);
const DRAUGHT: f64 = 0.3;

fn round() -> Press {
    Press {
        half: HALF,
        right: DVec2::X,
        draught: DRAUGHT,
        is_round: true,
    }
}

fn hull(half: DVec2) -> Press {
    Press {
        half,
        is_round: false,
        ..round()
    }
}

fn all_the_while(pressing: &Pressing, away: DVec2, let_go_for: f64) -> Wake {
    (0..=(LONGEST_FELT / BETWEEN) as usize).fold(Wake::NONE, |felt, record| {
        let lasted = if record == 0 { BETWEEN / 2.0 } else { BETWEEN };
        let ago = let_go_for + record as f64 * BETWEEN;

        felt.and(pressing.after(ago).felt(away).over(lasted))
    })
}

fn let_go(away: f64, seconds: f64) -> f64 {
    const FINEST: f64 = 0.01;

    let spread = 0.408 * HALF.x;

    (0..1200)
        .map(|part| {
            let a_metre = (f64::from(part) + 0.5) * FINEST;
            let lost = (-seconds * (0.06 + 0.004 * a_metre * a_metre)).exp();

            a_metre
                * (-a_metre * a_metre * spread * spread / 2.0).exp()
                * libm::j0(a_metre * away)
                * ((9.81 * a_metre).sqrt() * seconds).cos()
                * lost
                * FINEST
        })
        .sum::<f64>()
        * -round().cubic_metres()
        / TAU
}

#[test]
fn water_that_was_long_held_down_and_is_let_go_rings_as_deep_water_does() {
    let pressing = round().pressing();

    let mut highest: f64 = 0.0;

    for seconds in [1.0, 2.0, 4.0] {
        for away in [0.0, 2.0, 5.0, 9.0] {
            let felt = all_the_while(&pressing, DVec2::X * away, seconds).height;
            let truth = let_go(away, seconds);

            assert!(
                (felt - truth).abs() < 0.008,
                "{felt} for {truth} at {away} after {seconds}"
            );

            highest = highest.max(truth.abs());
        }
    }

    assert!(highest > 0.03, "{highest}");
}

#[test]
fn what_lies_still_raises_nothing_far_from_it() {
    for pressing in [round(), hull(DVec2::new(1.0, 3.0))].map(|press| press.pressing()) {
        let felt = all_the_while(&pressing, DVec2::new(4.0, 6.0), 0.0);

        assert!(felt.height.abs() < 0.004, "{felt:?}");
    }
}

#[test]
fn a_wake_leans_and_rises_as_its_heights_say() {
    const HARDLY: f64 = 0.02;

    let pressing = hull(DVec2::new(1.0, 3.0)).pressing();
    let away = DVec2::new(5.0, 3.0);

    for ago in [1.5, 3.0, 6.0] {
        let felt = pressing.after(ago).felt(away);
        let high = |aside: DVec2, later: f64| pressing.after(ago + later).felt(away + aside).height;

        let leans = DVec2::new(
            high(DVec2::X * HARDLY, 0.0) - high(DVec2::NEG_X * HARDLY, 0.0),
            high(DVec2::Y * HARDLY, 0.0) - high(DVec2::NEG_Y * HARDLY, 0.0),
        ) / (2.0 * HARDLY);
        let rises = (high(DVec2::ZERO, HARDLY) - high(DVec2::ZERO, -HARDLY)) / (2.0 * HARDLY);

        assert!(felt.slope.distance(leans) < 0.03, "{felt:?} for {leans}");
        assert!((felt.rises - rises).abs() < 0.05, "{felt:?} for {rises}");
    }
}

#[test]
fn a_long_hull_presses_as_much_as_it_displaces_along_the_whole_of_it() {
    let long = hull(DVec2::new(1.0, 4.0));
    let pressing = long.pressing();

    let sum: f64 = pressing.dents.iter().map(|dent| dent.cubic_metres).sum();
    let reaches = |way: DVec2| {
        pressing
            .dents
            .iter()
            .map(|dent| dent.cubic_metres * (dent.aside.dot(way).powi(2) + dent.spread.powi(2)))
            .sum::<f64>()
            / sum
    };

    assert!((sum - long.cubic_metres()).abs() < 1e-9);
    assert!((reaches(DVec2::Y).sqrt() - 0.488 * 4.0).abs() < 1e-6);
    assert!(reaches(DVec2::X).sqrt() < 0.45 * 4.0 / 2.0);
    assert!((round().cubic_metres() - PI / 2.0 * HALF.x * HALF.y * DRAUGHT).abs() < 1e-9);
}

#[test]
fn what_is_passed_over_as_too_early_or_too_late_hardly_moves_the_water() {
    let most = |is_kept: bool| {
        (0..PLACES * MOMENTS)
            .filter_map(|number| {
                let [place, moment] = [number / MOMENTS, number % MOMENTS];
                let far = place as f64 * SPREADS_BETWEEN_TWO_PLACES;
                let late = moment as f64 * MOMENTS_BETWEEN_TWO;

                (ANSWERS.at(far, late).is_some() == is_kept)
                    .then(|| ANSWERS.of_a_place[place][moment].x.abs())
            })
            .fold(0.0, f32::max)
    };
    let [kept, passed_over] = [true, false].map(most);

    assert!(passed_over < 0.002 * kept, "{passed_over} beside {kept}");
}

#[test]
fn a_wake_is_felt_nowhere_beyond_where_it_is_said_to_reach_and_somewhere_near_it() {
    for (press, ago) in [round(), hull(DVec2::new(1.0, 4.0))]
        .into_iter()
        .flat_map(|press| [0.1, 0.8, 3.0, 9.0, 16.0].map(|ago| (press, ago)))
    {
        let ringing = press.pressing().after(ago);
        let reaches = ringing.reaches();
        let is_felt_at = |far: f64| {
            (0..64).any(|way| {
                let way = DVec2::from_angle(f64::from(way) * PI / 32.0);

                ringing.felt(way * far) != Wake::NONE
            })
        };

        assert!(
            (0..400).all(|step| !is_felt_at(reaches * (1.0 + f64::from(step) * 0.01))),
            "{ago}: {reaches}"
        );
        assert_eq!(
            is_felt_at(reaches * 0.75),
            reaches > 0.0,
            "{ago}: {reaches}"
        );
    }
}
