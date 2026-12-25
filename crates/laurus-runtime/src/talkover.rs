pub(crate) mod indicator;
pub(crate) mod talking;
#[cfg(test)]
mod tests;

use std::{
    collections::{BTreeMap, BTreeSet},
    mem,
    time::Duration,
};

use bevy_ecs::{query::With, resource::Resource, world::World};
use laurus_audio::Packed;
use laurus_input::{Context, Player, Reads};
use laurus_platform::Key;
use laurus_scene::{self as scene, Kind, Standing, Whole};
use laurus_script::{Call, Gives, Refusal, Refuses, Said, Takes, Verb};

use crate::{net::leading::person_of, players::player_in, sound::ears::place_of_the_ears};

pub const TALKING: &str = "talking";
pub const SPEAKS: &str = "speak";

const EVERYONE: &str = "everyone";
const ONE_SIDE: &str = "side";
const NOBODY: &str = "nobody";
const SPEAKS_FOR_AFTER_A_FRAME: Duration = Duration::from_millis(400);
const PASSED_ON_WITHIN_TIMES_THE_REACH: f64 = 1.1;
const LONGEST_SIDE: usize = 64;
const MOST_FRAMES_WAITING: usize = 512;

scene::part! {
    "talkover" => HeardByOthers says "How those who play together over the network hear each other speak. It belongs to the whole scene; without it everyone hears everyone, evenly." {
        heard_by: String = EVERYONE.to_owned(), Kind::OneOf(&[EVERYONE, ONE_SIDE, NOBODY]), "Who hears one who speaks: everyone, those of their side, which a script names with voice_side, or nobody.";
        in_the_world: bool = false, Kind::Flag, "Whether a voice comes from the head of whom its speaker plays, with all a place does to a sound. Otherwise, and where they play nobody, it is heard evenly.";
        within: f32 = 30.0, Kind::number(1.0, 1e4, "m"), "How near one must be to hear a voice that comes from the world, in metres.";
    }
}

#[derive(Debug, Default, Resource)]
pub struct Talkover {
    pub(crate) is_on: bool,
    pub(crate) is_listening: bool,
    pub(crate) said: Vec<Packed>,
    pub(crate) heard: Vec<(Player, Packed)>,
    speaking: BTreeMap<Player, Duration>,
    muted: BTreeSet<Player>,
    sides: BTreeMap<Player, String>,
}

pub fn while_one_talks() -> Context {
    Context::default().with(SPEAKS, Reads::button([Key::KeyN]))
}

pub(crate) fn how_voices_are_heard(world: &mut World) -> HeardByOthers {
    world
        .query_filtered::<&HeardByOthers, With<Whole>>()
        .iter(world)
        .next()
        .cloned()
        .unwrap_or_default()
}

impl Talkover {
    pub(crate) fn speaks(&mut self, player: Player, frames: &[Packed]) {
        if let Some(last) = frames.last() {
            if last.ends {
                self.speaking.remove(&player);
            } else {
                self.speaking.insert(player, SPEAKS_FOR_AFTER_A_FRAME);
            }
        }
    }

    pub(crate) fn is_heard_here(&mut self, player: Player, frames: Vec<Packed>) {
        if self.is_listening && self.heard.len() + frames.len() <= MOST_FRAMES_WAITING {
            self.heard
                .extend(frames.into_iter().map(|frame| (player, frame)));
        }
    }

    pub(crate) fn passes(&mut self, passed: Duration) {
        self.speaking.retain(|_, left| {
            *left = left.saturating_sub(passed);

            !left.is_zero()
        });
    }

    pub(crate) fn takes_what_was_said(&mut self) -> Vec<Packed> {
        mem::take(&mut self.said)
    }

    pub(crate) fn keeps_the_hushed_and_the_sides_of(&mut self, before: &Self) {
        self.muted.clone_from(&before.muted);
        self.sides.clone_from(&before.sides);
    }

    pub(crate) fn has_left(&mut self, player: Player) {
        self.speaking.remove(&player);
        self.muted.remove(&player);
        self.sides.remove(&player);
    }

    pub(crate) fn is_alone(&mut self) {
        self.said.clear();
        self.heard.clear();
        self.speaking.clear();
    }

    fn side_of(&self, player: Option<Player>) -> Option<&str> {
        self.sides.get(&player?).map(String::as_str)
    }

    fn is_let_through(&self, how: &HeardByOthers, to: Option<Player>, of: Player) -> bool {
        !self.muted.contains(&of)
            && match how.heard_by.as_str() {
                NOBODY => false,
                ONE_SIDE => self.side_of(to) == self.side_of(Some(of)),
                _ => true,
            }
    }
}

pub(crate) fn hears(
    world: &mut World,
    how: &HeardByOthers,
    to: Option<Player>,
    of: Player,
) -> bool {
    if to == Some(of) || !world.resource::<Talkover>().is_let_through(how, to, of) {
        return false;
    }

    if !how.in_the_world {
        return true;
    }

    let at_the_person = |world: &mut World, player: Option<Player>| {
        let person = person_of(world, player?)?;

        world.get::<Standing>(person).map(|standing| standing.at)
    };
    let ears = place_of_the_ears(world, to).or_else(|| at_the_person(world, to));
    let head = at_the_person(world, Some(of));

    let Some((ears, head)) = ears.zip(head) else {
        return true;
    };

    ears.distance(head) <= f64::from(how.within) * PASSED_ON_WITHIN_TIMES_THE_REACH
}

fn side_in(call: &Call<'_>) -> Result<Option<String>, Refusal> {
    if *call.said(1) == Said::Nothing {
        return Ok(None);
    }

    let side = call.text(1)?;

    if side.len() > LONGEST_SIDE {
        return Err(Refusal::TooMany {
            what: "bytes in the name of a side",
            most: LONGEST_SIDE,
        });
    }

    Ok(Some(side.to_owned()))
}

pub const VERBS: &[Verb] = &[
    Verb {
        name: "who_speaks",
        takes: &[],
        gives: Gives::List(&Gives::Count),
        refuses: &[],
        says: "The numbers of the players who speak to the others over the network right now, as far as they are heard here; the host knows of all. What they say is told to no script.",
        example: "for player in who_speaks() {\n    print(`player ${player} speaks`);\n}",
        does: |world, _| {
            let speaking = &world.resource::<Talkover>().speaking;

            Ok(Said::List(
                speaking
                    .keys()
                    .map(|player| Said::Count(player.number().into()))
                    .collect(),
            ))
        },
    },
    Verb {
        name: "microphone_is_on",
        takes: &[],
        gives: Gives::Flag,
        refuses: &[],
        says: "Whether the person at this screen has turned their microphone on for this game, so others may hear them. Only they can, in the engine's settings.",
        example: "if !microphone_is_on() {\n    print(\"others hear you once you turn your microphone on in the settings\");\n}",
        does: |world, _| Ok(Said::Flag(world.resource::<Talkover>().is_on)),
    },
    Verb {
        name: "mute_voice",
        takes: &[("player", Takes::Number), ("muted", Takes::Flag)],
        gives: Gives::Nothing,
        refuses: &[Refuses::NoSuchPlayer],
        says: "Keeps the voice of a player from everyone, or lets it be heard again. The host's word alone counts, and it holds until they leave.",
        example: "if hosts() {\n    mute_voice(2, true);\n}",
        does: |world, call| {
            let player = player_in(call, 0)?;
            let is_muted = call.flag(1)?;
            let muted = &mut world.resource_mut::<Talkover>().muted;

            if is_muted {
                muted.insert(player);
            } else {
                muted.remove(&player);
            }

            Ok(Said::Nothing)
        },
    },
    Verb {
        name: "voice_side",
        takes: &[("player", Takes::Number), ("side", Takes::Anything)],
        gives: Gives::Nothing,
        refuses: &[Refuses::NoSuchPlayer, Refuses::TooMany],
        says: "Names the side a player is on, or takes it from them with (); where the scene's talkover part lets voices be heard by a side, only those of the same one hear each other. The host's word alone counts, and it holds until they leave.",
        example: "if hosts() {\n    voice_side(2, \"red\");\n}",
        does: |world, call| {
            let player = player_in(call, 0)?;
            let side = side_in(call)?;
            let sides = &mut world.resource_mut::<Talkover>().sides;

            match side {
                Some(side) => sides.insert(player, side),
                None => sides.remove(&player),
            };

            Ok(Said::Nothing)
        },
    },
];
