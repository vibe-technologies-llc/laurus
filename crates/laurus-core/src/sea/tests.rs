use std::f32::consts::TAU;

use glam::{DVec2, DVec3, Vec2};

use super::{
    Phased, Sea,
    shore::Soundings,
    surf::{Ashore, Over},
};

const SECONDS: f64 = 1e5;

fn blown_by(metres_a_second: f32) -> Phased {
    Sea::raised_by(Vec2::X, metres_a_second).phased(SECONDS, DVec2::ZERO)
}

fn steepness(of: &Phased) -> f32 {
    of.iter().map(|wave| wave[3] * wave[3] * 0.5).sum()
}

fn metres_long(wave: &[f32; 4]) -> f32 {
    TAU / wave[0].hypot(wave[1])
}

#[test]
fn nothing_waves_where_nothing_blows() {
    let calm = Sea::raised_by(Vec2::X, 0.0);
    let still = calm
        .at(12.0)
        .lifted(DVec2::new(3.0, 4.0), 0.0, &Over::open(1.0));

    assert!(calm.is_calm());
    assert!(
        blown_by(0.0)
            .iter()
            .all(|wave| wave[3].abs() < f32::EPSILON)
    );
    assert_eq!(still, super::Lifted::default());
}

#[test]
fn a_harder_wind_raises_steeper_longer_and_higher_waves() {
    let longest = |of: &Phased| {
        of.iter()
            .map(|wave| metres_long(wave) * wave[3] * wave[3])
            .sum::<f32>()
            / of.iter().map(|wave| wave[3] * wave[3]).sum::<f32>()
    };
    let [breath, gale] = [2.0, 15.0].map(blown_by);
    let [low, high] = [4.0, 12.0].map(|speed| Sea::raised_by(Vec2::X, speed).highest());

    assert!((steepness(&blown_by(5.0)) - 0.0286).abs() < 1e-4);
    assert!(steepness(&gale) > 3.0 * steepness(&breath));
    assert!(longest(&gale) > 4.0 * longest(&breath));
    assert!(high > 4.0 * low, "{low} and {high}");
}

#[test]
fn most_waves_go_where_the_wind_does() {
    let blown = blown_by(5.0);
    let [with, against] = [1.0_f32, -1.0].map(|way| {
        blown
            .iter()
            .filter(|wave| wave[0] * way > 0.0)
            .map(|wave| wave[3] * wave[3])
            .sum::<f32>()
    });

    assert!(with > 4.0 * against, "{with} and {against}");
}

#[test]
fn a_wave_stays_where_it_was_as_the_eye_moves_far_from_the_origin() {
    let far = DVec2::new(80_000.0, -45_000.0);
    let step = DVec2::new(0.4, -0.3);
    let sea = Sea::raised_by(Vec2::X, 5.0);

    let [here, there] = [far, far + step].map(|eye| sea.phased(SECONDS, eye));

    for (before, after) in here.iter().zip(&there) {
        let wanted = before[0] * step.x as f32 + before[1] * step.y as f32;
        let turned = (after[2] - before[2] - wanted).rem_euclid(TAU);

        assert!(turned.min(TAU - turned) < 2e-3, "{before:?} and {after:?}");
    }
}

#[test]
fn water_goes_as_fast_as_its_face_rises_and_stands_still_far_beneath() {
    let sea = Sea::raised_by(Vec2::new(1.0, 0.5), 9.0);
    let within = 1e-3;

    for place in [DVec2::ZERO, DVec2::new(311.0, -47.0)] {
        for seconds in [0.0, 71.3] {
            let [before, now, after] = [-within, 0.0, within]
                .map(|aside| sea.at(seconds + aside).lifted(place, 0.0, &Over::open(1.0)));

            let rises = (after.height - before.height) / (2.0 * within);
            let deep = sea.at(seconds).lifted(place, 60.0, &Over::open(1.0));

            assert!((rises - now.velocity.y).abs() < 0.2, "{rises} and {now:?}");
            assert!(now.height.abs() < sea.highest());
            assert!(deep.velocity.length() < 0.02, "{deep:?}");
        }
    }
}

const FALLS: f64 = 0.06;
const HALF: DVec2 = DVec2::new(60.0, 40.0);

fn leaning_ground(high_at: impl Fn(f64) -> f64) -> [[DVec3; 3]; 2] {
    let corner = |x: f64, z: f64| DVec3::new(x, high_at(x), z);
    let [a, b, c, d] = [
        corner(-90.0, -90.0),
        corner(-90.0, 90.0),
        corner(90.0, 90.0),
        corner(90.0, -90.0),
    ];

    [[a, b, c], [a, c, d]]
}

fn a_beach() -> Soundings {
    let mut soundings = Soundings::over(HALF).expect("a sheet that may have a shore");

    for triangle in leaning_ground(|x| -FALLS * (x + 40.0)) {
        soundings.meets(triangle, true);
    }

    soundings
}

fn post(at: DVec2, half: f64) -> [[DVec3; 3]; 2] {
    let corner = |z: f64, y: f64| DVec3::new(at.x, y, at.y + z);
    let [a, b, c, d] = [
        corner(-half, -5.0),
        corner(half, -5.0),
        corner(half, 5.0),
        corner(-half, 5.0),
    ];

    [[a, b, c], [a, c, d]]
}

#[test]
fn waves_go_to_a_beach_slower_the_shallower_it_is() {
    let shore = a_beach().shore().expect("a beach");

    let first = 3.0;
    let takes_to = |away: f64| {
        let slow_until = (36.0 / 9.81 / FALLS).min(away);

        2.0 * (slow_until / (9.81 * FALLS)).sqrt() + (away - slow_until) / 6.0
    };
    let at = |away: f64| shore.at(DVec2::new(away - 40.0, 3.0));

    for away in [6.0, 10.0, 25.0, 60.0] {
        let shored = at(away);
        let takes = f64::from(shored.arrives - at(first).arrives);
        let wanted = takes_to(away) - takes_to(first);

        assert!((f64::from(shored.deep) - FALLS * away).abs() < 0.01);
        assert!(
            (takes / wanted - 1.0).abs() < 0.06,
            "{takes} and {wanted} at {away}"
        );
        assert!(shored.leans[0] > 0.0 && shored.leans[1].abs() < 1e-3);
    }

    assert!(shore.at(DVec2::new(-55.0, 0.0)).deep < -0.5);
    assert_eq!(shore.at(DVec2::new(-55.0, 0.0)).near, 0.0);
}

#[test]
fn a_post_is_near_the_water_about_it_and_draws_no_waves_to_itself() {
    let at = DVec2::new(10.0, 5.0);
    let open = a_beach().shore().expect("a beach");
    let mut soundings = a_beach();

    for triangle in post(at, 0.2) {
        soundings.meets(triangle, false);
    }

    let stood_in = soundings.shore().expect("a beach with a post");
    let beside = at + DVec2::new(2.0, 0.0);

    assert!(stood_in.at(at).near < 0.5);
    assert!((stood_in.at(beside).near - 2.0).abs() < 0.5);
    assert_eq!(stood_in.at(beside).arrives, open.at(beside).arrives);
    assert!(open.at(beside).near > 7.0);
}

#[test]
fn a_bridge_over_the_water_is_no_shore_and_what_stands_through_its_face_is() {
    let slab = |bottom: f64, top: f64| {
        let [low, high] = [bottom, top].map(|y| leaning_ground(|_| y));

        low.map(|[a, b, c]| [a, c, b]).into_iter().chain(high)
    };
    let seen_through = |bottom: f64, top: f64| {
        let mut soundings = Soundings::over(HALF).expect("a sheet that may have a shore");

        for triangle in leaning_ground(|_| -4.0) {
            soundings.meets(triangle, true);
        }

        for triangle in slab(bottom, top) {
            soundings.meets(triangle, false);
        }

        soundings.shore()
    };

    assert!(seen_through(3.0, 4.0).is_none());
    assert!(seen_through(-6.0, -5.0).is_none());
    assert_eq!(
        seen_through(-1.0, 1.0)
            .expect("it stands in the water")
            .at(DVec2::ZERO)
            .near,
        0.0
    );
}

#[test]
fn waves_go_to_the_shore_and_never_stand_higher_than_its_depth_lets_them() {
    let shore = a_beach().shore().expect("a beach");
    let sea = Sea::raised_by(Vec2::NEG_X, 10.0);
    let over = Over {
        strength: 1.0,
        ashore: Some(Ashore {
            shore: &shore,
            middle: DVec2::ZERO,
        }),
    };
    let mut highest_off: f64 = 0.0;
    let mut highest_near: f64 = 0.0;

    for tick in 0..400 {
        let now = sea.at(f64::from(tick) * 0.173);

        for away in [-3.0, 0.0, 0.5, 2.0, 5.0, 12.0, 30.0, 70.0] {
            let place = DVec2::new(away - 40.0, f64::from(tick % 60) - 30.0);
            let lifted = now.lifted(place, 0.0, &over);
            let deep = (FALLS * away).max(0.0);

            assert!(lifted.height.is_finite());
            assert!(lifted.slope.is_finite() && lifted.velocity.is_finite());

            if away < 6.0 {
                assert!(
                    lifted.height.abs() < 0.75 * deep + 0.4,
                    "{lifted:?} over {deep}"
                );
            }

            if away == 12.0 {
                highest_near = highest_near.max(lifted.height.abs());
            } else if away == 70.0 {
                highest_off = highest_off.max(lifted.height.abs());
            }
        }
    }

    assert!(highest_near > 0.3 && highest_off > 0.5);
}

#[test]
fn the_face_of_a_breaking_wave_leans_as_its_height_changes_and_rises_as_fast_as_it_goes() {
    let shore = a_beach().shore().expect("a beach");
    let sea = Sea::raised_by(Vec2::NEG_X, 10.0);
    let over = Over {
        strength: 1.0,
        ashore: Some(Ashore {
            shore: &shore,
            middle: DVec2::ZERO,
        }),
    };
    let within = 1e-3;
    let mut most: f64 = 0.0;
    let mut off: f64 = 0.0;
    let mut slow: f64 = 0.0;

    for tick in 0..300 {
        let seconds = f64::from(tick) * 0.211;
        let place = DVec2::new(-29.75 + f64::from(tick % 7) * 1.5, 0.25);
        let height = |seconds: f64, aside: f64| {
            sea.at(seconds)
                .lifted(place + DVec2::X * aside, 0.0, &over)
                .height
        };

        let lifted = sea.at(seconds).lifted(place, 0.0, &over);
        let leans = (height(seconds, 0.05) - height(seconds, -0.05)) / 0.1;
        let rises =
            (height(seconds + within, 0.0) - height(seconds - within, 0.0)) / (2.0 * within);

        most = most.max(leans.abs());
        off += (leans - lifted.slope.x).powi(2);
        slow = slow.max((rises - lifted.velocity.y).abs());
    }

    let mostly_off = (off / 300.0).sqrt();

    assert!(most > 0.15, "{most}");
    assert!(mostly_off < 0.2 * most, "{mostly_off} of {most}");
    assert!(slow < 0.15, "{slow}");
}

#[test]
fn far_from_any_shore_the_sea_is_the_open_one() {
    let mut soundings = Soundings::over(HALF).expect("a sheet that may have a shore");

    for triangle in leaning_ground(|x| -1.5 * (x + 50.0)) {
        soundings.meets(triangle, true);
    }

    let shore = soundings.shore().expect("a cliff");
    let now = Sea::raised_by(Vec2::X, 8.0).at(33.0);
    let place = DVec2::new(50.0, -7.0);
    let ashore = Over {
        strength: 1.0,
        ashore: Some(Ashore {
            shore: &shore,
            middle: DVec2::ZERO,
        }),
    };

    assert_eq!(
        now.lifted(place, 0.0, &ashore),
        now.lifted(place, 0.0, &Over::open(1.0))
    );
}

#[test]
fn no_wave_breaks_in_a_pool_the_wind_has_no_way_over() {
    let mut soundings = Soundings::over(HALF).expect("a sheet that may have a shore");
    let hollow = |x: f64| (x.abs() - 5.0) * 0.1;

    for (from, to) in [(-90.0, 0.0), (0.0, 90.0)] {
        for (near, far) in [(-90.0, -10.0), (-10.0, 10.0), (10.0, 90.0)] {
            let high = if near == -10.0 { 0.0 } else { 3.0 };
            let corner = |x: f64, z: f64| DVec3::new(x, hollow(x) + high, z);
            let [a, b, c, d] = [
                corner(from, near),
                corner(from, far),
                corner(to, far),
                corner(to, near),
            ];

            soundings.meets([a, b, c], true);
            soundings.meets([a, c, d], true);
        }
    }

    let pool = soundings.shore().expect("a pool");

    assert!(pool.at(DVec2::new(2.0, 0.0)).deep > 0.2);
    assert_eq!(pool.at(DVec2::new(2.0, 0.0)).leans, [0.0; 2]);
}
