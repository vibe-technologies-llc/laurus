use std::{f32::consts::PI, sync::Arc};

use glam::{DVec3, Mat3, Quat, Vec3};
use laurus_platform::Size;

use crate::{
    clouds::Clouds,
    crowd::{Crowd, Wind},
    decals::Decal,
    grading::Grading,
    lens::{Lens, Shutter},
    murk::Murk,
    particles::Emitter,
    placings::Placings,
    rings::Stirring,
    stillness::Stillness,
    swell::Swell,
    trodden::Trod,
    weather::{Patch, Track, Weather},
    world::{LampProfile, MeshId, SkyPicture, ThrownPicture},
};

const BITS_OF_A_PART: u32 = 32;
const SUNLIGHT_ABOVE_THE_AIR: f32 = 128_000.0;
const KELVIN_OF_THE_SUN: f32 = 5772.0;
const ANGLE_ACROSS_THE_SUN: f32 = 0.0093;
const ANGLE_ACROSS_THE_MOON: f32 = 0.009;
const METRES_ABOVE_THE_SEA: f64 = 200.0;
const NEAREST_ON_SCREEN: f32 = 0.05;
const FARTHEST_PROJECTED: f64 = 1e12;
const STOPS_UNTIL_METERED: f32 = 9.0;
const STOPS_IN_THE_NIGHT: f32 = -3.0;
const LOWEST_STOP_METERED: f32 = -5.0;
const LOWEST_STOP_METERED_OF_A_NIGHT: f32 = -11.0;
const SUN_AT_WHICH_IT_IS_NIGHT: f32 = -16.0;
const NITS_AT_WHITE_FOR_NO_STOPS: f32 = 1.2;
pub const METRES_A_FLAT_EYE_STANDS_BACK: f64 = 1000.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Exposure {
    Held { stops: f32 },
    Metered { brighter: f32 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flat {
    pub high: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub position: DVec3,
    pub toward: Vec3,
    pub up: Vec3,
    pub vertical_field: f32,
    pub exposure: Exposure,
    pub white: Option<f32>,
    pub flat: Option<Flat>,
    pub grade: Grading,
    pub lens: Lens,
    pub shutter: Shutter,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OnScreen {
    pub at: [f32; 2],
    pub metres_ahead: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sightline {
    pub from: DVec3,
    pub toward: Vec3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aside {
    pub toward: [f32; 2],
    pub metres_ahead: f32,
    pub metres_away: f32,
}

impl View {
    #[must_use]
    pub fn drawn(&self) -> Self {
        let Some(flat) = self.flat else {
            return *self;
        };
        let ahead = self.toward.normalize_or(Vec3::NEG_Z).as_dvec3();
        let half = f64::from(flat.high) * 0.5;

        Self {
            position: self.position - ahead * METRES_A_FLAT_EYE_STANDS_BACK,
            vertical_field: (2.0 * (half / METRES_A_FLAT_EYE_STANDS_BACK).atan()) as f32,
            flat: None,
            lens: Lens::NONE,
            ..*self
        }
    }

    #[must_use]
    pub const fn without_a_lens(self) -> Self {
        Self {
            lens: Lens::NONE,
            shutter: Shutter::NONE,
            ..self
        }
    }

    pub(crate) fn metres_to_the_plane(&self) -> f32 {
        self.flat
            .map_or(0.0, |_| METRES_A_FLAT_EYE_STANDS_BACK as f32)
    }

    fn axes(&self) -> [Vec3; 3] {
        let ahead = self.toward.normalize_or(Vec3::NEG_Z);
        let right = ahead.cross(self.up).normalize_or(Vec3::X);

        [right, right.cross(ahead), ahead]
    }

    pub fn aside(&self, place: DVec3) -> Aside {
        let drawn = self.drawn();
        let between = (place - drawn.position).as_vec3();

        let [right, up, ahead] = drawn.axes().map(|axis| between.dot(axis));

        Aside {
            toward: [right, -up],
            metres_ahead: ahead,
            metres_away: between.length(),
        }
    }

    pub fn on_screen(&self, place: DVec3, size: Size) -> Option<OnScreen> {
        let shown = self.projected(place, [size.width, size.height].map(|side| side as f32));

        (shown.metres_ahead > NEAREST_ON_SCREEN).then_some(shown)
    }

    pub fn projected(&self, place: DVec3, [wide, high]: [f32; 2]) -> OnScreen {
        let drawn = self.drawn();
        let farthest = DVec3::splat(FARTHEST_PROJECTED);

        let between = (place - drawn.position).clamp(-farthest, farthest);
        let [right, up, ahead] = drawn.axes().map(|axis| between.dot(axis.as_dvec3()));

        let slope = f64::from(high) * 0.5
            / (f64::from((drawn.vertical_field * 0.5).tan())
                * ahead.abs().max(f64::from(NEAREST_ON_SCREEN)));
        let kept = |pixels: f64| pixels.clamp(-FARTHEST_PROJECTED, FARTHEST_PROJECTED) as f32;

        OnScreen {
            at: [
                kept(f64::from(wide) * 0.5 + right * slope),
                kept(f64::from(high) * 0.5 - up * slope),
            ],
            metres_ahead: ahead as f32,
        }
    }

    pub fn sightline(&self, at: [f32; 2], [wide, high]: [f32; 2]) -> Sightline {
        let drawn = self.drawn();
        let [right, up, ahead] = drawn.axes();
        let slopes = (drawn.vertical_field * 0.5).tan() / (high * 0.5);
        let aside = [(at[0] - wide * 0.5) * slopes, (at[1] - high * 0.5) * slopes];

        Sightline {
            from: drawn.position,
            toward: (ahead + right * aside[0] - up * aside[1]).normalize_or(ahead),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Pose(Posed);

#[derive(Clone, Debug)]
enum Posed {
    ByJoints(Jointed),
    ByWaves(Swell),
}

#[derive(Clone, Debug, Default)]
struct Jointed {
    joints: Arc<[[[f32; 4]; 3]]>,
    weights: Arc<[f32]>,
    pivots: Arc<[Vec3]>,
    keeps_volume: f32,
}

impl PartialEq for Jointed {
    fn eq(&self, other: &Self) -> bool {
        (Arc::ptr_eq(&self.joints, &other.joints) || self.joints == other.joints)
            && (Arc::ptr_eq(&self.weights, &other.weights) || self.weights == other.weights)
            && (Arc::ptr_eq(&self.pivots, &other.pivots) || self.pivots == other.pivots)
            && self.keeps_volume.to_bits() == other.keeps_volume.to_bits()
    }
}

impl PartialEq for Pose {
    fn eq(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (Posed::ByJoints(one), Posed::ByJoints(other)) => one == other,
            (Posed::ByWaves(one), Posed::ByWaves(other)) => one == other,
            _ => false,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Placing {
    pub whose: u64,
    pub mesh: MeshId,
    pub turned: Mat3,
    pub at: DVec3,
    pub pose: Option<Pose>,
    pub stillness: Stillness,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cone {
    pub inner: f32,
    pub outer: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lamp {
    pub at: DVec3,
    pub toward: Vec3,
    pub candela: Vec3,
    pub radius: f32,
    pub cone: Option<Cone>,
    pub pattern: Option<Pattern>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pattern {
    pub right: Vec3,
    pub picture: Option<ThrownPicture>,
    pub profile: Option<LampProfile>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sky {
    pub toward_the_sun: Vec3,
    pub lux_above_the_air: f32,
    pub kelvin: f32,
    pub angle_across_the_sun: f32,
    pub haze: f32,
    pub ground_reflectance: f32,
    pub above_the_sea: f64,
    pub moon: Option<Moon>,
    pub stars: Option<Stars>,
    pub picture: Option<PicturedSky>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PicturedSky {
    pub picture: SkyPicture,
    pub nits: f32,
    pub turned: f32,
    pub sun: Option<PicturedSun>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PicturedSun {
    pub toward: Vec3,
    pub lux: Vec3,
    pub angle_across: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moon {
    pub toward: Vec3,
    pub angle_across: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stars {
    pub brightness: f32,
    pub turned: Quat,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fog {
    pub lost_a_metre: f32,
    pub reflects: Vec3,
    pub forward: f32,
    pub level: f64,
    pub thins_over: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Scene<'a> {
    pub placings: &'a Placings,
    pub crowds: &'a [Crowd],
    pub trod: &'a [Trod],
    pub wind: Option<Wind>,
    pub stirring: Option<Stirring<'a>>,
    pub lamps: &'a [Lamp],
    pub sky: Sky,
    pub fog: Option<Fog>,
    pub murks: &'a [Murk],
    pub emitters: &'a [Emitter],
    pub decals: &'a [Decal],
    pub clouds: Option<Clouds>,
    pub weather: Option<Weather>,
    pub patches: &'a [Patch],
    pub tracks: Option<&'a Arc<[Track]>>,
    pub grain: f32,
}

impl Lamp {
    pub(crate) fn profile(&self) -> Option<LampProfile> {
        self.pattern.and_then(|pattern| pattern.profile)
    }

    pub(crate) fn shines_within(&self) -> Option<f32> {
        let of_the_cone = self.cone.map(|cone| cone.outer);
        let of_the_profile = self.profile().map(|profile| profile.throws.within);

        of_the_cone
            .into_iter()
            .chain(of_the_profile)
            .reduce(f32::min)
            .filter(|within| *within < PI)
    }

    pub(crate) fn throws_the_same_as(&self, other: &Self) -> bool {
        let thrown = |lamp: &Self| {
            lamp.pattern
                .map(|pattern| (pattern.picture, pattern.profile))
        };

        thrown(self) == thrown(other)
    }
}

impl Placing {
    pub const fn thing(&self) -> u32 {
        (self.whose >> BITS_OF_A_PART) as u32
    }
}

impl Pose {
    const UNMOVED: [[f32; 4]; 3] = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
    ];

    pub fn of(joints: impl IntoIterator<Item = [[f32; 4]; 3]>) -> Self {
        Self(Posed::ByJoints(Jointed {
            joints: joints
                .into_iter()
                .map(|rows| {
                    if rows.iter().flatten().all(|part| part.is_finite()) {
                        rows
                    } else {
                        Self::UNMOVED
                    }
                })
                .collect(),
            ..Jointed::default()
        }))
    }

    pub const fn swelling(swell: Swell) -> Self {
        Self(Posed::ByWaves(swell))
    }

    pub(crate) const fn swell(&self) -> Option<&Swell> {
        match &self.0 {
            Posed::ByWaves(swell) => Some(swell),
            Posed::ByJoints(_) => None,
        }
    }

    const fn jointed(&self) -> Option<&Jointed> {
        match &self.0 {
            Posed::ByJoints(jointed) => Some(jointed),
            Posed::ByWaves(_) => None,
        }
    }

    fn with(self, changed: impl FnOnce(Jointed) -> Jointed) -> Self {
        match self.0 {
            Posed::ByJoints(jointed) => Self(Posed::ByJoints(changed(jointed))),
            Posed::ByWaves(_) => self,
        }
    }

    #[must_use]
    pub fn weighed(self, weights: impl IntoIterator<Item = f32>) -> Self {
        self.with(|jointed| Jointed {
            weights: weights
                .into_iter()
                .map(|weight| if weight.is_finite() { weight } else { 0.0 })
                .collect(),
            ..jointed
        })
    }

    #[must_use]
    pub fn keeping_volume(self, share: f32, pivots: &Arc<[Vec3]>) -> Self {
        self.with(|jointed| Jointed {
            keeps_volume: if share.is_nan() {
                0.0
            } else {
                share.clamp(0.0, 1.0)
            },
            pivots: Arc::clone(pivots),
            ..jointed
        })
    }

    pub(crate) fn volume_kept(&self) -> f32 {
        self.jointed().map_or(0.0, |jointed| jointed.keeps_volume)
    }

    pub(crate) fn pivot(&self, joint: usize) -> Vec3 {
        self.jointed()
            .and_then(|jointed| jointed.pivots.get(joint).copied())
            .filter(|pivot| pivot.is_finite())
            .unwrap_or(Vec3::ZERO)
    }

    pub(crate) fn weights(&self) -> &[f32] {
        self.jointed().map_or(&[], |jointed| &jointed.weights)
    }

    pub(crate) fn joint(&self, index: usize) -> [[f32; 4]; 3] {
        self.jointed()
            .and_then(|jointed| jointed.joints.get(index).copied())
            .unwrap_or(Self::UNMOVED)
    }
}

impl Default for Sky {
    fn default() -> Self {
        Self {
            toward_the_sun: Vec3::new(0.4, 0.8, 0.3).normalize(),
            lux_above_the_air: SUNLIGHT_ABOVE_THE_AIR,
            kelvin: KELVIN_OF_THE_SUN,
            angle_across_the_sun: ANGLE_ACROSS_THE_SUN,
            haze: 1.0,
            ground_reflectance: 0.3,
            above_the_sea: METRES_ABOVE_THE_SEA,
            moon: None,
            stars: None,
            picture: None,
        }
    }
}

impl Default for Moon {
    fn default() -> Self {
        Self {
            toward: Vec3::Y,
            angle_across: ANGLE_ACROSS_THE_MOON,
        }
    }
}

impl Default for Stars {
    fn default() -> Self {
        Self {
            brightness: 1.0,
            turned: Quat::IDENTITY,
        }
    }
}

impl Sky {
    pub(crate) fn beyond_its_picture(self) -> Self {
        Self {
            picture: None,
            ..self
        }
    }

    pub(crate) fn as_shown(self) -> Self {
        let Some(shown) = self.picture else {
            return self;
        };

        let passed_over = Self {
            moon: None,
            stars: None,
            ..self
        };

        match shown.sun {
            Some(sun) => Self {
                toward_the_sun: sun.toward,
                lux_above_the_air: sun.lux.max_element(),
                angle_across_the_sun: sun.angle_across,
                ..passed_over
            },

            None => passed_over,
        }
    }

    pub(crate) fn shows_a_sun_of_its_picture(&self) -> bool {
        self.picture.is_some_and(|shown| shown.sun.is_some())
    }

    fn has_a_night(&self) -> bool {
        self.moon.is_some() || self.stars.is_some()
    }

    pub(crate) fn lowest_stop_metered(&self) -> f32 {
        if self.has_a_night() {
            LOWEST_STOP_METERED_OF_A_NIGHT
        } else {
            LOWEST_STOP_METERED
        }
    }

    fn stops_until_metered(&self) -> f32 {
        if !self.has_a_night() {
            return STOPS_UNTIL_METERED;
        }

        let height = self
            .toward_the_sun
            .normalize_or(Vec3::Y)
            .y
            .asin()
            .to_degrees();

        (STOPS_IN_THE_NIGHT + (height - SUN_AT_WHICH_IT_IS_NIGHT).ceil())
            .clamp(STOPS_IN_THE_NIGHT, STOPS_UNTIL_METERED)
    }
}

impl Exposure {
    fn stops_under(self, sky: &Sky) -> f32 {
        match self {
            Self::Held { stops } => stops,
            Self::Metered { .. } => sky.stops_until_metered(),
        }
    }

    pub(crate) fn against_the_metered(self, sky: &Sky) -> f32 {
        (STOPS_UNTIL_METERED - self.stops_under(sky)).exp2()
    }

    pub(crate) fn while_tracing(self, sky: &Sky) -> f32 {
        1.0 / (NITS_AT_WHITE_FOR_NO_STOPS * self.stops_under(sky).exp2())
    }
}

#[cfg(test)]
mod tests {
    use glam::{DVec3, Vec3};
    use laurus_platform::Size;

    use super::{Exposure, Flat, Grading, Lens, Shutter, View};

    #[test]
    fn a_flat_view_shows_as_many_metres_as_it_says_whatever_stands_a_little_before_or_behind() {
        let view = View {
            position: DVec3::new(4.0, 2.0, 0.0),
            toward: Vec3::NEG_Z,
            up: Vec3::Y,
            vertical_field: 1.0,
            exposure: Exposure::Metered { brighter: 0.0 },
            white: None,
            flat: Some(Flat { high: 8.0 }),
            grade: Grading::NONE,
            lens: Lens::NONE,
            shutter: Shutter::NONE,
        };
        let size = Size {
            width: 1600,
            height: 900,
        };

        let at = |place: DVec3| view.on_screen(place, size).expect("on the screen").at;

        let top = at(DVec3::new(4.0, 6.0, 0.0));
        let corner = at(DVec3::new(4.0 - 8.0 * 16.0 / 9.0 * 0.5, -2.0, 0.0));
        let behind = at(DVec3::new(0.0, 0.0, -0.5));
        let on_the_plane = at(DVec3::new(0.0, 0.0, 0.0));

        assert!(
            (top[0] - 800.0).abs() < 1e-2 && top[1].abs() < 1e-2,
            "{top:?}"
        );
        assert!(
            corner[0].abs() < 1e-2 && (corner[1] - 900.0).abs() < 1e-2,
            "{corner:?}"
        );
        assert!(
            (behind[0] - on_the_plane[0]).abs() < 0.5 && (behind[1] - on_the_plane[1]).abs() < 0.5,
            "{behind:?} {on_the_plane:?}"
        );
        assert_eq!(view.drawn().drawn(), view.drawn());
        assert!(view.drawn().position.z > 999.0);
    }
}
