mod policy;

use std::{
    collections::{BTreeMap, VecDeque},
    mem,
    sync::Arc,
    time::Duration,
};

use laurus_core::{Coding, span};
use laurus_platform::Size;
use laurus_vk::{BuiltSoFar, Device, Heap, Landed, MemoryUse, Pixels, Room, Texture};
use parking_lot::Mutex;
use rayon::prelude::*;

pub use self::policy::HeldAndWanted;
use self::policy::{By, Change, Kind, Levels, OffBy, Plan, Policy, Want};
use crate::{
    error::{Error, Result},
    fitting::size_after,
    wanted::{Asked, those_asked},
    world::{Exchange, Loader, Mesh, ShapeSource, Shaped, Texels, World, bytes_of_meshes},
};

const TICKS_A_SECOND: f32 = 60.0;
const TICKS_TOLD_APART: u32 = 1 << 7;
const TICKS_OF_A_FADE: f32 = 20.0;
const FADES_FROM: u32 = 16;
const IS_LEAVING: u32 = 1 << 23;
const LEVELS_FADED_FROM: u32 = 24;
const MOST_LEVELS_FADED: u32 = 7;
const MOST_ASKS_KEPT: usize = 1 << 16;
const HEARS_NOTHING_OF_A_NEW_SLOT_FOR: Duration = Duration::from_millis(250);
const TRIED_AGAIN_AFTER: Duration = Duration::from_secs(1);
const KEPT_FREE: u64 = 8;
const LEFT_OVER_IN_BLOCKS: u64 = 3;
const AS_GOOD_AS_A_LEVEL: f32 = 1e-3;
const TURNS_UNTIL_NO_FRAME_READS_WHAT_WAS_LET_GO: usize = 4;

pub trait Stored: Send + Sync {
    fn levels_since(&self, level: u32) -> Option<Vec<Vec<u8>>>;
}

#[derive(Clone)]
pub struct Streamed<'a> {
    pub tail: Texels<'a>,
    pub size: Size,
    pub left_out: u32,
    pub from: Arc<dyn Stored>,
}

#[derive(Clone)]
pub(crate) struct Source {
    pub texture: u32,
    pub coding: Coding,
    pub size: Size,
    pub levels: u32,
    pub left_out: u32,
    pub from: Arc<dyn Stored>,
}

struct Held {
    parcel: u32,
    slot: u32,
    source: Source,
}

#[derive(Clone, Copy)]
struct Heeded {
    stream: u32,
    since: Duration,
}

#[derive(Clone, Copy)]
struct Fading {
    stream: u32,
    begun: Duration,
    leaves_for: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Wanting {
    pub stream: u32,
    pub level: u32,
    pub may_be_off_by: f32,
    pub is_seen: bool,
}

struct HeldShape {
    parcel: u32,
    source: ShapeSource,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Streaming {
    pub textures: HeldAndWanted,
    pub shapes: HeldAndWanted,
    pub room: u64,
    pub levels_coarser: u32,
    pub coming: u32,
}

#[derive(Default)]
pub(crate) struct Streams {
    policy: Policy,
    held: BTreeMap<u32, Held>,
    shapes: BTreeMap<u32, HeldShape>,
    slots: BTreeMap<u32, Heeded>,
    numbered: u32,
    now: Duration,
    asked: Mutex<Vec<Asked>>,
    asked_of_shapes: Mutex<Vec<Wanting>>,
    waiting: Vec<Change>,
    fading: Vec<Fading>,
    leaving: VecDeque<u64>,
    coming: u32,
    room: u64,
    waits_until: Duration,
    given: Option<u64>,
    pub(crate) sharpened: u64,
}

struct Raising {
    stream: u32,
    to: u32,
    source: Source,
}

struct RaisingAShape {
    stream: u32,
    to: u32,
    source: ShapeSource,
}

#[must_use]
pub struct Raise {
    loader: Loader,
    each: Vec<Raising>,
    shapes: Vec<RaisingAShape>,
}

struct RaisedShape {
    stream: u32,
    asked: u32,
    came: Option<(u32, Vec<Mesh>)>,
}

struct Raised {
    stream: u32,
    to: u32,
    texture: Option<Texture>,
}

#[must_use]
pub struct Brought {
    each: Vec<Raised>,
    shapes: Vec<RaisedShape>,
    failed: Option<Error>,
}

fn ticks_of(now: Duration) -> f64 {
    (now.as_secs_f64() * f64::from(TICKS_A_SECOND)) % f64::from(TICKS_TOLD_APART)
}

fn fade_word(now: Duration, levels: u32, is_leaving: bool) -> u32 {
    let stamped = ticks_of(now) as u32 % TICKS_TOLD_APART;
    let leaves = if is_leaving { IS_LEAVING } else { 0 };

    stamped << FADES_FROM | leaves | levels.min(MOST_LEVELS_FADED) << LEVELS_FADED_FROM
}

fn fade_lasts() -> Duration {
    Duration::from_secs_f32(TICKS_OF_A_FADE / TICKS_A_SECOND)
}

impl Source {
    fn bytes_since(&self) -> Vec<u64> {
        let mut bytes: Vec<u64> = (0..self.levels)
            .map(|level| {
                let (width, height) = Coding::level_of(self.size.width, self.size.height, level);

                self.coding.bytes_of(width, height)
            })
            .collect();

        for level in (1..bytes.len()).rev() {
            bytes[level - 1] += bytes[level];
        }

        bytes
    }

    fn level_read_by(&self, halvings_read_across: u32) -> u32 {
        let sides = [self.size.width, self.size.height].map(|side| (side.max(1) as f32).log2());
        let halvings = (sides[0] + sides[1] - halvings_read_across as f32) / 2.0;

        (halvings + AS_GOOD_AS_A_LEVEL).floor().max(0.0) as u32
    }
}

impl Raise {
    fn read(&self) -> Vec<Option<Vec<Vec<u8>>>> {
        self.each
            .par_iter()
            .map_init(
                || span("read levels"),
                |_, Raising { to, source, .. }| {
                    source
                        .from
                        .levels_since(*to)
                        .filter(|levels| levels.len() as u32 == source.levels - to)
                },
            )
            .collect()
    }

    fn read_shapes(&self) -> Vec<Option<Shaped>> {
        self.shapes
            .par_iter()
            .map(|RaisingAShape { to, source, .. }| source.from.begun_with(source.stages_at(*to)))
            .collect()
    }

    fn uploaded(
        &mut self,
        read: &[Option<Vec<Vec<u8>>>],
        shapes: &[Option<Shaped>],
    ) -> Result<(Vec<Texture>, Vec<Vec<Mesh>>)> {
        let levels: Vec<Vec<&[u8]>> = read
            .iter()
            .flatten()
            .map(|levels| levels.iter().map(Vec::as_slice).collect())
            .collect();
        let pixels: Vec<Pixels<'_>> = self
            .each
            .iter()
            .zip(read)
            .filter(|(_, read)| read.is_some())
            .zip(&levels)
            .map(|((Raising { to, source, .. }, _), levels)| Pixels {
                format: source.coding.into(),
                size: size_after(source.size, *to),
                levels,
            })
            .collect();

        let textures = self.loader.puts_up(&pixels)?;
        let meshes = self
            .shapes
            .iter()
            .zip(shapes)
            .filter_map(|(RaisingAShape { source, .. }, shaped)| {
                Some(self.loader.begun_with(shaped.as_ref()?, source))
            })
            .collect::<Result<_>>()?;

        self.loader.lands()?;

        Ok((textures, meshes))
    }

    pub fn brought(mut self) -> Brought {
        let (read, shapes) = rayon::join(|| self.read(), || self.read_shapes());

        let (textures, meshes, failed) = match self.uploaded(&read, &shapes) {
            Ok((textures, meshes)) => (textures, meshes, None),
            Err(error) => (Vec::new(), Vec::new(), Some(error)),
        };
        let mut textures = textures.into_iter();
        let mut meshes = meshes.into_iter();

        Brought {
            each: self
                .each
                .iter()
                .zip(read)
                .map(|(Raising { stream, to, .. }, read)| Raised {
                    stream: *stream,
                    to: *to,
                    texture: read.and_then(|_| textures.next()),
                })
                .collect(),
            shapes: self
                .shapes
                .iter()
                .zip(shapes)
                .map(
                    |(RaisingAShape { stream, to, source }, shaped)| RaisedShape {
                        stream: *stream,
                        asked: *to,
                        came: shaped.and_then(|shaped| {
                            Some((source.level_with(shaped.stages), meshes.next()?))
                        }),
                    },
                )
                .collect(),
            failed,
        }
    }
}

impl Streams {
    pub fn adds(&mut self, parcel: u32, slot: u32, source: Source) -> u32 {
        let stream = self.numbered;

        self.numbered += 1;
        self.policy.adds(
            stream,
            Kind::Texture,
            Levels {
                bytes: source.bytes_since(),
                off_by: OffBy::ALevelEach,
            },
            source.left_out,
        );
        self.heeds(slot, stream);
        self.held.insert(
            stream,
            Held {
                parcel,
                slot,
                source,
            },
        );

        stream
    }

    pub fn adds_a_shape(&mut self, parcel: u32, source: ShapeSource, held: u64) -> u32 {
        let stream = self.numbered;
        let levels = Levels {
            bytes: source.bytes_with(),
            off_by: OffBy::Errors(source.errors()),
        };
        let coarsest = levels.bytes.len() as u32 - 1;

        self.numbered += 1;
        self.policy.adds(stream, Kind::Shape, levels, coarsest);
        self.policy.weighs(stream, coarsest, held);
        self.shapes.insert(stream, HeldShape { parcel, source });

        stream
    }

    pub fn shape(&self, stream: u32) -> Option<&ShapeSource> {
        self.shapes.get(&stream).map(|held| &held.source)
    }

    pub fn shape_of_a_parcel(&self, stream: u32) -> Option<(u32, &ShapeSource)> {
        self.shapes
            .get(&stream)
            .map(|held| (held.parcel, &held.source))
    }

    pub fn levels_short_of(&self, stream: u32) -> Option<i32> {
        self.policy.levels_short_of(stream)
    }

    pub fn textures_short_of(&self, slot: u32) -> Option<i32> {
        self.slots
            .get(&slot)
            .and_then(|heeded| self.levels_short_of(heeded.stream))
    }

    pub fn stream_of_each_mesh(&self) -> impl Iterator<Item = (u32, u32)> {
        self.shapes
            .iter()
            .flat_map(|(stream, held)| held.source.meshes.iter().map(move |mesh| (*mesh, *stream)))
    }

    pub fn hears_of_shapes(&self, wanted: impl Iterator<Item = Wanting>) {
        let mut asked = self.asked_of_shapes.lock();

        let left = MOST_ASKS_KEPT.saturating_sub(asked.len());

        asked.extend(wanted.take(left));
    }

    pub fn removes(&mut self, stream: u32) {
        self.policy.removes(stream);
        self.shapes.remove(&stream);

        if let Some(held) = self.held.remove(&stream) {
            self.slots.remove(&held.slot);
        }

        self.fading.retain(|fading| fading.stream != stream);
    }

    fn heeds(&mut self, slot: u32, stream: u32) {
        self.slots.insert(
            slot,
            Heeded {
                stream,
                since: self.now + HEARS_NOTHING_OF_A_NEW_SLOT_FOR,
            },
        );
    }

    pub fn moves(&mut self, from: u32, to: u32) {
        if let Some(Heeded { stream, .. }) = self.slots.remove(&from) {
            self.heeds(to, stream);

            if let Some(held) = self.held.get_mut(&stream) {
                held.slot = to;
            }
        }
    }

    pub fn holds(&self, slot: u32) -> bool {
        self.slots.contains_key(&slot)
    }

    pub fn are_any_textures(&self) -> bool {
        !self.held.is_empty()
    }

    pub fn are_any_shapes(&self) -> bool {
        !self.shapes.is_empty()
    }

    fn are_any(&self) -> bool {
        self.are_any_textures() || self.are_any_shapes()
    }

    pub fn bytes_of_the_tail(&self, stream: u32) -> u64 {
        self.policy.bytes_of_the_tail(stream)
    }

    pub fn bytes_past_the_tails(&self) -> u64 {
        self.policy.bytes_past_the_tails()
    }

    pub fn hears(&self, landed: &[Landed]) {
        let mut asked = self.asked.lock();

        let left = MOST_ASKS_KEPT.saturating_sub(asked.len());

        asked.extend(those_asked(landed).take(left));
    }

    fn heeds_what_was_asked(&mut self, heeds_new_slots: bool) {
        for wanting in mem::take(self.asked_of_shapes.get_mut()) {
            let by = if wanting.is_seen {
                By::Pixels
            } else {
                By::Rays
            };

            let want = Want {
                level: wanting.level,
                may_be_off_by: wanting.may_be_off_by,
            };

            self.policy.hears(wanting.stream, want, by);
        }

        for Asked { slot, pixels, rays } in mem::take(self.asked.get_mut()) {
            let Some(Heeded { stream, since }) = self.slots.get(&slot).copied() else {
                continue;
            };
            let Some(Held { source, .. }) = self.held.get(&stream) else {
                continue;
            };

            if !heeds_new_slots && self.now < since {
                continue;
            }

            for (halvings, by) in [(pixels, By::Pixels), (rays, By::Rays)] {
                if let Some(halvings) = halvings {
                    self.policy
                        .hears(stream, source.level_read_by(halvings), by);
                }
            }
        }
    }

    fn measures(&mut self, device: &Device, heap: &Heap) -> u64 {
        if let Some(given) = self.given {
            self.room = given;
            self.policy.takes_no_more_at_once_than(None);

            return given;
        }

        let Room { most, used } = device.room();
        let MemoryUse {
            reserved,
            used: in_blocks,
        } = device.memory();

        let ours = self.policy.held() + self.policy.on_its_way();
        let in_the_heap = heap.bytes().saturating_sub(heap.free_bytes());
        let holes =
            reserved.saturating_sub(in_blocks) + heap.held_bytes().saturating_sub(in_the_heap);

        let holes_that_fill = holes.saturating_sub(ours / LEFT_OVER_IN_BLOCKS);
        let others = used.saturating_sub(holes_that_fill).saturating_sub(ours);

        self.room = (most - most / KEPT_FREE).saturating_sub(others);
        self.policy
            .takes_no_more_at_once_than(Some(most.saturating_sub(used)));
        self.room
    }

    fn told(&self) -> Streaming {
        Streaming {
            textures: self.policy.of_a_kind(Kind::Texture),
            shapes: self.policy.of_a_kind(Kind::Shape),
            room: self.room,
            levels_coarser: self.policy.levels_coarser() as u32,
            coming: self.coming,
        }
    }
}

impl World {
    pub fn streaming(&self) -> Streaming {
        self.streams.told()
    }

    pub fn triangles_built_a_frame(&self) -> u64 {
        self.pace.triangles_a_turn()
    }

    pub fn built(&self) -> BuiltSoFar {
        self.pace.built()
    }

    pub const fn gives_what_is_streamed(&mut self, bytes: Option<u64>) {
        self.streams.given = bytes;
    }

    pub(crate) const fn sharpened(&self) -> u64 {
        self.streams.sharpened
    }

    pub(crate) fn ticks(&self) -> f32 {
        ticks_of(self.streams.now) as f32
    }

    pub(crate) fn slots_told_of(&self) -> Option<u32> {
        self.streams
            .are_any_textures()
            .then(|| self.device.slots_of_textures())
    }

    pub(crate) fn streams_anything(&self) -> bool {
        self.streams.are_any()
    }

    pub(crate) fn forgets_what_was_asked(&mut self) {
        self.streams.asked.get_mut().clear();
        self.streams.asked_of_shapes.get_mut().clear();
        self.streams.policy.forgets_what_was_asked();
    }

    pub(crate) fn hears(&self, landed: &[Landed]) {
        if self.streams.are_any_textures() {
            self.streams.hears(landed);
        }
    }

    pub fn streams(&mut self, passed: Duration) -> Result<Option<Raise>> {
        self.pace.turns();

        if !self.streams.are_any() {
            return Ok(None);
        }

        self.streams.now += passed;
        self.streams.turns();
        self.streams.heeds_what_was_asked(false);
        self.ends_the_fades(fade_lasts())?;

        let room = self.streams.measures(&self.device, &self.heap);
        let may_raise = self.streams.coming == 0 && self.streams.now >= self.streams.waits_until;

        let Plan { sheds, mut raises } = self.streams.policy.passes(passed, room, may_raise);
        let (of_shapes, sheds) = self.streams.parted(sheds);

        self.streams.waiting.extend(of_shapes);

        if may_raise {
            raises.append(&mut self.streams.waiting);
        }

        self.begins_to_shed(&sheds)?;

        if !self.streams.fading.is_empty() {
            self.streams.sharpened += 1;
        }

        Ok(self.raise(&raises))
    }

    pub fn settles_what_was_asked(&mut self) -> Result<bool> {
        let mut has_changed = !self.streams.fading.is_empty();

        self.ends_the_fades(Duration::ZERO)?;
        self.streams.heeds_what_was_asked(true);

        loop {
            let room = self.streams.measures(&self.device, &self.heap);
            let Plan { sheds, mut raises } = self.streams.policy.plans_at_once(room);
            let (of_shapes, sheds) = self.streams.parted(sheds);

            raises.append(&mut self.streams.waiting);
            raises.extend(of_shapes);

            if sheds.is_empty() && raises.is_empty() {
                raises = self.streams.policy.shapes_finer_than_wanted();
            }

            if sheds.is_empty() && raises.is_empty() {
                return Ok(has_changed);
            }

            has_changed = true;
            self.sheds(&sheds)?;

            if let Some(raise) = self.raise(&raises) {
                self.takes(raise.brought(), false)?;
            }
        }
    }

    pub fn takes_up(&mut self, brought: Brought) -> Result<()> {
        self.takes(brought, true)
    }

    fn raise(&mut self, raises: &[Change]) -> Option<Raise> {
        if raises.is_empty() {
            return None;
        }

        self.streams.coming = raises.len() as u32;

        Some(Raise {
            loader: Loader::into(&self.device, &self.heap, &self.numbers, Some(&self.pace)),
            shapes: raises
                .iter()
                .filter_map(|Change { stream, to }| {
                    Some(RaisingAShape {
                        stream: *stream,
                        to: *to,
                        source: self.streams.shape(*stream)?.clone(),
                    })
                })
                .collect(),
            each: raises
                .iter()
                .filter_map(|Change { stream, to }| {
                    Some(Raising {
                        stream: *stream,
                        to: *to,
                        source: self.streams.held.get(stream)?.source.clone(),
                    })
                })
                .collect(),
        })
    }

    fn takes(&mut self, brought: Brought, fades: bool) -> Result<()> {
        let mut exchanges = Vec::new();

        self.streams.coming = 0;
        self.takes_shapes(brought.shapes, brought.failed.is_some())?;

        for Raised {
            stream,
            to,
            texture,
        } in brought.each
        {
            let Some(texture) = texture else {
                if brought.failed.is_some() {
                    self.streams.policy.given_up(stream);
                } else {
                    self.streams.policy.stays_as_it_is(stream);
                }

                continue;
            };
            let Some(had) = self.streams.policy.resident(stream) else {
                continue;
            };
            let gained = had.saturating_sub(to);

            exchanges.extend(self.streams.exchange(stream, texture, |now| {
                if fades {
                    fade_word(now, gained, false)
                } else {
                    0
                }
            }));
            self.streams.policy.now_holds(stream, to);

            if fades {
                self.streams.fading.push(Fading {
                    stream,
                    begun: self.streams.now,
                    leaves_for: None,
                });
            }
        }

        self.streams.sharpened += 1;
        self.exchanges(exchanges)?;

        match brought.failed {
            Some(error) => {
                self.streams.waits_until = self.streams.now + TRIED_AGAIN_AFTER;

                Err(error)
            }

            None => Ok(()),
        }
    }

    fn takes_shapes(&mut self, shapes: Vec<RaisedShape>, has_failed: bool) -> Result<()> {
        for RaisedShape {
            stream,
            asked,
            came,
        } in shapes
        {
            let Some(had) = self.streams.policy.resident(stream) else {
                continue;
            };
            let gains = |to: u32| to == asked || (asked..had).contains(&to);

            let Some((to, meshes)) = came.filter(|(to, _)| gains(*to)) else {
                if has_failed {
                    self.streams.policy.given_up(stream);
                } else {
                    self.streams.policy.stays_as_it_is(stream);
                }

                continue;
            };

            let bytes = bytes_of_meshes(&meshes);

            self.reshapes(stream, meshes)?;
            self.streams
                .lets_go_of(self.streams.policy.bytes_of(stream));
            self.streams.policy.weighs(stream, to, bytes);
            self.streams.policy.now_holds(stream, to);

            if to != asked {
                self.streams.policy.comes_no_finer(stream);
            }
        }

        Ok(())
    }

    fn begins_to_shed(&mut self, sheds: &[Change]) -> Result<()> {
        let now = self.streams.now;
        let mut exchanges = Vec::with_capacity(sheds.len());

        for Change { stream, to } in sheds {
            let (Some(held), Some(had)) = (
                self.streams.held.get(stream),
                self.streams.policy.resident(*stream),
            ) else {
                continue;
            };

            exchanges.push(Exchange {
                parcel: held.parcel,
                texture: held.source.texture,
                with: None,
                faded: fade_word(now, to.saturating_sub(had), true),
            });
            self.streams
                .fading
                .retain(|fading| fading.stream != *stream);
            self.streams.fading.push(Fading {
                stream: *stream,
                begun: now,
                leaves_for: Some(*to),
            });
        }

        self.exchanges(exchanges)
    }

    fn ends_the_fades(&mut self, lasting: Duration) -> Result<()> {
        let now = self.streams.now;
        let ended: Vec<Fading> = self
            .streams
            .fading
            .extract_if(.., |fading| now >= fading.begun + lasting)
            .collect();
        let arrived = ended
            .iter()
            .filter(|fading| fading.leaves_for.is_none())
            .filter_map(|fading| {
                let held = self.streams.held.get(&fading.stream)?;

                Some(Exchange {
                    parcel: held.parcel,
                    texture: held.source.texture,
                    with: None,
                    faded: 0,
                })
            })
            .collect();
        let sheds: Vec<Change> = ended
            .iter()
            .filter_map(|fading| {
                Some(Change {
                    stream: fading.stream,
                    to: fading.leaves_for?,
                })
            })
            .collect();

        self.exchanges(arrived)?;
        self.sheds(&sheds)
    }

    fn sheds(&mut self, sheds: &[Change]) -> Result<()> {
        let mut held = Vec::with_capacity(sheds.len());

        for Change { stream, to } in sheds {
            if let Some(one) = self.streams.held.get(stream)
                && let Some(had) = self.streams.policy.resident(*stream)
                && let Some(texture) = self.texture_of(one.parcel, one.source.texture)
            {
                held.push((*stream, *to, texture, to.saturating_sub(had)));
            }
        }

        if held.is_empty() {
            return Ok(());
        }

        let finer: Vec<(&Texture, u32)> = held
            .iter()
            .map(|(_, _, texture, fewer)| (texture, *fewer))
            .collect();
        let copied = match self.device.coarser(&finer) {
            Ok(copied) => copied,

            Err(error) => {
                for (stream, ..) in &held {
                    self.streams.policy.given_up(*stream);
                }

                return Err(error.into());
            }
        };

        let mut exchanges = Vec::with_capacity(held.len());

        for ((stream, to, ..), texture) in held.iter().zip(copied) {
            if let Some(texture) = texture {
                exchanges.extend(self.streams.exchange(*stream, texture, |_| 0));
            }

            self.streams.policy.now_holds(*stream, *to);
        }

        self.streams.sharpened += 1;
        self.exchanges(exchanges)
    }
}

impl Streams {
    fn parted(&self, changes: Vec<Change>) -> (Vec<Change>, Vec<Change>) {
        changes
            .into_iter()
            .partition(|change| self.shapes.contains_key(&change.stream))
    }

    fn turns(&mut self) {
        if self.leaving.len() >= TURNS_UNTIL_NO_FRAME_READS_WHAT_WAS_LET_GO {
            self.leaving.pop_back();
        }

        self.leaving.push_front(0);
        self.policy.waits_for_what_leaves(self.leaving.iter().sum());
    }

    fn lets_go_of(&mut self, bytes: u64) {
        match self.leaving.front_mut() {
            Some(leaving) => *leaving += bytes,
            None => self.leaving.push_front(bytes),
        }

        self.waits_for_what_leaves();
    }

    fn waits_for_what_leaves(&mut self) {
        self.policy.waits_for_what_leaves(self.leaving.iter().sum());
    }

    fn exchange(
        &mut self,
        stream: u32,
        with: Texture,
        faded: impl FnOnce(Duration) -> u32,
    ) -> Option<Exchange> {
        let held = self.held.get(&stream)?;
        let exchange = Exchange {
            parcel: held.parcel,
            texture: held.source.texture,
            faded: faded(self.now),
            with: Some(with),
        };
        let had = held.slot;

        if let Some(with) = &exchange.with {
            self.moves(had, with.slot());
        }

        self.lets_go_of(self.policy.bytes_of(stream));

        Some(exchange)
    }
}
