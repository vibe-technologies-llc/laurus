use std::{
    f32::consts::FRAC_PI_2,
    time::{Duration, Instant},
};

use bevy_ecs::{entity::Entity, hierarchy::ChildOf, world::World as Entities};
use glam::{DVec3, Mat3, Vec2, Vec3};
use laurus_asset::Slices;
use laurus_physics::Shard;
use laurus_render::EyeId;
use laurus_scene::{FACES_UPRIGHT, FACES_WHOLLY, Place, Sprite, Standing};

use super::{Facing, Looker};
use crate::{
    Game,
    sprites::{quad_of, sprite_placed, sprite_placed_toward},
};

const CLOSE: f32 = 1e-5;
const MANY: u32 = 10_000;
const RUNS: u32 = 100;
const EYES: [DVec3; 5] = [
    DVec3::new(0.0, 1.0, 10.0),
    DVec3::new(10.0, 4.0, 0.0),
    DVec3::new(-3.0, -5.0, -4.0),
    DVec3::new(6.0, 20.0, -8.0),
    DVec3::new(-1.0, 0.0, 1.0),
];

fn sprite_that(faces: &str) -> Sprite {
    Sprite {
        faces: faces.to_owned(),
        ..Sprite::default()
    }
}

fn standing(at: DVec3, turned: Mat3) -> Standing {
    Standing { at, turned }
}

fn a_thing(faces: &str, stands: Standing) -> (Entities, Facing, Entity) {
    let mut entities = Entities::new();
    let mut facing = Facing::default();

    let entity = entities.spawn((sprite_that(faces), stands)).id();

    facing.follow(&entities, entity);

    (entities, facing, entity)
}

fn an_upright_thing() -> (Entities, Facing, Entity) {
    a_thing(FACES_UPRIGHT, Standing::default())
}

fn seen_from(entities: &Entities, facing: &mut Facing, entity: Entity, eye: DVec3) -> Mat3 {
    facing.turn(entities, false, &[(Looker::Itself, eye)]);
    facing.turned_of(entity).expect("a turning")
}

fn close(one: Vec3, other: Vec3) -> bool {
    (one - other).length() < CLOSE
}

#[test]
fn an_upright_sprite_turns_about_the_upright_to_look_at_each_eye() {
    let (entities, mut facing, entity) = an_upright_thing();

    for eye in EYES {
        let turned = seen_from(&entities, &mut facing, entity, eye);
        let toward = Vec3::new(eye.x as f32, 0.0, eye.z as f32).normalize();

        assert!(close(turned.z_axis, toward), "{eye} {turned}");
        assert!(close(turned.y_axis, Vec3::Y), "{eye} {turned}");
        assert!(
            close(turned.x_axis, Vec3::Y.cross(toward)),
            "{eye} {turned}"
        );
    }
}

#[test]
fn a_wholly_facing_sprite_is_square_to_the_way_to_each_eye_and_stays_level() {
    let (entities, mut facing, entity) = a_thing(FACES_WHOLLY, Standing::default());

    for eye in EYES {
        let turned = seen_from(&entities, &mut facing, entity, eye);

        assert!(close(turned.z_axis, eye.normalize().as_vec3()), "{eye}");
        assert!(turned.x_axis.y.abs() < CLOSE, "{eye} {turned}");
        assert!(turned.y_axis.y > 0.0, "{eye} {turned}");
        assert!((turned.determinant() - 1.0).abs() < CLOSE, "{turned}");
    }
}

#[test]
fn the_feet_of_a_facing_sprite_stay_on_its_place_with_any_pivot() {
    let place = DVec3::new(3.0, 1.0, -2.0);

    for faces in [FACES_UPRIGHT, FACES_WHOLLY] {
        for pivot in [[0.5, 0.0], [0.0, 1.0], [0.8, 0.3]] {
            let sprite = Sprite {
                wide: Some(2.0),
                high: Some(3.0),
                pivot_across: pivot[0],
                pivot_up: pivot[1],
                ..sprite_that(faces)
            };
            let (entities, mut facing, entity) = a_thing(faces, standing(place, Mat3::IDENTITY));

            let turned = seen_from(&entities, &mut facing, entity, DVec3::new(-7.0, 6.0, 5.0));
            let (at, sized) = sprite_placed_toward(
                &sprite,
                quad_of(&sprite, 1.0, &Slices::default(), 0),
                &standing(place, turned),
                turned.z_axis.as_dvec3(),
            );

            let feet = at + (sized * (Vec2::from(pivot) - Vec2::splat(0.5)).extend(0.0)).as_dvec3();

            assert!(feet.distance(place) < 1e-5, "{faces} {pivot:?} {feet}");
        }
    }
}

#[test]
fn a_higher_layer_of_a_facing_sprite_is_nearer_its_eye_and_not_along_the_world() {
    let sprite = Sprite {
        layer: 3,
        ..sprite_that(FACES_UPRIGHT)
    };
    let (entities, mut facing, entity) = an_upright_thing();

    let turned = seen_from(&entities, &mut facing, entity, DVec3::new(10.0, 0.0, 0.0));
    let quad = quad_of(&sprite, 1.0, &Slices::default(), 0);

    let (faced, _) = sprite_placed_toward(&sprite, quad, &standing(DVec3::ZERO, turned), DVec3::X);
    let (flat, _) = sprite_placed(&sprite, quad, &Standing::default());

    assert!(
        (faced.x - 0.03).abs() < 1e-6 && faced.z.abs() < 1e-6,
        "{faced}"
    );
    assert!((flat.z - 0.03).abs() < 1e-6, "{flat}");
}

#[test]
fn an_upright_sprite_seen_from_straight_above_keeps_the_bearing_it_had_or_its_entitys() {
    let above = DVec3::new(0.0, 8.0, 0.0);
    let turned_east = Mat3::from_rotation_y(FRAC_PI_2);
    let (entities, mut facing, entity) = a_thing(FACES_UPRIGHT, standing(DVec3::ZERO, turned_east));

    let first = seen_from(&entities, &mut facing, entity, above);
    let beside = seen_from(&entities, &mut facing, entity, DVec3::new(0.0, 0.0, -5.0));
    let below = seen_from(&entities, &mut facing, entity, -above);
    let nearly = seen_from(&entities, &mut facing, entity, DVec3::new(0.001, 8.0, 0.0));

    assert!(close(first.z_axis, Vec3::X), "{first}");
    assert!(close(below.z_axis, beside.z_axis), "{below} {beside}");
    assert!(close(nearly.z_axis, beside.z_axis), "{nearly} {beside}");
}

#[test]
fn a_wholly_facing_sprite_seen_from_straight_above_points_away_from_where_the_eye_came() {
    let (entities, mut facing, entity) = a_thing(FACES_WHOLLY, Standing::default());

    seen_from(&entities, &mut facing, entity, DVec3::new(0.0, 5.0, 5.0));

    let above = seen_from(&entities, &mut facing, entity, DVec3::new(0.0, 8.0, 0.0));

    assert!(close(above.z_axis, Vec3::Y), "{above}");
    assert!(close(above.y_axis, Vec3::NEG_Z), "{above}");
}

#[test]
fn a_leaning_rolled_and_scaled_entity_keeps_its_roll_and_scale_only_when_wholly_facing() {
    let turned = Place {
        roll: 30.0,
        pitch: 20.0,
        bearing: 40.0,
        ..Place::default()
    }
    .turned()
        * Mat3::from_diagonal(Vec3::new(2.0, 3.0, 1.0));
    let rolled = Place {
        roll: 30.0,
        ..Place::default()
    }
    .turned();
    let eye = DVec3::new(0.0, 0.0, 9.0);

    let (entities, mut facing, entity) = a_thing(FACES_UPRIGHT, standing(DVec3::ZERO, turned));

    let upright = seen_from(&entities, &mut facing, entity, eye);
    let (entities, mut facing, entity) = a_thing(FACES_WHOLLY, standing(DVec3::ZERO, turned));

    let wholly = seen_from(&entities, &mut facing, entity, eye);

    assert!(close(upright.x_axis, Vec3::X * 2.0), "{upright}");
    assert!(close(upright.y_axis, Vec3::Y * 3.0), "{upright}");
    assert!(close(wholly.x_axis, rolled.x_axis * 2.0), "{wholly}");
    assert!(close(wholly.y_axis, rolled.y_axis * 3.0), "{wholly}");
    assert!(close(wholly.z_axis, Vec3::Z), "{wholly}");
}

#[test]
fn a_child_of_a_turned_parent_faces_the_eye_and_keeps_its_place_and_scale() {
    let mut game = Game::default();

    let parent = game
        .world
        .spawn((
            Standing::default(),
            Place {
                bearing: 90.0,
                scale: 2.0,
                ..Place::default()
            },
        ))
        .id();
    let child = game
        .world
        .spawn((
            sprite_that(FACES_UPRIGHT),
            Standing::default(),
            Place {
                at: [1.0, 0.0, 0.0],
                ..Place::default()
            },
            ChildOf(parent),
        ))
        .id();

    game.stand();

    let mut facing = Facing::default();

    facing.follow(&game.world, child);

    let before = *game.world.get::<Standing>(child).expect("a standing");
    let turned = seen_from(&game.world, &mut facing, child, before.at + DVec3::Z * 9.0);
    let after = *game.world.get::<Standing>(child).expect("a standing");

    assert!(close(turned.x_axis, Vec3::X * 2.0), "{turned}");
    assert!(close(turned.z_axis, Vec3::Z * 2.0), "{turned}");
    assert_eq!(before, after);
    assert_eq!(facing.standing_of(child, before).at, before.at);
    assert_eq!(facing.standing_of(child, before).turned, turned);
}

#[test]
fn a_facing_sprite_looks_to_the_nearest_eye_and_does_not_flicker_between_two_as_near() {
    let (entities, mut facing, entity) = an_upright_thing();
    let east = Looker::Beside(EyeId(1));

    let mut looks = |away_south: f64, away_east: f64| {
        let eyes = [
            (Looker::Itself, DVec3::Z * away_south),
            (east, DVec3::X * away_east),
        ];

        facing.turn(&entities, false, &eyes);
        facing.turned_of(entity).expect("a turning").z_axis
    };

    let tied = looks(5.0, 5.0);
    let nearly_tied = looks(5.01, 5.0);
    let far_nearer = looks(8.0, 5.0);
    let nearly_tied_again = looks(5.0, 5.01);
    let nearer_again = looks(3.0, 5.0);

    assert!(close(tied, Vec3::Z));
    assert!(close(nearly_tied, Vec3::Z));
    assert!(close(far_nearer, Vec3::X));
    assert!(close(nearly_tied_again, Vec3::X));
    assert!(close(nearer_again, Vec3::Z));
}

#[test]
fn a_flat_scene_turns_nothing_and_what_was_turned_goes_back() {
    let (entities, mut facing, entity) = an_upright_thing();
    let eyes = [(Looker::Itself, DVec3::X * 5.0)];

    let in_the_flat = facing.turn(&entities, true, &eyes);
    let in_three = facing.turn(&entities, false, &eyes);
    let flat_again = facing.turn(&entities, true, &eyes);

    assert!(in_the_flat.is_empty());
    assert_eq!(in_three, [entity]);
    assert_eq!(flat_again, [entity]);
    assert_eq!(facing.turned_of(entity), None);
}

#[test]
fn an_eye_that_stays_turns_nothing_again_and_one_with_no_eye_keeps_what_it_had() {
    let (entities, mut facing, entity) = an_upright_thing();
    let eyes = [(Looker::Itself, DVec3::X * 5.0)];

    let first = facing.turn(&entities, false, &eyes);
    let again = facing.turn(&entities, false, &eyes);
    let unseen = facing.turn(&entities, false, &[]);

    assert_eq!(first, [entity]);
    assert!(again.is_empty());
    assert!(unseen.is_empty());
    assert!(facing.turned_of(entity).is_some());
}

#[test]
fn a_sprite_that_is_moved_is_turned_again_to_an_eye_that_stays() {
    let (mut entities, mut facing, entity) = an_upright_thing();
    let eyes = [(Looker::Itself, DVec3::X * 5.0)];

    facing.turn(&entities, false, &eyes);
    entities.get_mut::<Standing>(entity).expect("a standing").at = DVec3::new(5.0, 0.0, -5.0);
    facing.follow(&entities, entity);

    let moved = facing.turn(&entities, false, &eyes);
    let turned = facing.turned_of(entity).expect("a turning");

    assert_eq!(moved, [entity]);
    assert!(close(turned.z_axis, Vec3::Z), "{turned}");
}

#[test]
fn only_a_whole_sprite_that_says_it_faces_is_kept_to_be_turned() {
    let mut entities = Entities::new();
    let mut facing = Facing::default();

    let still = entities
        .spawn((Sprite::default(), Standing::default()))
        .id();
    let piece = entities
        .spawn((
            sprite_that(FACES_UPRIGHT),
            Standing::default(),
            Shard::default(),
        ))
        .id();

    facing.follow(&entities, still);
    facing.follow(&entities, piece);

    assert!(facing.is_of_nothing());
}

#[test]
#[ignore = "it measures and proves nothing"]
fn what_it_costs_that_ten_thousand_sprites_face_the_eye() {
    let mut entities = Entities::new();
    let mut facing = Facing::default();

    for number in 0..MANY {
        let at = DVec3::new(f64::from(number % 100), 0.0, f64::from(number / 100));
        let entity = entities
            .spawn((sprite_that(FACES_UPRIGHT), standing(at, Mat3::IDENTITY)))
            .id();

        facing.follow(&entities, entity);
    }

    let mut spent = |is_moving: bool| {
        let begun = Instant::now();

        for run in 0..RUNS {
            let moved = if is_moving { f64::from(run) * 0.1 } else { 0.0 };
            let eyes = [(Looker::Itself, DVec3::new(50.0 + moved, 3.0, -20.0))];

            facing.turn(&entities, false, &eyes);
        }

        begun.elapsed() / RUNS
    };

    let moving: Duration = spent(true);
    let resting = spent(false);

    println!("{MANY} facing sprites: {moving:?} with a moving eye, {resting:?} with a still one");
}
