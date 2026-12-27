use std::{
    cell::OnceCell, collections::BTreeMap, f32::consts::TAU, mem, sync::Arc, time::Duration,
};

use glam::{DVec3, Mat3, Mat4, Quat, Vec2, Vec3, Vec4};
use laurus_color::ImageDescription;
use laurus_core::Grid;
use laurus_platform::Size;
use laurus_vk::{Format, Kept, Records, Shared};

use crate::{
    air::Heavens,
    berths::{Berths, Dressed, Sent},
    bodies::{Bodies, Posing},
    boughs::folded,
    clouds::{Clouding, Clouds, Overcast},
    crowd::{BedId, Crowd, Standing, Wind, shares},
    culling::{Culls, Cuts, Judging, Remembered, SLOTS_OF_A_GROUP, Sorted},
    decals::{Decal, Decals, DecalsDrawn, Said, SeenFrom},
    display::display_seen_under,
    error::{Error, Result},
    focusing::pixels_of_a_slope,
    grading::Grading,
    heavens::{Charted, Overhead},
    kindled::{Kindled, Kindles},
    lampward::{Mapped, Maps, Throwing, Wanting},
    lasting::Lasting,
    lens::{Lens, Shutter},
    lights::Lighting,
    murk::{Murk, nearest},
    particles::{Berth, Emitter, Lately, ParticlesDrawn, Seen, Wafted, those_shown},
    placings::{Edition, Placings},
    probes::{Probed, Probes, Standing as ProbedFrom, Stirred},
    reveal::Reveal,
    rings::{NO_RINGS, Ringing, Rings, Shown as RingsShown, cell_under},
    scene::{Exposure, Fog, Lamp, PicturedSky, Placing, Scene, Sky, View},
    shaders,
    shone::{self, Lamplit, LampsLit, Shone, matters_within},
    stood::{Ball, Disturbed, Moved, Stood, Strewing},
    strip::Strides,
    sunward::Sunward,
    swell::{Tide, gusting, part_of_the_round, raised_over},
    trodden::{Listed, Treading, Treads, Trod, those_near},
    wanted::{Heeded, Tells, Wants},
    weather::{Lookout, Patch, Patches, Roofed, Roofs, Track, Tracked, Weather},
    world::{MeshId, NO_TEXTURE, Stock, Uncommon, Watching, World},
};

const MOST_STANDING: u32 = (1 << 24) - 1;
const METRES_A_PLACE_IS_WRAPPED_AT: f64 = 8192.0;
const IS_CUT: u32 = 1 << 31;
const PIXELS_TOLD_APART: f32 = 1.0;
const IS_A_SPRIG: u32 = 1 << 30;
pub(crate) const NEAREST: f32 = 0.02;
const LEAST_RADIUS_OF_A_LAMP: f32 = 1e-3;
const SECONDS_AN_EYE_TAKES: f32 = 0.35;
const CLEAR: Fog = Fog {
    lost_a_metre: 0.0,
    reflects: Vec3::ZERO,
    forward: 0.0,
    level: 0.0,
    thins_over: f32::INFINITY,
};
const HALTON: [u32; 2] = [2, 3];
const NEVER_REACHED: f32 = 2.0;
const COSINE_THE_SUN_TURNS_UNHEEDED: f32 = 0.999;
const METRES_A_LAMP_MOVES_UNHEEDED: f64 = 0.25;
const SHARE_BRIGHTER_UNHEEDED: f32 = 0.25;
const MOST_LAMPS_THAT_CHANGE_APART: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turns {
    All,
    EveryOther,
    OneInFour,
}

impl Turns {
    const fn frames(self) -> u32 {
        match self {
            Self::All => 1,
            Self::EveryOther => 2,
            Self::OneInFour => 4,
        }
    }

    const fn over(self, size: Size) -> Size {
        let Size { width, height } = size;

        match self {
            Self::All => size,
            Self::EveryOther => Size {
                width: width.div_ceil(2),
                height,
            },
            Self::OneInFour => Size {
                width: width.div_ceil(2),
                height: height.div_ceil(2),
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Traced(u32);

impl Traced {
    const PARTS: u32 = 100;
    const LEAST: u32 = 25;
    pub const WHOLE: Self = Self(Self::PARTS);

    pub const fn percent_of_each_side(percent: u32) -> Self {
        if percent < Self::LEAST {
            Self(Self::LEAST)
        } else if percent > Self::PARTS {
            Self::WHOLE
        } else {
            Self(percent)
        }
    }

    fn of(self, size: Size) -> Size {
        let [width, height] = [size.width, size.height].map(|across| {
            (u64::from(across) * u64::from(self.0)).div_ceil(u64::from(Self::PARTS)) as u32
        });

        Size { width, height }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lit {
    #[default]
    Traced,
    Rasterized,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Effort {
    pub bounces: u32,
    pub candidates: u32,
    pub brightest: f32,
    pub turns: Turns,
    pub traced: Traced,
    pub reconstructed: bool,
    pub lit: Lit,
}

impl Effort {
    pub const LIVE: Self = Self {
        bounces: 3,
        candidates: 4,
        brightest: 10.0,
        turns: Turns::EveryOther,
        traced: Traced::WHOLE,
        reconstructed: true,
        lit: Lit::Traced,
    };
    pub const REFERENCE: Self = Self {
        bounces: 8,
        candidates: 16,
        brightest: 25.0,
        turns: Turns::All,
        traced: Traced::WHOLE,
        reconstructed: false,
        lit: Lit::Traced,
    };

    const fn however_hurried(self) -> Self {
        Self {
            turns: Turns::All,
            traced: Traced::WHOLE,
            ..self
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Shot<'a> {
    pub scene: Scene<'a>,
    pub view: View,
    pub effort: Effort,
    pub size: Size,
    pub since_the_last: Duration,
    pub reveals: Option<Reveal>,
}

#[derive(Clone, Debug, PartialEq)]
struct Looked {
    view: View,
    shown: Size,
    placings: Edition,
    crowds: Vec<Crowd>,
    trod: Vec<Trod>,
    wind: Option<Wind>,
    rings: Option<RingsShown>,
    lamps: Vec<Lamp>,
    sky: Sky,
    fog: Option<Fog>,
    murks: Vec<Murk>,
    emitters: Vec<Emitter>,
    decals: Arc<[Decal]>,
    clouds: Option<Clouds>,
    weather: Option<Weather>,
    patches: Vec<Patch>,
    tracks: Option<Arc<[Track]>>,
    effort: Effort,
    seconds: Option<f32>,
}

fn what_codes_ask(world: &World, eye: DVec3) -> Vec<u8> {
    let stands = eye.map(|metres| metres.rem_euclid(METRES_A_PLACE_IS_WRAPPED_AT));
    let seconds = world.seconds_shown().unwrap_or_default();

    stands
        .as_vec3()
        .to_array()
        .into_iter()
        .chain([seconds])
        .flat_map(f32::to_ne_bytes)
        .chain(world.most_textures().to_ne_bytes())
        .collect()
}

fn shows_another_picture(now: Option<PicturedSky>, had: Option<PicturedSky>) -> bool {
    let Some((now, had)) = now.zip(had) else {
        return now.is_some() != had.is_some();
    };

    let turned = now.turned - had.turned;

    now.picture != had.picture
        || !is_about(now.nits, had.nits)
        || turned.cos() < COSINE_THE_SUN_TURNS_UNHEEDED
}

impl Looked {
    fn is_lit_otherwise_than(&self, before: &Self) -> bool {
        let (now, had) = (&self.sky, &before.sky);

        let is_as_bright = is_about(now.lux_above_the_air, had.lux_above_the_air);
        let has_turned = now
            .toward_the_sun
            .normalize_or_zero()
            .dot(had.toward_the_sun.normalize_or_zero())
            < COSINE_THE_SUN_TURNS_UNHEEDED;

        !is_as_bright
            || has_turned
            || self.clouds.is_some() != before.clouds.is_some()
            || shows_another_picture(now.picture, had.picture)
    }

    fn lamps_that_changed(&self, before: &Self, wanting: &[Wanting]) -> Vec<Ball> {
        let has_changed = |lamp: &Lamp, had: Option<&Lamp>| {
            had.is_none_or(|had| {
                !is_about(lamp.candela.max_element(), had.candela.max_element())
                    || lamp.at.distance_squared(had.at) > METRES_A_LAMP_MOVES_UNHEEDED.powi(2)
                    || !lamp.throws_the_same_as(had)
            })
        };
        let gone = before
            .lamps
            .iter()
            .skip(self.lamps.len())
            .map(|lamp| (lamp, wanting.first().map_or(0.0, |wanting| wanting.reach)));

        self.lamps
            .iter()
            .zip(wanting)
            .enumerate()
            .filter(|(number, (lamp, _))| has_changed(lamp, before.lamps.get(*number)))
            .map(|(_, (lamp, wanting))| (lamp, wanting.reach))
            .chain(gone)
            .map(|(lamp, reach)| Ball {
                centre: lamp.at,
                radius: matters_within(reach),
            })
            .collect()
    }

    fn stirs<'a>(
        &self,
        (before, by): (Option<&Self>, &'a Disturbed),
        wanting: &[Wanting],
    ) -> Stirred<'a> {
        let Some(before) = before else {
            return Stirred {
                by,
                lamps: Vec::new(),
                is_lit_otherwise: false,
                is_still: false,
            };
        };
        let lamps = self.lamps_that_changed(before, wanting);

        Stirred {
            is_lit_otherwise: self.is_lit_otherwise_than(before)
                || lamps.len() > MOST_LAMPS_THAT_CHANGE_APART,
            is_still: by.is_nothing()
                && self.lamps == before.lamps
                && self.sky == before.sky
                && self.fog == before.fog
                && self.murks == before.murks
                && self.clouds == before.clouds
                && self.lies_as(before)
                && self.wind == before.wind,
            lamps,
            by,
        }
    }

    fn lies_as(&self, before: &Self) -> bool {
        self.tracks == before.tracks
            && self.patches == before.patches
            && match (&self.weather, &before.weather) {
                (Some(now), Some(before)) => now.lies_as(before),
                (now, before) => now.is_none() && before.is_none(),
            }
    }

    fn strewing(&self) -> Strewing<'_> {
        Strewing {
            crowds: &self.crowds,
            wind: self.wind.as_ref(),
            eye: self.view.position,
            trod: &self.trod,
        }
    }
}

#[derive(Default)]
pub struct Eye {
    pub(crate) mean: Kept,
    pub(crate) squares: Kept,
    pub(crate) metered: Kept,
    pub(crate) strides: Option<Strides>,
    pub(crate) lasting: Lasting,
    pub(crate) seen: Remembered,
    pub(crate) rays: Kept,
    pub(crate) bodies: Bodies,
    pub(crate) rings: Rings,
    pub(crate) charted: Charted,
    pub(crate) berths: Berths,
    pub(crate) maps: Maps,
    pub(crate) probes: Arc<Probes>,
    pub(crate) wants: Wants,
    tells: Tells,
    sharpened: u64,
    stood: Stood,
    known: Option<Known>,
    pub(crate) clouding: Clouding,
    before: Option<Looked>,
    traced_before: Option<Size>,
    has_jumped: bool,
    settled: u32,
    rays_counted: u32,
    index: u32,
    pub(crate) adrift: Berth,
    pub(crate) roofs: Roofs,
    tracked: Option<Tracked>,
    decals: Decals,
    leaves_patches_out: bool,
    lighting: Lighting,
    lights_numbered: u32,
    lights_seen: u32,
    next_to_ask: u32,
    culls: Option<Culls>,
    cuts: Option<Cuts>,
    most_listed_apart: Option<u32>,
    strewn_before: BTreeMap<(u64, BedId), Standing>,
}

#[derive(Clone)]
struct Known {
    meshes: Edition,
    stock: Stock,
    reshaped: u64,
    most: Sorted,
    waters: u32,
    are_panes: bool,
    let_light_through: bool,
    uncommon: Uncommon,
}

impl Known {
    fn of(placings: &Placings, world: &World) -> Result<Self> {
        let mut most = Sorted::default();
        let mut waters: u32 = 0;
        let mut are_panes = false;
        let mut let_light_through = false;

        for (mesh, count) in placings.meshes() {
            let mesh = world.mesh(*mesh)?;

            most.counts(world.is_cut(mesh.material), mesh.count, (*count, 1));

            if world.is_waved(mesh.material) {
                waters = waters.saturating_add(*count);
            }

            are_panes |= world.is_a_pane(mesh.material);
            let_light_through |= world.lets_light_through(mesh.material);

            if let Some(clustered) = mesh.clustered() {
                most.counts_clusters(world.is_cut(mesh.material), clustered, *count);
            }
        }

        Ok(Self {
            meshes: placings.edition_of_the_meshes(),
            stock: world.stock(),
            reshaped: world.reshaped(),
            most,
            waters,
            are_panes,
            let_light_through,
            uncommon: world.shows_what_is_uncommon(),
        })
    }

    fn is_still_so(&self, placings: &Placings, world: &World) -> bool {
        self.meshes == placings.edition_of_the_meshes()
            && self.stock == world.stock()
            && self.reshaped == world.reshaped()
    }
}

pub(crate) struct Readied {
    pub frame: Shared,
    pub clip_from_world_held_still: [[f32; 4]; 4],
    pub dome: Shared,
    pub overhead: Overhead,
    pub exposure: f32,
    pub exposure_before: f32,
    pub lowest_stop: f32,
    pub shows_stars: bool,
    pub sees_panes: bool,
    pub shows: Uncommon,
    pub stains: bool,
    pub are_waters_met: bool,
    pub throws_patterns: bool,
    pub from: [DVec3; 2],
    pub sent: Sent,
    pub overcast: Option<Overcast>,
    murky: bool,
    pub lights: Shared,
    pub boughs: Shared,
    pub lamps: Shared,
    pub shone: Option<Shone>,
    pub probed: Option<Probed>,
    pub lamplit: Option<Lamplit>,
    pub wafted: Option<Wafted>,
    pub particles: ParticlesDrawn,
    pub lookout: Option<Lookout>,
    pub tracked: Option<Tracked>,
    pub decals: Said,
    pub decals_drawn: DecalsDrawn,
    pub strewn: Option<Strewn>,
    pub written: OnceCell<Written>,
    pub roofed: OnceCell<Roofed>,
    pub judging: Judging,
    pub posing: Posing,
    pub ringing: Option<Ringing>,
    pub size: Size,
    pub size_before: Size,
    pub shown: Size,
    pub jitter: [f32; 2],
    pub settled: u32,
    pub counts_rays: bool,
    pub rays_remembered: u32,
    index: u32,
    pub follows: bool,
    pub same_lights: bool,
    lights_numbered: u32,
    pub share_of_new_light: f32,
    pub since_the_last: Duration,
    pub reveals: Option<Reveal>,
    pub held_for: Shared,
    pub heeded: Option<Heeded>,
    looked: Looked,
    grain: f32,
    grade: Option<shaders::Grade>,
    lens: Option<Lens>,
    shutter: Option<Shutter>,
}

pub(crate) struct Strewn {
    pub crowds: Vec<u8>,
    pub details: Vec<u8>,
    pub shares: Vec<u8>,
    pub trod: Vec<u8>,
    pub blows: [f32; 2],
    pub meshes: Vec<MeshId>,
    pub standing: Vec<Standing>,
}

#[derive(Clone, Copy)]
pub(crate) struct Written {
    pub instances: Records,
}

pub(crate) struct Basis {
    pub forward: Vec3,
    pub right: Vec3,
    pub down: Vec3,
    pub tangents: Vec2,
}

pub(crate) const fn fogged_over(size: Size) -> Size {
    Size {
        width: size.width.div_ceil(2),
        height: size.height.div_ceil(2),
    }
}

fn is_about(one: f32, other: f32) -> bool {
    (one - other).abs() <= one.abs().max(other.abs()) * SHARE_BRIGHTER_UNHEEDED
}

fn radical(mut index: u32, base: u32) -> f32 {
    let mut share = 1.0;
    let mut sum = 0.0;

    while index > 0 {
        share /= base as f32;
        sum += share * (index % base) as f32;
        index /= base;
    }

    sum
}

fn share_of_new_light(since_the_last: Duration) -> f32 {
    1.0 - (-since_the_last.as_secs_f32() / SECONDS_AN_EYE_TAKES).exp()
}

#[derive(Clone, Copy)]
struct Leaving {
    aside: Vec3,
    sheared: Vec2,
}

impl Basis {
    fn leaves(&self, lens: &Lens, (view, size): (&View, Size), number: u32) -> Leaving {
        let from = lens.point(number);
        let slope = pixels_of_a_slope(view, size);

        Leaving {
            aside: self.right * from.x + self.down * from.y,
            sheared: from * lens.per_metre_in_focus() * slope,
        }
    }

    fn of(view: &View, size: Size) -> Self {
        let forward = view.toward.normalize_or(Vec3::NEG_Z);
        let right = forward
            .cross(view.up)
            .try_normalize()
            .unwrap_or_else(|| forward.any_orthonormal_vector());
        let tall = (view.vertical_field * 0.5).tan();
        let wide = tall * size.width as f32 / size.height as f32;

        Self {
            forward,
            right,
            down: forward.cross(right),
            tangents: Vec2::new(wide, tall),
        }
    }

    fn clip_from_world(&self, shift: Vec2) -> Mat4 {
        let rows = [
            (self.right / self.tangents.x + self.forward * shift.x).extend(0.0),
            (self.down / self.tangents.y + self.forward * shift.y).extend(0.0),
            Vec4::new(0.0, 0.0, 0.0, NEAREST),
            self.forward.extend(0.0),
        ];

        Mat4::from_cols(rows[0], rows[1], rows[2], rows[3]).transpose()
    }
}

pub fn stood(placing: &Placing, grid: &Grid, from: DVec3) -> [[f32; 4]; 3] {
    let at = (placing.at - from).as_vec3() + placing.turned * Vec3::from(grid.centre);
    let scaled = placing.turned * Mat3::from_diagonal(Vec3::splat(grid.half));

    [0, 1, 2].map(|row| {
        let part = scaled.row(row);

        [part.x, part.y, part.z, at[row]]
    })
}

pub fn in_columns(rows: &[[f32; 4]; 3]) -> [[f32; 3]; 4] {
    [0, 1, 2, 3].map(|column| [0, 1, 2].map(|row| rows[row][column]))
}

fn written(world: &World, lamp: &Lamp, from: DVec3) -> Result<shaders::Lamp> {
    let (cosine_of_the_edge, sharpness) = lamp.cone.map_or((-2.0, 1.0), |cone| {
        let edge = cone.outer.cos();

        (edge, 1.0 / (cone.inner.cos() - edge).max(1e-4))
    });

    let words = lamp
        .pattern
        .map(|pattern| world.words_of_the_pattern(&pattern))
        .transpose()?;
    let toward = lamp.toward.normalize_or(Vec3::NEG_Y);
    let rightward = lamp.pattern.map_or(0, |pattern| {
        folded(
            pattern
                .right
                .reject_from_normalized(toward)
                .try_normalize()
                .unwrap_or_else(|| toward.any_orthonormal_vector()),
        )
    });

    Ok(shaders::Lamp {
        position: (lamp.at - from).as_vec3().to_array(),
        radius: lamp.radius.max(LEAST_RADIUS_OF_A_LAMP),
        candela: lamp.candela.to_array(),
        cosine_of_the_edge,
        toward: toward.to_array(),
        sharpness,
        along: 1.0,
        across: 1.0,
        spanned: 0.0,
        glows: 0,
        rightward,
        picture: words.map_or(NO_TEXTURE, |words| words.picture),
        profile: words.map_or(NO_TEXTURE, |words| words.profile),
        laid: words.map_or(0, |words| words.laid),
    })
}

fn crowd_before<'a>(before: &'a [Crowd], number: usize, crowd: &'a Crowd) -> &'a Crowd {
    let same = |was: &&Crowd| was.whose == crowd.whose && was.bed == crowd.bed;

    before
        .get(number)
        .filter(same)
        .or_else(|| before.iter().find(same))
        .unwrap_or(crowd)
}

fn strewn(
    world: &World,
    (looked, before): (&Looked, &Looked),
    [from, from_before]: [DVec3; 2],
    stood: &BTreeMap<(u64, BedId), Standing>,
    judging: &mut Judging,
) -> Result<Option<Strewn>> {
    let mut slots = u64::from(judging.slots);
    let mut listed = 0_u64;
    let mut strewn = Strewn {
        crowds: Vec::new(),
        details: Vec::new(),
        shares: Vec::new(),
        trod: Vec::new(),
        blows: looked.wind.as_ref().map_or([0.0; 2], Wind::leans),
        meshes: Vec::new(),
        standing: Vec::with_capacity(looked.crowds.len()),
    };

    let mut treads = Treads::default();
    let treading = [(looked, from), (before, from_before)]
        .map(|(seen, from)| Treading::seen_from(&seen.trod, from));

    for (number, crowd) in looked.crowds.iter().enumerate() {
        let bed = world.bed(crowd.bed)?;
        let count = crowd.standing(bed, from);

        if count == 0 {
            continue;
        }

        let standing = Standing {
            whose: crowd.whose,
            bed: crowd.bed,
            first_slot: slots.min(u64::from(u32::MAX)) as u32,
            count,
            first_detail: strewn.meshes.len() as u32,
        };

        for detail in crowd.details.all() {
            let mesh = world.mesh(detail.mesh)?;
            let is_cut = world.is_cut(mesh.material);
            let number = strewn.meshes.len() as u32;

            let kind = IS_A_SPRIG | number | if is_cut { IS_CUT } else { 0 };
            let detailed = shaders::Detailed {
                first_index: mesh.first_index(),
                indices: mesh.count,
                first_listed: listed.min(u64::from(u32::MAX)) as u32,
                is_cut: u32::from(is_cut),
            };

            strewn.details.extend(detail.written(mesh, kind).bytes());
            strewn.meshes.push(detail.mesh);
            judging.details.extend(detailed.bytes());
            judging.most.counts(is_cut, mesh.count, (1, count));
            listed += u64::from(count);
        }

        let was = crowd_before(&before.crowds, number, crowd);
        let ball = (crowd.yields > 0.0).then(|| crowd.ball(world)).flatten();
        let trod = treading
            .each_ref()
            .map(|treading| ball.map_or(Listed::default(), |ball| treads.over(&ball, treading)));

        let written = crowd.written(
            bed,
            (&standing, stood.get(&(crowd.whose, crowd.bed))),
            [from, from_before],
            was,
            [looked.wind.as_ref(), before.wind.as_ref()],
            trod,
        );

        strewn.crowds.extend(written.bytes());
        strewn.standing.push(standing);
        slots += u64::from(count).next_multiple_of(u64::from(SLOTS_OF_A_GROUP));
    }

    if slots.max(listed) > u64::from(MOST_STANDING) {
        return Err(Error::TooManyStand {
            asked: slots.max(listed),
            most: MOST_STANDING,
        });
    }

    judging.slots = slots as u32;
    judging.listed = listed as u32;
    strewn.shares = shares(&strewn.standing);
    strewn.trod = treads.bytes();

    Ok((!strewn.standing.is_empty()).then_some(strewn))
}

impl Readied {
    pub const fn view(&self) -> &View {
        &self.looked.view
    }

    pub fn whose(&self, placings: &Placings, number: u32) -> Option<u64> {
        placings
            .get(number)
            .map(|placing| placing.whose)
            .or_else(|| {
                self.strewn
                    .as_ref()?
                    .standing
                    .iter()
                    .rfind(|standing| number >= standing.first_slot)
                    .map(|standing| standing.whose)
            })
    }

    pub const fn index(&self) -> u32 {
        self.index
    }

    const fn was_held_to_no_meter(&self) -> bool {
        self.index == 0
            && matches!(self.looked.view.exposure, Exposure::Metered { .. })
            && matches!(self.looked.effort.lit, Lit::Traced)
    }

    pub const fn grain(&self) -> f32 {
        self.grain
    }

    pub const fn grade(&self) -> Option<&shaders::Grade> {
        self.grade.as_ref()
    }

    pub const fn lens(&self) -> Option<&Lens> {
        self.lens.as_ref()
    }

    pub const fn shutter(&self) -> Option<&Shutter> {
        self.shutter.as_ref()
    }

    pub fn display(&self, pixels: &ImageDescription) -> Option<shaders::Display> {
        let white = self.view().white.filter(|_| self.grade.is_none());

        display_seen_under(pixels, white)
    }

    pub fn lamps_lit(&self) -> Option<LampsLit> {
        self.shone.as_ref().map(|shone| shone.told)
    }

    pub const fn traced_over(&self) -> Size {
        self.looked.effort.turns.over(self.size)
    }

    pub const fn fogged_over(&self) -> Size {
        fogged_over(self.size)
    }

    pub const fn sees_fog(&self) -> bool {
        self.looked.fog.is_some() || self.murky
    }

    pub const fn reconstructs(&self) -> bool {
        self.looked.effort.reconstructed
    }

    pub const fn format_of_the_light(&self) -> Format {
        if self.reconstructs() {
            Format::FourHalves
        } else {
            Format::FourFloats
        }
    }
}

pub(crate) fn written_lamps<'a>(
    world: &World,
    lamps: impl IntoIterator<Item = &'a Lamp>,
    from: DVec3,
    exposure: f32,
) -> Result<Vec<u8>> {
    let mut all = Vec::new();

    for lamp in lamps {
        let mut lamp = written(world, lamp, from)?;

        lamp.candela = lamp.candela.map(|part| part * exposure);
        all.extend(lamp.bytes());
    }

    if all.is_empty() {
        all.extend(shaders::Lamp::ZEROED.bytes());
    }

    Ok(all)
}

fn told_apart_a_metre_away(basis: &Basis, shown: Size) -> f32 {
    2.0 * basis.tangents.y / shown.height as f32 * PIXELS_TOLD_APART
}

fn asks_for_shapes(
    world: &World,
    placings: &Placings,
    (eye, basis, shown): (DVec3, &Basis, Size),
    turn: (&mut u32, bool),
) {
    world.asks_for_shapes(
        placings,
        &Watching {
            basis,
            eye,
            a_metre_away: told_apart_a_metre_away(basis, shown),
        },
        turn,
    );
}

fn asks_for_every_shape(world: &World, shot: &Shot<'_>) {
    let view = shot.view.drawn();
    let basis = Basis::of(&view, shot.effort.traced.of(shot.size));

    asks_for_shapes(
        world,
        shot.scene.placings,
        (view.position, &basis, shot.size),
        (&mut 0, true),
    );
}

impl World {
    pub fn brings_every_shape_wanted(&mut self, shots: &[Shot<'_>]) -> Result<()> {
        self.forgets_what_was_asked();

        for shot in shots {
            asks_for_every_shape(self, shot);
        }

        self.settles_what_was_asked()?;

        Ok(())
    }
}

impl Eye {
    pub fn new() -> Self {
        Self::default()
    }

    pub const fn culls(&mut self, culls: Culls) {
        self.culls = Some(culls);
    }

    pub const fn cuts(&mut self, cuts: Cuts) {
        self.cuts = Some(cuts);
    }

    pub const fn lists_apart_no_more_than(&mut self, runs: u32) {
        self.most_listed_apart = Some(runs);
    }

    pub const fn tells(&mut self, tells: Tells) {
        self.tells = tells;
    }

    pub(crate) fn keeps_its_strides(&mut self) {
        self.strides = Some(Strides::default());
    }

    pub const fn start_over(&mut self) {
        self.settled = 0;
        self.rays_counted = 0;
    }

    pub const fn jumps(&mut self) {
        self.start_over();
        self.has_jumped = true;
    }

    pub(crate) fn hears_as(&mut self, probes: &Arc<Probes>) {
        if !Arc::ptr_eq(&self.probes, probes) {
            self.probes = Arc::clone(probes);
        }
    }

    pub const fn settled(&self) -> u32 {
        self.settled
    }

    pub(crate) fn readied(&mut self, world: &World, shot: &Shot<'_>) -> Result<Readied> {
        let Shot {
            ref scene,
            view,
            effort,
            size: shown,
            since_the_last,
            reveals,
        } = *shot;
        let sky = scene.sky.as_shown();

        let given_clouds = scene.clouds.filter(|_| sky.picture.is_none());
        let plane = view.metres_to_the_plane();
        let centred = view.drawn();

        let size = effort.traced.of(shown);

        if size.width == 0 || size.height == 0 {
            return Err(Error::NothingToSee);
        }

        let known = match self.known.take() {
            Some(known) if known.is_still_so(scene.placings, world) => known,
            _ => Known::of(scene.placings, world)?,
        };
        let is_waved = known.waters > 0;
        let are_waters_met = known.waters > 1;
        let sees_panes = known.are_panes && effort.reconstructed && effort.lit == Lit::Traced;
        let shows = known.uncommon;
        let stains = known.let_light_through && effort.lit == Lit::Rasterized;
        let is_seen_straight_on = view.flat.is_some();
        let kindles = if effort.lit == Lit::Rasterized && !is_seen_straight_on {
            Kindles::WhatGlows
        } else {
            Kindles::Nothing
        };
        let is_blown = is_waved || scene.crowds.iter().any(|crowd| crowd.bows > 0.0);
        let most = self.known.insert(known).most;

        let basis = Basis::of(&centred, size);
        let index = self.index;
        let lens = Some(centred.lens).filter(|lens| lens.is_open() && reveals.is_none());

        let leaves_the_lens = lens
            .filter(|_| !effort.reconstructed)
            .map(|lens| basis.leaves(&lens, (&centred, size), index));
        let drawn = View {
            position: centred.position
                + leaves_the_lens.map_or(DVec3::ZERO, |leaves| leaves.aside.as_dvec3()),
            ..centred
        };
        let view = &drawn;
        let exposure = view.exposure.while_tracing(&sky);

        let seen = Seen {
            basis: &basis,
            eye: view.position,
            exposure,
        };
        let a_metre_away = told_apart_a_metre_away(&basis, shown);

        asks_for_shapes(
            world,
            scene.placings,
            (view.position, &basis, shown),
            (&mut self.next_to_ask, self.tells == Tells::EveryPixel),
        );

        let patches: Vec<Patch> = scene
            .patches
            .iter()
            .filter(|patch| view.flat.is_none() && patch.is_there())
            .copied()
            .collect();
        let weather = scene
            .weather
            .filter(|weather| !weather.is_none() || !patches.is_empty())
            .or_else(|| (!patches.is_empty()).then(Weather::unsaid))
            .filter(|_| view.flat.is_none())
            .map(Weather::kept_still);
        let lookout = weather.map(|kept| {
            let seconds = scene.weather.map_or(kept.seconds, |said| said.seconds);

            self.roofs.looks_up(scene.placings, view.position, seconds)
        });
        let tracks = scene
            .tracks
            .filter(|_| weather.is_some_and(|weather| weather.lies > 0.0));

        self.tracked =
            tracks.and_then(|tracks| Tracked::follows(self.tracked.take(), tracks, view.position));

        let (emitters, particles) = those_shown(
            scene.emitters,
            weather
                .as_ref()
                .map_or(0, |weather| weather.whose().count()),
            &seen,
        );

        let (decals, decals_drawn) = self.decals.said(
            scene.decals,
            &SeenFrom {
                eye: view.position,
                radians_of_a_pixel: 2.0 * basis.tangents.y / shown.height as f32,
            },
        );

        let looked = Looked {
            view: View {
                grade: Grading::NONE,
                lens: leaves_the_lens.and(lens).unwrap_or(Lens::NONE),
                shutter: Shutter::NONE,
                ..centred
            },
            shown,
            placings: scene.placings.edition(),
            crowds: scene.crowds.to_vec(),
            trod: if scene.crowds.iter().any(|crowd| crowd.yields > 0.0) {
                those_near(scene.trod, view.position)
            } else {
                Vec::new()
            },
            wind: scene.wind.filter(|_| is_blown || given_clouds.is_some()),
            rings: is_waved
                .then(|| Rings::shows(scene.stirring.as_ref()))
                .flatten(),
            lamps: scene.lamps.to_vec(),
            sky,
            fog: scene.fog,
            murks: scene.murks.to_vec(),
            emitters,
            decals: Arc::clone(&decals.shown),
            clouds: given_clouds,
            weather,
            patches,
            tracks: tracks.cloned(),
            effort: effort.however_hurried(),
            seconds: world.seconds_shown(),
        };
        let sharpened = mem::replace(&mut self.sharpened, world.sharpened());

        let is_as_before = self.before.as_ref() == Some(&looked) && sharpened == self.sharpened;
        let is_changing = lookout.as_ref().is_some_and(Lookout::is_changing);

        let settled = if is_as_before && !is_changing {
            self.settled
        } else {
            0
        };
        let heeded = world.slots_told_of().map(|slots| self.wants.heeds(slots));
        let tide = Tide {
            wind: looked.wind,
            eye: view.position,
            rings: looked.rings,
        };
        let raised = raised_over(looked.wind.as_ref(), view.position);
        let gusting = gusting(looked.wind.as_ref(), view.position);
        let (rings_cell, rings_aside) = cell_under(view.position);
        let ringing = self.rings.follow(
            world,
            scene.stirring.as_ref().filter(|_| is_waved),
            view.position,
        )?;
        let posing = self.bodies.posed(world, scene.placings, tide)?;
        let (lit, are_numbered_alike) = self.lighting.lit(
            scene,
            world,
            (&self.bodies, &posing),
            (centred.position, kindles),
        )?;

        let sent = self.berths.sends(
            &Dressed {
                world,
                placings: scene.placings,
                bodies: &self.bodies,
                posing: &posing,
                glows: &lit.of,
            },
            index,
        )?;

        self.lights_numbered += u32::from(!are_numbered_alike);

        let lights_numbered = self.lights_numbered;
        let same_lights = lights_numbered == self.lights_seen;
        let last = self.before.as_ref().filter(|_| !self.has_jumped);
        let follows = last.is_some_and(|before| {
            before.effort.reconstructed && before.shown == shown && before.effort.lit == effort.lit
        });
        let before = last.unwrap_or(&looked);
        let wafted = self.adrift.wafts(
            &looked.emitters,
            Lately {
                emitters: &before.emitters,
                something_moved: before.placings != looked.placings,
            },
            looked
                .weather
                .as_ref()
                .map(|weather| (weather, before.weather.as_ref())),
            &seen,
        );
        let size_before = self.traced_before.unwrap_or(size);

        let basis_before = Basis::of(&before.view, size_before);
        let jitter =
            Vec2::from(HALTON.map(|base| radical(index % 4096 + 1, base))) - Vec2::splat(0.5);
        let sheared = leaves_the_lens.map_or(Vec2::ZERO, |leaves| leaves.sheared);

        let [shift, held_still] = [jitter + sheared, sheared]
            .map(|pixels| pixels * 2.0 / Vec2::new(size.width as f32, size.height as f32));
        let exposure_before = before.view.exposure.while_tracing(&before.sky);
        let heavens = Heavens::over(&sky, centred.position.y);
        let lost = heavens.lost();

        let moon = heavens.moon(exposure);
        let stars = heavens.stars(exposure);

        let slots = sent.slots().max(1).next_multiple_of(SLOTS_OF_A_GROUP);
        let mut judging = Judging {
            culls: self.culls,
            cuts: self.cuts,
            most_listed_apart: self.most_listed_apart,
            a_metre_away,
            slots,
            slots_of_the_placings: slots,
            most,
            details: Vec::new(),
            listed: 0,
        };

        let strewn = strewn(
            world,
            (&looked, before),
            [view.position, before.view.position],
            &self.strewn_before,
            &mut judging,
        )?;

        let lamps = written_lamps(world, scene.lamps, view.position, exposure)?;

        let fog = scene.fog.unwrap_or(CLEAR);
        let (murks, murk) = nearest(scene.murks, view.position);
        let patched = Patches::nearest(&looked.patches, view.position);

        if patched.left_out > 0 && !self.leaves_patches_out {
            tracing::warn!(
                left_out = patched.left_out,
                "more patches are about than a frame holds, and those farthest are left out"
            );
        }

        self.leaves_patches_out = patched.left_out > 0;

        let (clouds, overcast) = given_clouds
            .and_then(|clouds| {
                let blown = |looked: &Looked| clouds.blown_by(looked.wind.as_ref());

                clouds.over(
                    view.position,
                    sky.above_the_sea,
                    heavens.toward(),
                    (blown(&looked), blown(before)),
                    !effort.reconstructed,
                )
            })
            .map_or((shaders::Clouds::ZEROED, None), |(clouds, overcast)| {
                (clouds, Some(overcast))
            });

        let sun_of_the_picture = sky.picture.and_then(|shown| shown.sun);
        let pictured = sky
            .picture
            .map(|shown| world.words_of_the_sky(shown.picture))
            .transpose()?;

        let frame = shaders::Frame {
            clip_from_world: basis.clip_from_world(shift).to_cols_array_2d(),
            clip_from_world_before: basis_before.clip_from_world(Vec2::ZERO).to_cols_array_2d(),
            forward: basis.forward.to_array(),
            exposure,
            rightward: (basis.right * basis.tangents.x).to_array(),
            exposure_before,
            downward: (basis.down * basis.tangents.y).to_array(),
            angle_of_a_pixel: 2.0 * basis.tangents.y / size.height as f32,
            moved_by: (view.position - before.view.position).as_vec3().to_array(),
            index,
            toward_the_sun: heavens.toward().to_array(),
            cosine_of_the_sun: heavens.cosine(),
            solid_angle_of_the_sun: heavens.solid_angle(),
            size: [size.width, size.height],
            jitter: (jitter + sheared).to_array(),
            lights: lit.count,
            first_lamp: lit.first_lamp,
            eye_from_the_boughs: (view.position - lit.said_from).as_vec3().to_array(),
            levels_of_the_boughs: lit.levels,
            bounces: effort.bounces,
            candidates: effort.candidates,
            brightest: effort.brightest,
            turns: effort.turns.frames(),
            shown: [shown.width, shown.height],
            size_before: [size_before.width, size_before.height],
            fog_colour: fog.reflects.to_array(),
            fog_thickness: fog.lost_a_metre,
            eye_above_the_fog: (view.position.y - fog.level) as f32,
            fog_thinning: fog.thins_over.recip(),
            fog_forward: fog.forward,
            above_the_sea: heavens.metres_above_the_sea(),
            radius_of_the_ground: Heavens::radius_of_the_ground(),
            dip_of_the_horizon: heavens.dip_of_the_horizon(),
            sun_shines: heavens.sun_shines.into(),
            air_lost: lost.by_the_air.to_array(),
            air_thinning: lost.air_thins,
            haze_lost: lost.by_the_haze,
            haze_thinning: lost.haze_thins,
            haze_gives_back: lost.haze_gives_back,
            forwardness_of_the_haze: lost.forwardness,
            metres_unhazed: plane,
            toward_the_moon: moon.map_or(Vec3::Y, |moon| moon.toward).to_array(),
            cosine_of_the_moon: moon.map_or(NEVER_REACHED, |moon| moon.cosine),
            toward_what_lights_the_moon: moon
                .map_or(Vec3::Y, |moon| moon.toward_the_sun)
                .to_array(),
            sine_of_the_moon: moon.map_or(1.0, |moon| moon.sine),
            moonlight: moon.map_or(Vec3::ZERO, |moon| moon.light).to_array(),
            moon_over_its_disc: moon.map_or(0.0, |moon| moon.over_its_disc),
            warm_star: stars.map_or(Vec3::ZERO, |stars| stars.warm).to_array(),
            moon_shines: heavens.moon_shines.into(),
            cool_star: stars.map_or(Vec3::ZERO, |stars| stars.cool).to_array(),
            shows_stars: stars.is_some().into(),
            stars_turned: stars.map_or(Quat::IDENTITY.to_array(), |stars| stars.turned),
            eye_from_the_decals: (view.position - decals.from).as_vec3().to_array(),
            twigs_of_the_decals: decals.twigs,
            murks,
            tells_one_in: heeded.map_or(0, |_| self.tells.one_in()),
            ticks: world.ticks(),
            murk,
            clouds,
            rings_cell,
            rings_aside,
            rings: ringing.as_ref().map_or(NO_RINGS, |ringing| ringing.word),
            waves: raised.waves,
            rollers: raised.rollers,
            windward: [raised.blows[0], raised.blows[1]],
            gusts: raised.blows[2],
            part_of_the_round: part_of_the_round(looked.wind.as_ref()),
            ruffles_aside: gusting.aside,
            gusty: gusting.gusty,
            panes: sees_panes.into(),
            sky_picture: pictured.map_or(NO_TEXTURE, |words| words.seen),
            sky_picture_from_afar: pictured.map_or(NO_TEXTURE, |words| words.from_afar),
            brightness_of_the_picture: sky.picture.map_or(0.0, |shown| shown.nits * exposure),
            turns_of_the_picture: sky.picture.map_or(0.0, |shown| shown.turned / TAU),
            sun_is_of_the_picture: sun_of_the_picture.is_some().into(),
            sheens: shows.sheens.into(),
            seeps: shows.seeps.into(),
            polished: shows.polished.into(),
            is_seen_straight_on: is_seen_straight_on.into(),
            sun_of_the_picture: sun_of_the_picture
                .map_or(Vec3::ZERO, |sun| sun.lux * exposure)
                .to_array(),
            weather: weather.map_or(shaders::Weather::ZEROED, |weather| {
                weather.written(
                    view.position,
                    lookout.as_ref().map_or(0, Lookout::things),
                    self.tracked.as_ref(),
                    &patched,
                )
            }),
        };

        let by = shone::Looked {
            basis: &basis,
            eye: view.position,
            exposure,
            angle_of_a_pixel: frame.angle_of_a_pixel,
        };
        let lamplit = (wafted.is_some() && effort.lit == Lit::Traced)
            .then(|| Lamplit::by_every_lamp(world, &by, scene.lamps))
            .transpose()?;

        let what_codes_ask = what_codes_ask(world, view.position);

        let (shone, probed) = if effort.lit == Lit::Rasterized {
            let lamps: Vec<Lamp> = scene
                .lamps
                .iter()
                .copied()
                .chain(lit.kindled.iter().map(|kindled| kindled.lamp))
                .collect();
            let wanting: Vec<Wanting> = lamps.iter().map(|lamp| by.wants(lamp)).collect();
            let seen_before = self.before.as_ref();

            let (maps, disturbed) = self.mapped(
                (world, scene.placings),
                (&looked, seen_before),
                (&lamps, &lit.kindled),
                &posing,
                (&wanting, &judging, stains),
            )?;

            let probed = (effort.bounces > 0).then(|| {
                self.probes.follows(
                    world,
                    &ProbedFrom {
                        eye: view.position,
                        about: basis.forward * plane,
                        size,
                        is_settling: !effort.reconstructed,
                    },
                    &looked.stirs((seen_before, &disturbed), &wanting),
                )
            });

            let shone = Shone::of(
                (world, &by),
                (&lamps, &lit.kindled),
                &wanting,
                maps,
                heavens.sun_shines.then(|| {
                    Sunward::from(
                        (&frame, &what_codes_ask),
                        judging.cuts_through(),
                        view.position,
                        (basis.forward, basis.tangents, plane),
                        heavens.toward(),
                    )
                }),
            )?;

            (Some(shone), probed)
        } else {
            (None, None)
        };

        Ok(Readied {
            frame: Shared::of(&[&frame.bytes(), what_codes_ask.as_slice()].concat()),
            clip_from_world_held_still: basis.clip_from_world(held_still).to_cols_array_2d(),
            grain: reveals.map_or(scene.grain, |_| 0.0),
            grade: view
                .grade
                .shown(view.white, |table| world.grading_table(table))
                .filter(|_| reveals.is_none()),
            lens: lens.filter(|_| effort.reconstructed),
            shutter: Some(view.shutter)
                .filter(|shutter| shutter.is_open() && effort.reconstructed && reveals.is_none()),
            dome: heavens.dome(exposure),
            overhead: Overhead {
                sky: sky.beyond_its_picture(),
                exposure,
                kilometres: heavens.kilometres(),
            },
            exposure,
            exposure_before,
            lowest_stop: sky.lowest_stop_metered(),
            shows_stars: stars.is_some(),
            sees_panes,
            shows,
            stains,
            are_waters_met,
            throws_patterns: scene.lamps.iter().any(|lamp| lamp.pattern.is_some()),
            from: [view.position, before.view.position],
            sent,
            overcast,
            murky: murks > 0,
            lights: lit.table,
            boughs: lit.boughs,
            lamps: Shared::of(&lamps),
            shone,
            probed,
            lamplit,
            wafted,
            particles,
            lookout,
            tracked: self.tracked.clone(),
            decals,
            decals_drawn,
            strewn,
            written: OnceCell::new(),
            roofed: OnceCell::new(),
            judging,
            posing,
            ringing,
            size,
            size_before,
            shown,
            jitter: jitter.to_array(),
            settled,
            counts_rays: false,
            heeded,
            rays_remembered: if size_before == size {
                self.rays_counted
            } else {
                0
            },
            index,
            follows,
            same_lights,
            lights_numbered,
            share_of_new_light: share_of_new_light(since_the_last),
            since_the_last,
            held_for: world.told_held(reveals.map(|reveal| reveal.aspect), scene.placings),
            reveals,
            looked,
        })
    }

    fn mapped(
        &self,
        (world, placings): (&World, &Placings),
        (looked, before): (&Looked, Option<&Looked>),
        (lamps, kindled): (&[Lamp], &[Kindled]),
        posing: &Posing,
        (wanting, judging, is_stained): (&[Wanting], &Judging, bool),
    ) -> Result<((Mapped, Moved), Disturbed)> {
        let (moved, mut disturbed) = self
            .stood
            .follows(world, placings, (&self.bodies, posing))?;

        if let Some(before) = before {
            disturbed.by_what_is_strewn(world, looked.strewing(), before.strewing());
        }

        let stays = (before == Some(looked) && disturbed.is_nothing())
            .then(|| self.maps.stays_as_it_is(lamps, is_stained))
            .flatten();
        let mapped = stays.unwrap_or_else(|| {
            self.maps.follows(
                lamps,
                wanting,
                &disturbed,
                Throwing {
                    kindled,
                    triangles: judging.most.triangles,
                    is_cut_through: judging.cuts_through(),
                    is_stained,
                },
            )
        });

        Ok(((mapped, moved), disturbed))
    }

    pub(crate) fn saw(&mut self, readied: Readied) {
        let was_held_to_no_meter = readied.was_held_to_no_meter();

        self.bodies.stood(readied.posing);
        self.rings.saw(readied.ringing);
        self.charted.saw(readied.overhead);

        let is_waiting = readied
            .shone
            .as_ref()
            .is_some_and(|shone| shone.mapped.is_waiting())
            || readied.probed.as_ref().is_some_and(Probed::is_waiting);

        if let Some(probed) = readied.probed {
            self.probes.saw(probed);
        }

        let (mapped, moved) = readied
            .shone
            .map(|shone| (shone.mapped, shone.moved))
            .unzip();

        self.maps.saw(mapped);
        self.stood.saw(moved);
        self.berths.saw(readied.sent);
        self.adrift.saw(readied.wafted, readied.particles);
        self.roofs.saw(readied.lookout);
        self.decals.saw(readied.decals_drawn);
        self.clouding.saw(readied.overcast);
        self.lasting.saw();
        self.strewn_before = readied
            .strewn
            .iter()
            .flat_map(|strewn| &strewn.standing)
            .map(|standing| ((standing.whose, standing.bed), *standing))
            .collect();

        self.before = Some(readied.looked);
        self.traced_before = Some(readied.size);
        self.has_jumped = was_held_to_no_meter;
        self.settled = if is_waiting || was_held_to_no_meter {
            0
        } else {
            readied.settled + 1
        };
        self.rays_counted = if readied.counts_rays {
            self.rays_counted.saturating_add(1)
        } else {
            0
        };
        self.lights_seen = readied.lights_numbered;
        self.index = self.index.wrapping_add(1);
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use glam::{DVec3, Vec2, Vec3};
    use laurus_platform::Size;

    use super::{Basis, Grading, Lens, NEAREST, Shutter, share_of_new_light};
    use crate::scene::{Exposure, View};

    const SIZE: Size = Size {
        width: 200,
        height: 100,
    };

    fn ahead() -> Basis {
        Basis::of(
            &View {
                position: DVec3::ZERO,
                toward: Vec3::NEG_Z,
                up: Vec3::Y,
                vertical_field: 1.0,
                exposure: Exposure::Held { stops: 0.0 },
                white: None,
                flat: None,
                grade: Grading::NONE,
                lens: Lens::NONE,
                shutter: Shutter::NONE,
            },
            SIZE,
        )
    }

    #[test]
    fn the_nearest_depth_is_one_and_the_farthest_nothing() {
        let clip = ahead().clip_from_world(Vec2::ZERO);
        let depth = |away: f32| {
            let at = clip * Vec3::new(0.0, 0.0, -away).extend(1.0);

            at.z / at.w
        };

        assert!((depth(NEAREST) - 1.0).abs() < 1e-6);
        assert!(depth(1e7) < 1e-8 && depth(1e7) > 0.0);
    }

    #[test]
    fn up_is_up_and_right_is_right_and_a_shift_moves_everything_by_as_much() {
        let place = Vec3::new(1.0, 2.0, -10.0).extend(1.0);
        let still = ahead().clip_from_world(Vec2::ZERO) * place;
        let shifted = ahead().clip_from_world(Vec2::new(0.25, -0.5)) * place;

        assert!(still.x > 0.0 && still.y < 0.0);
        assert!((shifted.x / shifted.w - still.x / still.w - 0.25).abs() < 1e-6);
        assert!((shifted.y / shifted.w - still.y / still.w + 0.5).abs() < 1e-6);
    }

    #[test]
    fn an_eye_adapts_by_how_long_it_has_looked() {
        let [none, some, more, all] =
            [0, 16, 160, 100_000].map(|passed| share_of_new_light(Duration::from_millis(passed)));

        assert!(none.abs() < f32::EPSILON);
        assert!(some > 0.0 && more > some * 5.0 && more < 1.0);
        assert!((share_of_new_light(Duration::MAX) - 1.0).abs() < f32::EPSILON);
        assert!((all - 1.0).abs() < 1e-6);
    }
}
