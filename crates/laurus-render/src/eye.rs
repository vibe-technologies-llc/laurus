use std::{cell::OnceCell, collections::HashMap, time::Duration};

use glam::{DVec3, Mat3, Mat4, Vec2, Vec3, Vec4};
use laurus_core::Grid;
use laurus_platform::Size;
use laurus_vk::{Draw, Kept, Records, Run, Shared};

use crate::{
    air::Heavens,
    bodies::{Bodies, Cast, Key, Posing},
    crowd::{Crowd, Standing, Wind, shares},
    error::{Error, Result},
    heavens::{Charted, Overhead},
    lasting::Lasting,
    lights::{Glows, Lights, lit},
    reveal::Reveal,
    scene::{Fog, Lamp, Placing, Scene, Sky, View},
    shaders,
    waves::waves,
    world::{Mesh, MeshId, World},
};

const MOST_STANDING: u32 = (1 << 24) - 1;
pub(crate) const NEAREST: f32 = 0.02;
const CORNER_OF_A_CUBE: f32 = 1.732_050_8;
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

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Effort {
    pub bounces: u32,
    pub candidates: u32,
    pub brightest: f32,
    pub turns: Turns,
    pub traced: Traced,
    pub reconstructed: bool,
}

impl Effort {
    pub const LIVE: Self = Self {
        bounces: 3,
        candidates: 4,
        brightest: 10.0,
        turns: Turns::EveryOther,
        traced: Traced::WHOLE,
        reconstructed: true,
    };
    pub const REFERENCE: Self = Self {
        bounces: 8,
        candidates: 16,
        brightest: 25.0,
        turns: Turns::All,
        traced: Traced::WHOLE,
        reconstructed: false,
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
    placings: Vec<Placing>,
    crowds: Vec<Crowd>,
    wind: Option<Wind>,
    lamps: Vec<Lamp>,
    sky: Sky,
    fog: Option<Fog>,
    effort: Effort,
}

#[derive(Default)]
pub struct Eye {
    pub(crate) mean: Kept,
    pub(crate) squares: Kept,
    pub(crate) metered: Kept,
    pub(crate) lasting: Lasting,
    pub(crate) bodies: Bodies,
    pub(crate) charted: Charted,
    before: Option<Looked>,
    traced_before: Option<Size>,
    settled: u32,
    index: u32,
    lights: Option<Lights>,
    lights_numbered: u32,
    lights_seen: u32,
}

pub(crate) struct Stood {
    pub mesh: MeshId,
    pub body: Option<Key>,
    pub rows: [[f32; 4]; 3],
}

struct StoodBefore<'a> {
    placings: &'a [Placing],
    by_whose: Option<HashMap<u64, &'a Placing>>,
}

impl<'a> StoodBefore<'a> {
    const fn among(placings: &'a [Placing]) -> Self {
        Self {
            placings,
            by_whose: None,
        }
    }

    fn of(&mut self, number: usize, placing: &'a Placing) -> &'a Placing {
        let same = |was: &&Placing| was.whose == placing.whose && was.mesh == placing.mesh;

        if let Some(was) = self.placings.get(number).filter(same) {
            return was;
        }

        let placings = self.placings;

        self.by_whose
            .get_or_insert_with(|| placings.iter().map(|was| (was.whose, was)).collect())
            .get(&placing.whose)
            .copied()
            .filter(same)
            .unwrap_or(placing)
    }
}

pub(crate) struct Readied {
    pub frame: Shared,
    pub clip_from_world_held_still: [[f32; 4]; 4],
    pub basis: Basis,
    pub dome: Shared,
    pub overhead: Overhead,
    pub exposure: f32,
    pub exposure_before: f32,
    pub lowest_stop: f32,
    pub shows_stars: bool,
    pub instances: Shared,
    pub lights: Shared,
    pub boughs: Shared,
    pub lamps: Shared,
    pub stood: Vec<Stood>,
    pub strewn: Option<Strewn>,
    pub posing: Posing,
    pub solid: Vec<Draw>,
    pub cut: Vec<Draw>,
    pub size: Size,
    pub size_before: Size,
    pub shown: Size,
    pub jitter: [f32; 2],
    pub settled: u32,
    pub follows: bool,
    pub same_lights: bool,
    lights_numbered: u32,
    pub share_of_new_light: f32,
    pub since_the_last: Duration,
    pub reveals: Option<Reveal>,
    looked: Looked,
}

pub(crate) struct Strewn {
    pub crowds: Vec<u8>,
    pub details: Vec<u8>,
    pub undrawn: Vec<u8>,
    pub draws: u32,
    pub solid: Vec<Run>,
    pub cut: Vec<Run>,
    pub listed: u32,
    pub shares: Vec<u8>,
    pub blows: [f32; 2],
    pub meshes: Vec<MeshId>,
    pub placings: u32,
    pub slots: u32,
    pub standing: Vec<Standing>,
    pub written: OnceCell<Written>,
}

#[derive(Clone, Copy)]
pub(crate) struct Written {
    pub instances: Records,
    pub drawn: Records,
    pub listed: Records,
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

impl Basis {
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

    fn sees(&self, centre: Vec3, radius: f32) -> bool {
        let away = centre.dot(self.forward);

        if away < NEAREST - radius {
            return false;
        }

        [(self.right, self.tangents.x), (self.down, self.tangents.y)]
            .into_iter()
            .all(|(aside, tangent)| {
                let reach = (1.0 + tangent * tangent).sqrt() * radius;

                centre.dot(aside).abs() <= away * tangent + reach
            })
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

fn written(lamp: &Lamp, from: DVec3) -> shaders::Lamp {
    let (cosine_of_the_edge, sharpness) = lamp.cone.map_or((-2.0, 1.0), |cone| {
        let edge = cone.outer.cos();

        (edge, 1.0 / (cone.inner.cos() - edge).max(1e-4))
    });

    shaders::Lamp {
        position: (lamp.at - from).as_vec3().to_array(),
        radius: lamp.radius.max(LEAST_RADIUS_OF_A_LAMP),
        candela: lamp.candela.to_array(),
        cosine_of_the_edge,
        toward: lamp.toward.normalize_or(Vec3::NEG_Y).to_array(),
        sharpness,
    }
}

fn crowd_before<'a>(before: &'a [Crowd], number: usize, crowd: &'a Crowd) -> &'a Crowd {
    let same = |was: &&Crowd| was.whose == crowd.whose && was.bed == crowd.bed;

    before
        .get(number)
        .filter(same)
        .or_else(|| before.iter().find(same))
        .unwrap_or(crowd)
}

fn moves_in_the_wind(world: &World, scene: &Scene<'_>) -> bool {
    let is_waved = |placing: &Placing| {
        world
            .mesh(placing.mesh)
            .is_ok_and(|mesh| world.is_waved(mesh.material))
    };

    scene.crowds.iter().any(|crowd| crowd.bows > 0.0) || scene.placings.iter().any(is_waved)
}

fn strewn(
    world: &World,
    looked: &Looked,
    before: &Looked,
    sees: impl Fn(Vec3, f32) -> bool,
) -> Result<Option<Strewn>> {
    if looked.crowds.is_empty() {
        return Ok(None);
    }

    let from = looked.view.position;
    let placings = looked.placings.len() as u32;
    let mut slots = u64::from(placings);
    let mut listed = 0_u64;
    let mut strewn = Strewn {
        crowds: Vec::new(),
        details: Vec::new(),
        undrawn: Vec::new(),
        draws: 0,
        solid: Vec::new(),
        cut: Vec::new(),
        listed: 0,
        shares: Vec::new(),
        blows: looked.wind.as_ref().map_or([0.0; 2], Wind::leans),
        meshes: Vec::new(),
        placings,
        slots: 0,
        standing: Vec::with_capacity(looked.crowds.len()),
        written: OnceCell::new(),
    };

    for (number, crowd) in looked.crowds.iter().enumerate() {
        let bed = world.bed(crowd.bed)?;
        let count = crowd.standing(bed, from);

        if count == 0 {
            continue;
        }

        let meshes = crowd
            .details
            .all()
            .iter()
            .map(|detail| world.mesh(detail.mesh))
            .collect::<Result<Vec<&Mesh>>>()?;
        let run = Run {
            first: strewn.draws,
            count: meshes.len() as u32,
        };
        let standing = Standing {
            whose: crowd.whose,
            first_slot: slots.min(u64::from(u32::MAX)) as u32,
            count,
            first_detail: run.first,
        };

        for (detail, mesh) in crowd.details.all().iter().zip(&meshes) {
            let first_listed = listed.min(u64::from(u32::MAX)) as u32;
            let undrawn = shaders::Drawn {
                indices: mesh.count,
                times: 0,
                first_index: (mesh.indices.offset() / 4) as u32,
                first_corner: 0,
                number: placings.saturating_add(first_listed),
            };

            strewn
                .details
                .extend(detail.written(mesh, first_listed).bytes());
            strewn.undrawn.extend(undrawn.bytes());
            strewn.meshes.push(detail.mesh);
            listed += u64::from(count);
        }

        let was = crowd_before(&before.crowds, number, crowd);
        let written = crowd.written(
            bed,
            &standing,
            [from, before.view.position],
            was,
            [looked.wind.as_ref(), before.wind.as_ref()],
        );
        let (centre, radius) = crowd.surrounds(bed, &meshes, from);

        if sees(centre, radius) {
            let is_cut = meshes.iter().any(|mesh| world.is_cut(mesh.material));

            if is_cut {
                strewn.cut.push(run);
            } else {
                strewn.solid.push(run);
            }
        }

        strewn.crowds.extend(written.bytes());
        strewn.standing.push(standing);
        strewn.draws += run.count;
        slots += u64::from(count);
    }

    if slots.max(listed) > u64::from(MOST_STANDING) {
        return Err(Error::TooManyStand {
            asked: slots.max(listed),
            most: MOST_STANDING,
        });
    }

    strewn.slots = slots as u32;
    strewn.listed = listed as u32;
    strewn.shares = shares(strewn.placings, &strewn.standing);

    Ok((!strewn.standing.is_empty()).then_some(strewn))
}

impl Readied {
    pub const fn view(&self) -> &View {
        &self.looked.view
    }

    pub fn strewn_into(&self) -> Option<(&Strewn, Written)> {
        let strewn = self.strewn.as_ref()?;

        Some((strewn, *strewn.written.get()?))
    }

    pub fn whose(&self, number: usize) -> Option<u64> {
        self.looked
            .placings
            .get(number)
            .map(|placing| placing.whose)
            .or_else(|| {
                self.strewn
                    .as_ref()?
                    .standing
                    .iter()
                    .rfind(|standing| number >= standing.first_slot as usize)
                    .map(|standing| standing.whose)
            })
    }

    pub const fn traced_over(&self) -> Size {
        self.looked.effort.turns.over(self.size)
    }

    pub const fn fogged_over(&self) -> Size {
        fogged_over(self.size)
    }

    pub const fn sees_fog(&self) -> bool {
        self.looked.fog.is_some()
    }

    pub const fn reconstructs(&self) -> bool {
        self.looked.effort.reconstructed
    }
}

impl Eye {
    pub fn new() -> Self {
        Self::default()
    }

    pub const fn start_over(&mut self) {
        self.settled = 0;
    }

    pub const fn settled(&self) -> u32 {
        self.settled
    }

    pub(crate) fn readied(&mut self, world: &World, shot: &Shot<'_>) -> Result<Readied> {
        let Shot {
            ref scene,
            ref view,
            effort,
            size: shown,
            since_the_last,
            reveals,
        } = *shot;

        let size = effort.traced.of(shown);

        if size.width == 0 || size.height == 0 {
            return Err(Error::NothingToSee);
        }

        let looked = Looked {
            view: *view,
            shown,
            placings: scene.placings.to_vec(),
            crowds: scene.crowds.to_vec(),
            wind: scene.wind.filter(|_| moves_in_the_wind(world, scene)),
            lamps: scene.lamps.to_vec(),
            sky: scene.sky,
            fog: scene.fog,
            effort: effort.however_hurried(),
        };
        let settled = if self.before.as_ref() == Some(&looked) {
            self.settled
        } else {
            0
        };
        let index = self.index;
        let mut posing = Posing::default();
        let mut casts = Vec::with_capacity(scene.placings.len());
        let mut bodies = Vec::with_capacity(scene.placings.len());

        self.bodies.are_of(world);

        for placing in scene.placings {
            let (body, cast) = match self.bodies.posed(world, placing, &mut posing)? {
                Some((key, cast)) => (Some(key), cast),
                None => (None, Cast::at_rest(world.mesh(placing.mesh)?)),
            };

            bodies.push(body);
            casts.push(cast);
        }

        let (lit, are_numbered_alike) = lit(&mut self.lights, scene, &casts, world, view.position)?;

        self.lights_numbered += u32::from(!are_numbered_alike);

        let lights_numbered = self.lights_numbered;
        let same_lights = lights_numbered == self.lights_seen;
        let mut glows = lit.of.iter().copied().peekable();
        let follows = self
            .before
            .as_ref()
            .is_some_and(|before| before.effort.reconstructed && before.shown == shown);
        let before = self.before.as_ref().unwrap_or(&looked);
        let basis = Basis::of(view, size);
        let size_before = self.traced_before.unwrap_or(size);

        let basis_before = Basis::of(&before.view, size_before);
        let jitter =
            Vec2::from(HALTON.map(|base| radical(index % 4096 + 1, base))) - Vec2::splat(0.5);
        let shift = jitter * 2.0 / Vec2::new(size.width as f32, size.height as f32);
        let exposure = view.exposure.while_tracing(&scene.sky);
        let exposure_before = before.view.exposure.while_tracing(&before.sky);
        let heavens = Heavens::over(&scene.sky, view.position.y);
        let lost = heavens.lost();

        let moon = heavens.moon(exposure);
        let stars = heavens.stars(exposure);
        let mut stood_before = StoodBefore::among(&before.placings);
        let mut instances = Vec::new();
        let mut standing = Vec::with_capacity(scene.placings.len());
        let mut solid = Vec::new();
        let mut cut = Vec::new();

        for (((number, placing), body), cast) in (0..).zip(scene.placings).zip(bodies).zip(casts) {
            let mesh = world.mesh(placing.mesh)?;
            let rows = stood(placing, &cast.grid, view.position);
            let was = stood_before.of(number as usize, placing);
            let rows_before = stood(was, &cast.grid_before, before.view.position);
            let glows = glows
                .next_if(|(of, _)| *of == number)
                .map_or(Glows::NOT, |(_, glows)| glows);
            let centre = Vec3::from(rows.map(|row| row[3]));
            let longest = [0, 1, 2]
                .map(|column| Vec3::from(rows.map(|row| row[column])).length_squared())
                .into_iter()
                .fold(0.0, f32::max)
                .sqrt();

            instances.extend(
                shaders::Instance {
                    world_from_grid: in_columns(&rows),
                    world_from_grid_before: in_columns(&rows_before),
                    corners: cast.corners,
                    corners_before: cast.corners_before,
                    indices: (mesh.indices.offset() / 4) as u32,
                    material: mesh.material,
                    first_light: glows.first_light,
                    boughs: glows.boughs,
                    slot_among_the_boughs: glows.slot,
                }
                .bytes(),
            );
            standing.push(Stood {
                mesh: placing.mesh,
                body,
                rows,
            });

            if basis.sees(centre, longest * CORNER_OF_A_CUBE) {
                let draw = Draw {
                    first_index: (mesh.indices.offset() / 4) as u32,
                    indices: mesh.count,
                    number,
                    times: 1,
                };

                if world.is_cut(mesh.material) {
                    cut.push(draw);
                } else {
                    solid.push(draw);
                }
            }
        }

        let strewn = strewn(world, &looked, before, |centre, radius| {
            basis.sees(centre, radius)
        })?;

        if instances.is_empty() {
            instances.extend(shaders::Instance::ZEROED.bytes());
        }

        let mut lamps: Vec<u8> = scene
            .lamps
            .iter()
            .flat_map(|lamp| {
                let mut lamp = written(lamp, view.position);

                lamp.candela = lamp.candela.map(|part| part * exposure);

                lamp.bytes()
            })
            .collect();

        if lamps.is_empty() {
            lamps.extend(shaders::Lamp::ZEROED.bytes());
        }

        let fog = scene.fog.unwrap_or(CLEAR);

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
            jitter: jitter.to_array(),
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
            stars_turned: stars.map_or([1.0, 0.0], |stars| stars.turned),
            waves: waves(looked.wind.as_ref(), view.position),
        };

        Ok(Readied {
            frame: Shared::of(&frame.bytes()),
            clip_from_world_held_still: basis.clip_from_world(Vec2::ZERO).to_cols_array_2d(),
            basis,
            dome: heavens.dome(exposure),
            overhead: Overhead {
                sky: scene.sky,
                exposure,
                kilometres: heavens.kilometres(),
            },
            exposure,
            exposure_before,
            lowest_stop: scene.sky.lowest_stop_metered(),
            shows_stars: stars.is_some(),
            instances: Shared::of(&instances),
            lights: lit.table,
            boughs: lit.boughs,
            lamps: Shared::of(&lamps),
            stood: standing,
            strewn,
            posing,
            solid,
            cut,
            size,
            size_before,
            shown,
            jitter: jitter.to_array(),
            settled,
            follows,
            same_lights,
            lights_numbered,
            share_of_new_light: share_of_new_light(since_the_last),
            since_the_last,
            reveals,
            looked,
        })
    }

    pub(crate) fn saw(&mut self, readied: Readied) {
        self.bodies.stood(readied.posing);
        self.charted.saw(readied.overhead);
        self.lasting.saw();
        self.before = Some(readied.looked);
        self.traced_before = Some(readied.size);
        self.settled = readied.settled + 1;
        self.lights_seen = readied.lights_numbered;
        self.index = self.index.wrapping_add(1);
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use glam::{DVec3, Mat3, Vec2, Vec3};
    use laurus_platform::Size;

    use super::{Basis, NEAREST, StoodBefore, share_of_new_light};
    use crate::{
        scene::{Exposure, Placing, View},
        world::MeshId,
    };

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
    fn what_touches_the_view_is_seen_and_what_is_outside_it_is_not() {
        let basis = ahead();
        let edge = 10.0 * basis.tangents.x;

        assert!(basis.sees(Vec3::new(0.0, 0.0, -10.0), 0.1));
        assert!(basis.sees(Vec3::new(edge + 0.1, 0.0, -10.0), 0.2));
        assert!(basis.sees(Vec3::ZERO, 0.5));
        assert!(!basis.sees(Vec3::new(edge + 1.0, 0.0, -10.0), 0.5));
        assert!(!basis.sees(Vec3::new(0.0, 0.0, 10.0), 5.0));
    }

    #[test]
    fn what_stood_before_is_found_by_whose_it_is_wherever_it_is_listed() {
        let standing = |whose, mesh, x| Placing {
            whose,
            mesh: MeshId::numbered(mesh),
            turned: Mat3::IDENTITY,
            at: DVec3::X * x,
            pose: None,
        };
        let before = [
            standing(7, 0, 1.0),
            standing(8, 0, 2.0),
            standing(9, 1, 3.0),
        ];
        let now = [
            standing(8, 0, 2.5),
            standing(9, 2, 3.5),
            standing(10, 0, 4.5),
            standing(7, 0, 1.5),
        ];
        let mut stood_before = StoodBefore::among(&before);

        let found: Vec<f64> = now
            .iter()
            .enumerate()
            .map(|(number, placing)| stood_before.of(number, placing).at.x)
            .collect();

        assert_eq!(found, [2.0, 3.5, 4.5, 1.0]);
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
