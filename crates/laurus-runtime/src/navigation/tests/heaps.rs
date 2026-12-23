use bevy_ecs::entity::Entity;
use glam::{DVec3, Vec3};
use laurus_physics::Moving;

use super::{Navigation, at, begun, entity, has_arrived, until};
use crate::game::Game;

const OPEN_GROUND: DVec3 = DVec3::new(20.0, 0.0, 2.0);

fn a_row_of(crates: usize, size: f64) -> String {
    (0..crates)
        .map(|nth| {
            let along = (nth as f64 - (crates as f64 - 1.0) / 2.0) * size * 1.02;

            format!(
                r#"
[entities.crate-{nth}]
place.at = [20.0, {}, {}]
solid = {{ size = [{size}, {size}, {size}], density = 500.0 }}
body = {{}}
"#,
                size / 2.0,
                OPEN_GROUND.z + along
            )
        })
        .collect()
}

const WHO_WALKS_BY: &str = r#"
[entities.guard]
place.at = [14.0, 0.02, 2.0]
walker = {}
navigates.to = [26.0, 0.0, 2.0]
"#;

fn is_walked(game: &Game, at: DVec3) -> Option<bool> {
    game.world
        .resource::<Navigation>()
        .meshes()
        .next()
        .map(|mesh| mesh.stands(at))
}

fn farthest_aside(game: &mut Game) -> f64 {
    let mut farthest = 0.0_f64;

    for _ in 0..60 * 30 {
        if has_arrived(game, "guard") {
            return farthest;
        }

        game.advance(super::A_SIXTIETH);
        farthest = farthest.max((at(game, "guard").z - OPEN_GROUND.z).abs());
    }

    panic!("it never arrives: {}", at(game, "guard"));
}

#[test]
fn a_walker_goes_round_loose_things_that_lie_in_its_way_and_moves_none_of_them() {
    let mut game = begun(&format!("{}{WHO_WALKS_BY}", a_row_of(5, 0.9)));

    let lay: Vec<DVec3> = (0..5)
        .map(|nth| at(&game, &format!("crate-{nth}")))
        .collect();
    let farthest = farthest_aside(&mut game);

    assert!((2.4..4.0).contains(&farthest), "{farthest}");

    for (nth, lay) in lay.into_iter().enumerate() {
        let lies = at(&game, &format!("crate-{nth}"));

        assert!(lies.distance(lay) < 0.03, "{lies} and {lay}");
    }
}

#[test]
fn crumbs_that_lie_in_the_way_are_walked_through_and_shoved_aside() {
    let mut game = begun(&format!("{}{WHO_WALKS_BY}", a_row_of(9, 0.2)));

    let farthest = farthest_aside(&mut game);

    assert!(farthest < 0.6, "{farthest}");
}

#[test]
fn what_lies_is_laid_into_the_mesh_and_taken_out_as_it_goes() {
    let mut game = begun(&format!("{}{WHO_WALKS_BY}", a_row_of(1, 0.9)));

    assert!(until(&mut game, 2, |game| is_walked(game, OPEN_GROUND)
        == Some(false)));

    let crate_: Entity = entity(&game, "crate-0");

    game.world
        .get_mut::<Moving>(crate_)
        .expect("it is a body")
        .velocity = Vec3::new(0.0, 4.0, -6.0);

    assert!(until(&mut game, 2, |game| is_walked(game, OPEN_GROUND)
        == Some(true)));

    until(&mut game, 5, |_| false);

    let lies = at(&game, "crate-0");

    assert!(lies.distance(OPEN_GROUND) > 1.5, "{lies}");
    assert_eq!(is_walked(&game, lies.with_y(0.0)), Some(false));

    game.world.despawn(crate_);

    assert!(until(&mut game, 2, |game| is_walked(
        game,
        lies.with_y(0.0)
    ) == Some(true)));
}
