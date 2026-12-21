use super::{
    Driving, Vehicle,
    tyres::{Going, Tyre, Wheeling, curve, sliding_share, spun_freely},
};

const A_STEP: f64 = 1.0 / 60.0;
const LOAD: f64 = 4000.0;

fn wheel(spins: f64) -> Wheeling {
    Wheeling {
        spins,
        radius: 0.3,
        inertia: 1.0,
        driven: 0.0,
        held: 0.0,
    }
}

fn going(along: f64, across: f64) -> Going {
    Going {
        along,
        across,
        heavy_along: 400.0,
        heavy_across: 400.0,
    }
}

#[test]
fn the_curve_of_a_tyre_peaks_at_its_slip_and_falls_to_sliding_past_it() {
    let peak = curve(1.0);

    assert!((peak - 1.0).abs() < 1e-9, "{peak}");
    assert!(curve(0.5) < peak && curve(2.0) < peak);
    assert!(curve(1e6) < sliding_share());
    assert!((0.75..0.9).contains(&sliding_share()));
}

#[test]
fn a_tyre_pushes_no_harder_than_its_grip_bears_whichever_way_it_slips() {
    let tyre = Tyre::under(1.0, LOAD, LOAD);

    for along in [-1.0, -0.1, 0.0, 0.05, 0.3, 2.0] {
        for across in [-1.0, -0.14, 0.0, 0.07, 0.5] {
            let [x, y] = tyre.pushes(along, across);

            assert!(x.hypot(y) <= LOAD * (1.0 + 1e-9), "{along} {across}");
            assert!(x * along >= 0.0 && y * across <= 0.0, "{along} {across}");
        }
    }
}

#[test]
fn a_heavier_tyre_grips_less_for_each_newton_it_bears() {
    let light = Tyre::under(1.0, LOAD / 2.0, LOAD);
    let heavy = Tyre::under(1.0, LOAD * 2.0, LOAD);

    assert!(light.most() / (LOAD / 2.0) > heavy.most() / (LOAD * 2.0));
}

#[test]
fn a_wheel_that_rolls_with_the_ground_is_neither_pushed_nor_slowed() {
    let tyre = Tyre::under(1.0, LOAD, LOAD);

    let rolled = tyre.rolls(&wheel(20.0 / 0.3), &going(20.0, 0.0), A_STEP);

    assert!(rolled.along.abs() < 1e-6, "{rolled:?}");
    assert!((rolled.spins * 0.3 - 20.0).abs() < 1e-6, "{rolled:?}");
}

#[test]
fn a_wheel_braked_past_its_grip_locks_and_slides() {
    let tyre = Tyre::under(1.0, LOAD, LOAD);
    let braked = Wheeling {
        held: 10_000.0,
        ..wheel(20.0 / 0.3)
    };

    let rolled = tyre.rolls(&braked, &going(20.0, 0.0), A_STEP);
    let sliding = -sliding_share() * LOAD * A_STEP;

    assert_eq!(rolled.spins, 0.0);
    assert!(
        (rolled.along - sliding).abs() < 0.02 * sliding.abs(),
        "{rolled:?}"
    );
}

#[test]
fn a_wheel_braked_within_its_grip_turns_on_and_slows_the_car_by_its_brake() {
    let tyre = Tyre::under(1.0, LOAD, LOAD);
    let braked = Wheeling {
        held: 600.0,
        ..wheel(20.0 / 0.3)
    };

    let mut spun = braked;
    let mut along = 0.0;

    for _ in 0..30 {
        let rolled = tyre.rolls(&spun, &going(20.0, 0.0), A_STEP);

        spun.spins = rolled.spins;
        along = rolled.along;
    }

    let held = -600.0 / 0.3 * A_STEP;

    assert!(spun.spins > 0.0);
    assert!((along - held).abs() < 0.05 * held.abs(), "{along} {held}");
}

#[test]
fn a_tyre_holds_what_stands_on_it_from_sliding_sideways() {
    let tyre = Tyre::under(1.0, LOAD, LOAD);

    let rolled = tyre.rolls(&wheel(0.0), &going(0.0, 0.05), A_STEP);
    let after = 0.05 + rolled.across / 400.0;

    assert!(after.abs() < 0.01, "{rolled:?}");
}

#[test]
fn a_wheel_off_the_ground_is_spun_by_its_engine_and_stopped_by_its_brake() {
    let driven = Wheeling {
        driven: 60.0,
        ..wheel(0.0)
    };
    let braked = Wheeling {
        held: 1000.0,
        ..wheel(3.0)
    };

    assert!((spun_freely(&driven, 1.0) - 60.0).abs() < 1e-9);
    assert_eq!(spun_freely(&braked, A_STEP), 0.0);
}

#[test]
fn the_engine_is_strongest_at_its_peak_and_cut_at_its_redline() {
    let vehicle = Vehicle::default();

    let peak = vehicle.torque_at(f64::from(vehicle.peak_at));

    assert!((peak - f64::from(vehicle.torque)).abs() < 1e-9);
    assert!(vehicle.torque_at(f64::from(vehicle.idle)) < peak);
    assert_eq!(vehicle.torque_at(f64::from(vehicle.redline)), 0.0);
}

#[test]
fn gears_are_read_from_their_ratios_and_what_is_no_ratio_is_passed_over() {
    let vehicle = Vehicle {
        gears: "3.5, two, -1, 1.25,, NaN, inf, 1e9, 0.8".to_owned(),
        ..Vehicle::default()
    };
    let none = Vehicle {
        gears: "none".to_owned(),
        ..Vehicle::default()
    };

    assert_eq!(vehicle.ratios(), [3.5, 1.25, 0.8]);
    assert_eq!(vehicle.gears(), 3);
    assert_eq!(none.ratios(), [1.0]);
    assert!(vehicle.ratio_of(-1) < 0.0);
    assert_eq!(vehicle.ratio_of(0), 0.0);
    assert_eq!(vehicle.ratio_of(4), 0.0);
}

#[test]
fn an_automatic_box_shifts_up_near_the_redline_and_down_again_when_slow() {
    let vehicle = Vehicle::default();
    let mut driving = Driving {
        throttle: 1.0,
        ..Driving::default()
    };

    let spins_at =
        |gear: i32, rpm: f64| rpm / vehicle.ratio_of(gear) / 60.0 * std::f64::consts::TAU;

    driving.works(&vehicle, Some([0.0; 2]), 0.0, A_STEP);

    assert_eq!(driving.gear, 1);

    driving.works(&vehicle, Some([spins_at(1, 6400.0); 2]), 10.0, A_STEP);

    assert_eq!(driving.gear, 2);

    let shifting = driving.works(&vehicle, Some([spins_at(2, 4000.0); 2]), 10.0, A_STEP);

    assert_eq!(shifting.drives, 0.0);

    for _ in 0..60 {
        driving.works(&vehicle, Some([spins_at(2, 1200.0); 2]), 5.0, A_STEP);
    }

    assert_eq!(driving.gear, 1);
}

#[test]
fn throttle_back_brakes_a_car_going_ahead_and_backs_one_that_stands() {
    let vehicle = Vehicle::default();
    let mut driving = Driving {
        throttle: -1.0,
        gear: 2,
        ..Driving::default()
    };

    let braking = driving.works(&vehicle, Some([30.0; 2]), 8.0, A_STEP);

    assert_eq!(driving.gear, 2);
    assert_eq!(braking.brakes, 1.0);
    assert!(braking.drives <= 0.0);

    let backing = driving.works(&vehicle, Some([0.0; 2]), 0.2, A_STEP);

    assert_eq!(driving.gear, -1);
    assert!(backing.drives < 0.0, "{backing:?}");
}

#[test]
fn a_tyre_that_hardly_moves_holds_at_its_peak_and_one_that_slides_fast_falls_from_it() {
    let still = Tyre::under(1.0, LOAD, LOAD).going(0.0);
    let fast = Tyre::under(1.0, LOAD, LOAD).going(20.0);

    let [held, _] = still.pushes(-1.0, 0.0);
    let [slid, _] = fast.pushes(-1.0, 0.0);

    assert!((held + LOAD).abs() < 1e-6, "{held}");
    assert!((slid + sliding_share() * LOAD).abs() < 1e-6, "{slid}");
}
