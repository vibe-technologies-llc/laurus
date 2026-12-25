use std::{fs, thread::sleep, time::Duration};

use bevy_ecs::entity::Entity;
use glam::DVec3;
use laurus_input::Player;
use laurus_net::Conditions;
use laurus_physics::{Body, Doing, Solid, Walker, Walking};
use laurus_platform::{Event, Key as Pressed, Position, Press};
use laurus_scene::{Id, Known, Place, Registry, Scene, Standing, View, Written};
use laurus_script::{Faults, Script, Scripts};

use super::{
    Scratch, hosted, joins, leaves,
    middle::{FAIR, FOUL, Middle, with_an_outage},
    seeds::{over_seeds, seed},
};
use crate::{
    game::{Bound, Game, Seat},
    minds::{Intent, Mind},
    mods::{ModsPlayed, Named, PlayedMod},
    net::{
        Net, Shared, WithOthers,
        greeting::{Greeting, Unlike},
    },
    person::Person,
    regions::{Regions, Wish, with_the_regions},
    scenario::Scenario,
    sketches::Sketches,
};

pub const A_FRAME: Duration = Duration::from_nanos(16_666_667);
const MOST_FRAMES: usize = 600;

pub fn id(text: &str) -> Id {
    Id::new(text).expect("an id")
}

pub fn at(at: [f64; 3]) -> Place {
    Place {
        at,
        ..Place::default()
    }
}

pub fn floor() -> (Id, Written) {
    (
        id("floor"),
        Written::default().with(&at([0.0, -0.5, 0.0])).with(&Solid {
            size: [4000.0, 1.0, 4000.0],
            ..Solid::default()
        }),
    )
}

pub fn someone(number: u32, stands: [f64; 3]) -> [(Id, Written); 2] {
    [
        (
            id(&format!("someone-{number}")),
            Written::default()
                .with(&at(stands))
                .with(&Walker::default())
                .with(&Person {
                    is_played: number == 1,
                    player: number,
                    ..Person::default()
                }),
        ),
        (
            id(&format!("eyes-{number}")),
            Written {
                parent: Some(id(&format!("someone-{number}"))),
                ..Written::default()
            }
            .with(&at([0.0, 1.6, 0.0]))
            .with(&View::default()),
        ),
    ]
}

pub fn begun(entities: impl IntoIterator<Item = (Id, Written)>, script: &str) -> Game {
    let mut game = Game::default();
    let mut entities: Vec<(Id, Written)> = entities.into_iter().collect();

    if !script.is_empty() {
        game.world
            .resource_mut::<Scripts>()
            .read("game.rhai", script)
            .expect("a script");
        entities.push((
            id("game"),
            Written::default().with(&Script {
                file: "game.rhai".to_owned(),
                ..Script::default()
            }),
        ));
    }

    game.begin(&Scene {
        entities: entities.into_iter().collect(),
        ..Scene::default()
    })
    .expect("a scene");
    game
}

pub struct Played {
    pub host: Game,
    pub guest: Game,
    pub middle: Middle,
    pub a_frame: Duration,
}

impl Played {
    pub fn by(mut host: Game, mut guest: Game, network: Conditions) -> Self {
        let (port, expects) = hosted(&mut host);

        let middle = Middle::toward((port, expects));

        joins(&mut guest, (middle.port(), expects));
        guest
            .world
            .resource_mut::<Net>()
            .goes_over_by(network, seed());

        Self {
            host,
            guest,
            middle,
            a_frame: A_FRAME,
        }
    }

    pub fn at_frames_a_second(self, frames: u32) -> Self {
        Self {
            a_frame: Duration::from_secs(1) / frames,
            ..self
        }
    }

    pub fn frame(&mut self) {
        self.host.advance(self.a_frame);
        self.middle.passes(self.a_frame);
        self.guest.advance(self.a_frame);
        self.middle.passes_on();

        for game in [&mut self.host, &mut self.guest] {
            with_the_regions(&mut game.world, Regions::follow_with_no_picture);
        }

        for game in [&self.host, &self.guest] {
            let faults = &game.world.resource::<Faults>().0;

            assert!(faults.is_empty(), "{faults:?}");
        }
    }

    pub fn frames(&mut self, frames: usize) {
        for _ in 0..frames {
            self.frame();
        }
    }

    pub fn milliseconds(&mut self, milliseconds: u64) {
        let ends = self.middle.now() + Duration::from_millis(milliseconds);

        while self.middle.now() < ends {
            self.frame();
        }
    }

    pub fn goes_over(&mut self, network: Conditions) {
        self.guest
            .world
            .resource_mut::<Net>()
            .goes_over_by(network, seed());
    }

    pub fn meets_an_outage(
        &mut self,
        over: Conditions,
        lasts: Duration,
        meanwhile: impl FnOnce(&mut Self),
    ) {
        let begins = self.middle.now() + self.a_frame + lasts * 2;

        self.goes_over(with_an_outage(over, lasts * 2, lasts));

        while self.middle.now() + self.a_frame < begins {
            self.frame();
        }

        meanwhile(self);

        while self.middle.now() < begins + lasts {
            self.frame();
        }

        self.goes_over(over);
    }

    pub fn until(&mut self, holds: impl Fn(&Self) -> bool) -> bool {
        for _ in 0..MOST_FRAMES {
            if holds(self) {
                return true;
            }

            self.frame();
        }

        false
    }

    pub fn is_seated(&mut self) {
        let two = Player::numbered(2);

        assert!(self.until(|played| {
            let net = played.guest.world.resource::<Net>();

            net.plays_as() == two && net.is_told_the_world()
        }));

        self.milliseconds(500);
    }
}

pub fn entity(game: &Game, text: &str) -> Option<Entity> {
    game.world.resource::<Known>().entity(&id(text))
}

pub fn place(game: &Game, text: &str) -> DVec3 {
    let entity = entity(game, text).expect("known");

    DVec3::from(game.world.get::<Place>(entity).expect("placed").at)
}

pub fn shown(game: &Game, text: &str) -> DVec3 {
    let entity = entity(game, text).expect("known");

    game.world.get::<Standing>(entity).expect("it stands").at
}

pub fn presses(game: &mut Game, key: Pressed, press: Press) {
    game.world
        .resource_mut::<Bound>()
        .0
        .hear(&Event::Key { key, press });
}

fn two_on_a_floor(network: Conditions) -> Played {
    let entities = || {
        [floor()]
            .into_iter()
            .chain(someone(1, [0.0; 3]))
            .chain(someone(2, [3.0, 0.0, 0.0]))
    };

    Played::by(begun(entities(), ""), begun(entities(), ""), network)
}

#[test]
fn who_joined_goes_the_frame_they_press_and_ends_where_the_host_has_them() {
    let mut played = two_on_a_floor(FOUL);

    played.is_seated();

    let eyes = entity(&played.guest, "eyes-2");
    let from = place(&played.guest, "someone-2");

    assert_eq!(played.guest.world.resource::<Seat>().watches, eyes);
    assert!(
        (from - place(&played.host, "someone-2")).length() < 1e-6,
        "{from} {}",
        place(&played.host, "someone-2")
    );

    presses(&mut played.guest, Pressed::KeyW, Press::Pressed);
    played.frames(2);

    assert!(place(&played.guest, "someone-2").z < from.z - 1e-3);
    assert_eq!(place(&played.host, "someone-2"), from);

    let mut furthest = 0.0_f64;
    let mut was = shown(&played.guest, "someone-2");

    for frame in 0..240 {
        match frame {
            40 => presses(&mut played.guest, Pressed::KeyD, Press::Pressed),
            90 => presses(&mut played.guest, Pressed::Space, Press::Pressed),
            95 => presses(&mut played.guest, Pressed::Space, Press::Released),
            140 => presses(&mut played.guest, Pressed::KeyW, Press::Released),
            200 => presses(&mut played.guest, Pressed::KeyD, Press::Released),
            _ => {}
        }

        if (20..80).contains(&frame) {
            played
                .guest
                .world
                .resource_mut::<Bound>()
                .0
                .hear(&Event::PointerPushed {
                    by: Position { x: 6.0, y: -1.0 },
                });
        }

        played.frame();

        let is = shown(&played.guest, "someone-2");

        furthest = furthest.max(((is - was) * DVec3::new(1.0, 0.0, 1.0)).length());
        was = is;
    }

    let a_step = 1.5 / 60.0;

    assert!(furthest < a_step * 1.6, "{furthest}");

    played.frames(90);

    let [here, there] = [&played.guest, &played.host].map(|game| place(game, "someone-2"));

    assert!((here - there).length() < 2e-3, "{here} {there}");
    assert!((here - from).length() > 2.0);
    assert_eq!(
        place(&played.host, "someone-1"),
        place(&played.guest, "someone-1")
    );
}

fn two_nimble_beside_a_wall(network: Conditions, runs: u32) -> Played {
    let entities = || {
        let nimble = Walker {
            keeps: 1.8,
            slides: 1.4,
            runs_on_walls: 1.2,
            leaps_late: 0.12,
            leaps_early: 0.15,
            ..Walker::default()
        };
        let wall = (
            id("wall"),
            Written::default()
                .with(&at([3.9, 3.0, -20.0]))
                .with(&Solid {
                    size: [1.0, 6.0, 60.0],
                    ..Solid::default()
                }),
        );
        let [(who, one), eyes] = someone(runs, [3.0, 0.0, 0.0]);
        let person = one.part::<Person>().expect("a person");

        let runner = one.with(&nimble).with(&Person {
            pace: 6.5,
            leap: 1.25,
            ..person
        });

        [floor(), wall, (who, runner), eyes]
            .into_iter()
            .chain(someone(3 - runs, [0.0; 3]))
    };

    Played::by(begun(entities(), ""), begun(entities(), ""), network)
}

#[test]
fn who_joined_is_told_which_side_a_wall_is_on_that_another_runs_along() {
    let mut played = two_nimble_beside_a_wall(FOUL, 1);
    let mut walls = Vec::new();

    played.is_seated();

    for frame in 0..160 {
        match frame {
            0 => presses(&mut played.host, Pressed::KeyW, Press::Pressed),
            60 => presses(&mut played.host, Pressed::Space, Press::Pressed),
            65 => presses(&mut played.host, Pressed::Space, Press::Released),
            _ => {}
        }

        played.frame();

        let runner = entity(&played.guest, "someone-1").expect("known");
        let walking = played
            .guest
            .world
            .get::<Walking>(runner)
            .expect("they walk");

        if walking.does() == Doing::RunningOnAWall {
            walls.push(walking.wall().expect("a wall"));
        }
    }

    assert!(walls.len() > 10, "{}", walls.len());
    assert!(walls.iter().all(|wall| wall.distance(DVec3::NEG_X) < 0.05));
}

#[test]
fn who_joined_slides_and_runs_along_a_wall_and_ends_where_the_host_has_them() {
    let mut played = two_nimble_beside_a_wall(FOUL, 2);

    played.is_seated();

    let does = |game: &Game| {
        let someone = entity(game, "someone-2").expect("known");

        game.world
            .get::<Walking>(someone)
            .expect("they walk")
            .does()
    };
    let mut seen = [Vec::new(), Vec::new()];

    for frame in 0..260 {
        match frame {
            0 => presses(&mut played.guest, Pressed::KeyW, Press::Pressed),
            50 => presses(&mut played.guest, Pressed::KeyC, Press::Pressed),
            90 => presses(&mut played.guest, Pressed::KeyC, Press::Released),
            130 => presses(&mut played.guest, Pressed::Space, Press::Pressed),
            135 => presses(&mut played.guest, Pressed::Space, Press::Released),
            230 => presses(&mut played.guest, Pressed::KeyW, Press::Released),
            _ => {}
        }

        played.frame();

        for (seen, game) in seen.iter_mut().zip([&played.guest, &played.host]) {
            seen.push(does(game));
        }
    }

    for (seen, who) in seen.iter().zip(["who joined", "the host"]) {
        assert!(seen.contains(&Doing::Sliding), "{who} saw no slide");
        assert!(seen.contains(&Doing::RunningOnAWall), "{who} saw no run");
    }

    played.frames(90);

    let [here, there] = [&played.guest, &played.host].map(|game| place(game, "someone-2"));

    assert!((here - there).length() < 2e-3, "{here} {there}");
}

fn furthest_in_a_frame(played: &mut Played, id: &str, frames: usize) -> f64 {
    let mut was = shown(&played.guest, id);
    let mut furthest = 0.0_f64;

    for _ in 0..frames {
        played.frame();

        let is = shown(&played.guest, id);

        furthest = furthest.max(((is - was) * DVec3::new(1.0, 0.0, 1.0)).length());
        was = is;
    }

    furthest
}

fn is_shoved(game: &mut Game, text: &str, by: DVec3) {
    let entity = entity(game, text).expect("known");
    let mut place = game.world.get_mut::<Place>(entity).expect("placed");

    place.at = (DVec3::from(place.at) + by).to_array();
}

#[test]
fn a_small_error_is_put_right_without_a_jump_and_a_large_one_at_once() {
    let mut played = two_on_a_floor(FOUL);

    played.is_seated();
    presses(&mut played.guest, Pressed::KeyW, Press::Pressed);
    played.frames(60);
    is_shoved(&mut played.host, "someone-2", DVec3::X * 0.6);

    let small = furthest_in_a_frame(&mut played, "someone-2", 90);
    let [here, there] = [&played.guest, &played.host].map(|game| place(game, "someone-2").x);

    assert!(small < 0.16, "{small}");
    assert!((here - there).abs() < 2e-3, "{here} {there}");

    is_shoved(&mut played.host, "someone-2", DVec3::X * 30.0);

    let large = furthest_in_a_frame(&mut played, "someone-2", 90);
    let [here, there] = [&played.guest, &played.host].map(|game| place(game, "someone-2").x);

    assert!(large > 29.0, "{large}");
    assert!((here - there).abs() < 2e-3, "{here} {there}");
}

#[test]
fn what_others_move_goes_evenly_between_the_moments_it_is_told_a_little_in_the_past() {
    let mut played = two_on_a_floor(FOUL);

    played.is_seated();
    presses(&mut played.host, Pressed::KeyW, Press::Pressed);
    played.frames(90);

    let mut was = shown(&played.guest, "someone-1");
    let mut steps = Vec::new();

    for _ in 0..180 {
        played.frame();

        let is = shown(&played.guest, "someone-1");

        steps.push(is.distance(was));
        was = is;
    }

    let mean = steps.iter().sum::<f64>() / steps.len() as f64;
    let behind = shown(&played.host, "someone-1").distance(was) / (mean * 60.0);
    let uneven = steps
        .iter()
        .filter(|step| (**step - mean).abs() > mean * 0.25)
        .count();

    assert!(mean > 0.02, "{mean}");
    assert!(uneven * 20 < steps.len(), "{uneven} of {}", steps.len());
    assert!((0.13..0.25).contains(&behind), "{behind}");

    presses(&mut played.host, Pressed::KeyW, Press::Released);
    played.frames(90);

    let [here, there] = [&played.guest, &played.host].map(|game| place(game, "someone-1"));

    assert!((here - there).length() < 1e-3, "{here} {there}");
}

#[test]
fn a_person_another_player_walks_as_is_never_who_plays_alone() {
    let [mut second, eyes] = someone(2, [0.0; 3]);

    second.1.put(&Person {
        is_played: true,
        player: 2,
        ..Person::default()
    });

    let mut game = begun([floor(), second, eyes], "");

    game.advance(A_FRAME);

    assert_eq!(game.world.resource::<Seat>().watches, None);
}

const CARTS: &str = r#"
let score = 0;

fn begins() {
    asks_for_players(4);
    asks("push", "KeyJ");
}

fn leads(player, seconds) {
    let cart = find("cart-" + player);

    if cart == () { return; }
    if held("push", player) { cart.place.at.x += 3.0 * seconds; }
    if pressed("push", player) { cart.place.at.y += 1; }
}
"#;

fn carts(network: Conditions) -> Played {
    let entities = || {
        [
            (id("cart-1"), Written::default().with(&at([0.0; 3]))),
            (id("cart-2"), Written::default().with(&at([0.0, 0.0, 5.0]))),
        ]
    };

    Played::by(begun(entities(), CARTS), begun(entities(), CARTS), network)
}

#[test]
fn what_a_script_leads_by_who_plays_moves_for_them_at_once_and_ends_where_the_host_has_it() {
    over_seeds(16, is_led_at_once_and_put_right);
}

fn is_led_at_once_and_put_right() {
    let mut played = carts(FOUL);

    played.is_seated();

    presses(&mut played.guest, Pressed::KeyJ, Press::Pressed);
    presses(&mut played.host, Pressed::KeyJ, Press::Pressed);
    played.frames(2);

    assert!(place(&played.guest, "cart-2").x > 0.01);
    assert_eq!(place(&played.guest, "cart-2").y, 1.0);
    assert_eq!(place(&played.host, "cart-2").x, 0.0);
    assert!(place(&played.host, "cart-1").x > 0.01);
    assert_eq!(place(&played.guest, "cart-1").x, 0.0);

    let furthest = furthest_in_a_frame(&mut played, "cart-2", 60);

    assert!(furthest < 3.0 / 60.0 * 1.6, "{furthest}");

    presses(&mut played.guest, Pressed::KeyJ, Press::Released);
    presses(&mut played.host, Pressed::KeyJ, Press::Released);
    played.frames(200);

    for cart in ["cart-1", "cart-2"] {
        let [here, there] = [&played.guest, &played.host].map(|game| place(game, cart));

        assert!(there.x > 2.0);
        assert!((here - there).length() < 2e-3, "{cart} {here} {there}");
        assert_eq!(there.y, 1.0);
    }
}

#[test]
fn a_host_replayed_from_its_tape_ends_where_it_did_with_who_joined_walking() {
    let entities = || {
        [floor()]
            .into_iter()
            .chain(someone(1, [0.0; 3]))
            .chain(someone(2, [3.0, 0.0, 0.0]))
    };
    let mut played = two_on_a_floor(FOUL);

    played.host.record();
    played.is_seated();
    presses(&mut played.guest, Pressed::KeyW, Press::Pressed);
    played.frames(50);
    presses(&mut played.guest, Pressed::KeyD, Press::Pressed);
    played.frames(50);

    let mut again = begun(entities(), "");

    for taped in played.host.recorded() {
        again.replay(&taped);
    }

    let stood = place(&played.host, "someone-2");

    assert!((stood - DVec3::X * 3.0).length() > 1.0);
    assert_eq!(place(&again, "someone-2"), stood);
}

#[test]
fn a_mind_of_a_host_notices_who_joined_as_it_does_who_plays_there() {
    let lookout = [
        (
            id("lookout"),
            Written::default()
                .with(&at([10.0, 0.0, 0.0]))
                .with(&Walker::default())
                .with(&Mind {
                    view: 360.0,
                    sight: 40.0,
                    ..Mind::default()
                }),
        ),
        (
            id("lookout-waits"),
            Written {
                parent: Some(id("lookout")),
                ..Written::default()
            }
            .with(&Intent {
                name: "waits".to_owned(),
                begins: true,
                ..Intent::default()
            }),
        ),
    ];
    let entities = || {
        [floor()]
            .into_iter()
            .chain(someone(1, [0.0; 3]))
            .chain(someone(2, [3.0, 0.0, 0.0]))
            .chain(lookout.clone())
    };
    let has = |played: &Played| {
        let lookout = entity(&played.host, "lookout").expect("known");

        played
            .host
            .world
            .get::<Mind>(lookout)
            .expect("a mind")
            .has
            .clone()
    };
    let mut played = Played::by(begun(entities(), ""), begun(entities(), ""), FAIR);

    played.frames(5);

    assert_eq!(has(&played), "");

    played.is_seated();
    presses(&mut played.guest, Pressed::KeyW, Press::Pressed);
    played.frames(5);

    assert_eq!(has(&played), "someone-2");
}

#[test]
fn who_joined_is_told_of_what_they_near_and_keeps_nothing_that_is_gone_on_the_host() {
    let entities = || {
        [floor()]
            .into_iter()
            .chain(someone(1, [0.0; 3]))
            .chain(someone(2, [3.0, 0.0, 0.0]))
            .chain([
                (id("house"), Written::default().with(&at([900.0, 0.0, 0.0]))),
                (
                    id("crate"),
                    Written::default()
                        .with(&at([900.0, 0.5, 0.0]))
                        .with(&Solid::default())
                        .with(&Body::default()),
                ),
                (
                    id("coin"),
                    Written::default()
                        .with(&at([900.0, 0.5, 5.0]))
                        .with(&Shared { within: 30.0 }),
                ),
            ])
    };
    let strange = (id("strange"), Written::default().with(&at([1.0; 3])));

    let mut played = Played::by(
        begun(entities(), ""),
        begun(entities().chain([strange]), ""),
        FOUL,
    );

    played.is_seated();

    assert!(entity(&played.guest, "house").is_some());
    assert!(entity(&played.guest, "crate").is_none());
    assert!(entity(&played.guest, "coin").is_none());
    assert!(entity(&played.guest, "strange").is_none());

    is_shoved(&mut played.host, "someone-2", DVec3::X * 800.0);

    assert!(played.until(|played| entity(&played.guest, "crate").is_some()));
    assert!(entity(&played.guest, "coin").is_none());

    is_shoved(&mut played.host, "someone-2", DVec3::X * 85.0);

    assert!(played.until(|played| entity(&played.guest, "coin").is_some()));

    let coin = entity(&played.host, "coin").expect("a coin");

    played.host.world.despawn(coin);

    assert!(played.until(|played| entity(&played.guest, "coin").is_none()));
    assert!(entity(&played.guest, "crate").is_some());

    is_shoved(&mut played.host, "someone-2", DVec3::X * -885.0);

    assert!(played.until(|played| entity(&played.guest, "crate").is_none()));
    assert!(entity(&played.guest, "house").is_some());
    assert!(entity(&played.host, "crate").is_some());
}

#[test]
fn one_whose_game_has_other_parts_is_refused_and_told_nothing_and_both_know_why() {
    let mut host = begun([floor()], "");
    let mut guest = begun([(id("own"), Written::default().with(&at([1.0; 3])))], "");

    host.world.insert_resource(Registry::default());

    let greeting = Greeting::of_the_game_in(&guest.world);

    assert_ne!(greeting, Greeting::of_the_game_in(&host.world));

    let at = hosted(&mut host);

    joins(&mut guest, at);

    let mut played = Played {
        middle: Middle::toward(at),
        host,
        guest,
        a_frame: A_FRAME,
    };
    let is_refused = |game: &Game| {
        matches!(
            game.world.resource::<Net>().is_unlike(),
            Some(Unlike::Parts)
        )
    };

    assert!(played.until(|played| is_refused(&played.guest)));

    played.frames(60);

    assert!(is_refused(&played.host));
    assert!(!played.guest.world.resource::<Net>().is_joined());
    assert!(played.host.world.resource::<Net>().peers().is_empty());
    assert!(entity(&played.guest, "own").is_some());
    assert!(entity(&played.guest, "floor").is_none());
}

#[test]
fn when_the_host_is_gone_the_world_of_who_joined_goes_on_by_itself_and_they_walk_in_it() {
    let entities = || {
        [floor()]
            .into_iter()
            .chain(someone(1, [0.0; 3]))
            .chain(someone(2, [3.0, 0.0, 0.0]))
            .chain([(
                id("crate"),
                Written::default()
                    .with(&at([0.0, 60.0, -10.0]))
                    .with(&Solid::default())
                    .with(&Body::default()),
            )])
    };
    let mut played = Played::by(begun(entities(), ""), begun(entities(), ""), FAIR);

    played.is_seated();

    let mut guest = played.guest;

    leaves(&mut played.host);
    guest.advance(A_FRAME);

    for _ in 0..30 {
        played.middle.passes(A_FRAME);
        guest.advance(A_FRAME);
    }

    assert!(!guest.world.resource::<Net>().is_joined());

    let from = ["crate", "someone-2"].map(|text| place(&guest, text));

    presses(&mut guest, Pressed::KeyW, Press::Pressed);

    for _ in 0..30 {
        guest.advance(A_FRAME);
    }

    let to = ["crate", "someone-2"].map(|text| place(&guest, text));

    assert!(to[0].y < from[0].y - 1.0, "{from:?} {to:?}");
    assert!(to[1].z < from[1].z - 0.3, "{from:?} {to:?}");
}

const A_VILLAGE_FAR_OFF: &str = r#"
laurus = "scene"
version = 1

[entities.floor]
place.at = [0.0, -0.5, 0.0]
solid.size = [4000.0, 1.0, 4000.0]

[entities.someone-1]
place = {}
walker = {}
person.is_played = true

[entities.eyes-1]
parent = "someone-1"
place.at = [0.0, 1.6, 0.0]
view = {}

[entities.someone-2]
place.at = [3.0, 0.0, 0.0]
walker = {}
person.player = 2

[entities.eyes-2]
parent = "someone-2"
place.at = [0.0, 1.6, 0.0]
view = {}

[entities.village]
from = "village.toml"
place.at = [900.0, 0.0, 0.0]
region.reach = 50.0
"#;
const A_VILLAGE: &str = r#"
laurus = "scene"
version = 1

[entities.mill]
place.at = [1.0, 0.0, 0.0]
"#;

#[test]
fn a_region_comes_on_the_host_as_who_joined_nears_it_and_is_told_to_them() {
    let scratch = Scratch::new("regions");
    let scene = scratch.0.join("scene.toml");

    fs::write(&scene, A_VILLAGE_FAR_OFF).expect("a scene");
    fs::write(scratch.0.join("village.toml"), A_VILLAGE).expect("a village");

    let [host, guest] = [(); 2].map(|()| {
        Scenario::open(&scene, &scratch.folders(), Game::default())
            .expect("a scene")
            .game
    });

    let mut played = Played::by(host, guest, FAIR);
    let has_the_mill = |played: &Played| {
        [&played.host, &played.guest].map(|game| entity(game, "village/mill").is_some())
    };

    played.is_seated();

    assert_eq!(has_the_mill(&played), [false; 2]);

    is_shoved(&mut played.host, "someone-2", DVec3::X * 870.0);

    let comes = (0..500).any(|_| {
        sleep(Duration::from_millis(2));
        played.frame();
        has_the_mill(&played) == [true; 2]
    });

    assert!(comes);
    assert_eq!(place(&played.guest, "village/mill"), DVec3::X);

    is_shoved(&mut played.host, "someone-2", DVec3::X * -870.0);

    assert!(played.until(|played| has_the_mill(played) == [false; 2]));
    assert!(entity(&played.guest, "village").is_some());
}

#[test]
fn over_every_kind_of_network_the_game_goes_on_and_what_who_joined_plays_moves_at_once() {
    for (kind, conditions) in Conditions::KINDS {
        let mut played = two_on_a_floor(conditions);

        played.is_seated();
        presses(&mut played.guest, Pressed::KeyW, Press::Pressed);

        let from = place(&played.guest, "someone-2");

        played.frames(2);

        assert!(
            place(&played.guest, "someone-2").z < from.z - 1e-3,
            "{kind}"
        );

        played.frames(120);
        presses(&mut played.guest, Pressed::KeyW, Press::Released);
        played.frames(120);

        let [here, there] = [&played.guest, &played.host].map(|game| place(game, "someone-2"));
        let measured = played
            .guest
            .world
            .resource::<Net>()
            .says_how_the_network_is();

        assert!((here - there).length() < 2e-3, "{kind}: {here} {there}");
        assert!((here - from).length() > 1.0, "{kind}: {here} {from}");
        assert!(measured.ends_with("% lost"), "{kind}: {measured}");
    }
}

#[test]
fn how_the_network_is_stands_among_what_is_watched_only_where_sketches_are_shown() {
    let watched = |game: &Game| -> Vec<String> {
        game.world
            .resource::<Sketches>()
            .watched()
            .map(|(name, says)| format!("{name}: {says}"))
            .collect()
    };
    let mut played = two_on_a_floor(Conditions::POOR);

    played.host.shows_sketches(true);
    played.is_seated();

    let told = watched(&played.host);

    assert!(watched(&played.guest).is_empty());
    assert_eq!(told.len(), 1);
    assert!(told[0].starts_with("network: player 2: "), "{told:?}");
}

#[test]
fn a_region_that_waits_for_a_script_comes_for_who_joined_once_the_host_brings_it() {
    let scratch = Scratch::new("summoned");
    let scene = scratch.0.join("scene.toml");

    fs::write(
        &scene,
        A_VILLAGE_FAR_OFF.replace(
            "region.reach = 50.0",
            "region.reach = 50.0\nregion.comes = \"asked\"",
        ),
    )
    .expect("a scene");
    fs::write(scratch.0.join("village.toml"), A_VILLAGE).expect("a village");

    let [host, guest] = [(); 2].map(|()| {
        Scenario::open(&scene, &scratch.folders(), Game::default())
            .expect("a scene")
            .game
    });

    let mut played = Played::by(host, guest, FAIR);

    let has_the_mill = |played: &Played| {
        [&played.host, &played.guest].map(|game| entity(game, "village/mill").is_some())
    };

    played.is_seated();
    is_shoved(&mut played.host, "someone-2", DVec3::X * 870.0);
    played.frames(60);

    assert_eq!(has_the_mill(&played), [false; 2]);

    with_the_regions(&mut played.host.world, |regions, _| {
        regions.is_asked(id("village"), Some(Wish::Brought));
    });

    let comes = (0..500).any(|_| {
        sleep(Duration::from_millis(2));
        played.frame();
        has_the_mill(&played) == [true; 2]
    });

    assert!(comes);
}

fn plays_with(game: &mut Game, mods: &[(&str, u8)]) {
    let mods = mods
        .iter()
        .map(|(release, digest)| PlayedMod {
            named: Named::said("Camp", release).expect("a name"),
            digest: Some([*digest; 32]),
            ..PlayedMod::default()
        })
        .collect();

    game.world.insert_resource(ModsPlayed::of(mods, Vec::new()));
}

fn begun_with(mods: [&[(&str, u8)]; 2]) -> Played {
    let mut host = begun([floor()], "");
    let mut guest = begun([], "");

    for (game, mods) in [&mut host, &mut guest].into_iter().zip(mods) {
        plays_with(game, mods);
    }

    let at = hosted(&mut host);

    joins(&mut guest, at);

    Played {
        middle: Middle::toward(at),
        host,
        guest,
        a_frame: A_FRAME,
    }
}

#[test]
fn one_with_other_mods_is_refused_and_both_are_told_which() {
    for (hosts, joins) in [
        (&[("1.0", 1)][..], &[("1.1", 2)][..]),
        (&[("1.0", 1)], &[("1.0", 2)]),
        (&[("1.0", 1)], &[]),
    ] {
        let mut played = begun_with([hosts, joins]);
        let differ = |game: &Game| {
            let differ = game
                .world
                .get_resource::<WithOthers>()
                .map(|with| with.mods_that_differ().to_vec());

            differ.unwrap_or_default()
        };

        assert!(played.until(|played| {
            [&played.host, &played.guest]
                .into_iter()
                .all(|game| !differ(game).is_empty())
        }));

        let (host, guest) = (differ(&played.host), differ(&played.guest));

        assert_eq!(host.len(), 1);
        assert_eq!(host[0].name, "Camp");
        assert_eq!(guest[0].name, "Camp");
        assert_eq!(host[0].ours, guest[0].theirs);
        assert_eq!(host[0].theirs, guest[0].ours);
        assert!(!played.guest.world.resource::<Net>().is_told_the_world());
    }
}

#[test]
fn two_with_the_same_mods_play_together() {
    let mut played = begun_with([&[("1.0", 1)], &[("1.0", 1)]]);

    assert!(played.until(|played| {
        let net = played.guest.world.resource::<Net>();

        net.is_told_the_world() && net.is_unlike().is_none()
    }));
}

#[test]
fn a_line_cut_on_purpose_is_told_nothing_until_it_comes_back() {
    let mut played = two_on_a_floor(Conditions::NONE);

    played.is_seated();
    played
        .guest
        .world
        .resource_mut::<Net>()
        .goes_dead(Duration::from_secs(2));

    let floor = entity(&played.host, "floor").expect("a floor");

    played
        .host
        .world
        .entity_mut(floor)
        .insert(at([0.0, -0.5, 8.0]));
    played.frames(60);

    assert_eq!(place(&played.guest, "floor").z, 0.0);
    assert!(played.until(|played| place(&played.guest, "floor").z == 8.0));
}
