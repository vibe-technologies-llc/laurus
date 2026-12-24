use std::{collections::BTreeMap, mem};

use bevy_ecs::{resource::Resource, world::World};
use laurus_input::Player;
use laurus_script::{Call, Gives, Hook, Refusal, Refuses, Said, Takes, Verb, scripts_answer};

use crate::game::{Asked, Bound};

pub const PLAYER: (&str, Takes) = ("player", Takes::Number);

#[derive(Debug, Default, Resource)]
pub struct WhoPlayed(BTreeMap<Player, u64>);

pub const VERBS: &[Verb] = &[
    Verb {
        name: "asks_for_players",
        takes: &[("most", Takes::Number)],
        gives: Gives::Nothing,
        refuses: &[Refuses::NoSuchPlayer],
        says: "Lets so many play, from 1 to 8: the first at the keyboard or a pad, each other who joins with a pad of their own.",
        example: "asks_for_players(2);",
        does: |world, call| {
            let most = player_in(call, 0)?;

            world.resource_mut::<Bound>().0.ask_for_players(most);

            Ok(Said::Nothing)
        },
    },
    Verb {
        name: "first_keeps_to_the_keyboard",
        takes: &[("keeps", Takes::Flag)],
        gives: Gives::Nothing,
        refuses: &[],
        says: "Whether the first player keeps to the keyboard and the mouse, so that every pad, the only one too, is for who joins; what the person says in the settings stands over it.",
        example: "asks_for_players(2);\nfirst_keeps_to_the_keyboard(true);",
        does: |world, call| {
            let keeps = call.flag(0)?;

            world
                .resource_mut::<Bound>()
                .0
                .first_keeps_to_the_keyboard(keeps);

            Ok(Said::Nothing)
        },
    },
    Verb {
        name: "players",
        takes: &[],
        gives: Gives::List(&Gives::Count),
        refuses: &[],
        says: "The numbers of who plays, the first always among them; who joins or is sent away shows from the next frame.",
        example: "for player in players() {\n    print(`player ${player} plays`);\n}",
        does: |world, _| {
            let players = world.resource::<Asked>().0.players();

            Ok(Said::List(players.into_iter().map(said).collect()))
        },
    },
    Verb {
        name: "has_lost_a_pad",
        takes: &[PLAYER],
        gives: Gives::Flag,
        refuses: &[Refuses::NoSuchPlayer],
        says: "Whether the player's pad was unplugged, until they have one again.",
        example: "if has_lost_a_pad(2) {\n    pause();\n}",
        does: |world, call| {
            let player = player_in(call, 0)?;

            Ok(Said::Flag(
                world.resource::<Asked>().0.has_lost_a_pad(player),
            ))
        },
    },
    Verb {
        name: "send_away",
        takes: &[PLAYER],
        gives: Gives::Nothing,
        refuses: &[Refuses::NoSuchPlayer],
        says: "Lets the player go.",
        example: "send_away(2);",
        does: |world, call| {
            let player = player_in(call, 0)?;

            world.resource_mut::<Bound>().0.send_away(player);

            Ok(Said::Nothing)
        },
    },
];

fn said(player: Player) -> Said {
    Said::Count(player.number().into())
}

pub fn player_in(call: &Call<'_>, index: usize) -> Result<Player, Refusal> {
    let number = call.number(index)?;

    (number.fract() == 0.0)
        .then(|| Player::numbered(number as u8))
        .flatten()
        .ok_or_else(|| Refusal::NoSuchPlayer {
            most: Player::LAST.number(),
        })
}

pub fn players_come_and_go(world: &mut World) {
    let now = world.resource::<Asked>().0.stays();
    let before = mem::replace(&mut world.resource_mut::<WhoPlayed>().0, now.clone());

    let not_in = |one: &BTreeMap<Player, u64>, other: &BTreeMap<Player, u64>| -> Vec<Player> {
        one.iter()
            .filter(|(player, stay)| **player != Player::FIRST && other.get(player) != Some(stay))
            .map(|(player, _)| *player)
            .collect()
    };

    for player in not_in(&before, &now) {
        scripts_answer(world, Hook::Leaves, &[said(player)]);
    }

    for player in not_in(&now, &before) {
        scripts_answer(world, Hook::Joins, &[said(player)]);
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use bevy_ecs::system::{Query, Res};
    use laurus_input::{Player, Reads, Source};
    use laurus_platform::{Event, Key, Lean, PadButton, PadId, Press, Side};
    use laurus_scene::{Id, Known, Name, Place, Scene, Written};
    use laurus_script::{Faults, Script, Scripts};

    use crate::{
        error::Result,
        game::{Asked, Bound, Fixed, Game, Plugin, Taped},
        verbs::SCRIPTED,
    };

    const A: PadId = PadId(1);
    const B: PadId = PadId(2);
    const A_FRAME: Duration = Duration::from_millis(17);
    const DRIVES: &str = r#"
        let heard = "";

        fn begins() {
            asks_for_players(3);
            asks("go", "PadLeftStickLeft", "PadLeftStickRight", "PadLeftStickDown", "PadLeftStickUp");
            asks("hop", "PadSouth, KeyJ");
        }

        fn joins(player) { heard += "+" + player; }
        fn leaves(player) { heard += "-" + player; }

        fn each_step(seconds) {
            for player in players() {
                let cart = find("cart-" + player);

                cart.place.at.x += toward("go", player).x;
            }
        }

        fn each_frame(seconds) {
            let all = find("all");

            if pressed("hop") { all.place.at.y += 1; }

            for player in players() {
                let cart = find("cart-" + player);

                if pressed("hop", player) { cart.place.at.y += 1; }
                if has_lost_a_pad(player) { cart.place.at.z = 1; } else { cart.place.at.z = 0; }
                if held("hop", player) && along("go", player) < -0.9 { send_away(player); }
            }

            me.name = heard;
        }
    "#;

    fn id(id: &str) -> Id {
        Id::new(id).expect("an id")
    }

    fn played(script: &str) -> Game {
        let mut game = Game::default();
        let placed = || Written::default().with(&Place::default());

        game.world
            .resource_mut::<Scripts>()
            .read("a.rhai", script)
            .expect("a script");
        game.begin(&Scene {
            entities: ["cart-1", "cart-2", "cart-3", "all"]
                .map(|name| (id(name), placed()))
                .into_iter()
                .chain([(
                    id("drives"),
                    Written::default().with(&Script {
                        file: "a.rhai".to_owned(),
                        ..Script::default()
                    }),
                )])
                .collect(),
            ..Scene::default()
        })
        .expect("a scene");

        game
    }

    fn hears(game: &mut Game, event: &Event) {
        game.world.resource_mut::<Bound>().0.hear(event);
    }

    fn goes_on(game: &mut Game) {
        game.advance(A_FRAME);

        let faults = &game.world.resource::<Faults>().0;

        assert!(faults.is_empty(), "{faults:?}");
    }

    fn press(game: &mut Game, pad: PadId, press: Press) {
        hears(
            game,
            &Event::PadButton {
                pad,
                button: PadButton::South,
                press,
            },
        );
        goes_on(game);
    }

    fn taps(game: &mut Game, pad: PadId) {
        press(game, pad, Press::Pressed);
        press(game, pad, Press::Released);
    }

    fn leans(game: &mut Game, pad: PadId, right: f32) {
        hears(
            game,
            &Event::PadStick {
                pad,
                side: Side::Left,
                to: Lean { right, up: 0.0 },
            },
        );
    }

    fn at(game: &Game, of: &str) -> [f64; 3] {
        let entity = game.world.resource::<Known>().entity(&id(of)).expect("it");

        game.world.get::<Place>(entity).expect("a place").at
    }

    fn heard(game: &Game) -> String {
        let entity = game.world.resource::<Known>().entity(&id("drives"));

        entity
            .and_then(|entity| game.world.get::<Name>(entity))
            .map(|name| name.0.clone())
            .unwrap_or_default()
    }

    fn two_drive() -> (Game, Vec<Taped>) {
        let mut game = played(DRIVES);

        game.record();
        taps(&mut game, A);
        taps(&mut game, B);
        leans(&mut game, A, 1.0);
        leans(&mut game, B, -0.6);

        for _ in 0..30 {
            goes_on(&mut game);
        }

        taps(&mut game, B);

        let tape = game.recorded();

        (game, tape)
    }

    #[test]
    fn a_script_moves_two_things_with_two_pads_and_its_tape_plays_the_same() {
        let (game, tape) = two_drive();
        let mut again = played(DRIVES);

        for taped in &tape {
            again.replay(taped);
        }

        let [one, two, three, all] =
            ["cart-1", "cart-2", "cart-3", "all"].map(|cart| at(&game, cart));

        assert!(one[0] > 25.0, "{one:?}");
        assert!((-25.0..-10.0).contains(&two[0]), "{two:?}");
        assert_eq!([one[1], two[1], all[1]], [1.0, 1.0, 3.0]);
        assert_eq!(three, [0.0; 3]);
        assert_eq!(heard(&game), "+2");

        for cart in ["cart-1", "cart-2", "all"] {
            assert_eq!(at(&again, cart), at(&game, cart));
        }

        assert_eq!(heard(&again), "+2");
    }

    #[test]
    fn a_script_hears_who_joins_who_leaves_and_who_has_lost_their_pad() {
        let (mut game, _) = two_drive();

        hears(&mut game, &Event::PadGone { pad: B });
        goes_on(&mut game);

        let lost = at(&game, "cart-2");

        for _ in 0..5 {
            goes_on(&mut game);
        }

        let stayed = at(&game, "cart-2");

        hears(&mut game, &Event::PadCame { pad: B });
        goes_on(&mut game);

        assert_eq!(lost[2], 1.0);
        assert_eq!(stayed[0], lost[0]);
        assert_eq!(at(&game, "cart-2")[2], 0.0);
        assert_eq!(heard(&game), "+2");

        leans(&mut game, B, -1.0);
        press(&mut game, B, Press::Pressed);
        goes_on(&mut game);

        assert_eq!(heard(&game), "+2-2");

        press(&mut game, B, Press::Released);
        leans(&mut game, B, 0.0);
        taps(&mut game, B);

        assert_eq!(heard(&game), "+2-2+2");
    }

    #[test]
    fn who_plays_is_told_again_to_the_next_game_and_to_one_that_asks_for_nobody_never() {
        let (before, _) = two_drive();
        let mut next = played(DRIVES);
        let mut alone = played(&DRIVES.replace("asks_for_players(3);", ""));

        for game in [&mut next, &mut alone] {
            game.has_the_players_of(&before);
            goes_on(game);
            press(game, B, Press::Pressed);
        }

        assert_eq!(heard(&next), "+2");
        assert_eq!(at(&next, "cart-2")[1], 1.0);
        assert_eq!(heard(&alone), "");
        assert_eq!(at(&alone, "cart-1")[1], 1.0);
    }

    #[test]
    fn more_players_than_there_may_be_are_refused_and_so_is_one_that_is_no_number_of_one() {
        let game = played(
            r#"
            fn begins() {
                let all = find("all");
                let refused = 0;

                for most in [0, 9, 1000000000, -1, 2.5] {
                    try { asks_for_players(most); } catch { refused += 1; }
                    try { send_away(most); } catch { refused += 1; }
                    try { held("hop", most); } catch { refused += 1; }
                    try { rumble(1, 1, 1, most); } catch { refused += 1; }
                }

                all.place.at.x = refused;
            }
            "#,
        );

        assert_eq!(at(&game, "all")[0], 20.0);
        assert_eq!(
            game.world.resource::<Bound>().0.most_players(),
            Player::FIRST
        );
    }

    #[test]
    fn a_plugin_asks_for_several_and_reads_each_of_them() {
        struct Racing;

        fn races(asked: Res<'_, Asked>, mut carts: Query<'_, '_, (&Id, &mut Place)>) {
            for (id, mut place) in &mut carts {
                for player in asked.0.players() {
                    if id.as_str() == format!("cart-{}", player.number()) {
                        place.at[1] += f64::from(u8::from(asked.0.of(player).pressed("hoot")));
                    }
                }
            }
        }

        impl Plugin for Racing {
            fn plugged(&self, into: &mut Game) -> Result<()> {
                let controls = &mut into.world.resource_mut::<Bound>().0;

                controls.ask_for_players(Player::LAST);
                controls.also_asks(
                    SCRIPTED,
                    "hoot",
                    Reads::button([Source::from(Key::KeyJ), PadButton::South.into()]),
                );
                into.every_step(Fixed::Decide, races);

                Ok(())
            }
        }

        let mut game = Game::with(&[&Racing]).expect("a game");
        let entities = ["cart-1", "cart-2"]
            .map(|name| (id(name), Written::default().with(&Place::default())))
            .into();

        game.begin(&Scene {
            entities,
            ..Scene::default()
        })
        .expect("a scene");

        for pad in [A, B, B] {
            taps(&mut game, pad);
        }

        assert_eq!(at(&game, "cart-1")[1], 1.0);
        assert_eq!(at(&game, "cart-2")[1], 1.0);
    }
}
