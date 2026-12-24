use std::collections::BTreeMap;

use bevy_ecs::{resource::Resource, world::World};
use laurus_input::Player;
use laurus_platform::{Gamepads, PadId, PadLight};
use laurus_script::{Call, Gives, Refusal, Refuses, Said, Takes, Verb};
use toml::{Table, Value};

use crate::{
    game::Bound,
    net::leading::Led,
    players::{PLAYER, player_in},
};

const COLOUR: (&str, Takes) = ("colour", Takes::Vector);
const OF_EACH: [[f32; 3]; 8] = [
    [0.0, 0.05, 1.0],
    [1.0, 0.0, 0.0],
    [0.0, 1.0, 0.05],
    [1.0, 0.0, 0.4],
    [1.0, 0.5, 0.0],
    [0.0, 0.8, 0.8],
    [1.0, 0.2, 0.0],
    [0.7, 0.7, 0.7],
];

#[derive(Clone, Debug, Default, PartialEq, Eq, Resource)]
pub struct Lights(BTreeMap<Player, PadLight>);

#[derive(Debug, Default)]
pub struct Lighting {
    told: BTreeMap<PadId, PadLight>,
}

pub const VERBS: &[Verb] = &[
    Verb {
        name: "light_pad",
        takes: &[COLOUR],
        gives: Gives::Nothing,
        refuses: &[],
        says: "Lights the pads of everyone at this screen in a colour, whose red, green and blue go from 0 to 1, until they are lit otherwise; a pad with no coloured light stays as it is.",
        example: "light_pad(vec(1, 0.2, 0));",
        does: |world, call| {
            let light = light_in(call)?;

            world
                .resource_mut::<Lights>()
                .shine_as(Player::all(), light);

            Ok(Said::Nothing)
        },
    },
    Verb {
        name: "light_pad",
        takes: &[COLOUR, PLAYER],
        gives: Gives::Nothing,
        refuses: &[Refuses::NoSuchPlayer],
        says: "Lights the pad of that player alone.",
        example: "light_pad(vec(1, 0, 0), 2);",
        does: |world, call| {
            let light = light_in(call)?;
            let player = player_in(call, 1)?;

            world.resource_mut::<Lights>().shine_as([player], light);

            Ok(Said::Nothing)
        },
    },
    Verb {
        name: "light_pad_by_player",
        takes: &[],
        gives: Gives::Nothing,
        refuses: &[],
        says: "Lights every pad in the colour of who holds it again, as it is before a script says otherwise.",
        example: "light_pad_by_player();",
        does: |world, _| {
            world.resource_mut::<Lights>().0.clear();

            Ok(Said::Nothing)
        },
    },
    Verb {
        name: "light_pad_by_player",
        takes: &[PLAYER],
        gives: Gives::Nothing,
        refuses: &[Refuses::NoSuchPlayer],
        says: "Lights the pad of that player in their own colour again.",
        example: "light_pad_by_player(2);",
        does: |world, call| {
            let player = player_in(call, 0)?;

            world.resource_mut::<Lights>().0.remove(&player);

            Ok(Said::Nothing)
        },
    },
];

fn light_in(call: &Call<'_>) -> Result<PadLight, Refusal> {
    Ok(PadLight::of(call.vector(0)?.as_vec3().to_array()))
}

fn read_from(written: &Value) -> Option<PadLight> {
    let parts: Vec<u8> = written
        .as_array()?
        .iter()
        .map(|part| u8::try_from(part.as_integer()?).ok())
        .collect::<Option<_>>()?;

    let shares = <[u8; 3]>::try_from(parts).ok()?;

    Some(PadLight::of(
        shares.map(|part| f32::from(part) / f32::from(u8::MAX)),
    ))
}

impl Lights {
    fn shine_as(&mut self, players: impl IntoIterator<Item = Player>, light: PadLight) {
        self.0
            .extend(players.into_iter().map(|player| (player, light)));
    }

    pub fn of(&self, player: Player) -> PadLight {
        self.0.get(&player).copied().unwrap_or_else(|| {
            PadLight::of(OF_EACH[usize::from(player.number() - 1) % OF_EACH.len()])
        })
    }

    pub fn written(&self) -> Option<Table> {
        let written: Table = self
            .0
            .iter()
            .map(|(player, light)| {
                let parts = light.red_green_blue().map(Value::from).to_vec();

                (player.number().to_string(), Value::Array(parts))
            })
            .collect();

        (!written.is_empty()).then_some(written)
    }

    pub fn read<'a>(written: impl IntoIterator<Item = (&'a String, &'a Value)>) -> Self {
        Self(
            written
                .into_iter()
                .filter_map(|(player, light)| {
                    let player = Player::numbered(player.parse().ok()?)?;

                    Some((player, read_from(light)?))
                })
                .collect(),
        )
    }
}

pub fn lit_as_who_plays(world: &World) -> PadLight {
    let plays = world.resource::<Led>().own.unwrap_or(Player::FIRST);

    world.resource::<Lights>().of(plays)
}

pub fn lit_in(world: &World, there: &[PadId]) -> BTreeMap<PadId, PadLight> {
    let lights = world.resource::<Lights>();
    let controls = &world.resource::<Bound>().0;
    let own = world.resource::<Led>().own;

    there
        .iter()
        .filter_map(|pad| Some((*pad, lights.of(own.or_else(|| controls.whose(*pad))?))))
        .collect()
}

impl Lighting {
    pub fn lights(&mut self, pads: &mut impl Gamepads, wanted: &BTreeMap<PadId, PadLight>) {
        let there = pads.there().to_vec();

        self.told.retain(|pad, _| there.contains(pad));

        for pad in there {
            let light = wanted.get(&pad).copied();

            if self.told.get(&pad).copied() == light {
                continue;
            }

            match light {
                Some(light) => self.told.insert(pad, light),
                None => self.told.remove(&pad),
            };

            pads.light(pad, light);
        }
    }
}

#[cfg(test)]
mod tests;
