use std::{collections::BTreeMap, sync::Arc};

use bevy_ecs::{entity::Entity, resource::Resource, world::World};
use laurus_scene::{Clock, Id};
use laurus_script::{Call, Gives, Refusal, Refuses, Said, Takes, Verb};

use crate::{
    error::Result,
    game::Game,
    net::{Opens, Whom},
    saves::{Saves, time_played},
};

const MOST_BYTES_KEPT: usize = 1 << 20;
const MOST_WISHED: usize = 16;
const MOST_BYTES_SAID_WITH_A_SAVE: usize = 4 << 10;

#[derive(Clone, Debug, PartialEq)]
pub enum Wish {
    GoTo {
        scene: String,
    },
    MakeReady {
        scene: String,
    },
    LetSceneGo,
    StartOver,
    Leave,
    FillTheScreen {
        fills: bool,
    },
    OpenSettings,
    Save {
        slot: Id,
        by: Entity,
        says: Option<BTreeMap<String, Said>>,
    },
    Load {
        slot: Id,
        by: Entity,
    },
    LoadAllTheSame {
        slot: Id,
        by: Entity,
    },
    BeginAnew,
    Host(Opens),
    Join(Whom),
    GoOnAlone,
}

#[derive(Debug, Default, Resource)]
pub struct Wished(pub Vec<Wish>);

#[derive(Clone, Copy, Debug, Default, Resource)]
pub struct FillsTheScreen(pub bool);

#[derive(Clone, Debug, Default, PartialEq, Resource)]
pub struct Kept(pub BTreeMap<String, Said>);

#[derive(Clone)]
pub struct Makes(Arc<dyn Fn() -> Result<Game> + Send + Sync>);

impl<F: Fn() -> Result<Game> + Send + Sync + 'static> From<F> for Makes {
    fn from(makes: F) -> Self {
        Self(Arc::new(makes))
    }
}

impl Makes {
    pub fn another(&self) -> Result<Game> {
        (self.0)()
    }

    pub fn another_after(&self, before: &Game) -> Result<Game> {
        let mut game = self.another()?;

        game.has_the_players_of(before);
        game.has_the_record_of(before);
        game.has_the_network_of(before);
        game.shows_sketches(before.are_sketches_shown());

        Ok(game)
    }
}

const SLOT: &[(&str, Takes)] = &[("name", Takes::Text)];
const SLOT_AND_SAYS: &[(&str, Takes)] = &[("name", Takes::Text), ("says", Takes::Table)];
const SAVES: Gives = Gives::List(&Gives::Table(&[
    ("name", Gives::Text),
    ("seconds_ago", Gives::Number),
    ("picture", Gives::OrNothing(&Gives::Text)),
    ("scene", Gives::OrNothing(&Gives::Text)),
    ("played", Gives::OrNothing(&Gives::Number)),
    ("says", Gives::Anything),
]));

pub const VERBS: &[Verb] = &[
    Verb {
        name: "save",
        takes: SLOT,
        gives: Gives::Nothing,
        refuses: &[Refuses::NotAnId],
        says: "Saves the game under the name, an id, once the frame is done.",
        example: "save(\"before-the-gate\");",
        does: |world, call| {
            let (slot, by) = (slot(call)?, call.me);
            let says = None;

            Ok(wished(world, Wish::Save { slot, by, says }))
        },
    },
    Verb {
        name: "save",
        takes: SLOT_AND_SAYS,
        gives: Gives::Nothing,
        refuses: &[Refuses::NotAnId, Refuses::OfItsSceneAlone, Refuses::TooMany],
        says: "Saves the game and says of it a small table, which saves() gives back; no entity is said.",
        example: "save(\"before-the-gate\", #{ chapter: 2 });",
        does: |world, call| {
            let (slot, by) = (slot(call)?, call.me);
            let says = Some(said_with_a_save(call)?);

            Ok(wished(world, Wish::Save { slot, by, says }))
        },
    },
    Verb {
        name: "load",
        takes: SLOT,
        gives: Gives::Nothing,
        refuses: &[Refuses::NotAnId],
        says: "Loads the game saved under the name once the frame is done, the scene opened anew as it was saved.",
        example: "load(\"before-the-gate\");",
        does: |world, call| {
            let (slot, by) = (slot(call)?, call.me);

            Ok(wished(world, Wish::Load { slot, by }))
        },
    },
    Verb {
        name: "saves",
        takes: &[],
        gives: SAVES,
        refuses: &[],
        says: "Every game saved: its name, how many seconds ago it was saved, its picture, the scene it stands in, how many seconds it was played and what was said with it, each () where not known.",
        example: "for saved in saves() {\n    print(`${saved.name}, ${saved.seconds_ago} seconds ago`);\n}",
        does: |world, _| Ok(saves(world)),
    },
    Verb {
        name: "remove_save",
        takes: SLOT,
        gives: Gives::Flag,
        refuses: &[Refuses::NotAnId],
        says: "Removes the game saved under the name, and says whether there was one.",
        example: "remove_save(\"before-the-gate\");",
        does: |world, call| {
            let saves = world.resource::<Saves>();

            Ok(Said::Flag(saves.forget(&slot(call)?)))
        },
    },
    Verb {
        name: "pause",
        takes: &[],
        gives: Gives::Nothing,
        refuses: &[],
        says: "Stops the game's clock until go_on; scripts are still called.",
        example: "pause();",
        does: |world, _| Ok(paused(world, true)),
    },
    Verb {
        name: "go_on",
        takes: &[],
        gives: Gives::Nothing,
        refuses: &[],
        says: "Starts the game's clock again.",
        example: "if is_paused() {\n    go_on();\n}",
        does: |world, _| Ok(paused(world, false)),
    },
    Verb {
        name: "is_paused",
        takes: &[],
        gives: Gives::Flag,
        refuses: &[],
        says: "Whether the game's clock stands still.",
        example: "let stands_still = is_paused();",
        does: |world, _| Ok(Said::Flag(world.resource::<Clock>().is_paused)),
    },
    Verb {
        name: "seconds_played",
        takes: &[],
        gives: Gives::Number,
        refuses: &[],
        says: "How many seconds the game has been played through every scene and save it went through, its pauses left out.",
        example: "let hours = seconds_played() / 3600.0;",
        does: |world, _| Ok(Said::Number(time_played(world).as_secs_f64())),
    },
    Verb {
        name: "go_to",
        takes: &[("scene", Takes::Text)],
        gives: Gives::Nothing,
        refuses: &[],
        says: "Opens another scene, by its file or its name, once the frame is done.",
        example: "go_to(\"cellar.toml\");",
        does: |world, call| {
            let scene = call.text(0)?.to_owned();

            Ok(wished(world, Wish::GoTo { scene }))
        },
    },
    Verb {
        name: "start_over",
        takes: &[],
        gives: Gives::Nothing,
        refuses: &[],
        says: "Opens this scene again as it began, once the frame is done.",
        example: "start_over();",
        does: |world, _| Ok(wished(world, Wish::StartOver)),
    },
    Verb {
        name: "leave",
        takes: &[],
        gives: Gives::Nothing,
        refuses: &[],
        says: "Ends the game once the frame is done.",
        example: "leave();",
        does: |world, _| Ok(wished(world, Wish::Leave)),
    },
    Verb {
        name: "open_settings",
        takes: &[],
        gives: Gives::Nothing,
        refuses: &[],
        says: "Opens the engine's settings over the game once the frame is done, as F10 does, so that a menu can offer them to a pointer alone.",
        example: "open_settings();",
        does: |world, _| Ok(wished(world, Wish::OpenSettings)),
    },
    Verb {
        name: "fill_the_screen",
        takes: &[("fills", Takes::Flag)],
        gives: Gives::Nothing,
        refuses: &[],
        says: "Fills the screen with the window, or with false gives the screen back.",
        example: "fill_the_screen(!fills_the_screen());",
        does: |world, call| {
            let fills = call.flag(0)?;

            Ok(wished(world, Wish::FillTheScreen { fills }))
        },
    },
    Verb {
        name: "fills_the_screen",
        takes: &[],
        gives: Gives::Flag,
        refuses: &[],
        says: "Whether the window fills the screen.",
        example: "if fills_the_screen() {\n    print(\"the window fills the screen\");\n}",
        does: |world, _| Ok(Said::Flag(world.resource::<FillsTheScreen>().0)),
    },
    Verb {
        name: "keep",
        takes: &[("name", Takes::Text), ("what", Takes::Anything)],
        gives: Gives::Nothing,
        refuses: &[Refuses::OfItsSceneAlone, Refuses::TooMany],
        says: "Keeps something under a name from scene to scene and in a saved game, or with () forgets it; no entity is kept.",
        example: "keep(\"crowns\", 3);",
        does: keep,
    },
    Verb {
        name: "kept",
        takes: &[("name", Takes::Text)],
        gives: Gives::Anything,
        refuses: &[],
        says: "What is kept under the name, or ().",
        example: "if kept(\"crowns\") == () {\n    keep(\"crowns\", 0);\n}",
        does: |world, call| {
            let kept = &world.resource::<Kept>().0;

            Ok(kept.get(call.text(0)?).cloned().unwrap_or_default())
        },
    },
];

type Refused<T> = std::result::Result<T, Refusal>;

fn slot(call: &Call<'_>) -> Refused<Id> {
    let text = call.text(0)?;

    Id::new(text)
        .filter(|id| !id.is_inside())
        .ok_or_else(|| Refusal::NotAnId {
            text: text.to_owned(),
        })
}

fn said_with_a_save(call: &Call<'_>) -> Refused<BTreeMap<String, Said>> {
    let says = call.table(1)?;

    if weighed("", call.said(1))? > MOST_BYTES_SAID_WITH_A_SAVE {
        return Err(Refusal::TooMany {
            what: "bytes are said with a save",
            most: MOST_BYTES_SAID_WITH_A_SAVE,
        });
    }

    Ok(says.clone())
}

fn saves(world: &World) -> Said {
    let saves = world.resource::<Saves>();

    let all = saves.all().into_iter().map(|(name, ago)| {
        let picture = saves.picture_of(&name).map_or(Said::Nothing, Said::Text);

        let head = Id::new(&name)
            .map(|slot| saves.head_of(&slot))
            .unwrap_or_default();
        let scene = head.scene.map_or(Said::Nothing, Said::Text);
        let played = head
            .played
            .map_or(Said::Nothing, |played| Said::Number(played.as_secs_f64()));
        let says = head.says.map_or(Said::Nothing, Said::Table);

        Said::Table(
            [
                ("name".to_owned(), Said::Text(name)),
                ("seconds_ago".to_owned(), Said::Number(ago.as_secs_f64())),
                ("picture".to_owned(), picture),
                ("scene".to_owned(), scene),
                ("played".to_owned(), played),
                ("says".to_owned(), says),
            ]
            .into(),
        )
    });

    Said::List(all.collect())
}

fn paused(world: &mut World, is_paused: bool) -> Said {
    world.resource_mut::<Clock>().is_paused = is_paused;

    Said::Nothing
}

pub(crate) fn is_wished(world: &mut World, wish: Wish) -> bool {
    let wished = &mut world.resource_mut::<Wished>().0;
    let has_room = wished.len() < MOST_WISHED;

    if has_room {
        wished.push(wish);
    }

    has_room
}

fn wished(world: &mut World, wish: Wish) -> Said {
    is_wished(world, wish);

    Said::Nothing
}

pub(crate) fn weighed(name: &str, said: &Said) -> Refused<usize> {
    said.weight_without_entities()
        .map(|weight| weight + name.len())
        .ok_or(Refusal::OfItsSceneAlone)
}

fn keep(world: &mut World, call: &Call<'_>) -> Refused<Said> {
    keeps(world, call.text(0)?, call.said(1).clone())?;

    Ok(Said::Nothing)
}

pub fn keeps(world: &mut World, name: &str, what: Said) -> Refused<()> {
    let kept = &mut world.resource_mut::<Kept>().0;

    if what == Said::Nothing {
        kept.remove(name);

        return Ok(());
    }

    let mut weight = weighed(name, &what)?;

    for (other, said) in kept.iter().filter(|(other, _)| *other != name) {
        weight += weighed(other, said)?;
    }

    if weight > MOST_BYTES_KEPT {
        return Err(Refusal::TooMany {
            what: "bytes are kept from scene to scene",
            most: MOST_BYTES_KEPT,
        });
    }

    kept.insert(name.to_owned(), what);

    Ok(())
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use laurus_scene::{Clock, Scene};
    use laurus_script::{Faults, Said, Script, Scripts};

    use super::{Kept, Wish, Wished};
    use crate::game::{Game, Goes};

    const A_TENTH: Duration = Duration::from_millis(100);

    fn played(script: &str, frames: usize) -> Game {
        let mut game = Game::default();

        game.world
            .resource_mut::<Scripts>()
            .read("a.rhai", script)
            .expect("a script");
        game.world.spawn(Script {
            file: "a.rhai".to_owned(),
            ..Script::default()
        });
        game.begin(&Scene::default()).expect("it begins");

        for _ in 0..frames {
            game.advance(A_TENTH);
        }

        let faults = &game.world.resource::<Faults>().0;

        assert!(faults.is_empty(), "{faults:?}");

        game
    }

    #[test]
    fn a_game_that_is_paused_stands_still_and_hears_that_it_goes_on() {
        let mut game = played(
            r#"
            let frames = 0;

            fn each_frame(seconds) {
                frames += 1;

                if frames == 4 { pause(); }
                if is_paused() && frames > 10 { go_on(); }
            }
            "#,
            8,
        );

        let stood_still = game.world.resource::<Clock>().since_the_start;

        assert_eq!(stood_still, 3 * A_TENTH);

        for _ in 0..8 {
            game.advance(A_TENTH);
        }

        assert!(game.world.resource::<Clock>().since_the_start > stood_still);
    }

    #[test]
    fn a_game_led_on_by_one_step_counts_one_step_and_one_frame_and_is_not_paused() {
        let mut game = played(
            r#"
            let steps = 0;
            let frames = 0;

            fn each_step(seconds) {
                steps += 1;
                keep("steps", steps);
            }

            fn each_frame(seconds) {
                frames += 1;
                keep("frames", frames);
            }
            "#,
            3,
        );
        let counted = |game: &Game, name: &str| match game.world.resource::<Kept>().0.get(name) {
            Some(Said::Count(count)) => *count,
            other => panic!("{name} is {other:?}"),
        };

        let [steps, frames] = ["steps", "frames"].map(|name| counted(&game, name));

        game.goes(Goes::ByOneStep);

        assert_eq!(counted(&game, "steps"), steps + 1);
        assert_eq!(counted(&game, "frames"), frames + 1);
        assert!(!game.world.resource::<Clock>().is_paused);
    }

    #[test]
    fn what_is_kept_is_found_again_and_an_entity_is_not_to_be_kept() {
        let game = played(
            r#"
            fn begins() {
                keep("crowns", 3);
                keep("seen", ["gate", #{ at: vec(1, 2, 3) }]);
                keep("gone", 1);
                keep("gone", ());

                try { keep("me", [me]); } catch { keep("refused", true); }

                if kept("crowns") == 3 && kept("gone") == () { go_to("next.toml"); }
            }
            "#,
            1,
        );

        let kept = &game.world.resource::<Kept>().0;

        assert_eq!(
            kept.keys().collect::<Vec<_>>(),
            ["crowns", "refused", "seen"]
        );
        assert_eq!(kept["crowns"], Said::Count(3));
        assert_eq!(
            game.world.resource::<Wished>().0,
            [Wish::GoTo {
                scene: "next.toml".to_owned()
            }]
        );
    }
}
