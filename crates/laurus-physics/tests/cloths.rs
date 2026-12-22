use std::{f64::consts::FRAC_PI_2, sync::Arc};

use bevy_ecs::entity::Entity;
use glam::{DAffine3, DVec3, Vec3};
use laurus_physics::{
    Around, Blowing, Body, Cast, Cloth, Form, Forms, Holds, Hung, Moving, Nearby, Past, Physics,
    Solid, Weave,
};
use laurus_scene::{Place, Terrain};

use crate::yard::{A_SECOND, Yard, at, slab};

const STEP: f64 = 1.0 / A_SECOND as f64;
const SMALLEST_THAT_LIES_ON: f64 = 0.012;

fn sheet(side: u32) -> Arc<Weave> {
    let across = side + 1;
    let half = side as f32 * 0.05;

    let points: Vec<[f32; 3]> = (0..across * across)
        .map(|corner| {
            [
                (corner % across) as f32 * 0.1 - half,
                0.0,
                (corner / across) as f32 * 0.1 - half,
            ]
        })
        .collect();
    let triangles: Vec<[u32; 3]> = (0..side * side)
        .flat_map(|square| {
            let from = square / side * across + square % side;

            [
                [from, from + across, from + 1],
                [from + 1, from + across, from + across + 1],
            ]
        })
        .collect();

    Arc::new(Weave::of(&points, &triangles).expect("a sheet is a cloth"))
}

fn let_go(high: f64) -> Hung {
    let stands = DAffine3::from_translation(DVec3::Y * high);

    Hung::new(sheet(16), Cloth::default().wears(1.0), &stands, &[], &[])
}

fn nearby(yard: &Yard, hung: &Hung, is_past: impl Fn(Entity) -> bool) -> Vec<Nearby> {
    let [least, most] = hung.reach();

    yard.world.resource::<Physics>().nearby(
        [least - DVec3::ONE, most + DVec3::ONE],
        Past::default(),
        is_past,
    )
}

fn still(nearby: &[Nearby]) -> Around<'_> {
    Around {
        seconds: STEP,
        holders: &[],
        limbs: &[],
        nearby,
        blowing: Blowing::default(),
    }
}

fn falls(yard: &mut Yard, hung: &mut Hung, seconds: usize, is_past: impl Fn(Entity) -> bool) {
    for _ in 0..seconds * A_SECOND {
        yard.steps(1);

        let nearby = nearby(yard, hung, &is_past);

        hung.goes_on(&still(&nearby));
    }
}

#[test]
fn a_cloth_let_go_lies_over_a_box_and_on_the_ground_and_rests() {
    let mut yard = Yard::with_ground();

    yard.put((at([0.0, 0.4, 0.0]), slab([0.6, 0.8, 0.6])));

    let mut hung = let_go(1.5);

    falls(&mut yard, &mut hung, 25, |_| false);

    let lies = hung.how_it_hangs();
    let on_the_box = lies
        .corners()
        .filter(|at| at.x.abs() < 0.3 && at.z.abs() < 0.3)
        .collect::<Vec<_>>();

    assert!(on_the_box.len() > 30);
    assert!(
        on_the_box
            .iter()
            .all(|at| at.y > 0.8 + SMALLEST_THAT_LIES_ON)
    );
    assert!(lies.corners().all(|at| at.y > SMALLEST_THAT_LIES_ON));
    assert!(hung.is_at_rest(), "{}", hung.fastest());
}

#[test]
fn a_cloth_goes_through_what_it_is_told_to() {
    let mut yard = Yard::with_ground();

    let held = yard.put((at([0.0, 0.4, 0.0]), slab([0.6, 0.8, 0.6])));
    let mut hung = let_go(1.5);

    falls(&mut yard, &mut hung, 8, |entity| entity == held);

    let [_, most] = hung.reach();

    assert!(most.y < 0.1, "{most}");
}

#[test]
fn a_ball_that_rolls_into_a_cloth_that_hangs_never_goes_through_it() {
    let mut yard = Yard::with_ground();

    let ball = yard.put((
        at([0.0, 0.3, 2.0]),
        Solid {
            shape: "ball".to_owned(),
            size: [0.6; 3],
            ..Solid::default()
        },
        Body::default(),
    ));

    yard.steps(1);
    yard.world
        .get_mut::<Moving>(ball)
        .expect("it is a body")
        .velocity = Vec3::NEG_Z * 4.0;

    let upright = DAffine3::from_rotation_x(FRAC_PI_2);
    let stands = DAffine3::from_translation(DVec3::Y * 0.9) * upright;
    let holds = Holds {
        least: Vec3::new(-1.0, -0.1, -0.81),
        most: Vec3::new(1.0, 0.1, -0.79),
        into_the_holder: DAffine3::IDENTITY,
    };

    let mut hung = Hung::new(
        sheet(16),
        Cloth::default().wears(1.0),
        &stands,
        &[holds],
        &[stands],
    );
    let mut pushed = 0.0_f64;

    for _ in 0..A_SECOND {
        yard.steps(1);

        let nearby = nearby(&yard, &hung, |_| false);

        hung.goes_on(&Around {
            holders: &[stands],
            nearby: &nearby,
            ..still(&[])
        });

        let middle = yard.at(ball);

        for at in hung.how_it_hangs().corners() {
            assert!(0.3 - at.distance(middle) < 0.03);

            pushed = pushed.max(-at.z);
        }
    }

    assert!(pushed > 0.3, "{pushed}");
}

#[test]
fn a_cloth_let_go_over_hills_lies_on_them_and_not_below() {
    let mut yard = Yard::empty();
    let mut forms = Forms::default();
    let hill = |x: f64, z: f64| 0.5 + 0.4 * (x * 2.0).sin() * (z * 2.0).cos();

    forms.keep(
        "hills.png".to_owned(),
        Cast::Mesh,
        Form::ground(81, 81, |x, z| {
            let [x, z] = [x, z].map(|along| along as f64 * 0.1 - 4.0);

            hill(x, z)
        })
        .expect("ground"),
    );
    yard.world.insert_resource(forms);
    yard.put((
        Place::default(),
        Terrain {
            heights: "hills.png".to_owned(),
            across: 8.0,
            rises: 1.0,
        },
        Solid {
            shape: "mesh".to_owned(),
            ..Solid::default()
        },
    ));

    let mut hung = let_go(1.5);

    falls(&mut yard, &mut hung, 6, |_| false);

    for at in hung.how_it_hangs().corners() {
        let above = at.y - hill(at.x, at.z);

        assert!((-0.02..0.45).contains(&above), "{at} {above}");
    }
}
