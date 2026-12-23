use std::{
    collections::BTreeMap,
    f32::consts::{FRAC_PI_2, FRAC_PI_4},
    iter::repeat_n,
    sync::Arc,
};

use glam::{DVec3, Mat4, Vec3, Vec4};
use laurus_platform::Size;
use laurus_vk::{Clip, Format, Graph, Kept, Over, Picture, Records};

use crate::{
    crested::holds_the_crests,
    culling::{Culler, Looks},
    eye::Readied,
    kindled::{Kindled, NOTHING_KINDLED},
    plots::{LEAST_PLOTS, Level, Plot, Plots, TEXELS_ACROSS, TEXELS_ACROSS_THE_LEAST},
    scene::Lamp,
    shaders::{Looking, Side, Tile},
    stained::holds_the_stains,
    stood::{Ball, Disturbed},
    sunward::TEXELS_TOLD_APART,
    world::World,
};

pub(crate) const ATLAS: Size = Size {
    width: TEXELS_ACROSS,
    height: TEXELS_ACROSS,
};
const SIDES_ALL_AROUND: usize = 6;
const WIDEST_SEEN_AT_ONCE: f32 = 60.0_f32.to_radians();
const NARROWEST_SEEN: f32 = 0.5_f32.to_radians();
const NEAREST_SEEN: f32 = 0.005;
const TEXELS_LEFT_AROUND: f32 = 2.0;
const HOLDS_ON_BY: f32 = 1.25;
const DOUBLINGS_BEFORE_A_CHANGE: f32 = 0.75;
const SHARE_FILLED_BEFORE_ALL_GROW_FINER: f32 = 0.75;
const SHARE_FILLED_BEFORE_ONE_GROWS_FINER: f32 = 0.875;
const LAMPS_DRAWN_WHATEVER_THEY_COST: usize = 4;
const MOST_SIDES_DRAWN_A_FRAME: usize = 384;
const MOST_TRIANGLES_THROWN_A_FRAME: u64 = 8_000_000;
const PRESSES_MORE_WHILE_DARK_BY: f32 = 4.0;
const AXES: [[Vec3; 3]; SIDES_ALL_AROUND] = [
    [Vec3::Y, Vec3::Z, Vec3::X],
    [Vec3::Y, Vec3::Z, Vec3::NEG_X],
    [Vec3::Z, Vec3::X, Vec3::Y],
    [Vec3::Z, Vec3::X, Vec3::NEG_Y],
    [Vec3::X, Vec3::Y, Vec3::Z],
    [Vec3::X, Vec3::Y, Vec3::NEG_Z],
];

#[derive(Clone, Copy, Debug, PartialEq)]
struct Seen {
    from: DVec3,
    toward: Vec3,
    outer: Option<f32>,
    nearest: f32,
}

#[derive(Clone, Debug)]
struct Map {
    plots: Vec<Plot>,
    asked: Level,
    seen: Seen,
    over: Ball,
    reach: f32,
    is_stale: bool,
    texels_astray: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Wanting {
    pub is_seen: bool,
    pub importance: f32,
    pub texels_across: f32,
    pub reach: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shines {
    ByItsMap,
    ThroughEverything,
    NotYet,
}

#[derive(Clone, Debug, Default)]
struct Held {
    lamps: Vec<Lamp>,
    maps: Vec<Option<Map>>,
    waited: Vec<u32>,
    shone_bare: Vec<bool>,
    left_out: Vec<u32>,
    plots: Plots,
    finest: Option<Level>,
}

#[derive(Default)]
pub(crate) struct Maps {
    pub atlas: Kept,
    pub stains: Kept,
    pub crests: Kept,
    held: Arc<Held>,
    shines: Arc<[Shines]>,
    puts_off: bool,
}

#[derive(Clone)]
pub(crate) struct Mapped {
    held: Arc<Held>,
    drawn: Vec<u32>,
    pub shines: Arc<[Shines]>,
    puts_off: bool,
}

#[derive(Clone, Copy)]
pub(crate) struct Throwing<'a> {
    pub kindled: &'a [Kindled],
    pub triangles: u64,
    pub is_cut_through: bool,
    pub is_stained: bool,
}

#[derive(Default)]
pub(crate) struct SidesDrawn {
    pub sides: Vec<u8>,
    pub tiles: Vec<u8>,
    pub count: u32,
}

struct Budget {
    lamps: usize,
    sides: usize,
    triangles: u64,
    each: u64,
    puts_off: bool,
}

struct Choosing<'a> {
    held: Held,
    wanting: &'a [Wanting],
    budget: Budget,
    drawn: Vec<u32>,
    texels_astray: f32,
}

impl Seen {
    fn of(lamp: &Lamp) -> Self {
        let toward = lamp.toward.normalize_or(Vec3::NEG_Y);
        let outer = lamp
            .shines_within()
            .filter(|outer| *outer <= WIDEST_SEEN_AT_ONCE);

        Self {
            from: lamp.at,
            toward: if outer.is_some() { toward } else { Vec3::ZERO },
            outer: outer.map(|outer| outer.max(NARROWEST_SEEN)),
            nearest: lamp.radius.max(NEAREST_SEEN),
        }
    }

    const fn sides(&self) -> usize {
        if self.outer.is_some() {
            1
        } else {
            SIDES_ALL_AROUND
        }
    }

    fn axes(&self) -> Vec<[Vec3; 3]> {
        if self.outer.is_some() {
            let right = self.toward.any_orthonormal_vector();

            vec![[right, self.toward.cross(right), self.toward]]
        } else {
            AXES.to_vec()
        }
    }

    fn spread(&self, across: u32) -> f32 {
        let across = across as f32;

        self.outer.map_or(1.0, f32::tan) * across / (across - 2.0 * TEXELS_LEFT_AROUND)
    }

    fn key(&self) -> [u64; 6] {
        let bits =
            |one: f32, other: f32| u64::from(one.to_bits()) << 32 | u64::from(other.to_bits());

        [
            self.from.x.to_bits(),
            self.from.y.to_bits(),
            self.from.z.to_bits(),
            bits(self.toward.x, self.toward.y),
            bits(self.toward.z, self.nearest),
            bits(self.outer.unwrap_or(0.0), 0.0),
        ]
    }
}

pub(crate) fn lit_by(lamp: &Lamp, reach: f32) -> Ball {
    let toward = lamp.toward.normalize_or(Vec3::NEG_Y);
    let ball = |ahead: f32, radius: f32| Ball {
        centre: lamp.at + (toward * ahead).as_dvec3(),
        radius,
    };
    let of_the_cone = lamp.cone.filter(|cone| cone.outer < FRAC_PI_2).map(|cone| {
        if cone.outer <= FRAC_PI_4 {
            let half = reach * 0.5 / cone.outer.max(0.0).cos();

            ball(half, half)
        } else {
            ball(reach * cone.outer.cos(), reach * cone.outer.sin())
        }
    });
    let of_the_profile = lamp
        .profile()
        .map(|profile| ball(reach * profile.throws.ahead, reach * profile.throws.radius));

    of_the_cone
        .into_iter()
        .chain(of_the_profile)
        .min_by(|one, other| one.radius.total_cmp(&other.radius))
        .unwrap_or(Ball {
            centre: lamp.at,
            radius: reach,
        })
}

pub(crate) fn spread_of(lamp: &Lamp) -> f32 {
    Seen::of(lamp).outer.map_or(1.0, f32::tan)
}

impl Map {
    fn across(&self) -> u32 {
        self.level().across()
    }

    fn level(&self) -> Level {
        self.plots.first().map_or(Level::LEAST, |plot| plot.level())
    }

    fn written(&self, eye: DVec3, leaves_out: u32) -> impl Iterator<Item = (Side, Looking, Clip)> {
        let across = self.across();
        let spread = self.seen.spread(across);
        let nearest = self.seen.nearest;
        let from = (self.seen.from - eye).as_vec3();
        let reach = self.reach;
        let texels_astray = self.texels_astray;

        self.seen.axes().into_iter().zip(self.plots.clone()).map(
            move |([right, up, toward], plot)| {
                let corner = plot.corner().map(|part| part as f32);
                let row = |axis: Vec3, over: f32| (axis / over).extend(-from.dot(axis) / over);
                let clip_from_world = Mat4::from_cols(
                    row(right, spread),
                    row(up, spread),
                    Vec4::new(0.0, 0.0, 0.0, nearest),
                    row(toward, 1.0),
                )
                .transpose();
                let whole = TEXELS_ACROSS as f32;

                (
                    Side {
                        seen_from: from.to_array(),
                        nearest,
                        right: right.to_array(),
                        spread,
                        up: up.to_array(),
                        across: across as f32,
                        toward: toward.to_array(),
                        corner,
                        texels_astray,
                    },
                    Looking {
                        clip_from_world: clip_from_world.to_cols_array_2d(),
                        scaled: [across as f32 / whole; 2],
                        shifted: corner.map(|at| (2.0 * at + across as f32) / whole - 1.0),
                        across: [across; 2],
                        depth_at_its_end: nearest / reach,
                        from: from.to_array(),
                        a_metre_away: texels_astray * 2.0 * spread / across as f32,
                        leaves_out,
                    },
                    plot.clip(),
                )
            },
        )
    }
}

impl Budget {
    const fn takes(&mut self, sides: usize) -> bool {
        let is_cheap = self.triangles >= self.each && self.sides >= sides;

        if self.lamps >= LAMPS_DRAWN_WHATEVER_THEY_COST && !is_cheap {
            self.puts_off = true;

            return false;
        }

        self.lamps += 1;
        self.sides = self.sides.saturating_sub(sides);
        self.triangles = self.triangles.saturating_sub(self.each);

        true
    }
}

fn kept_from(held: &Held, lamps: &[Lamp]) -> (Vec<Option<Map>>, Vec<Option<Map>>) {
    if held.lamps == lamps {
        return (held.maps.clone(), Vec::new());
    }

    let mut left = held.maps.clone();
    let mut maps: Vec<Option<Map>> = vec![None; lamps.len()];
    let seen: Vec<Seen> = lamps.iter().map(Seen::of).collect();

    for ((map, left), seen) in maps.iter_mut().zip(&mut left).zip(&seen) {
        *map = left.take_if(|left| left.seen == *seen);
    }

    let mut elsewhere: BTreeMap<[u64; 6], usize> = left
        .iter()
        .enumerate()
        .filter_map(|(index, map)| Some((map.as_ref()?.seen.key(), index)))
        .collect();

    for (map, seen) in maps.iter_mut().zip(&seen) {
        if map.is_none()
            && let Some(index) = elsewhere.remove(&seen.key())
        {
            *map = left[index].take();
        }
    }

    for ((map, left), seen) in maps.iter_mut().zip(&mut left).zip(&seen) {
        if map.is_none() {
            *map = left.take_if(|left| left.seen.sides() == seen.sides());
        }
    }

    (maps, left)
}

impl Held {
    fn follows(&self, lamps: &[Lamp]) -> Self {
        let (maps, left) = kept_from(self, lamps);
        let mut plots = self.plots.clone();

        for plot in left.into_iter().flatten().flat_map(|map| map.plots) {
            plots.give_back(plot);
        }

        let mut waited = self.waited.clone();

        let mut shone_bare = self.shone_bare.clone();

        waited.resize(lamps.len(), 0);
        shone_bare.resize(lamps.len(), false);

        Self {
            lamps: lamps.to_vec(),
            maps,
            waited,
            shone_bare,
            left_out: self.left_out.clone(),
            plots,
            finest: self.finest,
        }
    }

    fn is_told_what_changed(&mut self, wanting: &[Wanting], disturbed: &Disturbed) {
        for ((map, lamp), wanting) in self.maps.iter_mut().zip(&self.lamps).zip(wanting) {
            let Some(map) = map else {
                continue;
            };

            map.is_stale |= map.seen != Seen::of(lamp)
                || (wanting.is_seen && wanting.reach > map.reach)
                || disturbed.touches(&map.over);
        }
    }

    fn lets_go(&mut self, lamp: usize) {
        for plot in self.maps[lamp].take().into_iter().flat_map(|map| map.plots) {
            self.plots.give_back(plot);
        }
    }

    fn takes_plots(&mut self, count: usize, level: Level) -> Option<Vec<Plot>> {
        let mut plots = Vec::with_capacity(count);

        while plots.len() < count {
            let Some(plot) = self.plots.take(level) else {
                for plot in plots {
                    self.plots.give_back(plot);
                }

                return None;
            };

            plots.push(plot);
        }

        Some(plots)
    }
}

impl Choosing<'_> {
    fn sides(&self, lamp: usize) -> usize {
        Seen::of(&self.held.lamps[lamp]).sides()
    }

    fn holding_on(&self, lamp: usize) -> f32 {
        let importance = self.wanting[lamp].importance;

        if self.held.maps[lamp].is_some() {
            importance * HOLDS_ON_BY
        } else {
            importance
        }
    }

    fn presses(&self, lamp: usize) -> f32 {
        let waited = self.held.waited[lamp].saturating_add(1) as f32;
        let is_dark = self.held.maps[lamp].is_none();

        self.wanting[lamp].importance
            * waited
            * if is_dark {
                PRESSES_MORE_WHILE_DARK_BY
            } else {
                1.0
            }
    }

    fn asked(&self, lamp: usize) -> Level {
        let least = TEXELS_ACROSS_THE_LEAST as f32;
        let doublings = (self.wanting[lamp].texels_across / least)
            .max(f32::MIN_POSITIVE)
            .log2();

        self.held.maps[lamp]
            .as_ref()
            .map(|map| map.asked)
            .filter(|asked| (doublings - asked.doublings()).abs() <= DOUBLINGS_BEFORE_A_CHANGE)
            .unwrap_or_else(|| Level::nearest_to(doublings))
    }

    fn levels(&mut self, seen: &[usize]) -> Vec<(usize, Level, Level)> {
        let mut asking: Vec<(usize, Level, u32)> = seen
            .iter()
            .map(|lamp| (*lamp, self.asked(*lamp), self.sides(*lamp) as u32))
            .collect();

        let filled = |asking: &[(usize, Level, u32)], finest: Level| {
            asking
                .iter()
                .map(|(_, asked, sides)| sides * (*asked).min(finest).least_plots())
                .sum::<u32>()
        };
        let room = |share: f32| (LEAST_PLOTS as f32 * share) as u32;
        let had = self.held.finest;

        let finest = Level::from_the_finest_down().find(|finest| {
            let grows = had.is_some_and(|had| *finest > had);
            let share = if grows {
                SHARE_FILLED_BEFORE_ALL_GROW_FINER
            } else {
                1.0
            };

            filled(&asking, *finest) <= room(share)
        });

        self.held.finest = Some(finest.unwrap_or(Level::LEAST));

        let Some(finest) = finest else {
            let mut left = LEAST_PLOTS;

            asking.retain(|(_, _, sides)| {
                let has_room = *sides <= left;

                left -= if has_room { *sides } else { 0 };

                has_room
            });

            return asking
                .into_iter()
                .map(|(lamp, asked, _)| (lamp, asked, Level::LEAST))
                .collect();
        };

        let is_finer = |lamp: usize| {
            self.held.maps[lamp]
                .as_ref()
                .is_some_and(|map| map.level() > finest)
        };
        let holds_on = |lamp: usize| {
            self.wanting[lamp].importance * if is_finer(lamp) { HOLDS_ON_BY } else { 1.0 }
        };
        let mut left_over = filled(&asking, finest);

        let mut levels: Vec<(usize, Level, Level)> = asking
            .iter()
            .map(|(lamp, asked, _)| (*lamp, *asked, (*asked).min(finest)))
            .collect();
        let mut in_turn: Vec<usize> = (0..asking.len()).collect();

        in_turn
            .sort_by(|one, other| holds_on(asking[*other].0).total_cmp(&holds_on(asking[*one].0)));

        for index in in_turn {
            let (lamp, asked, sides) = asking[index];
            let share = if is_finer(lamp) {
                1.0
            } else {
                SHARE_FILLED_BEFORE_ONE_GROWS_FINER
            };
            let more = sides * 3 * finest.least_plots();

            if asked > finest && left_over + more <= room(share) {
                left_over += more;
                levels[index].2 = finest.finer();
            }
        }

        levels
    }

    fn lets_an_unseen_one_go(&mut self) -> bool {
        let least = (0..self.wanting.len())
            .filter(|lamp| !self.wanting[*lamp].is_seen && self.held.maps[*lamp].is_some())
            .min_by(|one, other| {
                let importance = |lamp: usize| self.wanting[lamp].importance;

                importance(*one).total_cmp(&importance(*other))
            });

        if let Some(lamp) = least {
            self.held.lets_go(lamp);
        }

        least.is_some()
    }

    fn plots_for(&mut self, count: usize, level: Level, least: Level) -> Option<Vec<Plot>> {
        let mut level = level;

        loop {
            if let Some(plots) = self.held.takes_plots(count, level) {
                return Some(plots);
            }

            if self.lets_an_unseen_one_go() {
                continue;
            }

            level = level.coarser().filter(|coarser| *coarser >= least)?;
        }
    }

    fn draws(&mut self, lamp: usize, asked: Level, plots: Vec<Plot>) {
        let reach = next_doubling(self.wanting[lamp].reach);
        let of = &self.held.lamps[lamp];

        self.held.maps[lamp] = Some(Map {
            plots,
            asked,
            seen: Seen::of(of),
            over: lit_by(of, reach),
            reach,
            is_stale: false,
            texels_astray: self.texels_astray,
        });
        self.held.waited[lamp] = 0;
        self.drawn.push(lamp as u32);
    }

    fn draws_anew(&mut self, (lamp, asked, level): (usize, Level, Level)) {
        let sides = self.sides(lamp);

        if !self.budget.takes(sides) {
            return;
        }

        self.held.lets_go(lamp);

        if let Some(plots) = self.plots_for(sides, level, Level::LEAST) {
            self.draws(lamp, asked, plots);
        }
    }

    fn grows_finer(&mut self, (lamp, asked, level): (usize, Level, Level), than: Level) {
        let sides = self.sides(lamp);

        let Some(plots) = self.plots_for(sides, level, than.finer()) else {
            return;
        };

        if self.budget.takes(sides) {
            self.held.lets_go(lamp);
            self.draws(lamp, asked, plots);
        } else {
            for plot in plots {
                self.held.plots.give_back(plot);
            }
        }
    }

    fn chooses(&mut self) -> Vec<Shines> {
        for lamp in 0..self.wanting.len() {
            let is_no_use = !self.wanting[lamp].is_seen
                && self.held.maps[lamp]
                    .as_ref()
                    .is_some_and(|map| map.is_stale);

            if is_no_use {
                self.held.lets_go(lamp);
            }
        }

        let mut seen: Vec<usize> = (0..self.wanting.len())
            .filter(|lamp| self.wanting[*lamp].is_seen)
            .collect();

        seen.sort_by(|one, other| self.holding_on(*other).total_cmp(&self.holding_on(*one)));

        let mut shines = vec![Shines::ThroughEverything; self.wanting.len()];
        let levels = self.levels(&seen);
        let has_room: Vec<bool> = {
            let mut has_room = vec![false; self.wanting.len()];

            for (lamp, _, _) in &levels {
                has_room[*lamp] = true;
            }

            has_room
        };

        for lamp in &seen {
            if !has_room[*lamp] {
                self.held.lets_go(*lamp);
            }
        }

        let level_now = |choosing: &Self, lamp: usize| {
            choosing.held.maps[lamp]
                .as_ref()
                .map(|map| (map.level(), map.is_stale))
        };

        for one in &levels {
            if level_now(self, one.0).is_some_and(|(level, _)| level > one.2) {
                self.draws_anew(*one);
            }
        }

        let mut pressing: Vec<(usize, Level, Level)> = levels
            .iter()
            .copied()
            .filter(|one| level_now(self, one.0).is_none_or(|(_, is_stale)| is_stale))
            .collect();

        pressing.sort_by(|one, other| self.presses(other.0).total_cmp(&self.presses(one.0)));

        for one in pressing {
            self.held.waited[one.0] = self.held.waited[one.0].saturating_add(1);
            self.draws_anew(one);
        }

        for one in &levels {
            if let Some((level, _)) = level_now(self, one.0)
                && level < one.2
                && !self.drawn.contains(&(one.0 as u32))
            {
                self.grows_finer(*one, level);
            }
        }

        for (lamp, asked, _) in &levels {
            shines[*lamp] = match &mut self.held.maps[*lamp] {
                Some(map) => {
                    map.asked = *asked;

                    Shines::ByItsMap
                }

                None if self.held.shone_bare[*lamp] => Shines::ThroughEverything,
                None => Shines::NotYet,
            };
        }

        self.held.shone_bare = shines
            .iter()
            .zip(self.wanting)
            .map(|(shines, wanting)| wanting.is_seen && *shines == Shines::ThroughEverything)
            .collect();

        shines
    }
}

fn left_out_by(lamps: &[Lamp], kindled: &[Kindled]) -> Vec<u32> {
    let are_lamps = lamps.len() - kindled.len();

    repeat_n(NOTHING_KINDLED, are_lamps)
        .chain(kindled.iter().map(|kindled| kindled.source))
        .collect()
}

fn next_doubling(reach: f32) -> f32 {
    reach.max(NEAREST_SEEN).log2().ceil().exp2()
}

impl Maps {
    fn has_its_atlases(&self, is_stained: bool) -> bool {
        self.atlas.holds_a_picture_of(ATLAS, Format::Depth)
            && holds_the_crests(&self.crests)
            && (!is_stained || holds_the_stains(&self.stains))
    }

    pub(crate) fn follows(
        &self,
        lamps: &[Lamp],
        wanting: &[Wanting],
        disturbed: &Disturbed,
        thrown: Throwing<'_>,
    ) -> Mapped {
        let has_an_atlas = self.has_its_atlases(thrown.is_stained);

        self.follows_with(
            lamps,
            wanting,
            if has_an_atlas {
                disturbed
            } else {
                &Disturbed::Everywhere
            },
            thrown,
        )
    }

    fn follows_with(
        &self,
        lamps: &[Lamp],
        wanting: &[Wanting],
        disturbed: &Disturbed,
        thrown: Throwing<'_>,
    ) -> Mapped {
        let mut held = self.held.follows(lamps);

        held.left_out = left_out_by(lamps, thrown.kindled);
        held.is_told_what_changed(wanting, disturbed);

        let mut choosing = Choosing {
            held,
            wanting,
            budget: Budget {
                lamps: 0,
                sides: MOST_SIDES_DRAWN_A_FRAME,
                triangles: MOST_TRIANGLES_THROWN_A_FRAME,
                each: thrown.triangles,
                puts_off: false,
            },
            drawn: Vec::new(),
            texels_astray: if thrown.is_cut_through {
                TEXELS_TOLD_APART
            } else {
                0.0
            },
        };

        let shines = choosing.chooses();

        Mapped {
            held: Arc::new(choosing.held),
            drawn: choosing.drawn,
            shines: shines.into(),
            puts_off: choosing.budget.puts_off,
        }
    }

    pub(crate) fn stays_as_it_is(&self, lamps: &[Lamp], is_stained: bool) -> Option<Mapped> {
        let is_done =
            self.held.lamps == lamps && !self.puts_off && !self.shines.contains(&Shines::NotYet);
        let is_there =
            self.held.maps.iter().all(Option::is_none) || self.has_its_atlases(is_stained);

        (is_done && is_there).then(|| Mapped {
            held: Arc::clone(&self.held),
            drawn: Vec::new(),
            shines: Arc::clone(&self.shines),
            puts_off: false,
        })
    }

    pub(crate) fn saw(&mut self, mapped: Option<Mapped>) {
        (self.held, self.shines, self.puts_off) = mapped.map_or_else(Default::default, |mapped| {
            (mapped.held, mapped.shines, mapped.puts_off)
        });

        if self.held.maps.iter().all(Option::is_none) {
            self.atlas.forget();
            self.stains.forget();
            self.crests.forget();
        }
    }
}

impl Mapped {
    pub(crate) fn is_waiting(&self) -> bool {
        self.puts_off || self.shines.contains(&Shines::NotYet)
    }

    pub(crate) fn maps_drawn(&self) -> u32 {
        self.drawn
            .iter()
            .filter_map(|lamp| self.map_of(*lamp as usize))
            .map(|map| map.plots.len() as u32)
            .sum()
    }

    fn map_of(&self, lamp: usize) -> Option<&Map> {
        self.held.maps.get(lamp)?.as_ref()
    }

    pub(crate) fn sides(&self, lamp: usize, eye: DVec3) -> impl Iterator<Item = Side> {
        self.map_of(lamp)
            .into_iter()
            .flat_map(move |map| map.written(eye, NOTHING_KINDLED))
            .map(|(side, _, _)| side)
    }

    pub(crate) fn sides_drawn(&self, eye: DVec3) -> SidesDrawn {
        let mut drawn = SidesDrawn::default();

        for (number, (side, _, clip)) in (0_u32..).zip(
            self.drawn
                .iter()
                .filter_map(|lamp| self.map_of(*lamp as usize))
                .flat_map(|map| map.written(eye, NOTHING_KINDLED)),
        ) {
            let [right, down] = clip.at;
            let across = (0..clip.size.width).step_by(TEXELS_ACROSS_THE_LEAST as usize);

            drawn.sides.extend(side.bytes());

            for (aside, below) in across
                .clone()
                .flat_map(|below| across.clone().map(move |aside| (aside, below)))
            {
                drawn.count += 1;
                drawn.tiles.extend(
                    Tile {
                        side: number,
                        corner: [right + aside, down + below],
                    }
                    .bytes(),
                );
            }
        }

        drawn
    }

    fn looks(&self, eye: DVec3, at_once: usize) -> Vec<Looks> {
        let all: Vec<(Looking, Clip)> = self
            .drawn
            .iter()
            .filter_map(|lamp| Some((*lamp as usize, self.map_of(*lamp as usize)?)))
            .flat_map(|(lamp, map)| map.written(eye, self.held.left_out[lamp]))
            .map(|(_, looking, clip)| (looking, clip))
            .collect();

        all.chunks(at_once.max(1))
            .map(|some| Looks {
                looking: some
                    .iter()
                    .flat_map(|(looking, _)| looking.bytes())
                    .collect(),
                clips: some.iter().map(|(_, clip)| *clip).collect(),
            })
            .collect()
    }

    pub(crate) fn thrown<'a>(
        &self,
        graph: &mut Graph<'a>,
        (world, culler): (&'a World, &'a Culler),
        (readied, maps): (&Readied, &'a Maps),
        boxes: Records,
    ) -> Option<Picture> {
        if self.held.maps.iter().all(Option::is_none) {
            return None;
        }

        if self.drawn.is_empty() {
            return graph.picture_left_in(&maps.atlas, ATLAS, Format::Depth);
        }

        let staying = graph.picture_staying_in(&maps.atlas, ATLAS, Format::Depth);
        let mut over = staying.map_or(Over::Nothing, |_| Over::WhatIsThere);
        let mut atlas = staying.unwrap_or_else(|| graph.picture(ATLAS, Format::Depth));

        for looks in self.looks(readied.from[0], readied.judging.looks_at_once()) {
            atlas = culler.thrown_onto(graph, (world, readied), looks, boxes, (atlas, over));
            over = Over::WhatIsThere;
        }

        if staying.is_none() {
            graph.keep_picture(atlas, &maps.atlas);
        }

        Some(atlas)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use glam::{DVec3, Vec3};

    use super::{
        Disturbed, LAMPS_DRAWN_WHATEVER_THEY_COST, MOST_TRIANGLES_THROWN_A_FRAME, Mapped, Maps,
        SIDES_ALL_AROUND, Shines, Throwing, Wanting,
    };
    use crate::{
        plots::{LEAST_PLOTS, Level, TEXELS_ACROSS},
        scene::{Cone, Lamp},
    };

    const NOTHING: Disturbed = Disturbed::Within(Vec::new());
    const CHEAP: u64 = 1000;
    const TOO_MANY_POINTS: usize = LEAST_PLOTS as usize / SIDES_ALL_AROUND + 100;
    const FRAMES_TO_SETTLE_IN: usize = 200;

    fn point(number: usize) -> Lamp {
        Lamp {
            at: DVec3::new(number as f64 * 4.0, 2.0, 0.0),
            toward: Vec3::NEG_Y,
            candela: Vec3::ONE,
            radius: 0.05,
            cone: None,
            pattern: None,
        }
    }

    fn points(count: usize) -> Vec<Lamp> {
        (0..count).map(point).collect()
    }

    fn wanting(importance: f32, texels_across: f32) -> Wanting {
        Wanting {
            is_seen: true,
            importance,
            texels_across,
            reach: 3.0,
        }
    }

    fn fading(count: usize, texels_across: f32) -> Vec<Wanting> {
        (0..count)
            .map(|number| wanting(1.0 / (1.0 + number as f32), texels_across))
            .collect()
    }

    fn frame(maps: &mut Maps, (lamps, wanting): (&[Lamp], &[Wanting]), each: u64) -> Mapped {
        disturbed(maps, (lamps, wanting), &NOTHING, each)
    }

    fn disturbed(
        maps: &mut Maps,
        (lamps, wanting): (&[Lamp], &[Wanting]),
        disturbed: &Disturbed,
        each: u64,
    ) -> Mapped {
        let mapped = maps.follows_with(
            lamps,
            wanting,
            disturbed,
            Throwing {
                kindled: &[],
                triangles: each,
                is_cut_through: false,
                is_stained: false,
            },
        );

        maps.saw(Some(mapped.clone()));

        mapped
    }

    fn settled(maps: &mut Maps, seen: (&[Lamp], &[Wanting]), each: u64) -> Mapped {
        (0..FRAMES_TO_SETTLE_IN)
            .map(|_| frame(maps, seen, each))
            .find(|mapped| !mapped.is_waiting() && mapped.drawn.is_empty())
            .expect("a frame that draws nothing")
    }

    fn levels(mapped: &Mapped) -> Vec<Option<Level>> {
        mapped
            .held
            .maps
            .iter()
            .map(|map| map.as_ref().map(|map| map.level()))
            .collect()
    }

    fn no_two_meet(mapped: &Mapped) -> bool {
        let least = Level::LEAST.across();
        let taken: Vec<[u32; 2]> = mapped
            .held
            .maps
            .iter()
            .flatten()
            .flat_map(|map| &map.plots)
            .flat_map(|plot| {
                let corner = plot.corner();
                let across = plot.level().across() / least;

                (0..across * across).map(move |one| {
                    [
                        corner[0] + one % across * least,
                        corner[1] + one / across * least,
                    ]
                })
            })
            .collect();

        taken.iter().flatten().all(|at| *at < TEXELS_ACROSS)
            && taken.iter().collect::<BTreeSet<_>>().len() == taken.len()
    }

    #[test]
    fn a_lamp_is_drawn_once_and_again_only_once_it_moves_or_reaches_farther() {
        let mut maps = Maps::default();
        let mut lamps = points(2);
        let mut wants = vec![wanting(0.5, 256.0); 2];

        let first = frame(&mut maps, (&lamps, &wants), CHEAP);
        let second = frame(&mut maps, (&lamps, &wants), CHEAP);

        lamps[1].at.y += 0.1;

        let moved = frame(&mut maps, (&lamps, &wants), CHEAP);

        lamps[1].candela *= 3.0;
        wants[0].reach *= 1.2;

        let brighter = frame(&mut maps, (&lamps, &wants), CHEAP);

        wants[0].reach *= 2.0;

        let far_brighter = frame(&mut maps, (&lamps, &wants), CHEAP);

        assert_eq!(
            [first, second, moved, brighter, far_brighter].map(|mapped| mapped.drawn),
            [vec![0, 1], vec![], vec![1], vec![], vec![0]]
        );
    }

    #[test]
    fn the_nearer_a_lamp_the_finer_its_map_and_a_beam_is_drawn_from_one_side() {
        let mut maps = Maps::default();
        let mut lamps = points(4);

        lamps[3].cone = Some(Cone {
            inner: 0.2,
            outer: 0.4,
        });

        let wants = [900.0, 250.0, 10.0, 500.0].map(|texels| wanting(0.5, texels));

        let mapped = frame(&mut maps, (&lamps, &wants), CHEAP);

        assert_eq!(
            levels(&mapped)
                .into_iter()
                .map(|level| level.map(Level::across))
                .collect::<Vec<_>>(),
            [1024, 256, 64, 512].map(Some)
        );
        assert_eq!(mapped.maps_drawn() as usize, 3 * SIDES_ALL_AROUND + 1);
        assert!(no_two_meet(&mapped));
    }

    #[test]
    fn where_there_is_no_room_for_all_those_that_matter_least_shine_through_everything() {
        let mut maps = Maps::default();
        let lamps = points(TOO_MANY_POINTS);
        let wants = fading(TOO_MANY_POINTS, 300.0);

        let mapped = settled(&mut maps, (&lamps, &wants), CHEAP);
        let has_a_map = LEAST_PLOTS as usize / SIDES_ALL_AROUND;

        assert!(
            mapped
                .shines
                .iter()
                .enumerate()
                .all(|(lamp, shines)| *shines
                    == if lamp < has_a_map {
                        Shines::ByItsMap
                    } else {
                        Shines::ThroughEverything
                    })
        );
        assert!(no_two_meet(&mapped));
    }

    #[test]
    fn an_eye_that_sways_never_takes_a_map_away_and_gives_it_back() {
        for (count, texels) in [(TOO_MANY_POINTS, 300.0), (60, 700.0), (9, 1000.0)] {
            let mut maps = Maps::default();
            let lamps = points(count);
            let at_first = fading(count, texels);

            let before = settled(&mut maps, (&lamps, &at_first), CHEAP);

            let swaying = |turn: usize| -> Vec<Wanting> {
                at_first
                    .iter()
                    .enumerate()
                    .map(|(lamp, had)| {
                        let sways = 1.0 + 0.05 * ((turn * 7 + lamp * 3) as f32).sin();

                        Wanting {
                            importance: had.importance * sways,
                            texels_across: had.texels_across * sways,
                            ..*had
                        }
                    })
                    .collect()
            };
            let drawn: Vec<usize> = (0..60)
                .map(|turn| {
                    let mapped = frame(&mut maps, (&lamps, &swaying(turn)), CHEAP);

                    assert_eq!(mapped.shines, before.shines);

                    mapped.drawn.len()
                })
                .collect();

            assert_eq!(drawn[30..].iter().sum::<usize>(), 0, "{count} {drawn:?}");
        }
    }

    #[test]
    fn a_costly_scene_brings_its_lamps_in_over_frames_and_starves_none_of_them() {
        const LAMPS: usize = 40;

        let mut maps = Maps::default();
        let lamps = points(LAMPS);
        let wants = fading(LAMPS, 100.0);
        let costly = MOST_TRIANGLES_THROWN_A_FRAME;

        let first = frame(&mut maps, (&lamps, &wants), costly);

        assert_eq!(first.drawn, [0, 1, 2, 3]);
        assert!(first.is_waiting());
        assert_eq!(first.shines[4..], [Shines::NotYet; LAMPS - 4]);

        settled(&mut maps, (&lamps, &wants), costly);

        let mut drawn = vec![0; LAMPS];

        for _ in 0..FRAMES_TO_SETTLE_IN {
            let mapped = disturbed(&mut maps, (&lamps, &wants), &Disturbed::Everywhere, costly);

            assert_eq!(mapped.drawn.len(), LAMPS_DRAWN_WHATEVER_THEY_COST);
            assert!(
                mapped
                    .shines
                    .iter()
                    .all(|shines| *shines == Shines::ByItsMap)
            );

            for lamp in mapped.drawn {
                drawn[lamp as usize] += 1;
            }
        }

        assert!(drawn.iter().all(|times| *times > 0), "{drawn:?}");
    }

    #[test]
    fn a_lamp_that_gains_room_shines_on_until_its_map_is_drawn() {
        let mut maps = Maps::default();
        let lamps = points(TOO_MANY_POINTS);
        let mut wants = fading(TOO_MANY_POINTS, 64.0);
        let costly = MOST_TRIANGLES_THROWN_A_FRAME;

        settled(&mut maps, (&lamps, &wants), costly);

        for want in wants.iter_mut().take(300) {
            want.is_seen = false;
        }

        let after = frame(&mut maps, (&lamps, &wants), costly);

        assert!(after.is_waiting());
        assert!(!after.shines.contains(&Shines::NotYet));

        let settled = settled(&mut maps, (&lamps, &wants), costly);

        assert!(
            settled.shines[300..]
                .iter()
                .all(|shines| *shines == Shines::ByItsMap)
        );
    }

    #[test]
    fn a_map_goes_with_its_lamp_wherever_that_is_listed_and_is_kept_while_unseen() {
        let mut maps = Maps::default();
        let lamps = points(6);
        let wants = vec![wanting(0.5, 256.0); 6];
        let turned_about: Vec<Lamp> = lamps.iter().rev().copied().collect();
        let unseen: Vec<Wanting> = wants
            .iter()
            .map(|wanting| Wanting {
                is_seen: false,
                ..*wanting
            })
            .collect();

        settled(&mut maps, (&lamps, &wants), CHEAP);

        let listed_otherwise = frame(&mut maps, (&turned_about, &wants), CHEAP);
        let one_less = frame(&mut maps, (&turned_about[1..], &wants[1..]), CHEAP);
        let looked_away = frame(&mut maps, (&turned_about[1..], &unseen[1..]), CHEAP);
        let looked_back = frame(&mut maps, (&turned_about[1..], &wants[1..]), CHEAP);

        for mapped in [&listed_otherwise, &one_less, &looked_away, &looked_back] {
            assert_eq!(mapped.maps_drawn(), 0);
        }

        assert!(
            looked_back
                .shines
                .iter()
                .all(|shines| *shines == Shines::ByItsMap)
        );
    }
}
