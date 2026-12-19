use glam::Vec3;
use laurus_physics::{Body, Fluid, Moving, Solid};
use laurus_scene::Place;

use crate::yard::{A_SECOND, Yard, at, slab};

fn of_density(size: [f64; 3], density: f32) -> Solid {
    Solid {
        density,
        ..slab(size)
    }
}

#[test]
fn what_is_lighter_than_water_floats_as_deep_as_it_is_heavy_and_what_is_heavier_sinks() {
    let mut yard = Yard::empty();

    yard.put((at([0.0, -10.5, 0.0]), slab([100.0, 1.0, 100.0])));
    yard.put((
        at([0.0, -5.0, 0.0]),
        slab([50.0, 10.0, 50.0]),
        Fluid::default(),
    ));

    let wood = yard.put((
        Place {
            pitch: 20.0,
            ..at([0.0, 1.0, 0.0])
        },
        of_density([2.0, 1.0, 2.0], 600.0),
        Body::default(),
    ));
    let stone = yard.put((
        at([10.0, 1.0, 0.0]),
        of_density([1.0; 3], 2500.0),
        Body::default(),
    ));

    yard.steps(A_SECOND * 20);

    let floats = yard.place(wood).clone();

    assert!((floats.at[1] + 0.1).abs() < 0.05, "{floats:?}");
    assert!(floats.pitch.abs() < 3.0, "{floats:?}");
    assert!((yard.at(stone).y + 9.5).abs() < 0.05, "{}", yard.at(stone));
}

#[test]
fn a_stream_carries_what_floats_in_it_the_way_it_faces() {
    let mut yard = Yard::empty();

    yard.put((
        Place {
            bearing: 90.0,
            ..at([0.0, -1.0, 0.0])
        },
        slab([50.0, 2.0, 500.0]),
        Fluid {
            speed: 2.0,
            ..Fluid::default()
        },
    ));

    let raft = yard.put((
        at([0.0, 0.0, 0.0]),
        of_density([2.0, 0.4, 2.0], 400.0),
        Body::default(),
    ));

    yard.steps(A_SECOND * 20);

    let velocity = yard.world.get::<Moving>(raft).expect("moving").velocity;

    assert!(
        (velocity - Vec3::new(2.0, 0.0, 0.0)).length() < 0.2,
        "{velocity}"
    );
}

#[test]
fn wind_blows_a_light_thing_off_and_leaves_a_heavy_one() {
    let mut yard = Yard::with_ground();

    yard.put((
        at([0.0, 5.0, 0.0]),
        slab([100.0, 10.0, 100.0]),
        Fluid {
            density: 1.2,
            speed: 15.0,
            ..Fluid::default()
        },
    ));

    let paper = yard.put((
        at([0.0, 0.25, 0.0]),
        of_density([0.5; 3], 5.0),
        Body::default(),
    ));
    let crate_ = yard.put((
        at([5.0, 0.25, 0.0]),
        of_density([0.5; 3], 700.0),
        Body::default(),
    ));

    yard.steps(A_SECOND * 3);

    assert!(yard.at(paper).z < -3.0, "{}", yard.at(paper));
    assert!(yard.at(crate_).z.abs() < 0.01, "{}", yard.at(crate_));
}
