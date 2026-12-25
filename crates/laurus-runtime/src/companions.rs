use std::{collections::BTreeMap, iter, mem};

use bevy_ecs::{entity::Entity, resource::Resource, world::World};
use glam::{DVec3, Vec3};
use laurus_input::Player;
use laurus_physics::{Driving, Walker, Walking};

use crate::{
    driving::vehicle_driven_by,
    game::{Asked, Bound},
    net::{
        Net,
        leading::{Led, person_of},
    },
    person::Person,
    regions::where_it_truly_is,
    verbs::player,
};

#[derive(Debug, Resource)]
pub struct Companions {
    named: Player,
    people: BTreeMap<Player, Entity>,
}

impl Default for Companions {
    fn default() -> Self {
        Self {
            named: Player::FIRST,
            people: BTreeMap::new(),
        }
    }
}

impl Companions {
    pub fn people(&self) -> impl Iterator<Item = (Player, Entity)> {
        self.people
            .iter()
            .map(|(player, person)| (*player, *person))
    }
}

pub fn last_who_is_someone(world: &mut World) -> Player {
    let mut people = world.query::<&Person>();

    people
        .iter(world)
        .filter_map(|person| Player::numbered(u8::try_from(person.player).ok()?))
        .max()
        .unwrap_or(Player::FIRST)
}

fn is_played_elsewhere(world: &World) -> bool {
    world.resource::<Led>().own.is_some() || world.get_resource::<Net>().is_some_and(Net::joins)
}

pub fn whoever_is_someone_may_play(world: &mut World) {
    let last = last_who_is_someone(world);

    if last <= world.resource::<Companions>().named || is_played_elsewhere(world) {
        return;
    }

    world.resource_mut::<Companions>().named = last;

    let controls = &mut world.resource_mut::<Bound>().0;

    if controls.most_players() < last {
        controls.ask_for_players(last);
    }
}

fn who_plays_beside_the_first(world: &mut World) -> BTreeMap<Player, Entity> {
    if is_played_elsewhere(world) {
        return BTreeMap::new();
    }

    let watched = player(world);
    let led = &world.resource::<Led>().steps;
    let here: Vec<Player> = world
        .resource::<Asked>()
        .0
        .players()
        .into_iter()
        .filter(|player| *player != Player::FIRST && led.iter().all(|(afar, _)| afar != player))
        .collect();

    here.into_iter()
        .filter_map(|player| Some((player, person_of(world, player)?)))
        .filter(|(_, person)| Some(*person) != watched)
        .collect()
}

fn is_let_go(world: &mut World, person: Entity) {
    let driven = vehicle_driven_by(world, person);

    if let Some(mut driving) = driven.and_then(|vehicle| world.get_mut::<Driving>(vehicle)) {
        driving.lets_go();
    }

    if let Some(mut walking) = world.get_mut::<Walking>(person) {
        walking.wanted = Vec3::ZERO;
    }

    if let Some(mut walker) = world.get_mut::<Walker>(person)
        && walker.crouches
    {
        walker.crouches = false;
    }
}

pub fn others_take_who_is_theirs(world: &mut World) {
    whoever_is_someone_may_play(world);

    let people = who_plays_beside_the_first(world);
    let before = mem::replace(
        &mut world.resource_mut::<Companions>().people,
        people.clone(),
    );

    for person in before.into_values() {
        if people.values().all(|played| *played != person) && world.get_entity(person).is_ok() {
            is_let_go(world, person);
        }
    }
}

pub fn who_is_played_here(world: &World) -> Vec<(Player, Entity)> {
    let first = player(world).map(|person| (Player::FIRST, person));

    iter::empty()
        .chain(first)
        .chain(world.resource::<Companions>().people())
        .collect()
}

pub fn where_companions_are(world: &World) -> impl Iterator<Item = DVec3> + '_ {
    world
        .resource::<Companions>()
        .people()
        .filter(|(_, person)| world.get_entity(*person).is_ok())
        .map(|(_, person)| where_it_truly_is(world, person))
}

pub fn everyone_who_plays(world: &World) -> Vec<Entity> {
    let here = who_is_played_here(world)
        .into_iter()
        .map(|(_, person)| person);
    let mut everyone = Vec::new();

    for person in here.chain(world.resource::<Led>().who_stand_afar()) {
        if world.get_entity(person).is_ok() && !everyone.contains(&person) {
            everyone.push(person);
        }
    }

    everyone
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use laurus_input::Player;
    use laurus_physics::{Solid, Walker};
    use laurus_platform::{Event, Key, Lean, PadButton, PadId, Press, Side};
    use laurus_scene::{Id, Known, Place, Scene, View, Written};
    use laurus_script::{Faults, Script, Scripts};

    use crate::{
        game::{Bound, Game, Seat},
        person::Person,
    };

    const ONLY: PadId = PadId(1);
    const A_FRAME: Duration = Duration::from_nanos(1_000_000_000 / 60 + 1);

    fn id(id: &str) -> Id {
        Id::new(id).expect("an id")
    }

    fn at(at: [f64; 3]) -> Place {
        Place {
            at,
            ..Place::default()
        }
    }

    fn someone(across: f64, player: u32) -> Written {
        Written::default()
            .with(&at([across, 0.0, 0.0]))
            .with(&Walker::default())
            .with(&Person {
                player,
                is_played: player == 1,
                ..Person::default()
            })
    }

    fn eyes_of(someone: &str, bearing: f32) -> Written {
        Written {
            parent: Some(id(someone)),
            ..Written::default()
        }
        .with(&Place {
            bearing,
            ..at([0.0, 1.6, 0.0])
        })
        .with(&View::default())
    }

    fn with_two(begins: &str, second_has_eyes: bool) -> Game {
        let mut game = Game::default();
        let floor = Written::default().with(&at([0.0, -0.5, 0.0])).with(&Solid {
            size: [50.0, 1.0, 50.0],
            ..Solid::default()
        });
        let says = Written::default().with(&Script {
            file: "a.rhai".to_owned(),
            ..Script::default()
        });
        let second_eyes = second_has_eyes.then(|| (id("second-eyes"), eyes_of("second", 90.0)));

        game.world
            .resource_mut::<Scripts>()
            .read("a.rhai", &format!("fn begins() {{ {begins} }}"))
            .expect("a script");
        game.begin(&Scene {
            entities: [
                (id("floor"), floor),
                (id("says"), says),
                (id("first"), someone(-5.0, 1)),
                (id("first-eyes"), eyes_of("first", 0.0)),
                (id("second"), someone(5.0, 2)),
            ]
            .into_iter()
            .chain(second_eyes)
            .collect(),
            ..Scene::default()
        })
        .expect("a scene");

        goes_on(&mut game, 1);
        game
    }

    fn hears(game: &mut Game, event: &Event) {
        game.world.resource_mut::<Bound>().0.hear(event);
    }

    fn goes_on(game: &mut Game, frames: u32) {
        for _ in 0..frames {
            game.advance(A_FRAME);
        }

        let faults = &game.world.resource::<Faults>().0;

        assert!(faults.is_empty(), "{faults:?}");
    }

    fn leans(game: &mut Game, side: Side, right: f32, up: f32) {
        hears(
            game,
            &Event::PadStick {
                pad: ONLY,
                side,
                to: Lean { right, up },
            },
        );
    }

    fn taps_the_only_pad(game: &mut Game) {
        for press in [Press::Pressed, Press::Released] {
            hears(
                game,
                &Event::PadButton {
                    pad: ONLY,
                    button: PadButton::Back,
                    press,
                },
            );
            goes_on(game, 1);
        }
    }

    fn holds(game: &mut Game, key: Key) {
        hears(
            game,
            &Event::Key {
                key,
                press: Press::Pressed,
            },
        );
    }

    fn place(game: &Game, of: &str) -> Place {
        let entity = game.world.resource::<Known>().entity(&id(of)).expect("it");

        game.world.get::<Place>(entity).expect("a place").clone()
    }

    #[test]
    fn the_first_keeps_the_keyboard_while_the_only_pad_leads_the_second() {
        let mut game = with_two("first_keeps_to_the_keyboard(true);", true);

        taps_the_only_pad(&mut game);
        holds(&mut game, Key::KeyW);
        leans(&mut game, Side::Left, 0.0, 1.0);
        goes_on(&mut game, 60);

        let [first, second] = ["first", "second"].map(|who| place(&game, who).at);

        assert!((-1.7..-1.2).contains(&first[2]), "{first:?}");
        assert!((first[0] + 5.0).abs() < 1e-3, "{first:?}");
        assert!((6.2..6.7).contains(&second[0]), "{second:?}");
        assert!(second[2].abs() < 1e-3, "{second:?}");
    }

    #[test]
    fn another_turns_the_eyes_of_their_own_person_and_nobody_elses() {
        let mut game = with_two("first_keeps_to_the_keyboard(true);", true);

        taps_the_only_pad(&mut game);
        leans(&mut game, Side::Right, 1.0, 0.0);
        goes_on(&mut game, 20);

        assert!(place(&game, "second-eyes").bearing > 95.0);
        assert_eq!(place(&game, "first-eyes").bearing, 0.0);
    }

    #[test]
    fn someone_without_eyes_of_their_own_walks_as_the_picture_looks() {
        let mut game = with_two("first_keeps_to_the_keyboard(true);", false);

        taps_the_only_pad(&mut game);
        leans(&mut game, Side::Left, 0.0, 1.0);
        goes_on(&mut game, 60);

        let second = place(&game, "second").at;

        assert!((-1.7..-1.2).contains(&second[2]), "{second:?}");
    }

    #[test]
    fn a_scene_with_someone_for_a_second_player_lets_two_play_and_a_script_has_the_last_word() {
        let most = |begins: &str| {
            let game = with_two(begins, true);

            game.world.resource::<Bound>().0.most_players().number()
        };

        assert_eq!(most(""), 2);
        assert_eq!(most("asks_for_players(4);"), 4);
        assert_eq!(most("asks_for_players(1);"), 1);
    }

    #[test]
    fn who_leaves_lets_their_person_stand_where_they_were() {
        let mut game = with_two("first_keeps_to_the_keyboard(true);", true);
        let second = Player::numbered(2).expect("a player");

        taps_the_only_pad(&mut game);
        leans(&mut game, Side::Left, 0.0, 1.0);
        goes_on(&mut game, 30);
        game.world.resource_mut::<Bound>().0.send_away(second);
        goes_on(&mut game, 30);

        let stood = place(&game, "second").at;

        goes_on(&mut game, 30);

        assert!(stood[0] > 5.3, "{stood:?}");
        assert!((place(&game, "second").at[0] - stood[0]).abs() < 0.01);
    }

    #[test]
    fn a_second_player_walks_while_the_first_flies() {
        let mut game = with_two("first_keeps_to_the_keyboard(true);", true);

        taps_the_only_pad(&mut game);
        *game.world.resource_mut::<Seat>() = Seat::default();
        holds(&mut game, Key::KeyW);
        leans(&mut game, Side::Left, 0.0, 1.0);
        goes_on(&mut game, 60);

        assert!(place(&game, "first").at[2].abs() < 1e-3);
        assert!(place(&game, "second").at[0] > 6.0);
    }
}
