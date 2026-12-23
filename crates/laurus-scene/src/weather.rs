use bevy_ecs::{query::With, world::World};

use crate::{
    parts::{Clouds, Fog, Wind},
    scene::Whole,
    value::Kind,
};

const SHARE: Kind = Kind::number(0.0, 1.0, "");
const SECONDS: Kind = Kind::number(0.0, 1e6, "s");
const LEAST_SECONDS: f32 = 1e-3;
const SECONDS_OF_AN_HOUR: f32 = 3600.0;
const TIMES_THE_RAIN_MELTS_SNOW: f32 = 4.0;
const TIMES_LONGER_A_PUDDLE_LASTS: f32 = 2.5;
const LEAST_SHARE_A_DRIZZLE_WETS: f32 = 0.25;

crate::part! {
    "weather" => Weather says "Rain and snow over the whole scene and what they leave behind: its clouds, fog and wind are led along with how hard it comes down." {
        rain: f32 = 0.0, SHARE, "How hard it rains, from 0 to 1, a downpour.";
        snow: f32 = 0.0, SHARE, "How hard it snows, from 0 to 1, a blizzard.";
        turns_to_rain: f32 = 0.0, SHARE, "How hard it is going to rain once the weather has turned.";
        turns_to_snow: f32 = 0.0, SHARE, "How hard it is going to snow once the weather has turned.";
        turns_within: f32 = 0.0, SECONDS, "In how many seconds the weather will have turned; 0 stays as it is.";
        clouds: f32 = 1.0, SHARE, "How much of the sky the clouds of the scene cover once it comes down as hard as it can.";
        visibility: f32 = 1500.0, Kind::number(0.1, 1e6, "m"), "How far one sees in the fog of the scene once it comes down as hard as it can, in metres.";
        wind: f32 = 8.0, Kind::number(0.0, 100.0, "m/s"), "How fast the wind of the scene blows once it comes down as hard as it can, in metres a second.";
        flashes: f32 = 0.0, Kind::number(0.0, 60.0, "/min"), "How many flashes of lightning a minute there are while it rains as hard as it can.";
        wet: f32 = 0.0, SHARE, "How wet all is that lies under the open sky, from 0 to 1. Rain raises it, and it dries after.";
        pools: f32 = 0.0, SHARE, "How full the puddles are, from 0 to 1. Rain fills them, and they dry last.";
        lies: f32 = 0.0, Kind::number(0.0, 10.0, "m"), "How deep snow lies on what faces up under the open sky, in metres.";
        wets_over: f32 = 20.0, SECONDS, "How many seconds a downpour takes to wet what was dry.";
        dries_over: f32 = 240.0, SECONDS, "How many seconds what is wet takes to dry.";
        puddles: f32 = 0.5, SHARE, "How much of the flat ground the puddles cover once they are full.";
        lies_an_hour: f32 = 1.0, Kind::number(0.0, 1000.0, "m/h"), "How many metres of snow come to lie in an hour of the hardest snow.";
        melts_an_hour: f32 = 0.0, Kind::number(0.0, 1000.0, "m/h"), "How many metres of snow melt in an hour while none falls.";
    },
    shown: {
        "" [
            rain,
            snow,
        ]
        "Turns" [
            turns_to_rain as "To rain",
            turns_to_snow as "To snow",
            turns_within as "Within" in 0.0 .. 120.0,
        ]
        "Leads" [
            clouds as "Clouds cover",
            visibility as "Seen in fog" in 50.0 .. 5000.0,
            wind as "Wind blows" in 0.0 .. 30.0,
        ]
        "Storm" [
            flashes as "Flashes" in 0.0 .. 20.0,
        ]
        "Wet" [
            wet as "Wetness",
            pools as "Puddles filled",
            puddles as "Puddles cover",
            wets_over as "Wets over" in 0.0 .. 120.0,
            dries_over as "Dries over" in 0.0 .. 1200.0,
        ]
        "Snow" [
            lies as "Depth" in 0.0 .. 0.5,
            lies_an_hour as "Lies in an hour" in 0.0 .. 5.0,
            melts_an_hour as "Melts in an hour" in 0.0 .. 5.0,
        ]
    }
}

fn led(from: f32, to: f32, by: f32) -> f32 {
    from + (to - from) * by
}

fn towards(from: f32, to: f32, at_most: f32) -> f32 {
    from + (to - from).clamp(-at_most, at_most)
}

fn share_a_step(seconds: f32, over: f32) -> f32 {
    seconds / over.max(LEAST_SECONDS)
}

impl Weather {
    pub const fn falls(&self) -> f32 {
        self.rain.max(self.snow)
    }

    pub fn gathers(&self) -> f32 {
        let clear = 1.0 - self.falls();

        1.0 - clear * clear * clear
    }

    pub fn is_none(&self) -> bool {
        [self.rain, self.snow, self.wet, self.pools, self.lies]
            .iter()
            .all(|share| *share <= 0.0)
    }

    pub fn is_turning(&self) -> bool {
        self.turns_within > 0.0
    }

    pub const fn turns_to(&mut self, rain: f32, snow: f32, within: f32) {
        self.turns_to_rain = rain;
        self.turns_to_snow = snow;
        self.turns_within = within;

        if within <= 0.0 {
            self.rain = rain;
            self.snow = snow;
            self.turns_within = 0.0;
        }
    }

    pub fn goes_on(&mut self, seconds: f32) {
        self.turns(seconds);
        self.wets_and_dries(seconds);
        self.lies_and_melts(seconds);
    }

    fn turns(&mut self, seconds: f32) {
        if !self.is_turning() {
            return;
        }

        if seconds >= self.turns_within {
            self.turns_to(self.turns_to_rain, self.turns_to_snow, 0.0);

            return;
        }

        let share = seconds / self.turns_within;

        self.rain = led(self.rain, self.turns_to_rain, share);
        self.snow = led(self.snow, self.turns_to_snow, share);
        self.turns_within -= seconds;
    }

    fn wets_and_dries(&mut self, seconds: f32) {
        let melting = if self.lies > 0.0 && self.melts() > 0.0 {
            1.0
        } else {
            0.0
        };
        let clear = 1.0 - self.rain;

        let wettest = (1.0 - clear * clear * clear * clear).max(melting);
        let wets = self.rain.max(LEAST_SHARE_A_DRIZZLE_WETS) / self.wets_over.max(LEAST_SECONDS);

        self.wet = if self.wet < wettest {
            towards(self.wet, wettest, seconds * wets)
        } else {
            towards(self.wet, wettest, share_a_step(seconds, self.dries_over))
        };

        let fullest = if self.rain > 0.0 { self.wet } else { 0.0 };

        self.pools = if self.pools < fullest {
            let fills_over = self.wets_over * TIMES_LONGER_A_PUDDLE_LASTS;

            towards(
                self.pools,
                fullest,
                share_a_step(seconds, fills_over) * self.rain,
            )
        } else {
            let dries_over = self.dries_over * TIMES_LONGER_A_PUDDLE_LASTS;

            towards(self.pools, fullest, share_a_step(seconds, dries_over))
        };
    }

    fn melts(&self) -> f32 {
        if self.rain > 0.0 {
            self.lies_an_hour.max(self.melts_an_hour) * TIMES_THE_RAIN_MELTS_SNOW * self.rain
        } else if self.snow > 0.0 {
            0.0
        } else {
            self.melts_an_hour
        }
    }

    fn lies_and_melts(&mut self, seconds: f32) {
        let hours = seconds / SECONDS_OF_AN_HOUR;
        let deeper = (self.snow * self.lies_an_hour - self.melts()) * hours;

        self.lies = (self.lies + deeper).clamp(0.0, 10.0);
    }
}

impl Wind {
    #[must_use]
    pub fn led_by(&self, weather: Option<&Weather>) -> Self {
        weather.map_or_else(
            || self.clone(),
            |weather| Self {
                speed: led(self.speed, weather.wind, weather.gathers()),
                ..self.clone()
            },
        )
    }
}

impl Clouds {
    #[must_use]
    pub fn led_by(&self, weather: Option<&Weather>) -> Self {
        weather.map_or_else(
            || self.clone(),
            |weather| Self {
                covers: led(self.covers, weather.clouds, weather.gathers()),
                ..self.clone()
            },
        )
    }
}

impl Fog {
    #[must_use]
    pub fn led_by(&self, weather: Option<&Weather>) -> Self {
        weather.filter(|weather| weather.falls() > 0.0).map_or_else(
            || self.clone(),
            |weather| Self {
                visibility: led(
                    self.visibility.recip(),
                    weather.visibility.recip(),
                    weather.gathers(),
                )
                .recip(),
                ..self.clone()
            },
        )
    }
}

pub fn wind_that_blows(world: &World) -> Option<Wind> {
    let mut winds = world.try_query_filtered::<(&Wind, Option<&Weather>), With<Whole>>()?;

    winds
        .iter(world)
        .next()
        .map(|(wind, weather)| wind.led_by(weather))
}

#[cfg(test)]
mod tests {
    use super::Weather;
    use crate::parts::{Clouds, Fog, Wind};

    const STEP: f32 = 1.0 / 60.0;

    fn after(mut weather: Weather, seconds: f32) -> Weather {
        for _ in 0..(seconds / STEP).round() as u32 {
            weather.goes_on(STEP);
        }

        weather
    }

    #[test]
    fn a_weather_turns_in_the_time_it_is_given_and_then_stays() {
        let mut weather = Weather::default();

        weather.turns_to(0.8, 0.0, 10.0);

        let half_way = after(weather.clone(), 5.0);
        let there = after(weather, 10.1);
        let later = after(there.clone(), 20.0);

        assert!((half_way.rain - 0.4).abs() < 1e-3, "{}", half_way.rain);
        assert!(half_way.is_turning());
        assert!((there.rain - 0.8).abs() < f32::EPSILON && !there.is_turning());
        assert!((later.rain - 0.8).abs() < f32::EPSILON);
    }

    #[test]
    fn rain_wets_and_fills_puddles_and_all_of_it_dries_after_the_puddles_last() {
        let raining = Weather {
            rain: 1.0,
            ..Weather::default()
        };

        let soaked = after(raining, 90.0);
        let mut clearing = soaked.clone();

        clearing.turns_to(0.0, 0.0, 0.0);

        let damp = after(clearing.clone(), 200.0);
        let puddled = after(clearing.clone(), 300.0);
        let dry = after(clearing, 700.0);

        assert!(soaked.wet > 0.999 && soaked.pools > 0.999);
        assert!(damp.wet > 0.1 && damp.wet < 0.3 && damp.pools > damp.wet);
        assert!(puddled.wet <= 0.0 && puddled.pools > 0.3);
        assert!(dry.is_none(), "{dry:?}");
    }

    #[test]
    fn a_drizzle_never_soaks_as_a_downpour_does() {
        let drizzle = after(
            Weather {
                rain: 0.1,
                ..Weather::default()
            },
            600.0,
        );

        assert!(drizzle.wet > 0.2 && drizzle.wet < 0.5, "{}", drizzle.wet);
        assert!(drizzle.pools <= drizzle.wet);
    }

    #[test]
    fn snow_comes_to_lie_stays_unless_it_is_to_melt_and_is_washed_away_by_rain() {
        let snowing = Weather {
            snow: 1.0,
            ..Weather::default()
        };
        let mut lies = after(snowing, 360.0);

        assert!((lies.lies - 0.1).abs() < 1e-3, "{}", lies.lies);
        assert!(lies.wet <= 0.0);

        lies.turns_to(0.0, 0.0, 0.0);

        let left_alone = after(lies.clone(), 600.0);
        let melting = after(
            Weather {
                melts_an_hour: 0.3,
                ..lies.clone()
            },
            600.0,
        );

        lies.turns_to(1.0, 0.0, 0.0);

        let washed = after(lies.clone(), 120.0);

        assert!((left_alone.lies - lies.lies).abs() < f32::EPSILON);
        assert!(melting.lies < 0.06 && melting.wet > 0.9);
        assert!(washed.lies <= 0.0, "{}", washed.lies);
    }

    #[test]
    fn clouds_fog_and_wind_are_led_by_it_and_are_as_written_without() {
        let (wind, fog, clouds) = (Wind::default(), Fog::default(), Clouds::default());
        let clear = Weather::default();
        let storm = Weather {
            rain: 1.0,
            clouds: 0.9,
            visibility: 300.0,
            wind: 14.0,
            ..Weather::default()
        };
        let shower = Weather {
            rain: 0.3,
            ..storm.clone()
        };

        for none in [None, Some(&clear)] {
            assert_eq!(wind.led_by(none), wind);
            assert_eq!(fog.led_by(none), fog);
            assert_eq!(clouds.led_by(none), clouds);
        }

        assert!((wind.led_by(Some(&storm)).speed - 14.0).abs() < 1e-5);
        assert!((fog.led_by(Some(&storm)).visibility - 300.0).abs() < 1e-2);
        assert!((clouds.led_by(Some(&storm)).covers - 0.9).abs() < 1e-5);

        let gathering = clouds.led_by(Some(&shower)).covers;

        assert!(gathering > clouds.covers && gathering < 0.9, "{gathering}");
    }
}
