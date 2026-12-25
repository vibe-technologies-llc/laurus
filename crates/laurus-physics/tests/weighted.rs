use bevy_ecs::entity::Entity;
use glam::{DVec3, Vec3};
use laurus_physics::{Boat, Body, Driving, Fluid, Moving, Shove, shove};
use laurus_scene::{Flat, Place, Whole};

use crate::yard::{A_SECOND, Yard, at, slab};

const TOY: [f64; 3] = [0.5, 1.0, 0.5];
const LOW: [f32; 3] = [0.0, -0.45, 0.0];

fn heavy_at(heavy_at: Option<[f32; 3]>) -> Body {
    Body {
        heavy_at,
        ..Body::default()
    }
}

fn weightless(hard_to_turn: f32) -> Body {
    Body {
        gravity: 0.0,
        spin_drag: 0.0,
        hard_to_turn,
        ..Body::default()
    }
}

fn moving(yard: &Yard, entity: Entity) -> Moving {
    *yard.world.get::<Moving>(entity).expect("it moves")
}

fn leans(yard: &Yard, entity: Entity) -> f32 {
    let up = yard.place(entity).turned() * Vec3::Y;

    up.y.clamp(-1.0, 1.0).acos().to_degrees()
}

fn pushed_over(yard: &mut Yard, toy: Entity) -> f32 {
    yard.steps(A_SECOND);
    shove(
        &mut yard.world,
        toy,
        Shove::PushAt {
            impulse: Vec3::new(135.0, 0.0, 0.0),
            at: DVec3::new(0.0, 1.0, 0.0),
        },
    );

    let mut most = 0.0_f32;

    for _ in 0..A_SECOND * 2 {
        yard.steps(1);
        most = most.max(leans(yard, toy));
    }

    yard.steps(A_SECOND * 10);
    most
}

fn toy(flat: bool, body: Body) -> (Yard, Entity) {
    let mut yard = Yard::empty();

    if flat {
        yard.put((Whole, Flat::default()));
    }

    yard.put((at([0.0, -0.5, 0.0]), slab([100.0, 1.0, 1.0])));

    let toy = yard.put((at([0.0, 0.5, 0.0]), slab(TOY), body));

    (yard, toy)
}

#[test]
fn a_body_heavy_low_down_rights_itself_from_a_push_that_topples_one_without() {
    for flat in [false, true] {
        let without = {
            let (mut yard, toy) = toy(flat, heavy_at(None));

            let most = pushed_over(&mut yard, toy);

            assert!(
                leans(&yard, toy) > 80.0,
                "{flat}: {} {most}",
                leans(&yard, toy)
            );
            most
        };

        let (mut yard, toy) = toy(flat, heavy_at(Some(LOW)));

        let most = pushed_over(&mut yard, toy);

        assert!((5.0..75.0).contains(&most), "{flat}: {most} {without}");
        assert!(leans(&yard, toy) < 3.0, "{flat}: {}", leans(&yard, toy));
    }
}

#[test]
fn saying_where_a_sleeping_body_is_heavy_wakes_it_and_it_topples() {
    let (mut yard, toy) = toy(false, heavy_at(None));

    yard.steps(A_SECOND * 5);

    assert_eq!(moving(&yard, toy), Moving::default());

    yard.world.get_mut::<Body>(toy).expect("a body").heavy_at = Some([0.9, 0.0, 0.0]);
    yard.steps(A_SECOND * 5);

    assert!(leans(&yard, toy) > 60.0, "{}", leans(&yard, toy));
}

#[test]
fn what_is_four_times_as_hard_to_turn_turns_a_quarter_as_fast_under_one_push() {
    for (flat, twist) in [(false, Vec3::Y), (true, Vec3::Z)] {
        let [plain, hard] = [1.0, 4.0].map(|hard_to_turn| {
            let mut yard = Yard::empty();

            if flat {
                yard.put((Whole, Flat::default()));
            }

            let thing = yard.put((
                at([0.0; 3]),
                slab([1.0, 2.0, 3.0]),
                weightless(hard_to_turn),
            ));

            yard.steps(1);
            shove(&mut yard.world, thing, Shove::Twist(twist * 50.0));
            shove(
                &mut yard.world,
                thing,
                Shove::Push(Vec3::new(500.0, 0.0, 0.0)),
            );
            yard.steps(1);

            moving(&yard, thing)
        });

        let quarter = plain.spin.dot(twist) / hard.spin.dot(twist);

        assert!((quarter - 4.0).abs() < 1e-3, "{flat}: {plain:?} {hard:?}");
        assert!(
            (plain.velocity.x - hard.velocity.x).abs() < 1e-4,
            "{flat}: {plain:?} {hard:?}"
        );
    }
}

#[test]
fn a_body_said_to_be_as_its_solids_again_turns_as_it_did() {
    let spins = |said_before: bool| {
        let mut yard = Yard::empty();
        let body = if said_before {
            Body {
                heavy_at: Some([0.3, 0.1, -0.2]),
                ..weightless(7.0)
            }
        } else {
            weightless(1.0)
        };

        let thing = yard.put((at([0.0; 3]), slab([1.0, 2.0, 3.0]), body));

        yard.steps(1);

        let mut told = yard.world.get_mut::<Body>(thing).expect("a body");

        told.heavy_at = None;
        told.hard_to_turn = 1.0;
        yard.steps(1);
        shove(
            &mut yard.world,
            thing,
            Shove::Twist(Vec3::new(3.0, 50.0, 7.0)),
        );
        yard.steps(1);

        moving(&yard, thing)
    };

    let [plain, restored] = [false, true].map(spins);

    assert!(
        (plain.spin - restored.spin).length() < 1e-5,
        "{plain:?} {restored:?}"
    );
    assert!(restored.velocity.length() < 1e-5, "{restored:?}");
}

#[test]
fn a_push_at_the_said_middle_of_a_body_of_several_solids_does_not_turn_it() {
    let mut yard = Yard::empty();

    let thing = yard.put((
        at([0.0; 3]),
        Body {
            heavy_at: Some([0.0, -1.0, 0.5]),
            ..weightless(2.0)
        },
    ));

    yard.put_in(thing, (at([-1.0, 0.0, 0.0]), slab([1.0; 3])));
    yard.put_in(thing, (at([1.0, 0.0, 0.0]), slab([1.0; 3])));
    yard.steps(1);
    shove(
        &mut yard.world,
        thing,
        Shove::PushAt {
            impulse: Vec3::new(100.0, 0.0, 0.0),
            at: DVec3::new(0.0, -1.0, 0.5),
        },
    );
    yard.steps(1);

    let moves = moving(&yard, thing);

    assert!(moves.spin.length() < 1e-5, "{moves:?}");
    assert!(moves.velocity.x > 0.01, "{moves:?}");
}

const HULL: [f64; 3] = [0.8, 1.8, 3.0];

fn afloat_after(heavy_at: Option<[f32; 3]>) -> f32 {
    let mut yard = Yard::empty();

    yard.put((
        at([0.0, -10.0, 0.0]),
        slab([4000.0, 20.0, 4000.0]),
        Fluid::default(),
    ));

    let hull = yard.put((
        Place {
            roll: 8.0,
            ..at([0.0; 3])
        },
        slab(HULL),
        Body {
            kilograms: Some(2100.0),
            heavy_at,
            ..Body::default()
        },
        Boat::default(),
        Driving::default(),
    ));

    yard.steps(A_SECOND * 30);
    leans(&yard, hull)
}

#[test]
fn a_boat_heavy_low_down_floats_upright_and_the_same_one_without_rolls() {
    let without = afloat_after(None);
    let with = afloat_after(Some([0.0, -0.7, 0.0]));

    assert!(without > 45.0, "{without}");
    assert!(with < 3.0, "{with}");
}
