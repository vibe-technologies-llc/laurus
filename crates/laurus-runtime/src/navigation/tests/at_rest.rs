use bevy_ecs::component::Component;
use glam::DVec3;
use laurus_physics::Embodied;
use laurus_scene::{Hidden, Resting};

use super::{
    A_GUARD, A_SIXTIETH, ON_THE_PLATFORM, after_steps, at, begun, entity, has_arrived, until,
};
use crate::{game::Game, navigation::Navigation};

fn way_past_the_wall(game: &Game) -> f64 {
    let navigation = game.world.resource::<Navigation>();
    let mesh = navigation.meshes().next().expect("a mesh");
    let way = mesh
        .way(DVec3::new(0.0, 0.0, 4.0), DVec3::new(8.0, 0.0, 4.0))
        .expect("a way");

    way.points
        .windows(2)
        .map(|leg| leg[0].distance(leg[1]))
        .sum()
}

fn told(game: &mut Game, id: &str, part: impl Component) {
    let entity = entity(game, id);

    game.world.entity_mut(entity).insert(part);
    after_steps_more(game, 90);
}

fn after_steps_more(game: &mut Game, steps: u64) {
    for _ in 0..steps {
        game.advance(A_SIXTIETH);
    }
}

#[test]
fn a_wall_at_rest_is_walked_through_and_a_hidden_one_is_walked_round() {
    let mut game = begun(A_GUARD);

    after_steps(&mut game, 10, |_| A_SIXTIETH);

    let round = way_past_the_wall(&game);

    told(&mut game, "wall", Hidden::default());

    let round_the_hidden = way_past_the_wall(&game);

    told(&mut game, "wall", Resting::default());

    let through = way_past_the_wall(&game);

    told(&mut game, "wall", Resting { rests: false });

    let round_again = way_past_the_wall(&game);

    assert!(round > 9.0, "{round}");
    assert_eq!(round_the_hidden, round);
    assert!((through - 8.0).abs() < 0.2, "{through}");
    assert!((round_again - round).abs() < 0.5, "{round_again} {round}");
}

#[test]
fn a_walker_at_rest_stays_where_it_is_and_goes_on_to_where_it_was_sent_once_it_wakes() {
    let mut game = begun(A_GUARD);

    let guard = entity(&game, "guard");

    after_steps(&mut game, 180, |_| A_SIXTIETH);
    game.world.entity_mut(guard).insert(Resting::default());
    after_steps_more(&mut game, 1);

    let rested_at = at(&game, "guard");

    after_steps_more(&mut game, 300);

    let still_at = at(&game, "guard");
    let is_solid = game.world.get::<Embodied>(guard).is_some();

    game.world.entity_mut(guard).remove::<Resting>();

    let arrives = until(&mut game, 40, |game| has_arrived(game, "guard"));

    assert!(
        rested_at.distance(DVec3::new(0.0, 0.02, 4.0)) > 1.0,
        "{rested_at}"
    );
    assert_eq!(still_at, rested_at);
    assert!(!is_solid);
    assert!(arrives, "{}", at(&game, "guard"));
    assert!(at(&game, "guard").distance(ON_THE_PLATFORM) < 0.4);
}
