use std::collections::BTreeSet;

use bevy_ecs::query::With;
use glam::DVec3;
use laurus_scene::{Scene, Tide, Weather as Falls, Whole};

use super::{
    middle::Weather,
    played::{A_FRAME, Played},
};
use crate::{
    game::Game,
    weather::lightning::{Stormed, thunder_at},
};

const A_STORM: &str = r#"
laurus = "scene"
version = 1

[weather]
rain = 1
turns_to_rain = 1
flashes = 60

[entities.someone-1]
place = {}
walker = {}
person.is_played = true

[entities.someone-2]
place.at = [3.0, 0.0, 0.0]
walker = {}
person.player = 2
"#;

fn in_a_storm() -> Game {
    let mut game = Game::default();

    let scene = Scene::read(A_STORM, game.registry()).expect("a scene");

    game.begin(&scene).expect("it begins");
    game
}

fn thunders(game: &mut Game) -> Option<u64> {
    let weather = game
        .world
        .query_filtered::<&Falls, With<Whole>>()
        .iter(&game.world)
        .next()
        .cloned()
        .expect("a weather");
    let stormed = game.world.resource::<Stormed>();
    let now = game.world.resource::<Tide>().shown;

    thunder_at((&weather, stormed), now, DVec3::ZERO).map(|thunder| thunder.chance)
}

#[test]
fn who_joined_a_storm_on_dry_land_hears_the_very_thunder_the_host_hears() {
    let mut host = in_a_storm();

    for _ in 0..777 {
        host.advance(A_FRAME);
    }

    let mut played = Played::by(host, in_a_storm(), Weather::FAIR);

    played.is_seated();

    let mut heard = [BTreeSet::new(), BTreeSet::new()];

    for _ in 0..1200 {
        played.frame();
        heard[0].extend(thunders(&mut played.host));
        heard[1].extend(thunders(&mut played.guest));

        let [here, there] =
            [&played.host, &played.guest].map(|game| game.world.resource::<Tide>().shown);

        assert!((0.0..0.3).contains(&(here - there)), "{here} {there}");
    }

    let [here, there] = heard;

    assert!(here.len() > 3, "{here:?}");
    assert!(here.symmetric_difference(&there).count() <= 1);
}
