use std::sync::Arc;

use bevy_ecs::entity::Entity;
use glam::{DVec3, Mat3, Quat, Vec2, Vec3};
use laurus_physics::{
    Barrier, Barriers, Body, Drawn, Grows, Physics, Solid, Sounds, Stature, Stem, Thicket, Traced,
    Unsolid, Windbreak,
};
use laurus_scene::{Place, Standing, Strewn};

use crate::yard::{Yard, at, slab};

const EASTWARD: DVec3 = DVec3::new(9.0, 0.0, 0.0);
const SOUTHWARD: DVec3 = DVec3::new(0.0, 0.0, 9.0);
const BREAST_HIGH: DVec3 = DVec3::new(0.0, 1.5, 0.0);

fn share(yard: &Yard, at: DVec3, wind: DVec3) -> f32 {
    yard.world
        .resource::<Physics>()
        .upwind_of(at, wind, Unsolid::default())
        .share_of_the_wind_that_reaches()
}

fn as_it_was(yard: &Yard, wind: DVec3) -> u64 {
    yard.world
        .resource::<Physics>()
        .upwind_of(BREAST_HIGH, wind, Unsolid::default())
        .as_it_was()
}

fn is_moved(yard: &mut Yard, entity: Entity, to: [f64; 3]) {
    yard.world.get_mut::<Place>(entity).expect("a place").at = to;
    yard.steps(1);
}

fn a_wall_off_to_the_west(metres: f64) -> Yard {
    let mut yard = Yard::with_ground();

    yard.put((at([-metres, 1.5, 0.0]), slab([0.2, 3.0, 6.0])));
    yard.steps(1);
    yard
}

fn a_house() -> (Yard, Entity) {
    let mut yard = Yard::with_ground();

    for (place, size) in [
        ([4.0, 1.5, 0.0], [0.2, 3.0, 8.0]),
        ([0.0, 1.5, 4.0], [8.0, 3.0, 0.2]),
        ([0.0, 1.5, -4.0], [8.0, 3.0, 0.2]),
        ([0.0, 3.1, 0.0], [8.2, 0.2, 8.2]),
        ([-4.0, 1.5, 2.3], [0.2, 3.0, 3.4]),
        ([-4.0, 1.5, -2.3], [0.2, 3.0, 3.4]),
        ([-4.0, 2.6, 0.0], [0.2, 0.8, 1.2]),
    ] {
        yard.put((at(place), slab(size)));
    }

    let door = yard.put((
        at([-4.0, 1.1, 0.0]),
        slab([0.05, 2.2, 1.2]),
        Body {
            moves: "led".to_owned(),
            ..Body::default()
        },
    ));

    yard.steps(1);
    (yard, door)
}

#[test]
fn a_wind_reaches_whole_where_nothing_that_shelters_stands_upwind() {
    let mut yard = Yard::with_ground();

    let ramp = Place {
        pitch: -20.0,
        bearing: 90.0,
        ..at([-10.0, 0.0, 0.0])
    };

    yard.put((ramp, slab([20.0, 1.0, 12.0])));
    yard.put((at([3.0, 1.5, 0.0]), slab([0.2, 3.0, 20.0])));
    yard.put((at([-40.0, 1.5, 0.0]), slab([0.2, 30.0, 60.0])));
    yard.put((
        at([-1.0, 1.5, 0.0]),
        Solid {
            shape: "cylinder".to_owned(),
            ..slab([0.2, 3.0, 0.2])
        },
    ));
    yard.put((
        at([-2.0, 1.5, 0.0]),
        Solid {
            lets_through: true,
            ..slab([0.2, 3.0, 20.0])
        },
    ));
    yard.steps(1);

    assert_eq!(
        share(&yard, BREAST_HIGH, EASTWARD).to_bits(),
        1.0_f32.to_bits()
    );
    assert!(share(&yard, BREAST_HIGH, -EASTWARD) < 0.3);
}

#[test]
fn a_wall_takes_the_wind_behind_it_and_the_less_the_further_off_it_stands() {
    let shares = [2.0, 5.0, 10.0, 16.0, 30.0]
        .map(|metres| share(&a_wall_off_to_the_west(metres), BREAST_HIGH, EASTWARD));

    assert!(shares[0].abs() < 1e-6, "{shares:?}");
    assert!(shares.is_sorted_by(|near, far| near < far), "{shares:?}");
    assert_eq!(shares[4].to_bits(), 1.0_f32.to_bits());
}

#[test]
fn a_wall_the_place_lies_within_is_no_shelter_to_it() {
    let mut yard = Yard::with_ground();

    yard.put((at([0.0, 1.5, 0.0]), slab([0.4, 3.0, 6.0])));
    yard.steps(1);

    assert_eq!(
        share(&yard, BREAST_HIGH, EASTWARD).to_bits(),
        1.0_f32.to_bits()
    );
}

#[test]
fn a_house_keeps_the_wind_out_until_its_door_opens_to_it() {
    let (mut yard, door) = a_house();

    let shut = [EASTWARD, SOUTHWARD, -EASTWARD].map(|wind| share(&yard, BREAST_HIGH, wind));

    is_moved(&mut yard, door, [-4.0, 1.1, 1.3]);

    let open = share(&yard, BREAST_HIGH, EASTWARD);
    let open_on_another_side = share(&yard, BREAST_HIGH, SOUTHWARD);

    assert!(shut.iter().all(|share| share.abs() < 1e-6), "{shut:?}");
    assert!((0.2..0.8).contains(&open), "{open}");
    assert!(open_on_another_side.abs() < 1e-6, "{open_on_another_side}");
}

#[test]
fn what_stands_upwind_is_as_it_was_until_it_the_wind_or_the_place_moves() {
    let (mut yard, door) = a_house();

    let crate_ = yard.put((at([30.0, 0.5, 0.0]), slab([1.0, 1.0, 1.0])));

    yard.steps(1);

    let before = as_it_was(&yard, EASTWARD);

    is_moved(&mut yard, crate_, [32.0, 0.5, 0.0]);

    assert_eq!(as_it_was(&yard, EASTWARD), before);
    assert_eq!(as_it_was(&yard, EASTWARD * 3.0), before);
    assert_ne!(as_it_was(&yard, SOUTHWARD), before);

    is_moved(&mut yard, door, [-4.0, 1.1, 0.3]);

    assert_ne!(as_it_was(&yard, EASTWARD), before);
}

fn a_model_off_to_the_west(yard: &mut Yard, metres: f64, high: f32) -> (Entity, Barriers) {
    let corners = [[0.0, -3.0], [0.0, 3.0], [high, 3.0], [high, -3.0]]
        .map(|[y, z]| Vec3::new(0.0, y, z))
        .to_vec();
    let traced = Traced::all_of(Sounds::Stone, corners, vec![[0, 1, 2], [0, 2, 3]]);
    let wall = Arc::new(Barrier::of(traced, Vec::new()).expect("a wall"));
    let drawn = yard.put(at([-metres, 0.0, 0.0]));

    let mut barriers = Barriers::default();

    barriers.stands(
        drawn,
        &wall,
        &Standing {
            at: DVec3::X * -metres,
            ..Standing::default()
        },
    );
    barriers.settles();
    (drawn, barriers)
}

fn behind(yard: &Yard, unsolid: Unsolid<'_>, wind: DVec3) -> (f32, u64) {
    let upwind = yard
        .world
        .resource::<Physics>()
        .upwind_of(BREAST_HIGH, wind, unsolid);

    (upwind.share_of_the_wind_that_reaches(), upwind.as_it_was())
}

#[test]
fn a_model_without_a_solid_shelters_as_a_solid_where_it_stands_does() {
    let is_none = |_: Entity| false;

    for metres in [2.0, 5.0, 10.0, 16.0, 30.0] {
        let mut yard = Yard::with_ground();

        let (_, barriers) = a_model_off_to_the_west(&mut yard, metres - 0.1, 3.0);

        yard.steps(1);

        let unsolid = Unsolid {
            drawn: Some(Drawn {
                barriers: &barriers,
                is_felt: &is_none,
            }),
            ..Unsolid::default()
        };
        let solid = a_wall_off_to_the_west(metres);

        let (drawn, _) = behind(&yard, unsolid, EASTWARD);
        let felt = share(&solid, BREAST_HIGH, EASTWARD);

        assert!((drawn - felt).abs() < 1e-5, "{metres}: {drawn} {felt}");
        assert_eq!(behind(&yard, unsolid, -EASTWARD).0, 1.0);
    }
}

#[test]
fn a_model_with_a_solid_a_narrow_one_and_one_that_moves_are_told_as_what_they_are() {
    let mut yard = Yard::with_ground();

    let (wall, barriers) = a_model_off_to_the_west(&mut yard, 3.0, 3.0);
    let (_, narrow) = a_model_off_to_the_west(&mut yard, 3.0, 0.65);
    let (_, moved) = a_model_off_to_the_west(&mut yard, 3.5, 3.0);

    yard.steps(1);

    let is_none = |_: Entity| false;
    let is_the_wall = |entity: Entity| entity == wall;
    let told = |barriers: &Barriers, is_felt: &(dyn Fn(Entity) -> bool + Sync)| {
        let drawn = Some(Drawn { barriers, is_felt });

        behind(
            &yard,
            Unsolid {
                drawn,
                ..Unsolid::default()
            },
            EASTWARD,
        )
    };

    let open = behind(&yard, Unsolid::default(), EASTWARD);

    assert_eq!(open.0, 1.0);
    assert!(told(&barriers, &is_none).0 < 0.2);
    assert_eq!(told(&barriers, &is_the_wall), open);
    assert_eq!(told(&narrow, &is_none), open);
    assert_ne!(told(&moved, &is_none).1, told(&barriers, &is_none).1);
    assert_eq!(told(&barriers, &is_none), told(&barriers, &is_none));
}

struct Rows {
    apart: f32,
    least: Vec2,
    most: Vec2,
}

impl Grows for Rows {
    fn largest(&self) -> f32 {
        1.0
    }

    fn around(&self) -> [Vec3; 2] {
        [-1.0, 1.0].map(|y| Vec3::new(400.0 * y, y, 400.0 * y))
    }

    fn grown_between(&self, least: Vec2, most: Vec2) -> Vec<Stem> {
        let [first, end] = [least.max(self.least), most.min(self.most)]
            .map(|at| (at / self.apart).ceil().to_array().map(|step| step as i32));

        (first[1]..end[1])
            .flat_map(|z| (first[0]..end[0]).map(move |x| Vec2::new(x as f32, z as f32)))
            .map(|at| Stem {
                at: Vec3::new(at.x * self.apart, 0.0, at.y * self.apart),
                turned: Quat::IDENTITY,
                size: 1.0,
                model: 0,
            })
            .collect()
    }
}

fn grown(rows: Rows, [tall, wide]: [f32; 2], standing: Standing) -> Vec<Windbreak> {
    let strewn = Strewn {
        a_square_metre: rows.apart.powi(-2),
        ..Strewn::default()
    };

    Windbreak::of(
        &Thicket(Arc::new(rows)),
        &Stature { tall, wide },
        &strewn,
        standing,
    )
    .into_iter()
    .collect()
}

fn everywhere(apart: f32) -> Rows {
    Rows {
        apart,
        least: Vec2::splat(-400.0),
        most: Vec2::splat(400.0),
    }
}

fn a_hedge() -> Rows {
    Rows {
        apart: 0.5,
        least: Vec2::new(-4.0, -400.0),
        most: Vec2::new(-3.0, 400.0),
    }
}

#[test]
fn a_wood_and_a_hedge_keep_the_wind_off_and_a_meadow_or_a_tree_here_and_there_do_not() {
    let yard = a_wall_off_to_the_west(100.0);
    let reaches = |grown: &[Windbreak], wind: DVec3| {
        behind(
            &yard,
            Unsolid {
                grown,
                ..Unsolid::default()
            },
            wind,
        )
        .0
    };
    let stands = Standing::default();

    let wood = reaches(&grown(everywhere(4.0), [9.0, 4.0], stands), EASTWARD);
    let hedge = grown(a_hedge(), [2.0, 0.8], stands);
    let meadow = reaches(&grown(everywhere(0.1), [0.6, 0.2], stands), EASTWARD);
    let low = reaches(&grown(a_hedge(), [1.2, 0.8], stands), EASTWARD);
    let park = reaches(&grown(everywhere(40.0), [9.0, 4.0], stands), EASTWARD);

    assert!((0.02..0.4).contains(&wood), "{wood}");
    assert!((0.3..0.7).contains(&reaches(&hedge, EASTWARD)));
    assert_eq!(reaches(&hedge, -EASTWARD), 1.0);
    assert_eq!(meadow, 1.0);
    assert_eq!(low, 1.0);
    assert!(park > 0.8, "{park}");
}

#[test]
fn what_grows_shelters_alike_whichever_way_the_wind_blows_and_the_ground_is_turned_or_stretched() {
    let yard = a_wall_off_to_the_west(100.0);

    let shares: Vec<f32> = [(0.0_f32, 1.0_f32), (30.0, 1.0), (45.0, 2.0), (90.0, 0.5)]
        .into_iter()
        .map(|(bearing, scale)| {
            let turned = Mat3::from_rotation_y(bearing.to_radians());
            let standing = Standing {
                turned: turned * scale,
                ..Standing::default()
            };
            let grown = grown(
                Rows {
                    apart: 0.5 / scale,
                    least: Vec2::new(-4.0, -400.0) / scale,
                    most: Vec2::new(-3.0, 400.0) / scale,
                },
                [2.0 / scale, 0.8 / scale],
                standing,
            );
            let wind = turned.as_dmat3() * EASTWARD;

            behind(
                &yard,
                Unsolid {
                    grown: &grown,
                    ..Unsolid::default()
                },
                wind,
            )
            .0
        })
        .collect();

    assert!(shares[0] < 0.7, "{shares:?}");
    assert!(
        shares.iter().all(|share| (share - shares[0]).abs() < 0.05),
        "{shares:?}"
    );
}
