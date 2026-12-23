use std::{collections::BTreeMap, f64::consts::TAU};

use bevy_ecs::resource::Resource;
use glam::{DVec3, Vec3};
use laurus_render::{Flash, Lamp};
use laurus_scene::{Clouds, Weather};

const SECONDS_BETWEEN_CHANCES: f64 = 2.0;
const SECONDS_INTO_A_CHANCE_AT_MOST: f64 = 0.9;
const SECONDS_A_FLASH_LASTS: f64 = 0.7;
const SECONDS_A_STROKE_FADES_OVER: f64 = 0.07;
const STROKES: [(f64, f64); 2] = [(0.0, 1.0), (0.3, 0.6)];
const METRES_OF_A_PLACE: f64 = 6000.0;
const FARTHEST_FROM_ITS_MIDDLE: f64 = 5000.0;
const BASE_WITHOUT_CLOUDS: f64 = 1200.0;
const SHARE_UP_A_CLOUD: f64 = 0.25;
const BENEATH_THE_CLOUDS: f64 = 40.0;
const NITS_IN_THE_CLOUD: f64 = 26_000.0;
const CANDELA: f64 = 3e8;
const TINT: Vec3 = Vec3::new(0.82, 0.88, 1.0);
const ACROSS_IT: f32 = 12.0;
const SOUND_GOES: f64 = 343.0;
const LONGEST_THUNDER: f64 = 12.0;
const MOST_CHANCES_KEPT: usize = 64;
const LOUD_AS_TOLD_AT: f64 = 1000.0;
const LOUDER_NEAR_BY: f64 = 8.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strike {
    pub chance: u64,
    pub at: DVec3,
    pub began: f64,
    strength: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Thunder {
    pub chance: u64,
    pub toward: DVec3,
    pub since: f64,
    pub quieter_by: f32,
}

#[derive(Clone, Debug, Default, PartialEq, Resource)]
pub struct Stormed(BTreeMap<u64, f32>);

struct Lot(u64);

impl Lot {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);

        let mixed = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);

        ((mixed ^ (mixed >> 31)) >> 11) as f64 / (1_u64 << 53) as f64
    }
}

fn chance_at(seconds: f64) -> u64 {
    (seconds.max(0.0) / SECONDS_BETWEEN_CHANCES) as u64
}

fn flashes_a_minute(weather: &Weather) -> f32 {
    weather.flashes * weather.rain
}

fn longest_until_it_is_heard_out() -> f64 {
    (FARTHEST_FROM_ITS_MIDDLE + METRES_OF_A_PLACE) / SOUND_GOES + LONGEST_THUNDER
}

impl Stormed {
    pub fn goes_on(&mut self, weather: &Weather, now: f64) {
        if !now.is_finite() {
            return;
        }

        let chance = chance_at(now);
        let oldest = chance_at(now - longest_until_it_is_heard_out());

        self.0
            .entry(chance)
            .or_insert_with(|| flashes_a_minute(weather));
        self.0.retain(|known, _| (oldest..=chance).contains(known));
    }

    fn a_minute(&self, weather: &Weather, chance: u64) -> f32 {
        self.0
            .get(&chance)
            .copied()
            .unwrap_or_else(|| flashes_a_minute(weather))
    }

    pub fn all(&self) -> impl Iterator<Item = (u64, f32)> {
        self.0.iter().map(|(chance, a_minute)| (*chance, *a_minute))
    }

    pub fn comes_back(all: impl IntoIterator<Item = (u64, f32)>) -> Self {
        Self(
            all.into_iter()
                .filter(|(_, a_minute)| a_minute.is_finite())
                .take(MOST_CHANCES_KEPT)
                .collect(),
        )
    }
}

fn struck_in(a_minute: f32, chance: u64, around: DVec3) -> Option<Strike> {
    let mut lot = Lot(chance.wrapping_mul(0x2545_f491_4f6c_dd1d));
    let a_minute = f64::from(a_minute);

    if lot.next() * 60.0 >= a_minute * SECONDS_BETWEEN_CHANCES {
        return None;
    }

    let middle = (around / METRES_OF_A_PLACE).round() * METRES_OF_A_PLACE;
    let turned = lot.next() * TAU;
    let away = lot.next().sqrt() * FARTHEST_FROM_ITS_MIDDLE;

    Some(Strike {
        chance,
        at: DVec3::new(
            middle.x + turned.cos() * away,
            0.0,
            middle.z + turned.sin() * away,
        ),
        began: chance as f64 * SECONDS_BETWEEN_CHANCES + lot.next() * SECONDS_INTO_A_CHANCE_AT_MOST,
        strength: 0.4 + 0.6 * lot.next(),
    })
}

fn lately<'a>(
    (weather, stormed): (&'a Weather, &'a Stormed),
    now: f64,
    within: f64,
    around: DVec3,
) -> impl Iterator<Item = Strike> + 'a {
    let chances = if now.is_finite() {
        chance_at(now - within)..chance_at(now) + 1
    } else {
        0..0
    };

    chances
        .rev()
        .filter_map(move |chance| struck_in(stormed.a_minute(weather, chance), chance, around))
        .filter(move |strike| strike.began <= now)
}

impl Strike {
    fn shines(&self, now: f64) -> f64 {
        let since = now - self.began;

        if !(0.0..SECONDS_A_FLASH_LASTS).contains(&since) {
            return 0.0;
        }

        let fades = 1.0 - since / SECONDS_A_FLASH_LASTS;

        STROKES
            .iter()
            .filter(|(after, _)| since >= *after)
            .map(|(after, share)| share * (-(since - after) / SECONDS_A_STROKE_FADES_OVER).exp())
            .sum::<f64>()
            * self.strength
            * fades
    }
}

pub fn flash_at(
    storm: (&Weather, &Stormed),
    clouds: Option<&Clouds>,
    now: f64,
    around: DVec3,
) -> Option<(Flash, Lamp)> {
    let (strike, shines) = lately(storm, now, SECONDS_A_FLASH_LASTS, around)
        .map(|strike| (strike, strike.shines(now)))
        .find(|(_, shines)| *shines > 1e-3)?;

    let (base, thick) = clouds.map_or((BASE_WITHOUT_CLOUDS, 0.0), |clouds| {
        (clouds.level, f64::from(clouds.thick))
    });

    Some((
        Flash {
            at: strike.at.with_y(base + thick * SHARE_UP_A_CLOUD),
            nits: (NITS_IN_THE_CLOUD * shines) as f32,
        },
        Lamp {
            at: strike.at.with_y(base - BENEATH_THE_CLOUDS),
            toward: Vec3::NEG_Y,
            candela: TINT * (CANDELA * shines) as f32,
            radius: ACROSS_IT,
            cone: None,
            pattern: None,
        },
    ))
}

pub fn thunder_at(storm: (&Weather, &Stormed), now: f64, ears: DVec3) -> Option<Thunder> {
    lately(storm, now, longest_until_it_is_heard_out(), ears)
        .filter_map(|strike| {
            let apart = (strike.at - ears).with_y(BASE_WITHOUT_CLOUDS);
            let away = apart.length();
            let since = now - strike.began - away / SOUND_GOES;

            (0.0..LONGEST_THUNDER).contains(&since).then(|| Thunder {
                chance: strike.chance,
                toward: apart / away,
                since,
                quieter_by: (20.0 * (away / LOUD_AS_TOLD_AT).log10()).max(-LOUDER_NEAR_BY) as f32,
            })
        })
        .min_by(|one, other| one.since.total_cmp(&other.since))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use glam::DVec3;
    use laurus_scene::{Clouds, Weather};

    use super::{SOUND_GOES, Stormed, flash_at, lately, thunder_at};

    const STORM: Weather = Weather {
        rain: 1.0,
        flashes: 12.0,
        ..CALM
    };
    const CALM: Weather = Weather {
        rain: 0.0,
        snow: 0.0,
        turns_to_rain: 0.0,
        turns_to_snow: 0.0,
        turns_within: 0.0,
        clouds: 1.0,
        visibility: 1500.0,
        wind: 8.0,
        flashes: 0.0,
        wet: 0.0,
        pools: 0.0,
        lies: 0.0,
        wets_over: 20.0,
        dries_over: 240.0,
        puddles: 0.5,
        lies_an_hour: 1.0,
        melts_an_hour: 0.0,
    };
    const HERE: DVec3 = DVec3::new(120.0, 2.0, -40.0);

    fn as_it_is(weather: &Weather) -> (&Weather, &Stormed) {
        static NOTHING_KEPT: Stormed = Stormed(BTreeMap::new());

        (weather, &NOTHING_KEPT)
    }

    fn shines(weather: &Weather, now: f64) -> f32 {
        flash_at(as_it_is(weather), None, now, HERE).map_or(0.0, |(flash, _)| flash.nits)
    }

    #[test]
    fn it_flashes_as_often_as_it_is_told_by_how_hard_it_rains_and_never_in_the_dry() {
        let count = |weather: &Weather| lately(as_it_is(weather), 6000.0, 6000.0, HERE).count();

        assert!((1080..=1320).contains(&count(&STORM)), "{}", count(&STORM));
        assert!((480..=720).contains(&count(&Weather { rain: 0.5, ..STORM })));
        assert_eq!(count(&Weather { rain: 0.0, ..STORM }), 0);
        assert_eq!(count(&CALM), 0);
    }

    #[test]
    fn no_second_has_more_than_three_rises_of_light_in_the_worst_of_storms() {
        let worst = Weather {
            flashes: 60.0,
            ..STORM
        };
        let seen: Vec<f32> = (0..240 * 120)
            .map(|step| shines(&worst, f64::from(step) / 240.0))
            .collect();
        let rises: Vec<usize> = (1..seen.len())
            .filter(|step| seen[*step] > seen[*step - 1] * 1.1 + 100.0)
            .collect();

        assert!(rises.len() > 100, "{}", rises.len());
        assert!(rises.windows(4).all(|four| four[3] - four[0] >= 240));
    }

    #[test]
    fn thunder_comes_after_the_flash_by_as_long_as_sound_takes_and_from_where_it_was() {
        let strike = (0..600)
            .find_map(|second| lately(as_it_is(&STORM), f64::from(second), 2.0, HERE).next())
            .expect("a strike");
        let away = (strike.at - HERE).with_y(1200.0).length();

        let arrives = strike.began + away / SOUND_GOES;

        let before = thunder_at(as_it_is(&STORM), arrives - 0.01, HERE);
        let after = thunder_at(as_it_is(&STORM), arrives + 0.01, HERE).expect("thunder");

        assert!(before.is_none_or(|before| before.chance != strike.chance));
        assert_eq!(after.chance, strike.chance);
        assert!((after.since - 0.01).abs() < 1e-6);
        assert!(after.toward.dot(strike.at - HERE) > 0.0);
        assert!(thunder_at(as_it_is(&CALM), arrives + 0.01, HERE).is_none());
    }

    #[test]
    fn thunder_is_heard_after_the_rain_it_struck_in_has_ended_and_none_from_before_it_began() {
        let strike = (0..600)
            .find_map(|second| lately(as_it_is(&STORM), f64::from(second), 2.0, HERE).next())
            .expect("a strike");
        let away = (strike.at - HERE).with_y(1200.0).length();

        let arrives = strike.began + away / SOUND_GOES + 0.01;

        let went_on_with = |until: &Weather, after: &Weather| {
            let mut stormed = Stormed::default();

            for step in 0..=(arrives * 60.0) as u32 {
                let now = f64::from(step) / 60.0;
                let has_struck = now > strike.began;

                stormed.goes_on(if has_struck { after } else { until }, now);
            }

            stormed
        };

        let ended = went_on_with(&STORM, &CALM);
        let began = went_on_with(&CALM, &STORM);

        let heard = thunder_at((&CALM, &ended), arrives, HERE).expect("thunder");

        assert_eq!(heard.chance, strike.chance);
        assert!(
            thunder_at((&STORM, &began), arrives, HERE)
                .is_none_or(|heard| heard.chance != strike.chance)
        );
        assert!(ended.all().count() <= 24);
        assert_eq!(Stormed::comes_back(ended.all()), ended);
    }

    #[test]
    fn a_flash_is_where_the_clouds_are_and_the_same_for_all_who_stand_about_one_place() {
        let clouds = Clouds {
            level: 800.0,
            thick: 1000.0,
            ..Clouds::default()
        };
        let now = (0..6000)
            .map(|step| f64::from(step) * 0.05)
            .find(|now| shines(&STORM, *now) > 1000.0)
            .expect("a flash");

        let (flash, lamp) = flash_at(as_it_is(&STORM), Some(&clouds), now, HERE).expect("a flash");
        let (other, _) = flash_at(
            as_it_is(&STORM),
            Some(&clouds),
            now,
            HERE + DVec3::X * 900.0,
        )
        .unwrap();

        assert_eq!(flash, other);
        assert!((800.0..1800.0).contains(&flash.at.y) && lamp.at.y < 800.0);
        assert!(lamp.candela.is_finite());
    }
}
