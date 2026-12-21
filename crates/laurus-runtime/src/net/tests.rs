use std::{thread::sleep, time::Duration};

use laurus_net::Key;
use laurus_scene::{Id, Known, Name, Place, Scene, Written};
use laurus_script::{Faults, Script, Scripts};

use super::{Net, Role};
use crate::game::Game;

const A_FRAME: Duration = Duration::from_millis(16);
const MOST_FRAMES: usize = 500;

fn placed(at: [f64; 3]) -> Written {
    Written::default().with(&Place {
        at,
        ..Place::default()
    })
}

fn game_of(entities: Vec<(&str, Written)>) -> Game {
    let mut game = Game::default();

    game.begin(&Scene {
        entities: entities
            .into_iter()
            .map(|(name, written)| (Id::new(name).expect("an id"), written))
            .collect(),
        ..Scene::default()
    })
    .expect("a scene");
    game
}

fn place_of(game: &mut Game, id: &str) -> Option<[f64; 3]> {
    let entity = game
        .world
        .resource::<Known>()
        .entity(&Id::new(id).expect("an id"))?;

    game.world.get::<Place>(entity).map(|place| place.at)
}

fn both_until(
    host: &mut Game,
    client: &mut Game,
    mut holds: impl FnMut(&mut Game, &mut Game) -> bool,
) -> bool {
    for _ in 0..MOST_FRAMES {
        host.advance(A_FRAME);
        client.advance(A_FRAME);
        sleep(Duration::from_millis(1));

        if holds(host, client) {
            return true;
        }
    }

    false
}

#[test]
fn who_joins_sees_the_hosts_world_as_it_changes_and_they_hear_each_other() {
    let mut host = game_of(vec![
        ("door", placed([1.0, 0.0, 0.0])),
        ("lamp", placed([0.0, 3.0, 0.0])),
    ]);
    let mut client = game_of(Vec::new());
    let hosting = Net::of(Role::Hosts { port: 0 }, Key::new().expect("a key")).expect("hosting");
    let expects = hosting.endpoint.key().public();

    let port = hosting.address().expect("an address").port();

    host.world.insert_resource(hosting);
    client.world.insert_resource(
        Net::of(
            Role::Joins {
                at: ([127, 0, 0, 1], port).into(),
                expects: Some(expects),
            },
            Key::new().expect("a key"),
        )
        .expect("joining"),
    );

    let sees_the_door = both_until(&mut host, &mut client, |_, client| {
        place_of(client, "door") == Some([1.0, 0.0, 0.0])
    });

    assert!(sees_the_door);
    assert!(client.world.resource::<Net>().is_joined());

    let door = host
        .world
        .resource::<Known>()
        .entity(&Id::new("door").expect("an id"))
        .expect("the door");
    let lamp = host
        .world
        .resource::<Known>()
        .entity(&Id::new("lamp").expect("an id"))
        .expect("the lamp");

    host.world.entity_mut(door).insert(Place {
        at: [4.0, 0.0, 0.0],
        ..Place::default()
    });
    host.world.despawn(lamp);
    client.world.resource_mut::<Net>().says("knock knock");

    let mut heard = Vec::new();

    let follows = both_until(&mut host, &mut client, |host, client| {
        heard.extend_from_slice(host.world.resource::<Net>().heard());

        place_of(client, "door") == Some([4.0, 0.0, 0.0])
            && place_of(client, "lamp").is_none()
            && !heard.is_empty()
    });

    assert!(follows);

    assert_eq!(heard.len(), 1);
    assert_eq!(heard[0].says, "knock knock");
    assert!(heard[0].from.is_some());
}

#[test]
fn a_game_played_by_nobody_else_refuses_to_send_and_hears_nothing() {
    let mut game = game_of(Vec::new());

    game.world
        .resource_mut::<Scripts>()
        .read(
            "talks.rhai",
            r#"
let refused = false;
let alone = false;

fn begins() {
    alone = !hosts() && !joined() && heard().len() == 0;
    try { send("hello"); } catch { refused = true; }
    me.name = if refused && alone { "refused" } else { "sent" };
}
"#,
        )
        .expect("a script");

    let talker = game
        .world
        .spawn(Script {
            file: "talks.rhai".to_owned(),
            ..Script::default()
        })
        .id();

    game.advance(A_FRAME);

    let faults = &game.world.resource::<Faults>().0;

    assert!(faults.is_empty(), "{faults:?}");
    assert_eq!(
        game.world.get::<Name>(talker).map(|name| name.0.as_str()),
        Some("refused")
    );
}
