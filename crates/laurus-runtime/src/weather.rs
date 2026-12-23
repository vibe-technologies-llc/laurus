use bevy_ecs::{
    change_detection::DetectChangesMut,
    query::With,
    system::{Query, Res},
};
use laurus_scene::{Weather, Whole};
use laurus_script::{Call, Gives, Refusal, Said, Takes, Verb};

use crate::{game::STEP, net::Net};

const LONGEST_TURN: f64 = 1e6;

pub fn weather_goes_on(
    net: Option<Res<'_, Net>>,
    mut weathers: Query<'_, '_, &mut Weather, With<Whole>>,
) {
    if net.is_some_and(|net| net.is_joined()) {
        return;
    }

    for mut weather in &mut weathers {
        let mut next = weather.clone();

        next.goes_on(STEP.as_secs_f32());
        weather.set_if_neq(next);
    }
}

fn finite(call: &Call<'_>, index: usize, most: f64) -> Result<f32, Refusal> {
    Some(call.number(index)?)
        .filter(|number| number.is_finite())
        .map(|number| number.clamp(0.0, most) as f32)
        .ok_or_else(|| call.refusal(index, Takes::Number))
}

pub const VERBS: &[Verb] = &[Verb {
    name: "turn_the_weather",
    takes: &[
        ("rain", Takes::Number),
        ("snow", Takes::Number),
        ("seconds", Takes::Number),
    ],
    gives: Gives::Flag,
    refuses: &[],
    says: "Turns the weather to so hard a rain and so hard a snow, each from 0 to 1, over so many seconds, with the clouds, the fog and the wind of the scene, and says whether there is a weather to turn: a scene has one where it has the part `weather`. Who joined a game over the network sees the host's and turns none.",
    example: "turn_the_weather(0.8, 0.0, 30.0);",
    does: |world, call| {
        let [rain, snow, within] = [
            finite(call, 0, 1.0)?,
            finite(call, 1, 1.0)?,
            finite(call, 2, LONGEST_TURN)?,
        ];

        if world
            .get_resource::<Net>()
            .is_some_and(|net| net.is_joined())
        {
            return Ok(Said::Flag(false));
        }

        let mut weathers = world.query_filtered::<&mut Weather, With<Whole>>();

        let turned = weathers
            .iter_mut(world)
            .next()
            .map(|mut weather| weather.turns_to(rain, snow, within));

        Ok(Said::Flag(turned.is_some()))
    },
}];

#[cfg(test)]
mod tests;
