use laurus_physics::{Doing, Fluid, Walker};

use crate::yard::{A_SECOND, Yard, at, slab};

const STILL: [f32; 3] = [0.0; 3];

fn in_a_wind(speed: f32) -> Yard {
    let mut yard = Yard::with_ground();

    yard.put((
        at([0.0, 5.0, 0.0]),
        slab([100.0, 10.0, 100.0]),
        Fluid {
            density: 1.2,
            speed,
            ..Fluid::default()
        },
    ));

    yard
}

#[test]
fn a_wind_moves_who_jumps_further_than_who_stands() {
    let mut yard = in_a_wind(20.0);

    let [stands, jumps] = [0.0, 5.0].map(|x| yard.put((at([x, 0.02, 0.0]), Walker::default())));

    yard.walks(jumps, STILL, A_SECOND);

    let from = [stands, jumps].map(|walker| yard.at(walker).z);

    for _ in 0..3 {
        yard.leaps(jumps, 0.5);
        yard.walks(jumps, STILL, A_SECOND);
    }

    assert_eq!(yard.does(jumps), Doing::OnFoot);
    assert!(
        (yard.at(stands).z - from[0]).abs() < 1e-3,
        "{} {}",
        from[0],
        yard.at(stands)
    );
    assert!(yard.at(jumps).z < from[1] - 0.5, "{}", yard.at(jumps));
}

#[test]
fn a_wind_leans_on_who_walks_and_a_storm_shoves_who_stands() {
    let went = |speed: f32, wanted: f32| {
        let mut yard = in_a_wind(speed);

        let walker = yard.put((at([0.0, 0.02, 0.0]), Walker::default()));

        yard.walks(walker, [0.0, 0.0, wanted], A_SECOND * 2);
        yard.at(walker).z
    };

    let [against, calm, with] =
        [(15.0, 1.5), (0.0, 1.5), (15.0, -1.5)].map(|(speed, wanted)| went(speed, wanted).abs());

    assert!(against < calm - 0.1, "{against} {calm}");
    assert!(with > calm + 0.1, "{with} {calm}");
    assert!(went(45.0, 0.0) < -1.0, "{}", went(45.0, 0.0));
}
