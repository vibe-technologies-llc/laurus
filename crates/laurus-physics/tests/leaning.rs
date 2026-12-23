use bevy_ecs::entity::Entity;
use glam::{Mat3, Vec3};
use laurus_physics::{Body, Cast, Form, Forms, Piece, Solid, Walker, Walking};
use laurus_scene::{Model, Place};

use crate::yard::{A_SECOND, Yard, at, slab};

fn narrowing(leans: f32) -> Piece {
    let narrower = 0.8 * leans.to_radians().tan();

    Piece {
        points: [(0.0, 0.4), (0.8, 0.4 - narrower)]
            .into_iter()
            .flat_map(|(y, half)| {
                [
                    [-half, y, -half],
                    [-half, y, half],
                    [half, y, -half],
                    [half, y, half],
                ]
            })
            .collect(),
        triangles: Vec::new(),
        placed: vec![(Mat3::IDENTITY, Vec3::ZERO)],
    }
}

fn a_crate_that_leans(yard: &mut Yard, leans: f32, place: Place, kilograms: f32) -> Entity {
    let file = format!("leaning-{leans}");

    yard.world.resource_mut::<Forms>().keep(
        file.clone(),
        Cast::Hull,
        Form::cast(Cast::Hull, &[narrowing(leans)]),
    );
    yard.put((
        place,
        Model {
            file,
            ..Model::default()
        },
        Solid {
            shape: "hull".to_owned(),
            ..slab([1.0; 3])
        },
        Body {
            kilograms: Some(kilograms),
            ..Body::default()
        },
    ))
}

struct Went {
    highest_over_the_ground: f64,
    steps_off_it: usize,
}

fn ground_that_falls(yard: &mut Yard, slope: f32) -> impl Fn(f64) -> f64 + use<> {
    let falls = f64::from(slope).to_radians().tan();

    yard.put((
        Place {
            roll: slope,
            ..at([0.0, -0.5 / f64::from(slope).to_radians().cos(), 0.0])
        },
        slab([200.0, 1.0, 200.0]),
    ));

    move |along| -along * falls
}

fn goes(
    yard: &mut Yard,
    walker: Entity,
    (wanted, steps): ([f32; 3], usize),
    ground: impl Fn(f64) -> f64,
) -> Went {
    let mut went = Went {
        highest_over_the_ground: 0.0,
        steps_off_it: 0,
    };

    for _ in 0..steps {
        yard.walks(walker, wanted, 1);

        let at = yard.at(walker);
        let stands = yard.world.get::<Walking>(walker).expect("it walks").stands;

        went.highest_over_the_ground = went.highest_over_the_ground.max(at.y - ground(at.x));
        went.steps_off_it += usize::from(!stands);
    }

    went
}

#[test]
fn a_crate_that_leans_is_pushed_a_long_way_on_the_level_and_downhill() {
    for slope in [0.0_f32, 10.0, 15.0] {
        for leans in [0.0_f32, 0.2, 1.0, 5.0, 20.0] {
            for speed in [1.0_f32, 2.0, 5.0] {
                let mut yard = Yard::empty();

                let ground = ground_that_falls(&mut yard, slope);
                let pushed = a_crate_that_leans(
                    &mut yard,
                    leans,
                    Place {
                        roll: slope,
                        ..at([1.5, ground(1.5), 0.0])
                    },
                    20.0,
                );
                let walker = yard.put((at([0.0, 0.05, 0.0]), Walker::default()));

                yard.steps(A_SECOND / 2);

                let went = goes(&mut yard, walker, ([speed, 0.0, 0.0], A_SECOND * 6), ground);
                let [ahead, behind] = [pushed, walker].map(|one| yard.at(one).x);
                let said = format!("{slope} {leans} {speed}: {behind} {ahead}");

                assert_eq!(went.steps_off_it, 0, "{said}");
                assert!(went.highest_over_the_ground < 0.05, "{said}");
                assert!((0.3..0.9).contains(&(ahead - behind)), "{said}");
                assert!(behind > f64::from(speed) * 6.0 * 0.7, "{said}");
            }
        }
    }
}

#[test]
fn who_brushes_past_a_leaning_crate_keeps_their_feet_on_the_ground() {
    for slope in [0.0_f32, 10.0] {
        for leans in [0.2_f32, 1.0, 5.0, 20.0] {
            for speed in [1.0_f32, 2.0, 5.0] {
                for (bearing, aside) in [(0.0_f32, 0.35), (30.0, 0.0), (45.0, 0.0)] {
                    let mut yard = Yard::empty();

                    let ground = ground_that_falls(&mut yard, slope);

                    a_crate_that_leans(
                        &mut yard,
                        leans,
                        Place {
                            bearing,
                            roll: if bearing == 0.0 { slope } else { 0.0 },
                            ..at([1.5, ground(1.0), aside])
                        },
                        40.0,
                    );

                    let walker = yard.put((at([0.0, 0.05, 0.0]), Walker::default()));

                    yard.steps(A_SECOND / 2);

                    let went = goes(&mut yard, walker, ([speed, 0.0, 0.0], A_SECOND * 4), ground);
                    let said = format!("{slope} {leans} {speed} {bearing}");

                    assert_eq!(went.steps_off_it, 0, "{said}");
                    assert!(went.highest_over_the_ground < 0.05, "{said}");
                }
            }
        }
    }
}

#[test]
fn who_presses_into_the_corner_of_two_leaning_walls_stands_in_it() {
    for opens in [60.0_f32, 90.0, 120.0, 160.0] {
        for leans in [0.2_f32, 5.0, 30.0] {
            for falls in [0.0_f32, 10.0] {
                for aside in [0.0_f32, 0.3] {
                    let mut yard = Yard::empty();

                    let ground = ground_that_falls(&mut yard, falls);

                    for side in [1.0_f32, -1.0] {
                        yard.put((
                            Place {
                                bearing: (90.0 - opens / 2.0) * side,
                                roll: leans,
                                ..at([4.0, ground(4.0), 0.0])
                            },
                            slab([0.2, 8.0, 40.0]),
                        ));
                    }

                    let walker = yard.put((at([0.0, 0.05, 0.0]), Walker::default()));

                    yard.steps(A_SECOND / 2);

                    let went = goes(
                        &mut yard,
                        walker,
                        ([2.0, 0.0, 2.0 * aside], A_SECOND * 5),
                        ground,
                    );
                    let along = yard.at(walker);
                    let said = format!("{opens} {leans} {falls} {aside}: {along}");

                    assert_eq!(went.steps_off_it, 0, "{said}");
                    assert!(went.highest_over_the_ground < 0.05, "{said}");
                    assert!((2.0..4.0).contains(&along.x), "{said}");
                }
            }
        }
    }
}

#[test]
fn a_slope_too_steep_is_climbed_at_no_speed_and_from_no_side() {
    for steep in [52.0_f32, 70.0, 89.8] {
        for falls in [0.0_f32, 15.0] {
            for speed in [0.5_f32, 2.0, 9.0] {
                for aside in [0.0_f32, 0.6, 2.0] {
                    let mut yard = Yard::empty();

                    let ground = ground_that_falls(&mut yard, falls);

                    yard.put((
                        Place {
                            roll: -steep,
                            ..at([3.0, ground(3.0), 0.0])
                        },
                        slab([20.0, 0.2, 160.0]),
                    ));

                    let walker = yard.put((at([0.0, 0.05, -60.0]), Walker::default()));

                    yard.steps(A_SECOND / 2);

                    let went = goes(
                        &mut yard,
                        walker,
                        ([speed, 0.0, speed * aside], A_SECOND * 5),
                        ground,
                    );
                    let along = yard.at(walker);
                    let said = format!(
                        "{steep} {falls} {speed} {aside}: {along} {}",
                        went.highest_over_the_ground
                    );

                    assert!(went.highest_over_the_ground < 0.05, "{said}");
                    assert_eq!(went.steps_off_it, 0, "{said}");
                    assert!(along.x < 3.0, "{said}");
                }
            }
        }
    }
}
