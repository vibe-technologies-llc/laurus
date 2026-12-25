use std::sync::Arc;

use bevy_ecs::{entity::Entity, hierarchy::ChildOf};
use glam::{DVec3, Mat3, Quat, Vec2, Vec3};
use laurus_physics::{
    Body, Cast, Form, Forms, Grows, LaidForm, Moving, Past, Physics, Piece, Solid, Sounds, Stem,
    Thicket, Walker, Walking,
};
use laurus_scene::{Place, Strewn};

use crate::yard::{A_SECOND, Yard, at, slab};

const APART: f32 = 4.0;
const STONE: &str = "stone.glb";
const PILLAR: &str = "pillar.glb";

struct InRows;

impl Grows for InRows {
    fn largest(&self) -> f32 {
        2.0
    }

    fn around(&self) -> [Vec3; 2] {
        [Vec3::new(-400.0, 0.0, -400.0), Vec3::new(400.0, 0.0, 400.0)]
    }

    fn grown_between(&self, least: Vec2, most: Vec2) -> Vec<Stem> {
        let [first, end] =
            [least, most].map(|at| (at / APART).ceil().to_array().map(|step| step as i32));

        (first[1]..end[1])
            .flat_map(|z| (first[0]..end[0]).map(move |x| Vec2::new(x as f32, z as f32) * APART))
            .map(|at| Stem {
                at: Vec3::new(at.x, 0.0, at.y),
                turned: Quat::IDENTITY,
                size: 2.0,
                model: 0,
            })
            .collect()
    }
}

fn trunk() -> Solid {
    Solid {
        shape: "cylinder".to_owned(),
        ..slab([0.25, 2.0, 0.25])
    }
}

fn strewn_over(yard: &mut Yard, stands: Place, solid: Solid) -> Entity {
    let terrain = yard.put(stands);

    yard.put((
        Thicket(Arc::new(InRows)),
        Strewn {
            model: STONE.to_owned(),
            ..Strewn::default()
        },
        solid,
        ChildOf(terrain),
    ))
}

fn stands_in_the_way(yard: &Yard, at: DVec3) -> bool {
    const FROM_ABOVE: f64 = 6.0;
    const A_TRUNK_IS_HIGHER_THAN: f64 = 1.0;

    let room = yard.world.resource::<Physics>().room_toward(
        at + DVec3::Y * FROM_ABOVE,
        Vec3::NEG_Y,
        FROM_ABOVE,
        0.1,
    );

    room < FROM_ABOVE - A_TRUNK_IS_HIGHER_THAN
}

fn walked(yard: &mut Yard, walker: Entity, wanted: Vec3, steps: usize) -> DVec3 {
    for _ in 0..steps {
        if let Some(mut walking) = yard.world.get_mut::<Walking>(walker) {
            walking.wanted = wanted;
        }

        yard.steps(1);
    }

    yard.at(walker)
}

#[test]
fn a_trunk_stops_who_walks_and_is_there_only_while_someone_is_near_it() {
    let mut yard = Yard::with_ground();

    let grove = strewn_over(&mut yard, at([0.0; 3]), trunk());

    let walker = yard.put((at([2.0, 0.05, 4.0]), Walker::default()));
    let first = DVec3::new(4.0, 0.0, 4.0);
    let afar = DVec3::new(32.0, 0.0, 32.0);

    let stopped = walked(&mut yard, walker, Vec3::X * 2.0, A_SECOND * 2);

    assert!((3.45..3.55).contains(&stopped.x), "{stopped}");
    assert!(stands_in_the_way(&yard, first));
    assert!(!stands_in_the_way(&yard, afar));

    yard.world.get_mut::<Place>(walker).expect("a place").at = [34.0, 0.05, 34.0];
    yard.steps(A_SECOND * 3);

    assert!(!stands_in_the_way(&yard, first));
    assert!(stands_in_the_way(&yard, afar));

    yard.world.entity_mut(grove).remove::<Solid>();
    yard.steps(1);

    assert!(!stands_in_the_way(&yard, afar));
}

#[test]
fn trunks_are_felt_by_what_asks_where_they_stand_with_nobody_near_and_told_of_as_they_change() {
    let mut yard = Yard::with_ground();
    let stands = Place {
        bearing: 90.0,
        scale: 2.0,
        ..at([1000.0, 0.0, 0.0])
    };

    let grove = strewn_over(
        &mut yard,
        stands,
        Solid {
            layer: "woods".to_owned(),
            ..trunk()
        },
    );

    let (least, most) = (
        DVec3::new(1007.0, -10.0, 7.0),
        DVec3::new(1017.0, 10.0, 17.0),
    );
    let past = |layers| Past {
        layers,
        ..Past::default()
    };

    let groves = |yard: &Yard, layers| {
        yard.world
            .resource::<Physics>()
            .groves_between(least, most, past(layers))
    };
    let signed = |yard: &Yard| {
        yard.world
            .resource::<Physics>()
            .still_as_it_was(least, most, past(""))
    };

    yard.steps(2);

    let felt = groves(&yard, "")[0].felt();
    let before = signed(&yard);

    assert!(!stands_in_the_way(&yard, DVec3::new(1008.0, 0.0, 8.0)));
    assert_eq!(felt.len(), 4);
    assert!(felt.iter().all(|felt| {
        let middle =
            felt.triangles.iter().flatten().sum::<DVec3>() / (felt.triangles.len() * 3) as f64;
        let off = (middle.with_y(0.0) / 8.0).round() * 8.0 - middle.with_y(0.0);

        felt.is_filled && off.length() < 0.1
    }));
    assert!(groves(&yard, "woods").is_empty());

    yard.steps(1);

    assert_eq!(before, signed(&yard));

    yard.world.get_mut::<Solid>(grove).expect("a solid").size = [0.5, 2.0, 0.5];
    yard.steps(1);

    assert_ne!(before, signed(&yard));
}

#[test]
fn what_rolls_is_stopped_by_a_trunk_that_stands_with_its_terrain() {
    let mut yard = Yard::with_ground();
    let stands = Place {
        bearing: 90.0,
        scale: 2.0,
        ..at([-1.0, 0.0, 3.0])
    };

    strewn_over(&mut yard, stands, trunk());

    let ball = yard.put((
        at([3.0, 0.5, 3.0]),
        Solid {
            shape: "ball".to_owned(),
            ..slab([1.0; 3])
        },
        Body::default(),
        Moving {
            velocity: Vec3::X * 6.0,
            spin: Vec3::ZERO,
        },
    ));

    yard.steps(A_SECOND);

    let stopped = yard.at(ball);

    assert!(stopped.x < 6.05, "{stopped}");
    assert!(stands_in_the_way(&yard, DVec3::new(7.0, 0.0, 3.0)));
}

#[test]
fn what_is_solid_as_its_model_is_felt_once_the_model_is_here_and_alters_with_it() {
    let mut yard = Yard::with_ground();
    let hull = Solid {
        shape: "hull".to_owned(),
        ..Solid::default()
    };
    let first = DVec3::new(4.0, 0.0, 4.0);
    let gap = |yard: &Yard| {
        yard.world
            .resource::<Physics>()
            .ray(
                first + DVec3::new(-2.0, 0.1, 0.0),
                Vec3::X,
                2.0,
                Past::default(),
            )
            .map(|met| met.distance)
    };

    strewn_over(&mut yard, at([0.0; 3]), hull);
    yard.put((at([2.0, 0.05, 1.5]), Walker::default()));
    yard.steps(2);

    assert_eq!(gap(&yard), None);

    for (half, wanted) in [(0.25, 1.5), (0.5, 1.0)] {
        yard.world
            .resource_mut::<Forms>()
            .keep(STONE.to_owned(), Cast::Hull, a_cube(half));
        yard.steps(2);

        let found = gap(&yard).expect("a stone");

        assert!((found - wanted).abs() < 1e-3, "{found} against {wanted}");
    }
}

#[test]
fn a_ray_a_sweep_and_a_look_around_meet_a_trunk_with_nothing_near_as_they_do_with_someone_by_it() {
    let mut yard = Yard::with_ground();
    let stands = Place {
        bearing: 25.0,
        scale: 1.5,
        ..at([0.0, 0.5, 0.0])
    };

    let grove = strewn_over(
        &mut yard,
        stands,
        Solid {
            layer: "woods".to_owned(),
            ..trunk()
        },
    );

    yard.steps(2);

    let asked = |yard: &Yard| {
        let physics = yard.world.resource::<Physics>();

        (0..160)
            .flat_map(|turn| {
                let bearing = f64::from(turn) * 0.0393;
                let from = DVec3::new(30.0, 1.6, 40.0);
                let toward = Vec3::new(bearing.cos() as f32, -0.02, bearing.sin() as f32);

                let beside = from + toward.as_dvec3() * 5.0;

                [
                    physics.ray(from, toward, 12.0, Past::default()),
                    physics.sweep(from, toward, 12.0, 0.4, Past::default()),
                ]
                .map(|met| met.map(|met| (met.entity, met.at, met.facing, met.distance)))
                .into_iter()
                .chain(
                    physics
                        .within(beside, 1.0, Past::default())
                        .into_iter()
                        .map(|(entity, away)| Some((entity, DVec3::ZERO, Vec3::ZERO, away))),
                )
                .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>()
    };
    let with_nothing_near = asked(&yard);

    let turned = Quat::from_rotation_y(-25_f32.to_radians()).as_dquat();
    let mut on_the_side = 0;

    for (entity, met, facing, _) in with_nothing_near.iter().flatten() {
        if *entity != grove || facing.y != 0.0 || *facing == Vec3::ZERO {
            continue;
        }

        let over = (turned.inverse() * (*met - DVec3::Y * 0.5) / 6.0).with_y(0.0);
        let from_its_middle = (over - over.round()).length() * 6.0;

        assert!((from_its_middle - 0.375).abs() < 1e-3, "{from_its_middle}");

        on_the_side += 1;
    }

    assert!(on_the_side > 30, "{on_the_side}");

    for x in 0..5 {
        for z in 0..5 {
            yard.put((
                at([18.0 + x as f32 * 6.0, 9.0, 28.0 + z as f32 * 6.0].map(f64::from)),
                Walker::default(),
            ));
        }
    }

    yard.steps(2);

    let with_some_about = asked(&yard);

    let met = with_nothing_near.iter().flatten();

    assert!(met.filter(|(entity, ..)| *entity == grove).count() > 40);
    assert_eq!(with_nothing_near.len(), with_some_about.len());

    for (nobody, someone) in with_nothing_near.iter().zip(&with_some_about) {
        match (nobody, someone) {
            (Some(nobody), Some(someone)) => {
                assert_eq!(nobody.0, someone.0);
                assert!(
                    nobody.1.distance(someone.1) < 1e-3,
                    "{nobody:?} {someone:?}"
                );
                assert!(
                    nobody.2.distance(someone.2) < 1e-3,
                    "{nobody:?} {someone:?}"
                );
                assert!((nobody.3 - someone.3).abs() < 1e-3);
            }

            (nobody, someone) => assert_eq!(nobody, someone),
        }
    }
}

#[test]
fn a_ray_meets_the_first_of_a_whole_wood_and_passes_what_it_is_told_to() {
    let mut yard = Yard::with_ground();

    let grove = strewn_over(&mut yard, at([0.0; 3]), trunk());

    yard.steps(2);

    let physics = yard.world.resource::<Physics>();
    let shot = |from: [f64; 3], past| physics.ray(from.into(), Vec3::X, 2000.0, past);

    let first = shot([-900.0, 1.0, 0.0], Past::default()).expect("a trunk");
    let between_the_rows = shot([-900.0, 1.0, 2.0], Past::default());
    let over_them = shot([-900.0, 5.0, 0.0], Past::default());
    let past_them_all = shot([-900.0, 1.0, 0.0], Past::one(grove));

    assert_eq!(first.entity, grove);
    assert!((first.at.x + 400.25).abs() < 0.3, "{first:?}");
    assert!(first.facing.abs_diff_eq(Vec3::NEG_X, 1e-3));
    assert_eq!(between_the_rows, None);
    assert_eq!(over_them, None);
    assert_eq!(past_them_all, None);

    let all = physics.ray_all(
        DVec3::new(-900.0, 1.0, 0.0),
        Vec3::X,
        2000.0,
        Past::default(),
    );
    let swept = physics.sweep_box(
        DVec3::new(-900.0, 1.0, 0.0),
        Vec3::splat(0.5),
        45.0,
        Vec3::X,
        2000.0,
        Past::default(),
    );

    assert_eq!(all, [first]);
    assert_eq!(swept.map(|met| met.entity), Some(grove));
}

struct OfTwoModels([String; 2]);

impl Grows for OfTwoModels {
    fn largest(&self) -> f32 {
        1.0
    }

    fn around(&self) -> [Vec3; 2] {
        [Vec3::ZERO, Vec3::X * APART]
    }

    fn grown_between(&self, least: Vec2, most: Vec2) -> Vec<Stem> {
        [0, 1]
            .into_iter()
            .map(|model| Stem {
                at: Vec3::X * APART * model as f32,
                turned: Quat::IDENTITY,
                size: 1.0,
                model,
            })
            .filter(|stem| {
                let at = Vec2::new(stem.at.x, stem.at.z);

                at.cmpge(least).all() && at.cmplt(most).all()
            })
            .collect()
    }

    fn models(&self) -> &[String] {
        &self.0
    }
}

fn a_cube(half: f32) -> Form {
    let corners = [-half, half].into_iter().flat_map(|x| {
        [-half, half]
            .into_iter()
            .flat_map(move |y| [-half, half].map(|z| [x, y, z]))
    });

    Form::cast(
        Cast::Hull,
        &[Piece {
            points: corners.collect(),
            triangles: Vec::new(),
            placed: vec![(Mat3::IDENTITY, Vec3::ZERO)],
        }],
    )
}

fn gap_before(yard: &Yard, at: DVec3) -> Option<f64> {
    yard.world
        .resource::<Physics>()
        .ray(at + DVec3::Z * 2.0, Vec3::NEG_Z, 2.0, Past::default())
        .map(|met| met.distance)
}

#[test]
fn each_of_a_row_is_solid_by_its_own_model_where_the_row_itself_stands() {
    let mut yard = Yard::with_ground();
    let hull = Solid {
        shape: "hull".to_owned(),
        ..Solid::default()
    };
    let row = OfTwoModels([STONE, PILLAR].map(str::to_owned));

    {
        let mut forms = yard.world.resource_mut::<Forms>();

        forms.keep(STONE.to_owned(), Cast::Hull, a_cube(0.25));
        forms.keep(PILLAR.to_owned(), Cast::Hull, a_cube(0.5));
    }

    yard.put((Thicket(Arc::new(row)), hull, at([1.0, 0.1, 0.0])));
    yard.put((at([2.0, 0.05, 4.0]), Walker::default()));
    yard.steps(2);

    for (across, wanted) in [(1.0, Some(1.75)), (5.0, Some(1.5)), (3.0, None)] {
        let found = gap_before(&yard, DVec3::new(across, 0.1, 0.0));

        assert_eq!(
            found.map(|gap| (gap * 1e3).round()),
            wanted.map(|gap: f64| gap * 1e3),
            "{across}"
        );
    }
}

#[test]
fn what_is_laid_on_an_entity_is_its_shape_whatever_shape_its_solid_names() {
    let mut yard = Yard::with_ground();

    let laid = yard.put((at([0.0, 0.5, 0.0]), slab([1.0; 3]), LaidForm(None)));
    let before = DVec3::new(0.0, 0.5, 0.0);

    yard.steps(2);

    assert_eq!(gap_before(&yard, before), None);

    yard.world
        .entity_mut(laid)
        .insert(LaidForm(Some(a_cube(0.25))));
    yard.steps(2);

    let gap = gap_before(&yard, before).expect("it is solid");

    assert!((gap - 1.75).abs() < 1e-3, "{gap}");
}

#[test]
fn a_ray_says_what_a_strewn_thing_is_made_of_with_nobody_near() {
    let mut yard = Yard::with_ground();

    strewn_over(
        &mut yard,
        at([0.0; 3]),
        Solid {
            sounds_like: "wood".to_owned(),
            ..trunk()
        },
    );
    yard.steps(1);

    let met = yard
        .world
        .resource::<Physics>()
        .ray(
            DVec3::new(4.0, 1.0, 10.0),
            Vec3::NEG_Z,
            100.0,
            Past::default(),
        )
        .expect("a trunk");

    assert_eq!(met.made_of, Some(Sounds::Wood));
}
