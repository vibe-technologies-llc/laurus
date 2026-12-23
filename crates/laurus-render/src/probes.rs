use std::collections::BTreeMap;

use glam::{DVec3, Vec3};
use laurus_platform::Size;
use laurus_vk::{Compute, Format, Graph, Kept, Pass, Picture, Records, Shared};
use parking_lot::Mutex;

use crate::{
    culling::over_groups,
    error::Result,
    eye::Readied,
    gpu::Gpu,
    heavens::knows_the_heavens,
    lasting::Given,
    painter::{shows_the_world, stands_in_the_weather},
    shaders::{Echo, Lattice, Lighting, Tier, probed, regrown, shone, steeped, walled},
    stood::{Ball, Disturbed},
    wanted::room_for_what_no_one_heeds,
    weather::Weathered,
    world::{Stock, World},
};

pub(crate) const TIERS: usize = 4;
const METRES_BETWEEN_PROBES: [f64; TIERS] = [1.0, 2.5, 6.0, 15.0];
const CELLS_OFF_ROUND_NUMBERS: f64 = 0.4863;
const BLOCKS_OF_A_WINDOW: [i32; 3] = [5, 3, 5];
const PROBES_ACROSS_A_BLOCK: i32 = 4;
const PROBES_OF_A_BLOCK: u32 = 64;
const BLOCKS_ACROSS_THE_ATLAS: u32 = 32;
const TEXELS_OF_LIGHT_ACROSS_A_BLOCK: u32 = 64;
const TEXELS_OF_DEPTH_ACROSS_A_BLOCK: u32 = 128;
const ECHOES_OF_A_PROBE: u64 = 80;
const FEWEST_ROWS: u32 = 10;
const MOST_ROWS: u32 = 20;
const NO_SLOT: u32 = u32::MAX;
const WALLS_OF_A_PROBE: u64 = 256;
const NO_WALL: [u8; size_of::<u32>()] = 0xff7f_7f7f_u32.to_ne_bytes();
const TURNS_KEPT_WHILE_UNASKED: u64 = 240;
const TURNS_KEPT_WHILE_ROOM_IS_SHORT: u64 = 8;
const BLOCKS_LIT_A_FRAME: usize = 24;
const BLOCKS_FIRST_LIT_A_FRAME: usize = 96;
const FEWEST_BLOCKS_LIT_BY_A_SMALL_EYE: usize = 2;
const PIXELS_OF_A_WHOLE_EYE: u64 = 1280 * 720;
const PIXELS_OF_AN_EYE_WITHOUT_THE_FINEST: u64 = 640 * 360;
const ROUNDS_THAT_WEIGH_AS_ONE: f32 = 4.0;
const ROUNDS_BEFORE_REST: u32 = 128;
const ROUNDS_BEFORE_A_STILL_PICTURE: u32 = 12;
const ROUNDS_HEEDED_WHILE_THINGS_MOVE: u32 = 14;
const ROUNDS_HEEDED_BESIDE_WHAT_MOVED: u32 = 6;
const ROUNDS_HEEDED_ONCE_LIT_OTHERWISE: u32 = 1;
const METRES_LIT_BESIDE_WHAT_MOVED: f32 = 2.0;
const MOST_THAT_MOVE_HEEDED_APART: usize = 64;
const SEED: u32 = 0x9e37_79b9;
const SCRAMBLED_BY: u32 = 0x85eb_ca6b;
const OFTEN_EACH_TIER_IS_LIT: [f64; TIERS] = [4.0, 3.0, 2.0, 1.5];

type At = (u8, [i32; 3]);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Held {
    slot: u32,
    lit: u32,
    plumbed: u32,
    rounds: u32,
    asked: u64,
    last: u64,
}

#[derive(Clone, Default)]
struct Known {
    stock: Option<Stock>,
    held: BTreeMap<At, Held>,
    free: Vec<u32>,
    rows: u32,
    turn: u64,
}

#[derive(Default)]
pub(crate) struct Probes {
    known: Mutex<Known>,
    around: Kept,
    ahead: Kept,
    far: Kept,
    walls: Kept,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Standing {
    pub eye: DVec3,
    pub about: Vec3,
    pub size: Size,
    pub is_settling: bool,
}

pub(crate) struct Stirred<'a> {
    pub by: &'a Disturbed,
    pub lamps: Vec<Ball>,
    pub is_lit_otherwise: bool,
    pub is_still: bool,
}

struct Told {
    lattice: Shared,
    slots: Shared,
}

pub(crate) struct Probed {
    next: Known,
    rows_before: u32,
    lit: Vec<u8>,
    blocks: u32,
    before: Told,
    after: Told,
    is_waiting: bool,
}

struct Asked {
    at: At,
    held: Option<Held>,
}

#[derive(Clone, Copy)]
pub(crate) struct Atlases {
    around: Picture,
    ahead: Picture,
    far: Picture,
    walls: Records,
}

pub(crate) struct Prober {
    walled: Compute,
    probed: Weathered<Compute>,
    steeped: Compute,
    regrown: Compute,
}

struct Window {
    first: [[i32; 3]; TIERS],
}

const fn light_of(rows: u32) -> Size {
    Size {
        width: BLOCKS_ACROSS_THE_ATLAS * TEXELS_OF_LIGHT_ACROSS_A_BLOCK,
        height: rows * TEXELS_OF_LIGHT_ACROSS_A_BLOCK,
    }
}

const fn depth_of(rows: u32) -> Size {
    Size {
        width: BLOCKS_ACROSS_THE_ATLAS * TEXELS_OF_DEPTH_ACROSS_A_BLOCK,
        height: rows * TEXELS_OF_DEPTH_ACROSS_A_BLOCK,
    }
}

const fn walls_of(rows: u32) -> u64 {
    (rows * BLOCKS_ACROSS_THE_ATLAS * PROBES_OF_A_BLOCK) as u64
        * WALLS_OF_A_PROBE
        * size_of::<u32>() as u64
}

fn metres_of_a_block(tier: usize) -> f64 {
    METRES_BETWEEN_PROBES[tier] * f64::from(PROBES_ACROSS_A_BLOCK)
}

fn share_of_new_light(rounds: u32) -> f32 {
    ROUNDS_THAT_WEIGH_AS_ONE / (rounds as f32 + ROUNDS_THAT_WEIGH_AS_ONE)
}

fn chance_of((tier, [x, y, z]): At, rounds: u32) -> u32 {
    [x, y, z, i32::from(tier), rounds as i32]
        .into_iter()
        .fold(SEED, |mixed, part| {
            (mixed ^ part as u32)
                .wrapping_mul(SCRAMBLED_BY)
                .rotate_left(13)
        })
}

fn first_probe((tier, block): At) -> DVec3 {
    (DVec3::from(block.map(f64::from)) * f64::from(PROBES_ACROSS_A_BLOCK) + CELLS_OFF_ROUND_NUMBERS)
        * METRES_BETWEEN_PROBES[usize::from(tier)]
}

fn ball_of(at: At) -> Ball {
    let metres = metres_of_a_block(usize::from(at.0));

    Ball {
        centre: (DVec3::from(at.1.map(f64::from)) + 0.5) * metres,
        radius: (metres * 0.5 * f64::sqrt(3.0)) as f32,
    }
}

impl Window {
    fn about(centre: DVec3) -> Self {
        Self {
            first: std::array::from_fn(|tier| {
                let middle = (centre / metres_of_a_block(tier)).floor().to_array();

                std::array::from_fn(|axis| middle[axis] as i32 - BLOCKS_OF_A_WINDOW[axis] / 2)
            }),
        }
    }

    fn blocks(&self) -> impl Iterator<Item = At> {
        let [x, y, z] = BLOCKS_OF_A_WINDOW;

        self.first
            .iter()
            .zip(0_u8..)
            .flat_map(move |(first, tier)| {
                (0..z).flat_map(move |deep| {
                    (0..y).flat_map(move |up| {
                        (0..x).map(move |across| {
                            (tier, [first[0] + across, first[1] + up, first[2] + deep])
                        })
                    })
                })
            })
    }

    fn told(&self, standing: &Standing, rows: u32, slots: impl Iterator<Item = u32>) -> Told {
        let lattice = Lattice {
            tier: std::array::from_fn(|tier| {
                let spacing = METRES_BETWEEN_PROBES[tier];
                let first = first_probe((tier as u8, self.first[tier]));

                Tier {
                    eye: ((standing.eye - first) / spacing).as_vec3().to_array(),
                    spacing: spacing as f32,
                }
            }),
            about: standing.about.to_array(),
            tiers: TIERS as u32,
            rows,
        };
        let slots: Vec<u8> = slots.flat_map(u32::to_ne_bytes).collect();

        Told {
            lattice: Shared::of(&lattice.bytes()),
            slots: Shared::of(&slots),
        }
    }
}

impl Standing {
    fn pixels(&self) -> u64 {
        u64::from(self.size.width) * u64::from(self.size.height)
    }

    fn finest_tier(&self) -> u8 {
        u8::from(self.pixels() < PIXELS_OF_AN_EYE_WITHOUT_THE_FINEST)
    }

    fn blocks_lit_a_frame(&self) -> usize {
        let share = self.pixels() as f64 / PIXELS_OF_A_WHOLE_EYE as f64;

        ((BLOCKS_LIT_A_FRAME as f64 * share.min(1.0)) as usize)
            .max(FEWEST_BLOCKS_LIT_BY_A_SMALL_EYE)
    }
}

impl Held {
    const fn heeds_at_most(&mut self, rounds: u32) {
        if self.lit > rounds {
            self.lit = rounds;
        }
    }

    fn slot_once_lit(self) -> u32 {
        if self.lit > 0 { self.slot } else { NO_SLOT }
    }
}

impl Known {
    fn is_stirred_by(&mut self, stirred: &Stirred<'_>) {
        if stirred.is_still {
            return;
        }

        let rounds = if stirred.is_lit_otherwise {
            ROUNDS_HEEDED_ONCE_LIT_OTHERWISE
        } else {
            ROUNDS_HEEDED_WHILE_THINGS_MOVE
        };
        let beside: Vec<Ball> = match stirred.by {
            Disturbed::Within(balls) if balls.len() <= MOST_THAT_MOVE_HEEDED_APART => balls
                .iter()
                .map(|ball| Ball {
                    radius: ball.radius + METRES_LIT_BESIDE_WHAT_MOVED,
                    ..*ball
                })
                .collect(),
            _ => Vec::new(),
        };

        for (at, held) in &mut self.held {
            held.heeds_at_most(rounds);

            let whole = ball_of(*at);

            if held.lit > ROUNDS_HEEDED_BESIDE_WHAT_MOVED
                && beside.iter().any(|ball| ball.meets(&whole))
            {
                held.heeds_at_most(ROUNDS_HEEDED_BESIDE_WHAT_MOVED);
                held.plumbed = held.plumbed.min(ROUNDS_HEEDED_BESIDE_WHAT_MOVED);
            }

            if held.lit > ROUNDS_HEEDED_ONCE_LIT_OTHERWISE
                && stirred.lamps.iter().any(|ball| ball.meets(&whole))
            {
                held.heeds_at_most(ROUNDS_HEEDED_ONCE_LIT_OTHERWISE);
            }
        }
    }

    fn let_go_of_one_unasked_for(&mut self, turns: u64) -> Option<u32> {
        let (at, held) = self
            .held
            .iter()
            .min_by_key(|(_, held)| held.asked)
            .map(|(at, held)| (*at, *held))?;

        (held.asked + turns < self.turn).then(|| {
            self.held.remove(&at);

            held.slot
        })
    }

    fn slot(&mut self) -> Option<u32> {
        if let Some(slot) = self.free.pop() {
            return Some(slot);
        }

        if let Some(slot) = self.let_go_of_one_unasked_for(TURNS_KEPT_WHILE_UNASKED) {
            return Some(slot);
        }

        if self.rows >= MOST_ROWS {
            return self.let_go_of_one_unasked_for(TURNS_KEPT_WHILE_ROOM_IS_SHORT);
        }

        let before = self.rows;

        self.rows = (before * 2).clamp(FEWEST_ROWS, MOST_ROWS);
        self.free
            .extend((before * BLOCKS_ACROSS_THE_ATLAS..self.rows * BLOCKS_ACROSS_THE_ATLAS).rev());
        self.free.pop()
    }

    fn asked_for(&mut self, at: At, finest: u8) -> Option<Held> {
        if !self.held.contains_key(&at) {
            if at.0 < finest {
                return None;
            }

            let slot = self.slot()?;

            self.held.insert(
                at,
                Held {
                    slot,
                    lit: 0,
                    plumbed: 0,
                    rounds: 0,
                    asked: self.turn,
                    last: 0,
                },
            );
        }

        let turn = self.turn;

        self.held.get_mut(&at).map(|held| {
            held.asked = turn;

            *held
        })
    }

    fn those_lit_now(
        &self,
        asked: &[Asked],
        standing: &Standing,
        stirred: &Stirred<'_>,
    ) -> Vec<At> {
        let centre = standing.eye + standing.about.as_dvec3();
        let away = |at: At| ball_of(at).centre.distance_squared(centre).to_bits();
        let mut fresh = Vec::new();
        let mut others = Vec::new();

        for (at, held) in asked
            .iter()
            .filter_map(|asked| Some((asked.at, asked.held?)))
        {
            if held.lit == 0 {
                fresh.push(at);
            } else if held.lit < ROUNDS_BEFORE_REST || !stirred.is_still {
                let waited = (self.turn - held.last) as f64;

                others.push((at, waited * OFTEN_EACH_TIER_IS_LIT[usize::from(at.0)]));
            }
        }

        fresh.sort_by_key(|at| (u8::MAX - at.0, away(*at)));
        others.sort_by(|(_, one), (_, other)| other.total_cmp(one));

        if !standing.is_settling {
            let at_once = standing.blocks_lit_a_frame();

            let of_the_coarsest = fresh
                .iter()
                .take_while(|(tier, _)| usize::from(*tier) == TIERS - 1)
                .count();

            fresh.truncate(
                of_the_coarsest.max(BLOCKS_FIRST_LIT_A_FRAME * at_once / BLOCKS_LIT_A_FRAME),
            );
            others.truncate(at_once.saturating_sub(fresh.len() / 4));
        }

        fresh.extend(others.into_iter().map(|(at, _)| at));

        fresh
    }

    fn followed(self, standing: &Standing, stirred: &Stirred<'_>) -> Probed {
        let mut next = self;

        let rows_before = next.rows;

        next.turn += 1;
        next.is_stirred_by(stirred);

        let window = Window::about(standing.eye + standing.about.as_dvec3());
        let finest = standing.finest_tier();

        let mut asked: Vec<Asked> = window.blocks().map(|at| Asked { at, held: None }).collect();

        for asked in asked.iter_mut().rev() {
            asked.held = next.asked_for(asked.at, finest);
        }

        let before = window.told(
            standing,
            next.rows,
            asked
                .iter()
                .map(|asked| asked.held.map_or(NO_SLOT, Held::slot_once_lit)),
        );

        let now = next.those_lit_now(&asked, standing, stirred);
        let mut lit = Vec::with_capacity(now.len() * size_of::<Lighting>());

        for at in &now {
            let Some(held) = next.held.get_mut(at) else {
                continue;
            };

            lit.extend(
                Lighting {
                    first_probe: (first_probe(*at) - standing.eye).as_vec3().to_array(),
                    spacing: METRES_BETWEEN_PROBES[usize::from(at.0)] as f32,
                    slot: held.slot,
                    chance: chance_of(*at, held.last as u32),
                    share: share_of_new_light(held.lit),
                    share_of_depth: share_of_new_light(held.plumbed),
                    rounds: held.rounds,
                }
                .bytes(),
            );

            held.lit += 1;
            held.plumbed += 1;
            held.rounds = held.rounds.saturating_add(1);
            held.last = next.turn;
        }

        let after = window.told(
            standing,
            next.rows,
            asked.iter().map(|asked| {
                next.held
                    .get(&asked.at)
                    .filter(|_| asked.held.is_some())
                    .map_or(NO_SLOT, |held| held.slot_once_lit())
            }),
        );
        let is_waiting = standing.is_settling
            && asked.iter().any(|asked| {
                next.held
                    .get(&asked.at)
                    .is_some_and(|held| held.lit < ROUNDS_BEFORE_A_STILL_PICTURE)
            });

        Probed {
            next,
            rows_before,
            blocks: now.len() as u32,
            lit,
            before,
            after,
            is_waiting,
        }
    }
}

impl Probes {
    fn has_its_atlases_of(&self, rows: u32) -> bool {
        rows > 0
            && self
                .around
                .holds_a_picture_of(light_of(rows), Format::FourHalves)
            && self
                .ahead
                .holds_a_picture_of(light_of(rows), Format::FourHalves)
            && self
                .far
                .holds_a_picture_of(depth_of(rows), Format::TwoHalves)
            && self.walls.holds_records_of(walls_of(rows))
    }

    pub(crate) fn follows(
        &self,
        world: &World,
        standing: &Standing,
        stirred: &Stirred<'_>,
    ) -> Probed {
        let stock = world.stock();
        let mut next = self.known.lock().clone();

        let is_of_this_world = next
            .stock
            .as_ref()
            .is_some_and(|had| had.is_of_the_same_world(&stock));

        if !is_of_this_world || !self.has_its_atlases_of(next.rows) {
            next = Known::default();
        }

        let is_dressed_otherwise = next
            .stock
            .replace(stock.clone())
            .is_some_and(|had| had != stock);

        if is_dressed_otherwise {
            for held in next.held.values_mut() {
                held.heeds_at_most(ROUNDS_HEEDED_BESIDE_WHAT_MOVED);
            }
        }

        next.followed(standing, stirred)
    }

    pub(crate) fn saw(&self, probed: Probed) {
        *self.known.lock() = probed.next;
    }
}

impl Probed {
    pub(crate) const fn is_waiting(&self) -> bool {
        self.is_waiting
    }
}

fn is_asked_of(pass: &mut Pass<'_, '_>, told: &Told, atlases: Atlases) {
    pass.shares(shone::bound::LATTICES, &told.lattice)
        .shares(shone::bound::SLOTS_OF_THE_LATTICE, &told.slots)
        .reads(shone::bound::PROBES_AROUND, atlases.around)
        .reads(shone::bound::PROBES_AHEAD, atlases.ahead)
        .reads(shone::bound::PROBES_FAR, atlases.far)
        .reads_records(shone::bound::PROBES_WALLS, atlases.walls);
}

pub(crate) fn knows_no_probes(pass: &mut Pass<'_, '_>, blank: Picture) {
    pass.is_given(shone::bound::LATTICES, &Lattice::ZEROED.bytes())
        .is_given(shone::bound::SLOTS_OF_THE_LATTICE, &NO_SLOT.to_ne_bytes())
        .reads(shone::bound::PROBES_AROUND, blank)
        .reads(shone::bound::PROBES_AHEAD, blank)
        .reads(shone::bound::PROBES_FAR, blank)
        .is_given(shone::bound::PROBES_WALLS, &NO_WALL);
}

pub(crate) fn knows_the_probes(
    pass: &mut Pass<'_, '_>,
    heard: Option<(&Probed, Atlases)>,
    blank: Picture,
) {
    match heard {
        Some((probed, atlases)) => is_asked_of(pass, &probed.after, atlases),
        None => knows_no_probes(pass, blank),
    }
}

impl Prober {
    pub(crate) fn new(gpu: &Gpu) -> Result<Self> {
        let device = gpu.device();

        Ok(Self {
            walled: Compute::new(device, &walled::PROGRAM, &walled::COMPUTE_MAIN)?,
            probed: Weathered::made(|switches| {
                Ok(Compute::switched(
                    device,
                    &probed::PROGRAM,
                    &probed::COMPUTE_MAIN,
                    switches,
                )?)
            })?,
            steeped: Compute::new(device, &steeped::PROGRAM, &steeped::COMPUTE_MAIN)?,
            regrown: Compute::new(device, &regrown::PROGRAM, &regrown::COMPUTE_MAIN)?,
        })
    }

    fn atlases_before<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        probes: &'a Probes,
        probed: &Probed,
    ) -> Option<(Atlases, bool)> {
        let (before, now) = (probed.rows_before, probed.next.rows);

        if before == 0 {
            return None;
        }

        if before == now {
            return Some((
                Atlases {
                    around: graph.picture_staying_in(
                        &probes.around,
                        light_of(now),
                        Format::FourHalves,
                    )?,
                    ahead: graph.picture_staying_in(
                        &probes.ahead,
                        light_of(now),
                        Format::FourHalves,
                    )?,
                    far: graph.picture_staying_in(&probes.far, depth_of(now), Format::TwoHalves)?,
                    walls: graph.records_staying_in(&probes.walls, walls_of(now))?,
                },
                true,
            ));
        }

        let had = Atlases {
            around: graph.picture_left_in(&probes.around, light_of(before), Format::FourHalves)?,
            ahead: graph.picture_left_in(&probes.ahead, light_of(before), Format::FourHalves)?,
            far: graph.picture_left_in(&probes.far, depth_of(before), Format::TwoHalves)?,
            walls: graph.records_left_in(&probes.walls, walls_of(before))?,
        };
        let blank = Atlases::blank(graph, now);
        let mut pass = graph.compute(&self.regrown, light_of(before), &[]);

        pass.reads(regrown::bound::AROUND_BEFORE, had.around)
            .reads(regrown::bound::AHEAD_BEFORE, had.ahead)
            .reads(regrown::bound::FAR_BEFORE, had.far)
            .reads_records(regrown::bound::WALLS_BEFORE, had.walls);

        Some((
            Atlases {
                around: pass.writes(regrown::bound::AROUND, blank.around),
                ahead: pass.writes(regrown::bound::AHEAD, blank.ahead),
                far: pass.writes(regrown::bound::FAR, blank.far),
                walls: pass.writes_records(regrown::bound::WALLS, blank.walls),
            },
            false,
        ))
    }

    fn echoes<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        world: &'a World,
        (readied, probed): (&Readied, &Probed),
        given: &Given,
        (harmonics, atlases): (Records, Atlases),
    ) -> Records {
        let probes = probed.blocks * PROBES_OF_A_BLOCK;
        let echoes = graph.records(
            u64::from(probes.next_power_of_two()) * ECHOES_OF_A_PROBE * size_of::<Echo>() as u64,
        );
        let unheeded = room_for_what_no_one_heeds(graph, world);
        let mut pass = graph.compute(
            world
                .joint()
                .map_or_else(|| self.probed.by(readied), |joint| &joint.probed),
            over_groups(probes),
            &[],
        );

        shows_the_world(&mut pass, world, readied);
        pass.traces(probed::bound::TRACED, given.structure)
            .shares(probed::bound::LIGHTS, &readied.lights)
            .shares(probed::bound::BOUGHS, &readied.boughs)
            .shares(probed::bound::LAMPS, &readied.lamps)
            .is_given(probed::bound::LIGHTING, &probed.lit)
            .reads_records(probed::bound::HARMONICS, harmonics);
        stands_in_the_weather(&mut pass, readied);
        knows_the_heavens(&mut pass, &given.charts);

        is_asked_of(&mut pass, &probed.before, atlases);

        if let Some(unheeded) = unheeded {
            pass.writes_records(probed::bound::WANTED, unheeded);
        }

        pass.writes_records(probed::bound::ECHOES, echoes)
    }

    fn walls<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        world: &'a World,
        (readied, probed): (&Readied, &Probed),
        given: &Given,
        (onto, builds_upon_them): (Records, bool),
    ) -> Records {
        let mut pass = graph.compute(
            &self.walled,
            over_groups(probed.blocks * PROBES_OF_A_BLOCK),
            &[],
        );

        shows_the_world(&mut pass, world, readied);
        pass.traces(walled::bound::TRACED, given.structure)
            .is_given(walled::bound::LIGHTING, &probed.lit);

        if builds_upon_them {
            pass.writes_upon_records(walled::bound::WALLS, onto)
        } else {
            pass.writes_records(walled::bound::WALLS, onto)
        }
    }

    pub(crate) fn lit<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        world: &'a World,
        probes: &'a Probes,
        (readied, probed): (&Readied, &Probed),
        (given, harmonics): (&Given, Records),
    ) -> Atlases {
        let had = self.atlases_before(graph, probes, probed);

        if probed.blocks == 0
            && let Some((had, true)) = had
        {
            return had;
        }

        let onto = had.map_or_else(
            || Atlases::blank(graph, probed.next.rows),
            |(atlases, _)| atlases,
        );
        let walls = self.walls(
            graph,
            world,
            (readied, probed),
            given,
            (onto.walls, had.is_some()),
        );
        let heard = match had {
            Some((had, _)) => Atlases { walls, ..had },
            None => Atlases::knowing_only(walls, given.charts.sky),
        };
        let echoes = self.echoes(graph, world, (readied, probed), given, (harmonics, heard));
        let mut pass = graph.compute(
            &self.steeped,
            over_groups(probed.blocks * PROBES_OF_A_BLOCK),
            &[],
        );

        pass.is_given(steeped::bound::LIGHTING, &probed.lit)
            .reads_records(steeped::bound::ECHOES, echoes);

        let mut writes = |binding, picture| {
            if had.is_some() {
                pass.writes_upon(binding, picture)
            } else {
                pass.writes(binding, picture)
            }
        };

        let atlases = Atlases {
            around: writes(steeped::bound::AROUND, onto.around),
            ahead: writes(steeped::bound::AHEAD, onto.ahead),
            far: writes(steeped::bound::FAR, onto.far),
            walls,
        };

        if !had.is_some_and(|(_, stays)| stays) {
            graph.keep_picture(atlases.around, &probes.around);
            graph.keep_picture(atlases.ahead, &probes.ahead);
            graph.keep_picture(atlases.far, &probes.far);
            graph.keep_records(atlases.walls, &probes.walls);
        }

        atlases
    }
}

impl Atlases {
    const fn knowing_only(walls: Records, blank: Picture) -> Self {
        Self {
            around: blank,
            ahead: blank,
            far: blank,
            walls,
        }
    }

    fn blank(graph: &mut Graph<'_>, rows: u32) -> Self {
        Self {
            around: graph.picture(light_of(rows), Format::FourHalves),
            ahead: graph.picture(light_of(rows), Format::FourHalves),
            far: graph.picture(depth_of(rows), Format::TwoHalves),
            walls: graph.records(walls_of(rows)),
        }
    }
}

#[cfg(test)]
mod tests;
