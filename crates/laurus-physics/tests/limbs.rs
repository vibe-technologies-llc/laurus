use bevy_ecs::entity::Entity;
use glam::{DQuat, DVec3, Vec3};
use laurus_physics::{
    Bends, Bent, Blow, Body, Laid, Limb, Limbs, Limp, Moving, Solid, Walker, struck,
};
use laurus_scene::{Flat, Whole};

use crate::yard::{A_SECOND, Yard, at};

const DEGREES_PAST_A_LIMIT: f64 = 2.5;
const KNEE_BENT_AT_THE_START: f64 = 30.0;
const A_CENTIMETRE: f64 = 0.01;

struct Bone {
    under: Option<usize>,
    at: [f64; 3],
    reaches: [f64; 3],
    round: f64,
    kilograms: f64,
    bends: Bends,
    axis: [f64; 3],
}

fn socket(leans: f64, twists: f64) -> Bends {
    Bends::Socket {
        leans: leans.to_radians(),
        twists: twists.to_radians(),
    }
}

fn hinge(least: f64, most: f64) -> Bends {
    Bends::Hinge {
        least: least.to_radians(),
        most: most.to_radians(),
    }
}

fn bones() -> Vec<Bone> {
    let bone = |under, at, reaches, round, kilograms, bends, axis| Bone {
        under,
        at,
        reaches,
        round,
        kilograms,
        bends,
        axis,
    };

    vec![
        bone(
            None,
            [0.0, 1.0, 0.0],
            [0.0, 0.2, 0.0],
            0.12,
            12.0,
            socket(30.0, 20.0),
            [0.0, 1.0, 0.0],
        ),
        bone(
            Some(0),
            [0.0, 1.2, 0.0],
            [0.0, 0.3, 0.0],
            0.14,
            20.0,
            socket(30.0, 20.0),
            [0.0, 1.0, 0.0],
        ),
        bone(
            Some(1),
            [0.0, 1.55, 0.0],
            [0.0, 0.2, 0.0],
            0.1,
            5.0,
            socket(45.0, 45.0),
            [0.0, 1.0, 0.0],
        ),
        bone(
            Some(0),
            [0.1, 0.95, 0.0],
            [0.0, -0.42, 0.0],
            0.07,
            8.0,
            socket(80.0, 35.0),
            [0.0, -1.0, 0.0],
        ),
        bone(
            Some(3),
            [0.1, 0.5, 0.0],
            [0.0, -0.42, 0.0],
            0.05,
            4.0,
            hinge(-3.0, 150.0),
            [1.0, 0.0, 0.0],
        ),
        bone(
            Some(0),
            [-0.1, 0.95, 0.0],
            [0.0, -0.42, 0.0],
            0.07,
            8.0,
            socket(80.0, 35.0),
            [0.0, -1.0, 0.0],
        ),
        bone(
            Some(5),
            [-0.1, 0.5, 0.0],
            [0.0, -0.42, 0.0],
            0.05,
            4.0,
            hinge(-3.0, 150.0),
            [1.0, 0.0, 0.0],
        ),
        bone(
            Some(1),
            [0.2, 1.45, 0.0],
            [0.28, 0.0, 0.0],
            0.05,
            2.5,
            socket(100.0, 60.0),
            [1.0, 0.0, 0.0],
        ),
        bone(
            Some(7),
            [0.5, 1.45, 0.0],
            [0.25, 0.0, 0.0],
            0.04,
            1.5,
            hinge(-3.0, 150.0),
            [0.0, -1.0, 0.0],
        ),
        bone(
            Some(1),
            [-0.2, 1.45, 0.0],
            [-0.28, 0.0, 0.0],
            0.05,
            2.5,
            socket(100.0, 60.0),
            [-1.0, 0.0, 0.0],
        ),
        bone(
            Some(9),
            [-0.5, 1.45, 0.0],
            [-0.25, 0.0, 0.0],
            0.04,
            1.5,
            hinge(-3.0, 150.0),
            [0.0, 1.0, 0.0],
        ),
    ]
}

fn limbs_of(bones: &[Bone], lifted: f64, turned: &dyn Fn(usize) -> DQuat) -> Vec<Limb> {
    let stands: Vec<(DVec3, DQuat)> = bones
        .iter()
        .enumerate()
        .map(|(index, bone)| (DVec3::from(bone.at) + DVec3::Y * lifted, turned(index)))
        .collect();

    bones
        .iter()
        .zip(stands)
        .map(|(bone, (at, turned))| {
            let above = bone
                .under
                .map_or(DVec3::ZERO, |under| DVec3::from(bones[under].at));

            Limb {
                under: bone.under,
                starts: Laid::still(at, turned),
                reaches: DVec3::from(bone.reaches),
                round: bone.round,
                kilograms: bone.kilograms,
                bends: bone.bends,
                axis: DVec3::from(bone.axis),
                rests_at: DVec3::from(bone.at) - above,
                rests_turned: DQuat::IDENTITY,
            }
        })
        .collect()
}

fn a_figure(yard: &mut Yard, lifted: f64) -> Entity {
    yard.put(Limbs::of(limbs_of(&bones(), lifted, &|_| DQuat::IDENTITY)))
}

fn limbs(yard: &Yard, figure: Entity) -> &Limbs {
    yard.world.get::<Limbs>(figure).expect("limbs")
}

fn past_its_limits(limbs: &Limbs) -> Vec<(usize, f64)> {
    limbs
        .bends()
        .into_iter()
        .zip(&limbs.limbs)
        .enumerate()
        .filter_map(|(index, (bent, limb))| {
            let past = match (bent?, limb.bends) {
                (
                    Bent::Socket { leans, twists },
                    Bends::Socket {
                        leans: most,
                        twists: most_twist,
                    },
                ) => (leans - most).max(twists.abs() - most_twist),

                (Bent::Hinge(by), Bends::Hinge { least, most }) => (least - by).max(by - most),
                _ => f64::INFINITY,
            };

            (past.to_degrees() > DEGREES_PAST_A_LIMIT).then_some((index, past.to_degrees()))
        })
        .collect()
}

fn struck_at_the_chest(yard: &mut Yard, figure: Entity, impulse: [f64; 3]) {
    yard.world
        .get_mut::<Limbs>(figure)
        .expect("limbs")
        .blows
        .push(Blow {
            at: DVec3::new(0.0, 1.4, 0.1),
            impulse: DVec3::from(impulse),
        });
}

fn lowest_point(limbs: &Limbs) -> f64 {
    limbs
        .limbs
        .iter()
        .zip(&limbs.is)
        .map(|(limb, laid)| {
            let ends = [laid.at, laid.at + laid.turned * limb.reaches];

            ends.iter().map(|end| end.y).fold(f64::INFINITY, f64::min) - limb.round
        })
        .fold(f64::INFINITY, f64::min)
}

#[test]
fn a_figure_struck_falls_with_every_limb_within_its_limits() {
    let mut yard = Yard::with_ground();

    let figure = a_figure(&mut yard, 0.02);

    struck_at_the_chest(&mut yard, figure, [0.0, 0.0, -120.0]);

    let mut worst = Vec::new();

    for _ in 0..A_SECOND * 4 {
        yard.steps(1);
        worst.extend(past_its_limits(limbs(&yard, figure)));
    }

    assert!(worst.is_empty(), "{worst:?}");
    assert!(
        limbs(&yard, figure).is[0].at.z < -0.3,
        "{:?}",
        limbs(&yard, figure).is[0]
    );
}

#[test]
fn a_figure_struck_lands_and_lies_still_on_the_ground() {
    let mut yard = Yard::with_ground();

    let figure = a_figure(&mut yard, 0.02);

    struck_at_the_chest(&mut yard, figure, [0.0, 0.0, -120.0]);
    yard.steps(A_SECOND * 6);

    let limbs = limbs(&yard, figure);

    assert!(limbs.lie_still(), "{:?}", limbs.is);
    assert!(
        lowest_point(limbs) > -A_CENTIMETRE,
        "{}",
        lowest_point(limbs)
    );
    assert!(limbs.is[0].at.y < 0.3, "{:?}", limbs.is[0]);
}

#[test]
fn a_figure_flung_along_in_a_flat_scene_comes_to_rest_with_each_limb_as_deep_as_it_was() {
    let mut yard = Yard::with_ground();

    yard.put((Whole, Flat::default()));

    let figure = a_figure(&mut yard, 0.02);

    struck_at_the_chest(&mut yard, figure, [300.0, 60.0, 200.0]);
    yard.steps(1);

    let lay: Vec<f64> = limbs(&yard, figure)
        .is
        .iter()
        .map(|laid| laid.at.z)
        .collect();

    yard.steps(A_SECOND * 6);

    let limbs = limbs(&yard, figure);
    let flung = limbs.is[0].at.x;

    assert!(limbs.lie_still(), "{:?}", limbs.is);
    assert!((0.5..8.0).contains(&flung), "{flung}");
    assert!(limbs.is[0].at.y < 0.4, "{:?}", limbs.is[0]);

    for (laid, was) in limbs.is.iter().zip(&lay) {
        assert!((laid.at.z - was).abs() < A_CENTIMETRE, "{laid:?} {was}");
        assert!(laid.velocity.z.abs() < 1e-6, "{laid:?}");
    }
}

#[test]
fn limbs_of_one_figure_pass_through_each_other_and_not_through_another() {
    let mut yard = Yard::with_ground();
    let crossed: Vec<Bone> = bones()
        .into_iter()
        .map(|bone| Bone {
            round: bone.round * 3.0,
            ..bone
        })
        .collect();

    let figure = yard.put(Limbs::of(limbs_of(&crossed, 0.3, &|_| DQuat::IDENTITY)));

    yard.steps(1);

    let fastest = limbs(&yard, figure)
        .is
        .iter()
        .map(|laid| laid.velocity.length())
        .fold(0.0, f64::max);

    assert!(fastest < 0.5, "{fastest}");

    let other = yard.put(Limbs::of(limbs_of(&bones(), 3.0, &|_| DQuat::IDENTITY)));

    yard.steps(A_SECOND * 3);

    assert!(
        limbs(&yard, other).is[2].at.y > 0.6,
        "{:?}",
        limbs(&yard, other).is[2]
    );
}

#[test]
fn a_knee_bent_back_is_told_as_a_bend_above_nought() {
    let mut yard = Yard::empty();
    let bent_back = DQuat::from_rotation_x(KNEE_BENT_AT_THE_START.to_radians());

    let figure = yard.put(Limbs::of(limbs_of(&bones(), 10.0, &|index| {
        if index == 4 {
            bent_back
        } else {
            DQuat::IDENTITY
        }
    })));

    yard.steps(1);

    let Some(Bent::Hinge(knee)) = limbs(&yard, figure).bends()[4] else {
        panic!("a knee is a hinge");
    };

    assert!(
        (knee.to_degrees() - KNEE_BENT_AT_THE_START).abs() < 1.0,
        "{}",
        knee.to_degrees()
    );
}

#[test]
fn a_walker_struck_by_a_ball_is_told_how_hard_and_where() {
    let mut yard = Yard::with_ground();

    let walker = yard.put((at([0.0, 0.0, 0.0]), Walker::default()));

    yard.steps(2);
    yard.put((
        at([0.0, 1.2, 3.0]),
        Solid {
            shape: "ball".to_owned(),
            size: [0.3; 3],
            ..Solid::default()
        },
        Body {
            kilograms: Some(5.0),
            gravity: 0.0,
            ..Body::default()
        },
        Moving {
            velocity: Vec3::new(0.0, 0.0, -15.0),
            ..Moving::default()
        },
    ));

    let mut blow = None;

    for _ in 0..A_SECOND {
        yard.steps(1);
        blow = blow.or_else(|| struck(&yard.world, walker));
    }

    let blow = blow.expect("it was struck");

    assert!(blow.impulse.z < -30.0, "{blow:?}");
    assert!((blow.at.y - 1.2).abs() < 0.2, "{blow:?}");
    assert!(blow.at.z > 0.0 && blow.at.z < 0.5, "{blow:?}");
}

#[test]
fn a_limp_walker_is_out_of_the_world_until_it_is_no_longer_limp() {
    let mut yard = Yard::with_ground();

    let walker = yard.put((at([0.0, 0.0, 0.0]), Walker::default()));

    yard.steps(2);
    yard.world.entity_mut(walker).insert(Limp);
    yard.world
        .get_mut::<laurus_scene::Place>(walker)
        .expect("placed")
        .at = [4.0, 0.0, 0.0];

    let ball = yard.put((
        at([4.0, 1.0, 0.0]),
        Solid {
            shape: "ball".to_owned(),
            size: [0.3; 3],
            ..Solid::default()
        },
        Body::default(),
    ));

    yard.steps(A_SECOND);

    assert!(yard.at(ball).y < 0.2, "{:?}", yard.at(ball));

    yard.world.despawn(ball);

    yard.world.entity_mut(walker).remove::<Limp>();
    yard.walks(walker, [1.0, 0.0, 0.0], A_SECOND);

    assert!(
        (yard.at(walker).x - 5.0).abs() < 0.1,
        "{:?}",
        yard.at(walker)
    );
}
