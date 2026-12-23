pub mod lightning;

use bevy_ecs::{
    change_detection::DetectChangesMut,
    query::With,
    resource::Resource,
    system::{Local, Query, Res, ResMut},
};
use glam::DVec2;
use laurus_render::{Flash, Weather as Falls};
use laurus_scene::{Clock, Flat, Tide, Weather, Whole, Wind};
use laurus_script::{Call, Gives, Refusal, Said, Takes, Verb};

use self::lightning::Stormed;
use crate::{game::STEP, net::Net};

const LONGEST_TURN: f64 = 1e6;

#[derive(Clone, Copy, Debug, Default, PartialEq, Resource)]
pub struct Blown {
    before: DVec2,
    now: DVec2,
}

impl Blown {
    fn goes_on(&mut self, wind: Option<&Wind>) {
        self.before = self.now;

        if let Some(wind) = wind {
            self.now += DVec2::from(wind.blows().map(f64::from))
                * f64::from(wind.speed)
                * STEP.as_secs_f64();
        }
    }

    fn shown(&self, clock: &Clock) -> DVec2 {
        self.before.lerp(self.now, f64::from(clock.share_of_a_step))
    }
}

type Skies<'w, 's> = Query<
    'w,
    's,
    (
        &'static mut Weather,
        Option<&'static Wind>,
        Option<&'static Flat>,
    ),
    With<Whole>,
>;

pub fn weather_goes_on(
    net: Option<Res<'_, Net>>,
    tide: Res<'_, Tide>,
    mut stormed: ResMut<'_, Stormed>,
    mut blown: ResMut<'_, Blown>,
    mut skies: Skies<'_, '_>,
    mut is_said: Local<'_, bool>,
) {
    let is_told = net.is_some_and(|net| net.is_joined());

    for (mut weather, wind, flat) in &mut skies {
        if flat.is_some() {
            if (!weather.is_none() || weather.is_turning()) && !*is_said {
                *is_said = true;
                tracing::warn!("a flat scene has no sky over it, so its weather is left out");
            }

            continue;
        }

        if !is_told {
            let mut next = weather.clone();

            next.goes_on(STEP.as_secs_f32());
            weather.set_if_neq(next);
        }

        stormed.goes_on(&weather, tide.stepped);
        blown.goes_on(wind.map(|wind| wind.led_by(Some(&weather))).as_ref());
    }
}

pub fn falls_of(
    weather: &Weather,
    wind: Option<&Wind>,
    (blown, clock, tide): (&Blown, &Clock, &Tide),
    flash: Option<Flash>,
) -> Falls {
    let wind = wind.map_or(DVec2::ZERO, |wind| {
        DVec2::from(wind.blows().map(f64::from)) * f64::from(wind.speed)
    });

    Falls {
        rain: weather.rain,
        snow: weather.snow,
        wet: weather.wet,
        pools: weather.pools,
        puddles: weather.puddles,
        lies: weather.lies,
        seconds: tide.shown,
        blown: blown.shown(clock),
        wind: wind.as_vec2(),
        flash,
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
