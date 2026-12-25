use std::{
    env, fs, net::SocketAddr, path::PathBuf, process, sync::Arc, thread::sleep, time::Duration,
};

use laurus_input::Player;
use laurus_net::{Channel, Code, Key, PublicKey};
use laurus_platform::{Event, Key as Pressed, Press};
use laurus_scene::{Clock, Id, Known, Name, Place, Scene, Written};
use laurus_script::{Faults, Said, Script, Scripts};
use parking_lot::Mutex;

use super::{Net, Role, STEPS};
use crate::{
    cables::Cable,
    course::Kept,
    game::{Asked, Bound, Game},
    prefabs::PrefabFiles,
    regions::with_the_regions,
    roots::Roots,
    saves::{self, Head, time_played},
    serving::MeetingPlace,
    stage::Folders,
};

const A_FRAME: Duration = Duration::from_millis(16);
const MOST_FRAMES: usize = 500;
const FRAMES_OF_NOTHING: usize = 20;
const FRAMES_OF_A_REFUSAL: usize = 100;
const HOPS: &str = r#"
let heard = "";

fn begins() {
    asks_for_players(MOST);
    asks("hop", "KeyJ");
}

fn joins(player) { heard += "+" + player; }
fn leaves(player) { heard += "-" + player; }

fn each_frame(seconds) {
    let all = find("all");

    if pressed("hop") { all.place.at.y += 1; }

    for player in players() {
        let cart = find("cart-" + player);

        if pressed("hop", player) { cart.place.at.y += 1; }
        cart.place.at.z = if held("hop", player) { 1 } else { 0 };
    }

    me.name = heard;
}
"#;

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
fn who_joined_saves_what_they_say_and_how_long_they_played() {
    let mut host = game_of(vec![("door", placed([1.0, 0.0, 0.0]))]);
    let mut client = game_of(Vec::new());
    let hosting = Net::of(Role::Hosts { port: 0 }, Key::new().expect("a key")).expect("hosting");
    let expects = hosting.key();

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

    assert!(both_until(&mut host, &mut client, |_, client| {
        place_of(client, "door").is_some()
    }));

    let folder = env::temp_dir().join(format!("laurus-guest-save-{}", process::id()));
    let path = folder.join("guest.toml");
    let says = [("chapter".to_owned(), Said::Count(4))].into();

    let began = Arc::new(
        PrefabFiles::within(Roots::of(&path, None, &folder))
            .to_play(&Scene::default(), client.registry())
            .expect("an empty scene"),
    );

    let taken = with_the_regions(&mut client.world, |regions, world| {
        saves::taken(world, regions, "town.toml", &began, &Kept::default())
    });

    taken.saying(Some(&says)).written_to(&path).expect("a save");

    let head = Head::read(&path);

    fs::remove_dir_all(&folder).ok();

    assert_eq!(head.scene.as_deref(), Some("town.toml"));
    assert_eq!(head.says, Some(says));
    assert_eq!(head.played, Some(time_played(&client.world)));
}

#[test]
fn who_joins_sees_the_hosts_world_as_it_changes_and_they_hear_each_other() {
    let mut host = game_of(vec![
        ("door", placed([1.0, 0.0, 0.0])),
        ("lamp", placed([0.0, 3.0, 0.0])),
    ]);
    let mut client = game_of(Vec::new());
    let hosting = Net::of(Role::Hosts { port: 0 }, Key::new().expect("a key")).expect("hosting");
    let expects = hosting.key();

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

fn hops_for(most: u8) -> Game {
    let mut game = Game::default();

    game.world
        .resource_mut::<Scripts>()
        .read("hops.rhai", &HOPS.replace("MOST", &most.to_string()))
        .expect("a script");
    game.begin(&Scene {
        entities: ["cart-1", "cart-2", "cart-3", "all"]
            .map(|name| (Id::new(name).expect("an id"), placed([0.0; 3])))
            .into_iter()
            .chain([(
                Id::new("hops").expect("an id"),
                Written::default().with(&Script {
                    file: "hops.rhai".to_owned(),
                    ..Script::default()
                }),
            )])
            .collect(),
        ..Scene::default()
    })
    .expect("a scene");

    game
}

fn hosted(host: &mut Game) -> (u16, PublicKey) {
    let hosting = Net::of(Role::Hosts { port: 0 }, Key::new().expect("a key")).expect("hosting");
    let expects = hosting.key();

    let port = hosting.address().expect("an address").port();

    host.world.insert_resource(hosting);

    (port, expects)
}

fn joins(client: &mut Game, (port, expects): (u16, PublicKey)) {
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
}

fn all_until(games: &mut [&mut Game], mut holds: impl FnMut(&mut [&mut Game]) -> bool) -> bool {
    for _ in 0..MOST_FRAMES {
        for game in games.iter_mut() {
            game.advance(A_FRAME);

            let faults = &game.world.resource::<Faults>().0;

            assert!(faults.is_empty(), "{faults:?}");
        }

        sleep(Duration::from_millis(1));

        if holds(games) {
            return true;
        }
    }

    false
}

fn for_a_while(games: &mut [&mut Game]) {
    let mut frames = 0;

    all_until(games, |_| {
        frames += 1;
        frames == FRAMES_OF_NOTHING
    });
}

fn hop(game: &mut Game, press: Press) {
    game.world.resource_mut::<Bound>().0.hear(&Event::Key {
        key: Pressed::KeyJ,
        press,
    });
}

fn heard(game: &Game) -> String {
    let hops = game
        .world
        .resource::<Known>()
        .entity(&Id::new("hops").expect("an id"));

    hops.and_then(|hops| game.world.get::<Name>(hops))
        .map(|name| name.0.clone())
        .unwrap_or_default()
}

fn cart(game: &mut Game, number: u8) -> [f64; 3] {
    place_of(game, &format!("cart-{number}")).expect("a cart")
}

fn plays_as(game: &Game) -> Option<Player> {
    game.world.resource::<Net>().plays_as()
}

fn leaves(game: &mut Game) {
    let net = game
        .world
        .remove_resource::<Net>()
        .expect("a game played with others");

    for peer in net.peers() {
        net.line.leave(peer);
    }
}

#[test]
fn a_joiners_press_is_read_by_a_script_on_the_host_under_its_number() {
    let mut host = hops_for(3);
    let mut client = hops_for(3);
    let two = Player::numbered(2);

    let at = hosted(&mut host);

    joins(&mut client, at);

    let seated = all_until(&mut [&mut host, &mut client], |games| {
        plays_as(games[1]) == two && heard(games[0]) == "+2"
    });

    assert!(seated);

    let server = client.world.resource::<Net>().peers()[0];

    client
        .world
        .resource_mut::<Net>()
        .line
        .send(server, Channel::Sequenced, &[STEPS, 0xff])
        .expect("a broken message");
    hop(&mut client, Press::Pressed);

    let mut heard_here = false;

    let hopped = all_until(&mut [&mut host, &mut client], |games| {
        heard_here |= games[1].world.resource::<Asked>().0.held("hop");

        cart(games[0], 2) == [0.0, 1.0, 1.0]
    });

    assert!(hopped);
    assert!(!heard_here);
    assert_eq!(cart(&mut host, 1), [0.0; 3]);
    assert_eq!(place_of(&mut host, "all"), Some([0.0; 3]));

    hop(&mut client, Press::Released);

    let let_go = all_until(&mut [&mut host, &mut client], |games| {
        cart(games[0], 2) == [0.0, 1.0, 0.0]
    });

    assert!(let_go);
    assert_eq!(heard(&host), "+2");
}

#[test]
fn who_joins_past_the_most_plays_nothing_until_one_leaves_and_they_press() {
    let mut host = hops_for(2);
    let mut first = hops_for(2);
    let mut second = hops_for(2);
    let two = Player::numbered(2);

    let at = hosted(&mut host);

    joins(&mut first, at);
    joins(&mut second, at);

    let met = all_until(&mut [&mut host, &mut first, &mut second], |games| {
        games[1].world.resource::<Net>().is_joined()
            && games[2].world.resource::<Net>().is_joined()
            && [plays_as(games[1]), plays_as(games[2])].contains(&two)
    });

    assert!(met);

    let (mut seated, mut waiting) = if plays_as(&first) == two {
        (first, second)
    } else {
        (second, first)
    };

    hop(&mut seated, Press::Pressed);
    hop(&mut waiting, Press::Pressed);

    let held = all_until(&mut [&mut host, &mut seated, &mut waiting], |games| {
        cart(games[0], 2) == [0.0, 1.0, 1.0]
    });

    hop(&mut waiting, Press::Released);
    for_a_while(&mut [&mut host, &mut seated, &mut waiting]);

    assert!(held);
    assert_eq!(plays_as(&waiting), None);
    assert_eq!(cart(&mut host, 1), [0.0; 3]);
    assert_eq!(cart(&mut host, 2), [0.0, 1.0, 1.0]);
    assert_eq!(heard(&host), "+2");

    leaves(&mut seated);

    let left = all_until(&mut [&mut host, &mut waiting], |games| {
        heard(games[0]) == "+2-2"
    });

    assert!(left);
    assert!(
        !host
            .world
            .resource::<Asked>()
            .0
            .of(Player::numbered(2).expect("a player"))
            .held("hop")
    );

    hop(&mut waiting, Press::Pressed);

    let joined = all_until(&mut [&mut host, &mut waiting], |games| {
        plays_as(games[1]) == two && heard(games[0]) == "+2-2+2"
    });

    assert!(joined);
    assert_eq!(cart(&mut host, 2)[1], 1.0);

    hop(&mut waiting, Press::Released);
    for_a_while(&mut [&mut host, &mut waiting]);
    hop(&mut waiting, Press::Pressed);

    let hopped = all_until(&mut [&mut host, &mut waiting], |games| {
        cart(games[0], 2)[1] == 2.0
    });

    assert!(hopped);
}

struct Scratch(PathBuf);

impl Scratch {
    fn new(named: &str) -> Self {
        let folder = env::temp_dir().join(format!("laurus-net-{named}-{}", process::id()));

        fs::create_dir_all(&folder).expect("a folder");

        Self(folder)
    }

    fn folders(&self) -> Folders {
        Folders {
            sources: self.0.join("sources"),
            library: self.0.join("library"),
            settings: self.0.join("settings"),
            saves: self.0.join("saves"),
            upscalers: self.0.join("data"),
            packs: self.0.join("packs"),
        }
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

fn meeting_in(scratch: &Scratch) -> (MeetingPlace, SocketAddr) {
    let place = MeetingPlace::open(0, &scratch.folders()).expect("a meeting place");
    let port = place.address().expect("an address").port();

    (place, ([127, 0, 0, 1], port).into())
}

#[test]
fn a_host_is_given_a_code_by_a_rendezvous_and_one_who_has_it_joins_by_it() {
    let scratch = Scratch::new("code");
    let (mut place, rendezvous) = meeting_in(&scratch);
    let said = Arc::new(Mutex::new(Vec::new()));
    let mut host = game_of(vec![("door", placed([1.0, 0.0, 0.0]))]);
    let mut client = game_of(Vec::new());

    let hosting = Net::of(
        Role::HostsByCode {
            port: 0,
            rendezvous,
        },
        Key::new().expect("a key"),
    )
    .expect("hosting");
    let said_to = Arc::clone(&said);

    host.world
        .insert_resource(hosting.says_its_code(move |code| said_to.lock().push(code)));

    let coded = all_until(&mut [&mut host], |games| {
        place.turns().expect("a turn");
        games[0].world.resource::<Net>().code().is_some()
    });

    assert!(coded);

    let code = host.world.resource::<Net>().code().expect("a code");

    assert_eq!(*said.lock(), vec![code]);

    client.world.insert_resource(
        Net::of(
            Role::JoinsByCode { code, rendezvous },
            Key::new().expect("a key"),
        )
        .expect("joining"),
    );

    assert!(client.world.resource::<Net>().joins());
    assert!(!client.world.resource::<Net>().is_joined());

    let sees_the_door = all_until(&mut [&mut host, &mut client], |games| {
        place.turns().expect("a turn");
        place_of(games[1], "door") == Some([1.0, 0.0, 0.0])
    });

    assert!(sees_the_door);
    assert!(client.world.resource::<Net>().is_joined());
    assert_eq!(host.world.resource::<Net>().peers().len(), 1);
    assert_eq!(said.lock().len(), 1);
}

#[test]
fn a_code_no_one_hosts_joins_nothing_and_a_host_without_a_rendezvous_has_no_code() {
    let scratch = Scratch::new("nobody");
    let (mut place, rendezvous) = meeting_in(&scratch);
    let mut host = game_of(Vec::new());
    let mut client = game_of(Vec::new());

    host.world.insert_resource(
        Net::of(Role::Hosts { port: 0 }, Key::new().expect("a key")).expect("hosting"),
    );
    client.world.insert_resource(
        Net::of(
            Role::JoinsByCode {
                code: Code::of_chance(5),
                rendezvous,
            },
            Key::new().expect("a key"),
        )
        .expect("joining"),
    );

    let mut frames = 0;

    all_until(&mut [&mut host, &mut client], |_| {
        place.turns().expect("a turn");
        frames += 1;
        frames == FRAMES_OF_A_REFUSAL
    });

    assert!(host.world.resource::<Net>().code().is_none());
    assert!(!client.world.resource::<Net>().is_joined());
    assert!(client.world.resource::<Net>().peers().is_empty());
}

mod afloat;
mod alone;
mod at_rest;
mod blown;
mod breaking;
mod climbing;
mod costs;
mod cut;
mod edited;
mod felt;
mod flat;
mod flooded;
mod flying;
mod following;
mod jolted;
mod landing;
mod limp;
mod market;
mod marks;
mod meets;
mod middle;
mod painted;
mod plates;
mod played;
mod recorded;
mod riding;
mod seeds;
mod shoving;
mod stories;
mod storms;
mod together;
mod treated;
mod trodden;
mod tunes;
mod unconfirmed;
mod unlike;
mod varied;
mod voiced;

#[test]
fn a_world_played_by_several_goes_at_one_pace_and_says_so_to_who_would_slow_it() {
    const SLOWS: &str = r#"
        fn begins() { me.name = if slow_down(0.0, 9.0, 0.0) { "slowed" } else { "as ever" }; }
    "#;

    for hosts in [false, true] {
        let mut game = game_of(Vec::new());

        if hosts {
            game.world.insert_resource(
                Net::of(Role::Hosts { port: 0 }, Key::new().expect("a key")).expect("hosting"),
            );
        }

        game.world
            .resource_mut::<Scripts>()
            .read("slows.rhai", SLOWS)
            .expect("a script");

        let slows = game
            .world
            .spawn(Script {
                file: "slows.rhai".to_owned(),
                ..Script::default()
            })
            .id();

        for _ in 0..10 {
            game.advance(A_FRAME);
        }

        let name = game.world.get::<Name>(slows).map(|name| name.0.as_str());
        let went = game.world.resource::<Clock>().since_the_start;

        assert_eq!(name, Some(if hosts { "as ever" } else { "slowed" }));
        assert_eq!(went > A_FRAME * 9, hosts);
    }
}

#[test]
fn who_joins_is_told_where_a_cable_is_parted() {
    let mut host = game_of(vec![(
        "line",
        placed([1.0, 3.0, 0.0]).with(&Cable {
            length: Some(2.0),
            ..Cable::default()
        }),
    )]);
    let mut client = game_of(Vec::new());
    let hosting = Net::of(Role::Hosts { port: 0 }, Key::new().expect("a key")).expect("hosting");
    let expects = hosting.key();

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

    let parted_at = |game: &mut Game| {
        let line = game
            .world
            .resource::<Known>()
            .entity(&Id::new("line").expect("an id"))?;

        game.world.get::<Cable>(line)?.parted
    };

    assert!(both_until(&mut host, &mut client, |_, client| {
        place_of(client, "line").is_some()
    }));

    let line = host
        .world
        .resource::<Known>()
        .entity(&Id::new("line").expect("an id"))
        .expect("the line");

    host.world.get_mut::<Cable>(line).expect("a cable").parted = Some(1.25);

    assert!(both_until(&mut host, &mut client, |_, client| {
        parted_at(client) == Some(1.25)
    }));
}
