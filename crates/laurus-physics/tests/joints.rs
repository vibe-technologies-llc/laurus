use bevy_ecs::entity::Entity;
use glam::{DVec3, Vec3};
use laurus_physics::{
    Body, Hinge, Moving, Physics, Rope, Slider, Socket, Solid, Spring, Touches, Weld,
};
use laurus_scene::{Place, Standing, truly_standing};

use crate::yard::{A_SECOND, Yard, at, slab};

const A_HAIR: f64 = 0.02;

fn weighing(kilograms: f32) -> Body {
    Body {
        kilograms: Some(kilograms),
        ..Body::default()
    }
}

fn weightless() -> Body {
    Body {
        gravity: 0.0,
        spin_drag: 0.0,
        ..weighing(10.0)
    }
}

fn stands(yard: &Yard, entity: Entity) -> Standing {
    truly_standing(
        entity,
        |entity| yard.world.get::<Place>(entity).cloned(),
        |entity| {
            yard.world
                .get::<bevy_ecs::hierarchy::ChildOf>(entity)
                .map(bevy_ecs::hierarchy::ChildOf::parent)
        },
    )
}

fn spins(yard: &mut Yard, entity: Entity, spin: Vec3) {
    yard.world.get_mut::<Moving>(entity).expect("moving").spin = spin;
}

#[test]
fn a_door_on_a_hinge_turns_about_it_as_far_as_it_may() {
    let mut yard = Yard::empty();

    let hinge = yard.put((
        at([10.0, 1.0, 0.0]),
        Hinge {
            least: Some(0.0),
            most: Some(90.0),
            ..Hinge::default()
        },
    ));
    let door = yard.put_in(
        hinge,
        (at([0.5, 0.0, 0.0]), slab([1.0, 2.0, 0.1]), weightless()),
    );

    yard.steps(1);
    spins(&mut yard, door, Vec3::new(0.0, -8.0, 0.0));
    yard.steps(A_SECOND / 2);

    let opening = yard.place(door).clone();

    assert!((opening.bearing - 57.3).abs() < 3.0, "{opening:?}");
    assert!((yard.at(door).length() - 0.5).abs() < A_HAIR);

    yard.steps(A_SECOND * 2);

    let open = yard.place(door).clone();

    assert!(open.bearing > 60.0 && open.bearing < 92.0, "{open:?}");

    spins(&mut yard, door, Vec3::new(0.0, 8.0, 0.0));
    yard.steps(A_SECOND * 3);

    let shut = yard.place(door).clone();

    assert!(shut.bearing > -2.0, "{shut:?}");
}

#[test]
fn a_hinge_made_while_the_door_stands_open_knows_how_far_it_may_still_go() {
    let mut yard = Yard::empty();

    let hinge = yard.put((
        at([0.0; 3]),
        Hinge {
            most: Some(90.0),
            turns: 120.0,
            strength: 500.0,
            ..Hinge::default()
        },
    ));
    let stood = Place {
        at: [0.5 * 0.5, 0.0, 0.5 * 0.75_f64.sqrt()],
        bearing: 60.0,
        ..Place::default()
    };

    let door = yard.put_in(hinge, (stood, slab([1.0, 2.0, 0.1]), weightless()));

    yard.steps(A_SECOND * 2);

    let open = yard.place(door).clone();

    assert!((open.bearing - 90.0).abs() < 2.0, "{open:?}");

    yard.world.get_mut::<Hinge>(hinge).expect("a hinge").turns = -90.0;
    yard.steps(A_SECOND);

    let goes_back = yard.place(door).clone();

    assert!(goes_back.bearing.abs() < 5.0, "{goes_back:?}");
}

#[test]
fn a_slider_lifts_what_is_on_it_up_its_own_up_and_no_further() {
    let mut yard = Yard::empty();

    let slider = yard.put((
        at([5.0, 0.0, 0.0]),
        Slider {
            least: Some(0.0),
            most: Some(3.0),
            goes: 2.0,
            strength: 1e5,
            ..Slider::default()
        },
    ));
    let lift = yard.put_in(
        slider,
        (at([1.0, 0.0, 0.0]), slab([2.0, 0.2, 2.0]), weighing(200.0)),
    );
    let on_it = yard.put((at([6.0, 0.6, 0.0]), slab([0.5; 3]), weighing(50.0)));

    yard.steps(A_SECOND);

    let halfway = yard.at(lift);

    assert!((halfway.y - 2.0).abs() < 0.1, "{halfway}");

    yard.steps(A_SECOND * 3);

    let up = yard.at(lift);

    assert!((up - DVec3::new(1.0, 3.0, 0.0)).length() < 0.05, "{up}");
    assert!((yard.at(on_it).y - 3.35).abs() < 0.05);
}

#[test]
fn a_bridge_of_planks_hangs_between_two_ends_of_the_world() {
    let mut yard = Yard::empty();
    let mut above = None;
    let mut planks = Vec::new();

    for plank in 0..8 {
        let joint = match above {
            None => yard.put((at([0.0; 3]), Socket::default())),
            Some(above) => yard.put_in(above, (at([0.5, 0.0, 0.0]), Socket::default())),
        };
        let body = yard.put_in(
            joint,
            (at([0.5, 0.0, 0.0]), slab([0.96, 0.1, 1.0]), weighing(20.0)),
        );

        planks.push(body);
        above = Some(body);

        if plank == 7 {
            yard.put_in(body, (at([0.5, 0.0, 0.0]), Socket::default()));
        }
    }

    yard.steps(A_SECOND * 10);

    let ends = [0, 7].map(|plank| stands(&yard, planks[plank]).at);
    let middle = stands(&yard, planks[4]).at;

    assert!((ends[0].x - 0.5).abs() < 0.1, "{ends:?}");
    assert!((ends[1].x - 7.5).abs() < 0.1, "{ends:?}");
    assert!(middle.y < -0.02 && middle.y > -1.0, "{middle}");
}

#[test]
fn what_hangs_on_a_rope_swings_no_further_away_than_it_is_long() {
    let mut yard = Yard::empty();

    let rope = yard.put((
        at([0.0, 10.0, 0.0]),
        Rope {
            length: 2.0,
            ..Rope::default()
        },
    ));
    let bucket = yard.put_in(rope, (at([1.5, 0.0, 0.0]), slab([0.3; 3]), weighing(5.0)));

    let mut farthest: f64 = 0.0;
    let mut lowest: f64 = 0.0;

    for _ in 0..A_SECOND * 4 {
        yard.steps(1);
        farthest = farthest.max(yard.at(bucket).length());
        lowest = lowest.min(yard.at(bucket).y);
    }

    assert!(farthest < 2.1, "{farthest}");
    assert!(lowest < -1.9, "{lowest}");
}

#[test]
fn a_spring_gives_way_by_the_weight_that_hangs_on_it() {
    let mut yard = Yard::empty();

    let spring = yard.put((
        at([0.0; 3]),
        Spring {
            length: 1.0,
            stiffness: 981.0,
            damping: 100.0,
            ..Spring::default()
        },
    ));
    let weight = yard.put_in(
        spring,
        (at([0.0, -1.0, 0.0]), slab([0.2; 3]), weighing(50.0)),
    );

    yard.steps(A_SECOND * 10);

    let hangs = yard.at(weight);

    assert!((hangs.y + 1.5).abs() < 0.03, "{hangs}");
}

#[test]
fn a_weld_breaks_under_more_than_it_bears_and_says_so_once() {
    let mut yard = Yard::with_ground();

    let weld = yard.put((
        at([0.0, 3.0, 0.0]),
        Weld {
            breaks_over: Some(1200.0),
            ..Weld::default()
        },
    ));
    let shelf = yard.put_in(weld, (at([0.0; 3]), slab([1.0, 0.1, 1.0]), weighing(100.0)));

    yard.steps(A_SECOND * 2);

    assert!(yard.at(shelf).y.abs() < A_HAIR);
    assert!(!yard.world.get::<Weld>(weld).expect("a weld").is_broken);

    yard.put((at([0.0, 3.4, 0.0]), slab([0.5; 3]), weighing(100.0)));

    let mut broke = Vec::new();

    for _ in 0..A_SECOND * 2 {
        yard.steps(1);
        broke.extend(yard.world.resource::<Touches>().broke.clone());
    }

    assert_eq!(broke, [weld]);
    assert!(yard.at(shelf).y < -2.5);

    yard.world.get_mut::<Weld>(weld).expect("a weld").is_broken = false;
    yard.world.get_mut::<Body>(shelf).expect("a body").gravity = 0.0;
    yard.steps(2);
    yard.world.despawn(weld);
    yard.steps(2);

    assert!(yard.world.get_resource::<Physics>().is_some());
}

#[test]
fn bodies_that_hang_from_bodies_are_placed_from_where_those_are_now() {
    let mut yard = Yard::empty();

    let cart = yard.put((
        at([0.0; 3]),
        slab([1.0, 0.2, 1.0]),
        Body {
            moves: "led".to_owned(),
            ..Body::default()
        },
    ));
    let hinge = yard.put_in(cart, (at([0.0, 0.5, 0.0]), Socket::default()));
    let mast = yard.put_in(hinge, (at([0.0, 0.0, 0.0]), Solid::default(), weightless()));

    for _ in 0..A_SECOND {
        yard.world.get_mut::<Place>(cart).expect("placed").at[0] += 0.05;
        yard.steps(1);
    }

    yard.steps(A_SECOND);

    let carried = stands(&yard, mast).at;

    assert!(
        (carried - DVec3::new(3.0, 0.5, 0.0)).length() < 0.05,
        "{carried}"
    );
}

#[test]
fn a_rope_and_a_spring_bear_what_hangs_on_them_up_to_what_breaks_them() {
    let bears = |breaks_over: f32| {
        let mut yard = Yard::empty();
        let breaks_over = Some(breaks_over);

        let rope = yard.put((
            at([0.0; 3]),
            Rope {
                breaks_over,
                ..Rope::default()
            },
        ));
        let spring = yard.put((
            at([5.0, 0.0, 0.0]),
            Spring {
                breaks_over,
                ..Spring::default()
            },
        ));

        for joint in [rope, spring] {
            yard.put_in(
                joint,
                (at([0.0, -1.0, 0.0]), slab([0.2; 3]), weighing(10.0)),
            );
        }

        yard.steps(A_SECOND * 3);

        [
            !yard.world.get::<Rope>(rope).expect("a rope").is_broken,
            !yard
                .world
                .get::<Spring>(spring)
                .expect("a spring")
                .is_broken,
        ]
    };

    assert_eq!(bears(250.0), [true; 2]);
    assert_eq!(bears(90.0), [false; 2]);
}
