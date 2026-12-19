use glam::{DVec2, DVec3, Vec2, Vec3};
use laurus_platform::Size;
use laurus_vk::{Compute, Format, Graph, Kept, Pass, Picture, Sampler};

use crate::{
    crowd::Wind,
    error::Result,
    eye::Readied,
    gpu::Gpu,
    heavens::{Charts, knows_the_heavens, knows_the_sky},
    shaders::{self, Shadowing, billowed, clouded, shadowed, traced, vaulted, weathered, weighed},
};

const BILLOWS: Size = Size {
    width: 1040,
    height: 1040,
};
const WEATHER: Size = Size {
    width: 256,
    height: 256,
};
const SHADE: Size = Size {
    width: 512,
    height: 512,
};
const HELD_SHADE: Size = Size {
    height: 7 * SHADE.height,
    ..SHADE
};
const ONE_GROUP: Size = Size {
    width: 64,
    height: 1,
};
const WEIGHED: Size = Size {
    width: 3,
    height: 1,
};
const AROUND: Size = Size {
    width: 256,
    height: 128,
};

const CLOUDS_IN_A_TILE_OF_WEATHER: f64 = 8.0;
const ASLANT: f64 = 0.65;
const SHORTER_ASLANT: f64 = 0.618_033_988_749_894_9;
const WISPS_IN_A_CLOUD: f64 = 6.3;
const METRES_OF_A_SHADE: [f64; 2] = [24.0, 160.0];
const OUTRUNS_THE_WIND_BELOW: f64 = 2.0;
const FADES_AT_THE_RIM: f32 = 0.5;
const LOST_TO_BILLOWS: f32 = 0.2;
const SOON_LOST: i32 = 12;
const KEPT_OF_THE_WEATHER: f32 = 0.66;
const CLOSES_AT_LAST: f32 = 0.14;
const LATE_TO_CLOSE: i32 = 8;
const LOWEST_LIGHT: f32 = 0.1;
const METRES_BETWEEN_TWO_SKIES: DVec2 = DVec2::new(91_733.0, 57_809.0);
const LEAST_ACROSS: f64 = 1.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clouds {
    pub covers: f32,
    pub base: f64,
    pub thick: f32,
    pub lost_a_metre: f32,
    pub across: f32,
    pub number: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Shaded {
    clouds: Clouds,
    toward: Vec3,
    knot: DVec2,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Overcast {
    shaded: [Shaded; 2],
    over: [[f32; 2]; 2],
}

#[derive(Default)]
pub struct Clouding {
    billows: Kept,
    weather: Kept,
    shades: [Kept; 2],
    shaded: [Option<Shaded>; 2],
}

#[derive(Clone, Copy)]
pub struct Aloft {
    billows: Picture,
    weather: Picture,
    shades: [Picture; 2],
    weighed: Picture,
    around: Picture,
}

pub struct Forecast {
    billowed: Compute,
    weathered: Compute,
    shadowed: Compute,
    weighed: Compute,
    vaulted: Compute,
    clouded: Compute,
}

impl Clouds {
    fn are_there(&self) -> bool {
        self.covers > 0.0 && self.lost_a_metre > 0.0 && self.thick > 0.0
    }

    fn share_of_the_weather(&self) -> f32 {
        let covers = self.covers.min(1.0);

        LOST_TO_BILLOWS * (1.0 - (1.0 - covers).powi(SOON_LOST))
            + KEPT_OF_THE_WEATHER * covers
            + CLOSES_AT_LAST * covers.powi(LATE_TO_CLOSE)
    }

    fn metres_of_a_tile(&self) -> [f64; 4] {
        let across = f64::from(self.across).max(LEAST_ACROSS);
        let weather = across * CLOUDS_IN_A_TILE_OF_WEATHER;

        [
            weather,
            weather * SHORTER_ASLANT,
            across,
            across / WISPS_IN_A_CLOUD,
        ]
    }

    pub(crate) fn blown_by(&self, wind: Option<&Wind>) -> DVec2 {
        wind.map_or(DVec2::ZERO, |wind| wind.blown) * OUTRUNS_THE_WIND_BELOW
    }

    pub(crate) fn over(
        self,
        eye: DVec3,
        above_the_sea: f64,
        toward: Vec3,
        (blown, blown_before): (DVec2, DVec2),
        is_retraced: bool,
    ) -> Option<(shaders::Clouds, Overcast)> {
        if !self.are_there() {
            return None;
        }

        let toward = toward.with_y(toward.y.max(LOWEST_LIGHT)).normalize();
        let at =
            DVec2::new(eye.x, eye.z) - blown + METRES_BETWEEN_TWO_SKIES * f64::from(self.number);
        let tiles = self.metres_of_a_tile();
        let aslant = DVec2::from_angle(ASLANT);
        let within = |at: DVec2, tile: f64| (at / tile).rem_euclid(DVec2::ONE).as_vec2().to_array();

        let shades = METRES_OF_A_SHADE.map(|metres| {
            let half = DVec2::new(f64::from(SHADE.width), f64::from(SHADE.height)) * 0.5;
            let knot = (at / metres).floor();

            let over = (at / metres - knot + half) / (half * 2.0);
            let shaded = Shaded {
                clouds: self,
                toward,
                knot,
            };

            (shaded, over.as_vec2().to_array())
        });

        let written = shaders::Clouds {
            there: 1,
            retraced: is_retraced.into(),
            base: (self.base + above_the_sea) as f32,
            thickness: self.thick,
            lost: self.lost_a_metre,
            least: 1.0 - self.share_of_the_weather() * (1.0 + FADES_AT_THE_RIM),
            aslant: aslant.as_vec2().to_array(),
            per_metre: tiles.map(|metres| metres.recip() as f32),
            over_the_weather: within(at, tiles[0]),
            over_the_weather_aslant: within(aslant.rotate(at), tiles[1]),
            over_the_billows: within(at, tiles[2]),
            over_the_wisps: within(at, tiles[3]),
            over_the_near_shade: shades[0].1,
            over_the_far_shade: shades[1].1,
            shades_per_metre: METRES_OF_A_SHADE
                .map(|metres| (metres * f64::from(SHADE.width)).recip() as f32),
            leans: (Vec2::new(toward.x, toward.z) / toward.y).to_array(),
            steepness: toward.y,
            drifted: (blown - blown_before).as_vec2().to_array(),
        };

        Some((
            written,
            Overcast {
                shaded: shades.map(|(shaded, _)| shaded),
                over: shades.map(|(_, over)| over),
            },
        ))
    }
}

impl Clouding {
    pub fn saw(&mut self, overcast: Option<Overcast>) {
        if let Some(overcast) = overcast {
            self.shaded = overcast.shaded.map(Some);
        }
    }
}

impl Aloft {
    pub fn is_known_to(&self, pass: &mut Pass<'_, '_>) {
        self.casts_shade_on(pass);
        pass.reads(traced::bound::CLOUDS_AROUND, self.around);
    }

    fn casts_shade_on(&self, pass: &mut Pass<'_, '_>) {
        pass.reads(traced::bound::BILLOWS, self.billows)
            .reads(traced::bound::WEATHER, self.weather)
            .reads(traced::bound::NEAR_SHADE, self.shades[0])
            .reads(traced::bound::FAR_SHADE, self.shades[1])
            .reads(traced::bound::OVERALL, self.weighed);
    }

    pub fn is_unknown_to(pass: &mut Pass<'_, '_>, spare: Picture) {
        Self {
            billows: spare,
            weather: spare,
            shades: [spare; 2],
            weighed: spare,
            around: spare,
        }
        .is_known_to(pass);
    }
}

impl Forecast {
    pub fn new(gpu: &Gpu) -> Result<Self> {
        let device = gpu.device();

        Ok(Self {
            billowed: Compute::new(device, &billowed::PROGRAM, &billowed::COMPUTE_MAIN)?,
            weathered: Compute::new(device, &weathered::PROGRAM, &weathered::COMPUTE_MAIN)?,
            shadowed: Compute::new(device, &shadowed::PROGRAM, &shadowed::COMPUTE_MAIN)?,
            weighed: Compute::new(device, &weighed::PROGRAM, &weighed::COMPUTE_MAIN)?,
            vaulted: Compute::new(device, &vaulted::PROGRAM, &vaulted::COMPUTE_MAIN)?,
            clouded: Compute::new(device, &clouded::PROGRAM, &clouded::COMPUTE_MAIN)?,
        })
    }

    fn uneven<'a>(&'a self, graph: &mut Graph<'a>, clouding: &'a Clouding) -> [Picture; 2] {
        let billows = graph
            .picture_left_in(&clouding.billows, BILLOWS, Format::TwoHalves)
            .unwrap_or_else(|| {
                let blank = graph.picture(BILLOWS, Format::TwoHalves);
                let made = graph
                    .compute(&self.billowed, BILLOWS, &[])
                    .writes(billowed::bound::MADE, blank);

                graph.keep_picture(made, &clouding.billows);

                made
            });
        let weather = graph
            .picture_left_in(&clouding.weather, WEATHER, Format::TwoHalves)
            .unwrap_or_else(|| {
                let blank = graph.picture(WEATHER, Format::TwoHalves);
                let made = graph
                    .compute(&self.weathered, WEATHER, &[])
                    .writes(weathered::bound::MADE, blank);

                graph.keep_picture(made, &clouding.weather);

                made
            });

        [billows, weather]
    }

    fn shade<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        clouding: &'a Clouding,
        readied: &Readied,
        (overcast, which): (&Overcast, usize),
        [billows, weather]: [Picture; 2],
    ) -> Picture {
        let kept = &clouding.shades[which];
        let is_as_before = clouding.shaded[which] == Some(overcast.shaded[which]);

        if let Some(shade) = is_as_before
            .then(|| graph.picture_left_in(kept, HELD_SHADE, Format::FourHalves))
            .flatten()
        {
            return shade;
        }

        let shadowing = Shadowing {
            over: overcast.over[which],
            per_metre: (METRES_OF_A_SHADE[which] * f64::from(SHADE.width)).recip() as f32,
            wispy: (which == 0).into(),
        };
        let blank = graph.picture(HELD_SHADE, Format::FourHalves);
        let mut pass = graph.compute(&self.shadowed, SHADE, &shadowing.bytes());

        pass.shares(shadowed::bound::FRAME, &readied.frame)
            .samples_with(shadowed::bound::REPEATED, Sampler::SmoothRepeated)
            .reads(shadowed::bound::BILLOWS, billows)
            .reads(shadowed::bound::WEATHER, weather);

        let shade = pass.writes(shadowed::bound::SHADE, blank);

        graph.keep_picture(shade, kept);

        shade
    }

    pub fn aloft<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        clouding: &'a Clouding,
        readied: &Readied,
        overcast: &Overcast,
        charts: &Charts,
    ) -> Aloft {
        let uneven = self.uneven(graph, clouding);
        let shades =
            [0, 1].map(|which| self.shade(graph, clouding, readied, (overcast, which), uneven));
        let blank = graph.picture(WEIGHED, Format::FourFloats);
        let mut pass = graph.compute(&self.weighed, ONE_GROUP, &[]);

        pass.shares(weighed::bound::FRAME, &readied.frame)
            .samples_with(weighed::bound::REPEATED, Sampler::SmoothRepeated)
            .reads(weighed::bound::FAR_SHADE, shades[1]);
        knows_the_sky(&mut pass, charts);

        let mut aloft = Aloft {
            billows: uneven[0],
            weather: uneven[1],
            shades,
            weighed: pass.writes(weighed::bound::WEIGHED, blank),
            around: charts.sky,
        };
        let blank = graph.picture(AROUND, Format::FourHalves);
        let mut pass = graph.compute(&self.vaulted, AROUND, &[]);

        pass.shares(vaulted::bound::FRAME, &readied.frame)
            .samples_with(vaulted::bound::REPEATED, Sampler::SmoothRepeated);
        knows_the_sky(&mut pass, charts);
        aloft.casts_shade_on(&mut pass);
        aloft.around = pass.writes(vaulted::bound::VAULT, blank);

        aloft
    }

    pub fn clouded<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        readied: &Readied,
        charts: &Charts,
        away: Picture,
    ) -> Picture {
        let size = readied.fogged_over();
        let blank = graph.picture(size, Format::FourHalves);
        let mut pass = graph.compute(&self.clouded, size, &[]);

        pass.shares(clouded::bound::FRAME, &readied.frame)
            .samples_with(clouded::bound::REPEATED, Sampler::SmoothRepeated)
            .reads(clouded::bound::AWAY, away);
        knows_the_heavens(&mut pass, charts);

        pass.writes(clouded::bound::SEEN, blank)
    }
}
