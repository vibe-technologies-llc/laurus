use glam::{Quat, Vec3};

use super::{
    DAYS_A_MONTH_OF_THE_MOON, Day, Equatorial, Stands, longitude_of_the_sun, on_the_ecliptic,
};
use crate::parts::Sky;

fn at(hour: f64, date: u32, latitude: f32) -> Day {
    Day {
        hour,
        date,
        latitude,
        ..Day::default()
    }
}

fn close(left: f32, right: f32, within: f32) -> bool {
    let apart = (left - right).rem_euclid(360.0);

    apart.min(360.0 - apart) <= within
}

fn apart(one: Stands, other: Stands) -> f32 {
    let toward = |stands: Stands| {
        let (up, flat) = stands.height.to_radians().sin_cos();
        let (east, north) = stands.bearing.to_radians().sin_cos();

        [east * flat, up, north * flat]
    };
    let [one, other] = [toward(one), toward(other)];

    let along: f32 = one.iter().zip(other).map(|(one, other)| one * other).sum();

    along.clamp(-1.0, 1.0).acos().to_degrees()
}

#[test]
fn an_equinox_noon_on_the_equator_has_the_sun_straight_up() {
    let sun = at(12.0, 80, 0.0).sun();

    assert!(sun.height > 89.5, "{sun:?}");
}

#[test]
fn the_sun_rises_in_the_east_and_sets_in_the_west() {
    let morning = at(9.0, 80, 0.0).sun();
    let evening = at(15.0, 80, 0.0).sun();

    assert!(close(morning.bearing, 90.0, 1.0), "{morning:?}");
    assert!(close(evening.bearing, 270.0, 1.0), "{evening:?}");
    assert!((morning.height - 45.0).abs() < 0.5 && (evening.height - 45.0).abs() < 0.5);
}

#[test]
fn midsummer_noon_at_sixty_north_stands_south_at_the_height_of_the_latitude() {
    let sun = at(12.0, 172, 60.0).sun();

    assert!((sun.height - (30.0 + 23.44)).abs() < 0.1, "{sun:?}");
    assert!(close(sun.bearing, 180.0, 0.1), "{sun:?}");

    let midnight = at(0.0, 172, 70.0).sun();

    assert!(
        midnight.height > 0.0 && close(midnight.bearing, 0.0, 1.0),
        "{midnight:?}"
    );
}

#[test]
fn south_of_the_equator_the_noon_sun_stands_north() {
    let sun = at(12.0, 80, -35.0).sun();

    assert!((sun.height - 55.0).abs() < 0.5, "{sun:?}");
    assert!(close(sun.bearing, 0.0, 1.0), "{sun:?}");
}

#[test]
fn at_a_pole_the_sun_goes_round_at_the_height_of_its_declination() {
    for hour in [0.0, 6.0, 12.0, 18.0] {
        let north = at(hour, 172, 90.0).sun();
        let south = at(hour, 172, -90.0).sun();

        assert!((north.height - 23.44).abs() < 0.1, "{north:?}");
        assert!((south.height + 23.44).abs() < 0.1, "{south:?}");
        assert!(north.bearing.is_finite() && south.bearing.is_finite());
    }

    let [noon, evening] = [12.0, 18.0].map(|hour| at(hour, 172, 90.0).sun().bearing);

    assert!(close(noon, 180.0, 0.1) && close(evening, 270.0, 0.1));
}

#[test]
fn a_north_turned_turns_the_bearings_and_nothing_else() {
    let turned = Day {
        north: 90.0,
        ..at(10.0, 100, 40.0)
    };

    let [plain, turned] = [at(10.0, 100, 40.0).sun(), turned.sun()];

    assert!((plain.height - turned.height).abs() < 1e-5);
    assert!(close(turned.bearing, plain.bearing + 90.0, 1e-3));
}

#[test]
fn the_moon_is_beside_the_sun_when_new_and_opposite_when_full() {
    for date in [1, 80, 172, 266, 355] {
        for hour in [0.0, 7.5, 12.0, 19.0] {
            let of = |age: f64| Day {
                moon_age: Some(age),
                ..at(hour, date, 52.0)
            };

            let new = of(0.0);
            let full = of(DAYS_A_MONTH_OF_THE_MOON / 2.0);

            let beside = apart(new.sun(), new.moon().expect("a moon"));
            let opposite = apart(full.sun(), full.moon().expect("a moon"));

            assert!(beside < 0.05, "{beside} on {date} at {hour}");
            assert!(opposite > 179.8, "{opposite} on {date} at {hour}");
        }
    }
}

#[test]
fn a_half_moon_stands_a_quarter_of_the_sky_from_the_sun() {
    let half = Day {
        moon_age: Some(DAYS_A_MONTH_OF_THE_MOON / 4.0),
        ..at(18.0, 80, 0.0)
    };

    let moon = half.moon().expect("a moon");
    let between = apart(half.sun(), moon);

    assert!((between - 90.0).abs() < 2.0, "{between}");
    assert!(moon.height > 60.0, "{moon:?}");
}

#[test]
fn the_moon_comes_up_some_fifty_minutes_later_each_day() {
    let rises = |days: u32| {
        let mut day = Day {
            moon_age: Some(7.0),
            minutes_a_day: 24.0 * 60.0,
            ..at(0.0, 80 + days, 0.0)
        };

        day.moon_age = day.moon_age.map(|age| age + f64::from(days));

        let mut below = day.moon().expect("a moon").height < 0.0;

        loop {
            day.goes_on(60.0);

            let is_below = day.moon().expect("a moon").height < 0.0;

            if below && !is_below {
                return day.hour * 60.0;
            }

            below = is_below;
        }
    };

    let later = rises(1) - rises(0);

    assert!((35.0..65.0).contains(&later), "{later}");
}

#[test]
fn midnight_a_new_year_and_a_leap_day_go_on_into_the_next() {
    let after_midnight = |date: u32| {
        let mut day = Day {
            minutes_a_day: 24.0,
            moon_age: Some(29.0),
            ..at(23.5, date, 45.0)
        };

        day.goes_on(60.0);

        day
    };

    let [ordinary, leap_eve, last, of_a_leap] = [100, 59, 365, 366].map(after_midnight);

    assert_eq!(
        [ordinary.date, leap_eve.date, last.date, of_a_leap.date],
        [101, 60, 1, 1]
    );
    assert!((ordinary.hour - 0.5).abs() < 1e-9, "{}", ordinary.hour);

    let age = ordinary.moon_age.expect("an age");

    assert!((age - (29.0 + 1.0 / 24.0)).abs() < 1e-9, "{age}");

    let mut aged = after_midnight(100);

    aged.goes_on(60.0 * 24.0);

    let wrapped = aged.moon_age.expect("an age");

    assert!(wrapped < 1.0, "{wrapped}");
}

#[test]
fn hours_added_past_either_end_of_the_day_go_on_into_other_days() {
    let settled = |hour: f64| {
        let mut day = Day {
            moon_age: Some(10.0),
            ..at(hour, 100, 45.0)
        };

        day.goes_on(1.0);

        day
    };

    let ahead = settled(49.0);
    let back = settled(-1.0);
    let whole = settled(24.0);

    assert_eq!((ahead.date, ahead.moon_age), (102, Some(12.0)));
    assert_eq!((back.date, back.moon_age), (99, Some(9.0)));
    assert_eq!((whole.date, whole.moon_age), (101, Some(11.0)));
    assert!((ahead.hour - 1.0).abs() < 1e-12 && (back.hour - 23.0).abs() < 1e-12);
    assert!(whole.hour.abs() < 1e-12);
}

#[test]
fn a_day_standing_still_is_left_as_it_is() {
    let day = Day {
        moon_age: Some(3.0),
        ..at(7.25, 12, 45.0)
    };
    let mut after = day.clone();

    for _ in 0..600 {
        after.goes_on(1.0 / 60.0);
    }

    assert_eq!(after, day);
}

#[test]
fn a_whole_day_by_steps_comes_back_to_where_it_began() {
    let mut day = Day {
        minutes_a_day: 60.0,
        ..at(6.0, 100, 45.0)
    };

    for _ in 0..216_000 {
        day.goes_on(1.0 / 60.0);
    }

    assert!((day.hour - 6.0).abs() < 1e-7, "{}", day.hour);
    assert_eq!(day.date, 101);
}

#[test]
fn a_day_of_any_numbers_that_may_be_written_leads_no_number_that_is_not_one() {
    let ends = [-1e9, -24.0, 0.0, 12.0, 24.0, 1e9];

    for (hour, latitude) in ends
        .iter()
        .flat_map(|hour| [-90.0, 0.0, 90.0].map(|latitude| (*hour, latitude)))
    {
        let mut day = Day {
            minutes_a_day: f32::MIN_POSITIVE,
            moon_age: Some(29.530588),
            ..at(hour, 366, latitude)
        };

        let sky = Sky::default().led_by_the_day(Some(&day));

        day.goes_on(1.0 / 60.0);

        assert!(
            sky.stars_turned(Some(&day)).is_finite(),
            "the stars at {hour} {latitude}"
        );

        for number in [
            sky.sun_height,
            sky.sun_bearing,
            sky.moon_height.expect("a moon"),
            sky.moon_bearing,
        ] {
            assert!(number.is_finite(), "{number} at {hour} {latitude}");
        }

        assert!((0.0..24.0).contains(&day.hour), "{}", day.hour);
        assert!((1..=366).contains(&day.date), "{}", day.date);
    }
}

#[test]
fn a_sky_without_a_day_or_a_day_without_an_age_keeps_what_it_says() {
    let sky = Sky {
        moon_height: Some(20.0),
        moon_bearing: 70.0,
        ..Sky::default()
    };

    assert_eq!(sky.led_by_the_day(None), sky);

    let led = sky.led_by_the_day(Some(&at(12.0, 80, 0.0)));

    assert!(led.sun_height > 89.5);
    assert_eq!(
        (led.moon_height, led.moon_bearing),
        (sky.moon_height, sky.moon_bearing)
    );
}

const HOURS_A_SIDEREAL_DAY: f64 = 23.934_469_6;

fn fixed_among_the_stars(star: &Equatorial) -> Vec3 {
    let (up, flat) = star.declination.sin_cos();
    let (east, ahead) = star.right_ascension.sin_cos();

    Vec3::new((flat * east) as f32, up as f32, (flat * ahead) as f32)
}

fn stands_at(toward: Vec3) -> Stands {
    Stands {
        height: toward.y.clamp(-1.0, 1.0).asin().to_degrees(),
        bearing: toward.x.atan2(-toward.z).to_degrees().rem_euclid(360.0),
    }
}

fn seen_among(turned: Quat, fixed: Vec3) -> Stands {
    stands_at(turned.inverse() * fixed)
}

fn turned_under(day: &Day) -> Quat {
    Sky::default().stars_turned(Some(day))
}

fn furthest_apart(one: Quat, other: Quat) -> f32 {
    [Vec3::X, Vec3::Y, Vec3::Z]
        .map(|axis| (one * axis - other * axis).length().to_degrees())
        .into_iter()
        .fold(0.0, f32::max)
}

#[test]
fn the_pole_stands_at_the_height_of_the_latitude_at_true_north() {
    for hour in [0.0, 5.5, 12.0, 18.25] {
        for latitude in [-52.0, 10.0, 45.0] {
            let pole = seen_among(turned_under(&at(hour, 200, latitude)), Vec3::Y);

            assert!((pole.height - latitude).abs() < 1e-3, "{pole:?}");
            assert!(close(pole.bearing, 0.0, 1e-3), "{pole:?} at {hour}");
        }
    }
}

#[test]
fn a_star_on_the_equator_crosses_due_south_at_its_sidereal_time() {
    let day = at(21.0, 40, 45.0);
    let sun = on_the_ecliptic(longitude_of_the_sun(day.since_the_start_of_the_year()));
    let star = fixed_among_the_stars(&Equatorial {
        declination: 0.0,
        right_ascension: sun.right_ascension + (9.0_f64 * 15.0).to_radians(),
    });

    let crossing = seen_among(turned_under(&day), star);
    let later = seen_among(turned_under(&at(22.0, 40, 45.0)), star);

    assert!(close(crossing.bearing, 180.0, 1e-2), "{crossing:?}");
    assert!((crossing.height - 45.0).abs() < 1e-2, "{crossing:?}");
    assert!(later.bearing > 195.0 && later.bearing < 215.0, "{later:?}");
}

#[test]
fn after_a_sidereal_day_the_stars_are_back() {
    for date in [1, 80, 172, 266, 355] {
        let before = at(20.0, date, 45.0);
        let after = at(20.0 + HOURS_A_SIDEREAL_DAY, date, 45.0);

        let off = furthest_apart(turned_under(&before), turned_under(&after));
        let off_after_a_day_of_the_sun =
            furthest_apart(turned_under(&before), turned_under(&at(44.0, date, 45.0)));

        assert!(off < 0.15, "{off} on {date}");
        assert!(
            (0.8..1.2).contains(&off_after_a_day_of_the_sun),
            "{off_after_a_day_of_the_sun} on {date}"
        );
    }
}

#[test]
fn a_star_where_the_sun_or_the_moon_is_lies_where_the_day_says() {
    for (hour, date, latitude) in [(3.0, 10, 52.0), (10.5, 172, -33.0), (19.0, 300, 0.0)] {
        let day = Day {
            moon_age: Some(9.0),
            north: 25.0,
            ..at(hour, date, latitude)
        };
        let longitude = longitude_of_the_sun(day.since_the_start_of_the_year());

        let [sun, moon] = [
            longitude,
            longitude + 9.0 / DAYS_A_MONTH_OF_THE_MOON * 360.0,
        ]
        .map(on_the_ecliptic)
        .map(|body| seen_among(turned_under(&day), fixed_among_the_stars(&body)));

        let off_the_sun = apart(sun, day.sun());
        let off_the_moon = apart(moon, day.moon().expect("a moon"));

        assert!(off_the_sun < 0.05, "{off_the_sun} on {date} at {hour}");
        assert!(off_the_moon < 0.05, "{off_the_moon} on {date} at {hour}");
    }
}

#[test]
fn a_north_turned_turns_the_stars_with_the_sun() {
    let plain = at(22.0, 100, 40.0);
    let turned = Day {
        north: 90.0,
        ..plain.clone()
    };
    let star = Vec3::new(0.6, 0.0, 0.8);

    let [plain, turned] = [plain, turned].map(|day| seen_among(turned_under(&day), star));

    assert!((plain.height - turned.height).abs() < 1e-3);
    assert!(close(turned.bearing, plain.bearing + 90.0, 1e-3));
}

#[test]
fn without_a_day_the_stars_are_turned_about_what_is_straight_up() {
    for bearing in [-360.0_f32, -100.0, 0.0, 37.0, 180.0, 360.0] {
        let sky = Sky {
            stars_bearing: bearing,
            ..Sky::default()
        };
        let (sine, cosine) = bearing.to_radians().sin_cos();

        let turned = sky.stars_turned(None);

        for along in [Vec3::X, Vec3::Y, Vec3::Z, Vec3::new(0.48, 0.6, -0.64)] {
            let by_hand = Vec3::new(
                along.x * cosine - along.z * sine,
                along.y,
                along.x * sine + along.z * cosine,
            );
            let off = (turned * along - by_hand).length();

            assert!(off < 1e-5, "{off} of {along} at {bearing}");
        }
    }
}

#[test]
fn a_bearing_of_the_stars_beside_a_day_turns_them_about_the_pole() {
    let day = at(22.0, 100, 40.0);
    let sky = Sky {
        stars_bearing: 30.0,
        ..Sky::default()
    };

    let turned = sky.stars_turned(Some(&day));
    let star = |ascension: f64| {
        fixed_among_the_stars(&Equatorial {
            declination: 0.3,
            right_ascension: ascension.to_radians(),
        })
    };

    let [pole, pole_before] = [turned, turned_under(&day)].map(|q| seen_among(q, Vec3::Y));
    let moved = seen_among(turned, star(10.0));
    let there_before = seen_among(turned_under(&day), star(40.0));

    assert!(apart(pole, pole_before) < 1e-2);
    assert!(apart(moved, there_before) < 1e-2);
}

#[test]
fn the_stars_go_on_without_a_leap_over_midnight_the_date_and_the_poles() {
    let step = 1.0 / 3600.0;

    for (date, within) in [(100, 0.02), (59, 0.02), (365, 0.4), (366, 1.0)] {
        let day = Day {
            minutes_a_day: 24.0 * 60.0,
            ..at(24.0 - step, date, 45.0)
        };
        let mut next = day.clone();

        next.goes_on(step * 2.0 * 3600.0);

        let off = furthest_apart(turned_under(&day), turned_under(&next));

        assert!(off < within, "{off} after {date}");
    }

    for latitude in [-90.0, 90.0] {
        let pole = turned_under(&at(3.0, 100, latitude));
        let near = turned_under(&at(3.0, 100, latitude * 0.999_99));

        assert!(furthest_apart(pole, near) < 0.01);
        assert!(close(seen_among(pole, Vec3::Y).height, latitude, 1e-2));
    }
}
