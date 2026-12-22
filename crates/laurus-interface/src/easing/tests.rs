use laurus_scene::Curve;

use super::{Ease, Eased, Eases, Over};

fn over(now: f64, seconds: f64, curve: Curve) -> Over {
    Over {
        now,
        seconds,
        curve,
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
fn without_moving_what_slides_or_grows_is_there_at_once_and_what_fades_still_fades() {
    let mut eases = Eases::default();

    eases.fades(0.0, over(0.0, 1.0, Curve::Linear));
    eases.slides([100.0, -20.0], over(0.0, 2.0, Curve::Linear));
    eases.grows(3.0, over(0.0, 2.0, Curve::Linear));
    eases.shakes(50.0, over(0.0, 2.0, Curve::Linear));

    for now in [0.0, 0.25, 0.9] {
        let stands = eases.at_without_moving(now);

        assert_eq!(stands.offset, [100.0, -20.0]);
        assert_eq!(stands.grows, 3.0);
        assert_eq!(stands.opacity, eases.at(now).opacity);
        assert_ne!(stands, eases.at(now));
    }

    assert_eq!(
        Eases::default().at_without_moving(1.0),
        Eases::default().at(1.0)
    );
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
