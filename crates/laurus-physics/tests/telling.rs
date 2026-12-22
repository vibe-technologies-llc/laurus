use std::{collections::BTreeSet, f64::consts::FRAC_PI_2};

use bevy_ecs::entity::Entity;
use glam::{DVec3, Mat3, Vec3};
use laurus_physics::{
    Allows, Body, Bulk, Cast, Contour, Form, Forms, Hinge, Joint, Past, Physics, Piece, Pin, Rail,
    Rope, Sliding, Socket, Solid, Swinging, Turning, Walker, all_one_with, bulk_of, joint_of,
    joints_that_hold,
};
use laurus_scene::{Model, Place};

use crate::yard::{A_SECOND, Yard, at, slab};

const A_HAIR: f64 = 0.02;
const SHAPES: [&str; 4] = ["box", "ball", "capsule", "cylinder"];

fn weightless() -> Body {
    Body {
        gravity: 0.0,
        ..Body::default()
    }
}

fn shaped(shape: &str) -> Solid {
    Solid {
        shape: shape.to_owned(),
        size: [1.0, 3.0, 2.0],
        ..Solid::default()
    }
}

fn joint(yard: &Yard, of: Entity) -> Joint {
    joint_of(&yard.world, of).expect("a joint")
}

fn turning(joint: &Joint) -> Turning {
    match joint.holds[0].allows {
        Allows::Turning(turning) => turning,
        allows => panic!("{allows:?} is no hinge's"),
    }
}

fn sliding(joint: &Joint) -> Sliding {
    match joint.holds[0].allows {
        Allows::Sliding(sliding) => sliding,
        allows => panic!("{allows:?} is no rail's"),
    }
}

fn bulk(yard: &Yard, of: Entity) -> Bulk {
    bulk_of(&yard.world, of).expect("it is solid")
}

#[test]
fn a_pin_tells_of_the_box_in_which_it_holds_a_cloth() {
    let mut yard = Yard::empty();

    let cloth = yard.put(Place {
        at: [4.0, 2.0, 0.0],
        bearing: 90.0,
        scale: 2.0,
        ..Place::default()
    });
    let pin = yard.put_in(
        cloth,
        (
            Place::default(),
            Pin {
                at: [1.0, 0.0, 0.0],
                size: [0.1, 0.2, 0.4],
                ..Pin::default()
            },
        ),
    );
    let held = bulk_of(&yard.world, pin).expect("it holds");

    assert!(
        held.at.distance(DVec3::new(4.0, 2.0, 2.0)) < 1e-6,
        "{held:?}"
    );
    assert_eq!(
        held.contour,
        Contour::Box {
            half: DVec3::new(0.1, 0.2, 0.4)
        }
    );
}

#[test]
fn a_door_is_stopped_where_the_ends_of_its_arc_are_told() {
    let mut yard = Yard::empty();

    let hinge = yard.put((
        Place {
            at: [4.0, 1.0, -2.0],
            bearing: 30.0,
            pitch: 20.0,
            ..Place::default()
        },
        Hinge {
            least: Some(-20.0),
            most: Some(75.0),
            turns: 120.0,
            strength: 500.0,
            ..Hinge::default()
        },
    ));
    let stood = Place {
        at: [0.5 * 0.5, 0.3, 0.5 * 0.75_f64.sqrt()],
        bearing: 60.0,
        ..Place::default()
    };

    let door = yard.put_in(hinge, (stood, slab([1.0, 2.0, 0.1]), weightless()));

    let told = turning(&joint(&yard, hinge));
    let [least, most] = told.limits.expect("limits");
    let flat = |yard: &Yard| yard.at(door) * DVec3::new(1.0, 0.0, 1.0);

    assert!((told.stands.to_degrees() - 60.0).abs() < 1e-3, "{told:?}");
    assert!((told.arm_at(told.stands) - flat(&yard)).length() < 1e-6);

    yard.steps(A_SECOND * 2);

    let open = flat(&yard);

    yard.world.get_mut::<Hinge>(hinge).expect("a hinge").turns = -120.0;
    yard.steps(A_SECOND * 3);

    let shut = flat(&yard);

    assert!(
        (told.arm_at(most) - open).length() < A_HAIR,
        "{open} {told:?}"
    );
    assert!(
        (told.arm_at(least) - shut).length() < A_HAIR,
        "{shut} {told:?}"
    );

    let now = turning(&joint(&yard, hinge));

    assert!((now.stands - least).abs() < 0.03, "{now:?}");
    assert!((now.arm - told.arm).length() < A_HAIR, "{now:?}");
}

#[test]
fn what_is_on_a_rail_is_stopped_where_its_travel_is_told_to_end() {
    let mut yard = Yard::empty();

    let rail = yard.put((
        Place {
            at: [5.0, 0.0, 0.0],
            roll: 90.0,
            ..Place::default()
        },
        Rail {
            least: Some(-0.5),
            most: Some(2.0),
            goes: 3.0,
            strength: 1e5,
            ..Rail::default()
        },
    ));
    let lift = yard.put_in(rail, (at([1.0, 0.5, 0.0]), slab([0.5; 3]), weightless()));

    let told = sliding(&joint(&yard, rail));
    let [_, most] = told.limits.expect("limits");

    assert!((told.stands - 0.5).abs() < 1e-9, "{told:?}");

    yard.steps(A_SECOND * 2);

    let there = yard.at(lift);

    assert!(
        (told.beside + DVec3::Y * most - there).length() < 0.05,
        "{there} {told:?}"
    );
}

#[test]
fn a_limit_left_unsaid_is_as_far_as_the_joint_goes_and_none_at_all_is_none() {
    let mut yard = Yard::empty();

    let half = yard.put(Hinge {
        most: Some(90.0),
        ..Hinge::default()
    });
    let free = yard.put(Hinge::default());

    assert_eq!(
        turning(&joint(&yard, half)).limits,
        Some([-2.0 * FRAC_PI_2, FRAC_PI_2])
    );
    assert_eq!(turning(&joint(&yard, free)).limits, None);
    assert_eq!(joint(&yard, free).holds.len(), 1);
    assert_eq!(
        (
            joint(&yard, free).holds[0].one,
            joint(&yard, free).holds[0].other
        ),
        (None, None)
    );
}

#[test]
fn a_joint_tells_the_two_bodies_it_holds_and_a_body_the_joints_that_hold_it() {
    let mut yard = Yard::empty();

    let frame = yard.put((at([0.0, 2.0, 0.0]), slab([1.0; 3]), weightless()));
    let leaf_of_it = yard.put_in(frame, (at([0.0, 1.0, 0.0]), slab([0.2; 3])));
    let socket = yard.put_in(
        frame,
        (
            at([1.0, 0.0, 0.0]),
            Socket {
                leans: Some(30.0),
                twists: Some(10.0),
                ..Socket::default()
            },
        ),
    );
    let limb = yard.put_in(socket, (at([0.0, -1.0, 0.0]), slab([0.2; 3]), weightless()));
    let rope = yard.put_in(
        limb,
        Rope {
            length: 2.0,
            ..Rope::default()
        },
    );

    let held = joint(&yard, socket).holds;
    let [one, other] = [held[0].one, held[0].other].map(|end| end.expect("a body"));
    let Allows::Swinging(Swinging {
        hangs,
        up,
        leans,
        twists,
    }) = held[0].allows
    else {
        panic!("{held:?} is no socket's");
    };
    let tied = joint(&yard, rope).holds;

    assert_eq!((one.of, other.of), (frame, limb));
    assert!((other.at - DVec3::new(1.0, 1.0, 0.0)).length() < 1e-9);
    assert!((hangs - DVec3::NEG_Y).length() < 1e-9 && (up - DVec3::Y).length() < 1e-9);
    assert_eq!(
        [leans, twists].map(|limit| limit.map(|limit| limit.to_degrees().round())),
        [Some(30.0), Some(10.0)]
    );

    assert_eq!(tied[0].one.map(|end| end.of), Some(limb));
    assert_eq!(tied[0].other, None);
    assert_eq!(tied[0].allows, Allows::Straying { as_far_as: 2.0 });

    assert_eq!(joints_that_hold(&yard.world, limb), [socket, rope]);
    assert_eq!(joints_that_hold(&yard.world, frame), [socket]);
    assert_eq!(joints_that_hold(&yard.world, leaf_of_it), []);

    let one_with_it: BTreeSet<Entity> = all_one_with(&yard.world, frame).into_iter().collect();

    assert_eq!(one_with_it, BTreeSet::from([frame, leaf_of_it, socket]));
}

#[test]
fn a_ray_meets_each_shape_where_what_is_told_of_it_says_it_ends() {
    let mut yard = Yard::empty();

    let told = SHAPES.map(|shape| {
        let place = Place {
            scale: 2.0,
            ..Place::default()
        };
        let solid = yard.put((place, shaped(shape)));

        bulk(&yard, solid).contour
    });

    assert_eq!(
        told,
        [
            Contour::Box {
                half: DVec3::new(1.0, 3.0, 2.0)
            },
            Contour::Ball { round: 1.0 },
            Contour::Capsule {
                half: 2.0,
                round: 1.0
            },
            Contour::Cylinder {
                half: 3.0,
                round: 1.0
            },
        ]
    );

    for shape in SHAPES {
        let mut yard = Yard::empty();
        let place = Place {
            at: [20.0, 4.0, 0.0],
            bearing: 25.0,
            scale: 1.5,
            ..Place::default()
        };

        let solid = yard.put((place, shaped(shape)));

        yard.steps(1);

        let told = bulk(&yard, solid);
        let high = match told.contour {
            Contour::Box { half } => half.y,
            Contour::Ball { round } => round,
            Contour::Capsule { half, round } => half + round,
            Contour::Cylinder { half, .. } => half,
            Contour::Edges(_) => panic!("{told:?}"),
        };
        let met = yard
            .world
            .resource::<Physics>()
            .ray(
                told.at + DVec3::Y * 50.0,
                Vec3::NEG_Y,
                100.0,
                Past::default(),
            )
            .expect("it is met");

        assert!(
            (met.at.y - told.at.y - high).abs() < 1e-6,
            "{shape} {met:?}"
        );
    }
}

#[test]
fn a_model_is_told_by_the_edges_of_its_hull_and_a_mesh_by_what_is_around_it() {
    let mut yard = Yard::empty();

    let a_cube = Piece {
        points: (0..8)
            .map(|corner| [0, 1, 2].map(|axis| if corner >> axis & 1 == 0 { -0.5 } else { 0.5 }))
            .collect(),
        triangles: vec![[0, 1, 2], [4, 6, 5], [0, 4, 7]],
        placed: vec![(Mat3::IDENTITY, Vec3::new(3.0, 0.0, 0.0))],
    };
    let mut forms = Forms::default();
    let of_a_model = |cast: &str| {
        let place = Place {
            at: [0.0, 1.0, 0.0],
            scale: 2.0,
            ..Place::default()
        };
        let model = Model {
            file: "cube".to_owned(),
            ..Model::default()
        };

        (place, model, shaped(cast))
    };

    let hull = yard.put(of_a_model("hull"));
    let mesh = yard.put(of_a_model("mesh"));
    let loose = yard.put((of_a_model("mesh"), Body::default()));

    assert_eq!(bulk_of(&yard.world, hull), None);

    for cast in [Cast::Hull, Cast::Mesh] {
        forms.keep(
            "cube".to_owned(),
            cast,
            Form::cast(cast, std::slice::from_ref(&a_cube)),
        );
    }

    yard.world.insert_resource(forms);

    let Bulk {
        at,
        contour: Contour::Edges(edges),
        ..
    } = bulk(&yard, hull)
    else {
        panic!("a hull has edges");
    };
    let around = bulk(&yard, mesh);

    assert_eq!(at, DVec3::Y);
    assert!(edges.len() >= 12, "{}", edges.len());
    assert!(edges.iter().flatten().all(|corner| {
        let from_the_middle = *corner - DVec3::X * 6.0;

        (from_the_middle.abs() - DVec3::ONE).length() < 1e-9
    }));
    assert!((around.at - DVec3::new(6.0, 1.0, 0.0)).length() < 1e-9);
    assert_eq!(around.contour, Contour::Box { half: DVec3::ONE });
    assert_eq!(bulk_of(&yard.world, loose), None);
}

#[test]
fn a_walker_is_told_as_it_stands_on_its_feet() {
    let mut yard = Yard::empty();

    let walker = yard.put((
        Place {
            at: [1.0, 2.0, 3.0],
            pitch: 40.0,
            ..Place::default()
        },
        Walker::default(),
        slab([9.0; 3]),
    ));

    let told = bulk(&yard, walker);

    assert!((told.at - DVec3::new(1.0, 2.9, 3.0)).length() < 1e-6);
    assert!((told.turned * DVec3::Y - DVec3::Y).length() < 1e-9);
    assert!(
        matches!(told.contour, Contour::Capsule { half, round }
            if (half + round - 0.9).abs() < 1e-6 && (round - 0.25).abs() < 1e-6),
        "{told:?}"
    );
}
