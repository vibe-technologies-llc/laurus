use std::{collections::BTreeMap, sync::Arc};

use bevy_ecs::{entity::Entity, resource::Resource, world::World};
use laurus_scene::{Clock, Id};
use laurus_script::{Call, Refusal, Said, Takes, Verb};

use crate::{error::Result, game::Game, saves::Saves};

const MOST_BYTES_KEPT: usize = 1 << 20;
const MOST_WISHED: usize = 16;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wish {
    GoTo { scene: String },
    StartOver,
    Leave,
    FillTheScreen { fills: bool },
    Save { slot: Id, by: Entity },
    Load { slot: Id, by: Entity },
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

        Ok(game)
    }
}

const SLOT: &[(&str, Takes)] = &[("name", Takes::Text)];

pub const VERBS: &[Verb] = &[
    Verb {
        name: "save",
        takes: SLOT,
        does: |world, call| {
            let (slot, by) = (slot(call)?, call.me);

            Ok(wished(world, Wish::Save { slot, by }))
        },
    },
    Verb {
        name: "load",
        takes: SLOT,
        does: |world, call| {
            let (slot, by) = (slot(call)?, call.me);

            Ok(wished(world, Wish::Load { slot, by }))
        },
    },
    Verb {
        name: "saves",
        takes: &[],
        does: |world, _| Ok(saves(world)),
    },
    Verb {
        name: "remove_save",
        takes: SLOT,
        does: |world, call| {
            let saves = world.resource::<Saves>();

            Ok(Said::Flag(saves.forget(&slot(call)?)))
        },
    },
    Verb {
        name: "pause",
        takes: &[],
        does: |world, _| Ok(paused(world, true)),
    },
    Verb {
        name: "go_on",
        takes: &[],
        does: |world, _| Ok(paused(world, false)),
    },
    Verb {
        name: "is_paused",
        takes: &[],
        does: |world, _| Ok(Said::Flag(world.resource::<Clock>().is_paused)),
    },
    Verb {
        name: "go_to",
        takes: &[("scene", Takes::Text)],
        does: |world, call| {
            let scene = call.text(0)?.to_owned();

            Ok(wished(world, Wish::GoTo { scene }))
        },
    },
    Verb {
        name: "start_over",
        takes: &[],
        does: |world, _| Ok(wished(world, Wish::StartOver)),
    },
    Verb {
        name: "leave",
        takes: &[],
        does: |world, _| Ok(wished(world, Wish::Leave)),
    },
    Verb {
        name: "fill_the_screen",
        takes: &[("fills", Takes::Flag)],
        does: |world, call| {
            let fills = call.flag(0)?;

            Ok(wished(world, Wish::FillTheScreen { fills }))
        },
    },
    Verb {
        name: "fills_the_screen",
        takes: &[],
        does: |world, _| Ok(Said::Flag(world.resource::<FillsTheScreen>().0)),
    },
    Verb {
        name: "keep",
        takes: &[("name", Takes::Text), ("what", Takes::Anything)],
        does: keep,
    },
    Verb {
        name: "kept",
        takes: &[("name", Takes::Text)],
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

fn saves(world: &World) -> Said {
    let saves = world.resource::<Saves>();

    let all = saves.all().into_iter().map(|(name, ago)| {
        let picture = saves.picture_of(&name).map_or(Said::Nothing, Said::Text);

        Said::Table(
            [
                ("name".to_owned(), Said::Text(name)),
                ("seconds_ago".to_owned(), Said::Number(ago.as_secs_f64())),
                ("picture".to_owned(), picture),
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

fn wished(world: &mut World, wish: Wish) -> Said {
    let wished = &mut world.resource_mut::<Wished>().0;

    if wished.len() < MOST_WISHED {
        wished.push(wish);
    }

    Said::Nothing
}

fn keep(world: &mut World, call: &Call<'_>) -> Refused<Said> {
    let (name, what) = (call.text(0)?, call.said(1));
    let kept = &mut world.resource_mut::<Kept>().0;

    if *what == Said::Nothing {
        kept.remove(name);

        return Ok(Said::Nothing);
    }

    let weighs = |name: &str, said: &Said| {
        said.weight_without_entities()
            .map(|weight| weight + name.len())
            .ok_or(Refusal::OfItsSceneAlone)
    };
    let mut weight = weighs(name, what)?;

    for (other, said) in kept.iter().filter(|(other, _)| *other != name) {
        weight += weighs(other, said)?;
    }

    if weight > MOST_BYTES_KEPT {
        return Err(Refusal::TooMany {
            what: "bytes are kept from scene to scene",
            most: MOST_BYTES_KEPT,
        });
    }

    kept.insert(name.to_owned(), what.clone());

    Ok(Said::Nothing)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use laurus_scene::{Clock, Scene};
    use laurus_script::{Faults, Said, Script, Scripts};

    use super::{Kept, Wish, Wished};
    use crate::game::Game;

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
