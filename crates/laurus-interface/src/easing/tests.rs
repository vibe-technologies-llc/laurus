use super::{CURVES, Curve, Ease, Eased, Eases, Over};

const SHARES: usize = 1000;

fn over(now: f64, seconds: f64, curve: Curve) -> Over {
    Over {
        now,
        seconds,
        curve,
    }
}

#[test]
fn every_curve_begins_at_nothing_ends_whole_and_stays_between() {
    let curves: Vec<Curve> = CURVES
        .iter()
        .filter_map(|name| Curve::named(name))
        .collect();

    let halves = curves.iter().map(|curve| curve.at(0.5)).collect::<Vec<_>>();

    assert_eq!(curves, [Curve::Linear, Curve::In, Curve::Out, Curve::InOut]);
    assert_eq!(Curve::named("bounce"), None);
    assert_eq!(halves, [0.5, 0.125, 0.875, 0.5]);

    for curve in curves {
        let all: Vec<f64> = (0..=SHARES)
            .map(|step| curve.at(step as f64 / SHARES as f64))
            .collect();

        assert_eq!(curve.at(0.0), 0.0, "{curve:?}");
        assert_eq!(curve.at(1.0), 1.0, "{curve:?}");
        assert!(all.is_sorted(), "{curve:?}");
        assert!(all.iter().all(|at| (0.0..=1.0).contains(at)), "{curve:?}");

        for (beyond, held_to) in [(-1.0, 0.0), (2.0, 1.0), (f64::NAN, 0.0)] {
            assert_eq!(curve.at(beyond), held_to, "{curve:?} {beyond}");
        }
    }
}

#[test]
fn an_ease_lands_exactly_where_it_goes_and_one_of_no_time_is_there_at_once() {
    let counting = Ease {
        from: 0.0_f64,
        to: 37.0,
        over: over(0.0, 0.4, Curve::Out),
    };
    let at_once = Ease {
        over: over(0.0, 0.0, Curve::Out),
        ..counting
    };

    assert_eq!(counting.at(0.0), 0.0);
    assert_eq!(counting.at(0.2), 37.0 * 0.875);
    assert_eq!(counting.at(0.4), 37.0);
    assert_eq!(counting.at(99.0), 37.0);
    assert_eq!(at_once.at(0.0), 37.0);
}

#[test]
fn a_second_ease_of_a_kind_starts_from_where_the_first_stands() {
    let mut eases = Eases::default();

    eases.fades(0.0, over(0.0, 1.0, Curve::Linear));
    eases.slides([100.0, 0.0], over(0.0, 2.0, Curve::Linear));

    let half_faded = eases.at(0.5);

    eases.fades(1.0, over(0.5, 1.0, Curve::Linear));

    let turned = eases.at(0.5);
    let back = eases.at(1.0);

    assert_eq!(Eases::default().at(3.0), Eased::default());
    assert_eq!(half_faded.opacity, 0.5);
    assert_eq!(turned.opacity, 0.5);
    assert_eq!(back.opacity, 0.75);
    assert_eq!(back.offset, [50.0, 0.0]);
    assert_eq!(eases.at(9.0).opacity, 1.0);
}

#[test]
fn a_shake_dies_away_over_its_time_and_a_second_never_cuts_the_first_short() {
    let mut eases = Eases::default();

    eases.shakes(10.0, over(0.0, 1.0, Curve::Linear));

    let farthest = |eases: &Eases, from: f64, to: f64| {
        (0..=100)
            .map(|step| {
                eases
                    .at(from + (to - from) * f64::from(step) / 100.0)
                    .offset
            })
            .flat_map(|offset| offset.map(f32::abs))
            .fold(0.0, f32::max)
    };

    let early = farthest(&eases, 0.0, 0.1);
    let late = farthest(&eases, 0.9, 1.0);

    eases.shakes(2.0, over(0.5, 1.0, Curve::Linear));

    let again = eases.at(0.5);

    assert!(early > 8.0 && early <= 10.0, "{early}");
    assert!(late <= 1.0, "{late}");
    assert_eq!(again.offset, [0.0; 2]);
    assert!(farthest(&eases, 0.5, 0.6) > 4.0);
    assert_eq!(eases.at(1.5).offset, [0.0; 2]);
    assert_eq!(eases.at(2.0).offset, [0.0; 2]);
}
