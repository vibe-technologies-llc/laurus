use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use bevy_ecs::entity::Entity;
use glam::{DVec3, Vec3};
use laurus_physics::{
    Body, Driving, Past, Physics, Solid, Sounds, Surface, Surfaced, Surfacing, Vehicle, stuff_met,
};
use laurus_scene::Place;

use crate::{
    vehicles::plain_car,
    yard::{A_SECOND, Yard, at, slab},
};

struct Halves {
    ahead_of_zero: Surface,
}

impl Surfacing for Halves {
    fn surface_at(&self, place: DVec3) -> Option<Surface> {
        Some(if place.x > 0.0 {
            self.ahead_of_zero
        } else {
            Surface::default()
        })
    }

    fn says_how_it_grips(&self) -> bool {
        self.ahead_of_zero.friction.is_some() || self.ahead_of_zero.bounce.is_some()
    }
}

const ICE: Surface = Surface {
    friction: Some(0.02),
    bounce: None,
    sounds: Some(Sounds::Glass),
};

fn covered(yard: &mut Yard, ground: Entity, surface: Surface) {
    yard.world
        .entity_mut(ground)
        .insert(Surfaced(Arc::new(Halves {
            ahead_of_zero: surface,
        })));
}

fn ground(yard: &mut Yard, friction: f32) -> Entity {
    yard.put((
        at([0.0, -0.5, 0.0]),
        Solid {
            friction,
            ..slab([200.0, 1.0, 400.0])
        },
    ))
}

struct Throttled {
    covers: AtomicBool,
    under: Halves,
}

impl Surfacing for Throttled {
    fn surface_at(&self, place: DVec3) -> Option<Surface> {
        self.covers
            .load(Ordering::Relaxed)
            .then(|| self.under.surface_at(place))
            .flatten()
    }

    fn says_how_it_grips(&self) -> bool {
        self.under.says_how_it_grips()
    }
}

fn drives(yard: &mut Yard, car: Entity, [throttle, brake]: [f32; 2], steps: usize) {
    for _ in 0..steps {
        let mut driving = yard.world.get_mut::<Driving>(car).expect("it drives");

        driving.throttle = throttle;
        driving.brake = brake;
        yard.steps(1);
    }
}

struct Run {
    gathered: f64,
    braked: f64,
    ended: DVec3,
}

fn a_car_run(across: f64, friction: f32, surface: Option<Surface>) -> Run {
    let mut yard = Yard::empty();

    let floor = ground(&mut yard, friction);
    let under = surface.map(|surface| {
        Arc::new(Throttled {
            covers: AtomicBool::new(false),
            under: Halves {
                ahead_of_zero: surface,
            },
        })
    });

    if let Some(under) = &under {
        yard.world.entity_mut(floor).insert(Surfaced(under.clone()));
    }

    let car = plain_car(
        &mut yard,
        at([across, 0.7, 150.0]),
        Vehicle::default(),
        false,
    );

    drives(&mut yard, car, [0.0, 0.0], A_SECOND);

    let stood = yard.at(car);

    drives(&mut yard, car, [0.6, 0.0], A_SECOND * 4);

    let gathered = yard.at(car);

    if let Some(under) = &under {
        under.covers.store(true, Ordering::Relaxed);
    }

    drives(&mut yard, car, [0.0, 1.0], A_SECOND * 6);

    Run {
        gathered: (gathered - stood).length(),
        braked: (yard.at(car) - gathered).length(),
        ended: yard.at(car),
    }
}

#[test]
fn a_car_brakes_longer_on_what_is_laid_as_ice_than_on_what_lies_beside_it() {
    let on_rock = a_car_run(-20.0, 0.7, Some(ICE)).braked;
    let on_ice = a_car_run(20.0, 0.7, Some(ICE)).braked;

    assert!(on_ice > 1.5 * on_rock, "{on_rock} {on_ice}");
}

#[test]
fn a_car_on_ground_that_says_nothing_of_itself_drives_to_the_bit_as_before() {
    let bits = |across: f64, surface: Option<Surface>| {
        a_car_run(across, 0.7, surface)
            .ended
            .to_array()
            .map(f64::to_bits)
    };

    assert_eq!(bits(20.0, None), bits(20.0, Some(Surface::default())));
    assert_eq!(bits(-20.0, None), bits(-20.0, Some(ICE)));
}

#[test]
fn a_box_that_is_said_to_be_slippery_loses_a_wheel_its_hold() {
    let on_stone = a_car_run(0.0, 0.7, None).gathered;
    let on_ice = a_car_run(0.0, 0.02, None).gathered;

    assert!(on_stone > 4.0 * on_ice, "{on_stone} {on_ice}");
}

#[test]
fn a_crate_slides_on_one_cover_and_stands_on_another_on_one_slope() {
    let slid = |across: f64| {
        let mut yard = Yard::empty();
        let slope = Place {
            pitch: 25.0,
            ..at([0.0, 0.0, 0.0])
        };
        let above = (slope.turned() * Vec3::Y).as_dvec3() * 1.01;

        let floor = yard.put((slope.clone(), slab([60.0, 1.0, 60.0])));

        covered(
            &mut yard,
            floor,
            Surface {
                friction: Some(0.0),
                ..Surface::default()
            },
        );

        let put = above + DVec3::X * across;
        let crated = yard.put((
            Place {
                at: put.to_array(),
                ..slope
            },
            slab([1.0; 3]),
            Body::default(),
        ));

        yard.steps(A_SECOND * 2);

        (yard.at(crated) - put).length()
    };

    let stood = slid(-10.0);
    let slipped = slid(10.0);

    assert!(stood < 0.05, "{stood}");
    assert!(slipped > 1.0, "{slipped}");
}

#[test]
fn a_ball_bounces_by_what_covers_the_ground_it_falls_on() {
    let rises_to = |across: f64| {
        let mut yard = Yard::empty();

        let floor = ground(&mut yard, 0.7);

        covered(
            &mut yard,
            floor,
            Surface {
                bounce: Some(1.0),
                ..Surface::default()
            },
        );

        let ball = yard.put((
            at([across, 3.0, 0.0]),
            Solid {
                shape: "ball".to_owned(),
                ..slab([1.0; 3])
            },
            Body::default(),
        ));
        let mut has_struck = false;
        let mut highest: f64 = 0.0;

        for _ in 0..A_SECOND * 3 {
            yard.steps(1);

            let now = yard.at(ball).y;

            has_struck |= now < 0.6;

            if has_struck {
                highest = highest.max(now);
            }
        }

        highest
    };

    let dull = rises_to(-10.0);
    let lively = rises_to(10.0);

    assert!(dull < 0.7, "{dull}");
    assert!(lively > 1.0, "{lively}");
}

#[test]
fn what_is_heard_of_ground_is_the_stuff_of_what_covers_it_there() {
    let mut yard = Yard::empty();

    let floor = ground(&mut yard, 0.7);

    covered(&mut yard, floor, ICE);
    yard.steps(2);

    let physics = yard.world.resource::<Physics>();
    let heard = |across: f64| {
        physics
            .ray(
                DVec3::new(across, 2.0, 0.0),
                Vec3::NEG_Y,
                10.0,
                Past::default(),
            )
            .and_then(|met| met.made_of)
    };
    let struck = |across: f64| stuff_met(&yard.world, floor, DVec3::new(across, 0.0, 0.0));

    assert_eq!(heard(-3.0), Some(Sounds::Stone));
    assert_eq!(heard(3.0), Some(Sounds::Glass));
    assert_eq!(struck(-3.0), Some(Sounds::Stone));
    assert_eq!(struck(3.0), Some(Sounds::Glass));
}
