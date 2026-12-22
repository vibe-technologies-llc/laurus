use std::{
    cmp::Reverse,
    collections::{BTreeMap, BTreeSet},
    mem,
    time::Duration,
};

const REMEMBERED_FOR: Duration = Duration::from_secs(1);
const LOOKED_AT_IN_A_TURN: usize = 1024;
const MOST_COARSER: usize = 16;
const KEPT_FOR_COPIES: u64 = 16;
const MOST_RAISED_AT_ONCE: usize = 64;
const MOST_BYTES_RAISED_AT_ONCE: u64 = 48 << 20;
const MOST_BYTES_SHED_AT_ONCE: u64 = 64 << 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum By {
    Pixels,
    Rays,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Change {
    pub stream: u32,
    pub to: u32,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Plan {
    pub sheds: Vec<Change>,
    pub raises: Vec<Change>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HeldAndWanted {
    pub count: u32,
    pub held: u64,
    pub wanted: u64,
}

#[derive(Clone, Copy, Debug, Default)]
struct Asked {
    lately: Option<Want>,
    before: Option<Want>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Urgency {
    is_for_rays: bool,
    lacking: Reverse<u32>,
    stream: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Unasked {
    since: Duration,
    stream: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Texture,
    Shape,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Want {
    pub level: u32,
    pub may_be_off_by: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Levels {
    pub bytes: Vec<u64>,
    pub off_by: OffBy,
}

#[derive(Clone, Debug, PartialEq)]
pub enum OffBy {
    ALevelEach,
    Errors(Vec<f32>),
}

#[derive(Debug)]
struct Stream {
    kind: Kind,
    bytes: Vec<u64>,
    off_by: OffBy,
    tail: u32,
    finest: u32,
    resident: u32,
    coming: Option<u32>,
    pixels: Asked,
    rays: Asked,
    turned_at: Duration,
    asked_at: Duration,
    wants: [u32; MOST_COARSER],
    urgency: Option<Urgency>,
    welcome: Option<Urgency>,
    unasked: Option<Unasked>,
}

#[derive(Debug, Default)]
pub struct Policy {
    now: Duration,
    streams: BTreeMap<u32, Stream>,
    next: u32,
    taken: [u64; MOST_COARSER],
    held: u64,
    coming: u64,
    leaving: u64,
    most_at_once: Option<u64>,
    coarser: usize,
    urgent: BTreeSet<Urgency>,
    welcome: BTreeSet<Urgency>,
    spare: BTreeSet<Unasked>,
    keeps_shapes_no_finer_than_wanted: bool,
}

impl Asked {
    fn hears(&mut self, want: Want) {
        self.lately = Some(self.lately.map_or(want, |had| had.and(want)));
    }

    const fn turns(&mut self) {
        self.before = self.lately;
        self.lately = None;
    }

    fn want(self) -> Option<Want> {
        self.lately.into_iter().chain(self.before).reduce(Want::and)
    }
}

impl From<u32> for Want {
    fn from(level: u32) -> Self {
        Self {
            level,
            may_be_off_by: 0.0,
        }
    }
}

impl Want {
    fn and(self, other: Self) -> Self {
        Self {
            level: self.level.min(other.level),
            may_be_off_by: self.may_be_off_by.min(other.may_be_off_by),
        }
    }
}

impl OffBy {
    fn made_coarser(&self, want: Want, doublings: u32) -> u32 {
        let level = want.level;

        match self {
            Self::ALevelEach => level + doublings,
            Self::Errors(_) if doublings == 0 => level,

            Self::Errors(errors) => {
                let most = want.may_be_off_by * 2.0_f32.powi(doublings as i32);
                let coarser = errors.iter().skip(level as usize + 1);

                level + coarser.take_while(|error| **error <= most).count() as u32
            }
        }
    }
}

impl Stream {
    fn bytes_since(&self, level: u32) -> u64 {
        self.bytes.get(level as usize).copied().unwrap_or(0)
    }

    fn wanted(&self, coarser: usize) -> u32 {
        let coarser = coarser as u32;
        let by_pixels = self
            .pixels
            .want()
            .map(|want| self.off_by.made_coarser(want, coarser.saturating_sub(1)));
        let by_rays = self
            .rays
            .want()
            .map(|want| self.off_by.made_coarser(want, coarser));

        by_pixels
            .into_iter()
            .chain(by_rays)
            .fold(self.tail, u32::min)
            .max(self.finest)
    }

    fn is_wanted_by_rays_alone(&self, level: u32) -> bool {
        self.pixels.want().is_none_or(|want| want.level > level)
    }
}

impl Policy {
    pub fn adds(&mut self, stream: u32, kind: Kind, levels: Levels, resident: u32) {
        let Levels { bytes, off_by } = levels;
        let tail = resident;

        let held = Stream {
            kind,
            wants: [tail; MOST_COARSER],
            bytes,
            off_by,
            tail,
            finest: 0,
            resident,
            coming: None,
            pixels: Asked::default(),
            rays: Asked::default(),
            turned_at: self.now,
            asked_at: Duration::ZERO,
            urgency: None,
            welcome: None,
            unasked: None,
        };

        let bytes = held.bytes_since(tail);

        self.held += bytes;

        for taken in &mut self.taken {
            *taken += bytes;
        }

        self.streams.insert(stream, held);
    }

    pub fn removes(&mut self, stream: u32) {
        let Some(held) = self.streams.remove(&stream) else {
            return;
        };

        self.held -= held.bytes_since(held.resident);
        self.coming -= held.coming.map_or(0, |level| held.bytes_since(level));

        for (taken, level) in self.taken.iter_mut().zip(held.wants) {
            *taken -= held.bytes_since(level);
        }

        held.urgency.map(|urgency| self.urgent.remove(&urgency));
        held.welcome.map(|welcome| self.welcome.remove(&welcome));
        held.unasked.map(|unasked| self.spare.remove(&unasked));
    }

    pub fn resident(&self, stream: u32) -> Option<u32> {
        self.streams.get(&stream).map(|held| held.resident)
    }

    pub fn levels_short_of(&self, stream: u32) -> Option<i32> {
        self.streams
            .get(&stream)
            .map(|held| held.resident as i32 - held.wants[0] as i32)
    }

    pub fn bytes_of(&self, stream: u32) -> u64 {
        self.streams
            .get(&stream)
            .map_or(0, |held| held.bytes_since(held.resident))
    }

    pub fn of_a_kind(&self, kind: Kind) -> HeldAndWanted {
        self.streams.values().filter(|held| held.kind == kind).fold(
            HeldAndWanted::default(),
            |sum, held| HeldAndWanted {
                count: sum.count + 1,
                held: sum.held + held.bytes_since(held.resident),
                wanted: sum.wanted + held.bytes_since(held.wants[0]),
            },
        )
    }

    pub fn weighs(&mut self, stream: u32, level: u32, bytes: u64) {
        let Some(held) = self.streams.get_mut(&stream) else {
            return;
        };
        let Some(said) = held.bytes.get_mut(level as usize) else {
            return;
        };
        let had = mem::replace(said, bytes);

        if held.resident == level {
            self.held = self.held - had + bytes;
        }

        if held.coming == Some(level) {
            self.coming = self.coming - had + bytes;
        }

        for (taken, _) in self
            .taken
            .iter_mut()
            .zip(held.wants)
            .filter(|(_, wants)| *wants == level)
        {
            *taken = *taken - had + bytes;
        }
    }

    pub fn forgets_what_was_asked(&mut self) {
        for held in self.streams.values_mut() {
            held.pixels = Asked::default();
            held.rays = Asked::default();
        }

        self.looks_at_some(self.streams.len());
    }

    pub fn shapes_finer_than_wanted(&mut self) -> Vec<Change> {
        let coarser = self.coarser;
        let mut changes = Vec::new();

        for (stream, held) in &mut self.streams {
            let to = held.wants[coarser];

            if held.kind == Kind::Shape && held.coming.is_none() && held.resident < to {
                held.coming = Some(to);
                self.coming += held.bytes_since(to);
                changes.push(Change {
                    stream: *stream,
                    to,
                });
            }
        }

        changes
    }

    pub fn bytes_of_the_tail(&self, stream: u32) -> u64 {
        self.streams
            .get(&stream)
            .map_or(0, |held| held.bytes_since(held.tail))
    }

    pub const fn held(&self) -> u64 {
        self.held
    }

    pub const fn on_its_way(&self) -> u64 {
        self.coming + self.leaving
    }

    pub const fn levels_coarser(&self) -> usize {
        self.coarser
    }

    pub fn bytes_past_the_tails(&self) -> u64 {
        self.held.saturating_sub(self.taken[MOST_COARSER - 1])
    }

    pub fn hears(&mut self, stream: u32, want: impl Into<Want>, by: By) {
        let want = want.into();
        let now = self.now;

        if let Some(held) = self.streams.get_mut(&stream) {
            match by {
                By::Pixels => held.pixels.hears(want),
                By::Rays => held.rays.hears(want),
            }

            held.asked_at = now;
        }
    }

    pub fn stays_as_it_is(&mut self, stream: u32) {
        if let Some(held) = self.streams.get_mut(&stream) {
            match held.coming {
                Some(to) if to > held.resident => held.tail = held.resident,
                _ => held.finest = held.resident,
            }
        }

        self.given_up(stream);
    }

    pub fn comes_no_finer(&mut self, stream: u32) {
        if let Some(held) = self.streams.get_mut(&stream) {
            held.finest = held.resident;
        }

        self.looks_at(stream);
    }

    pub fn given_up(&mut self, stream: u32) {
        if let Some(held) = self.streams.get_mut(&stream)
            && let Some(level) = held.coming.take()
        {
            self.coming -= held.bytes_since(level);
        }

        self.looks_at(stream);
    }

    pub fn now_holds(&mut self, stream: u32, level: u32) {
        if let Some(held) = self.streams.get_mut(&stream) {
            let coming = held
                .coming
                .take()
                .map_or(0, |level| held.bytes_since(level));
            let had = held.bytes_since(held.resident);

            held.resident = level;
            self.coming -= coming;
            self.held = self.held - had + held.bytes_since(level);
        }

        self.looks_at(stream);
    }

    fn looks_at(&mut self, stream: u32) {
        let Some(held) = self.streams.get_mut(&stream) else {
            return;
        };

        if self.now >= held.turned_at + REMEMBERED_FOR {
            held.pixels.turns();
            held.rays.turns();
            held.turned_at = self.now;
        }

        for (coarser, taken) in self.taken.iter_mut().enumerate() {
            let wanted = held.wanted(coarser);
            let had = mem::replace(&mut held.wants[coarser], wanted);

            *taken = *taken - held.bytes_since(had) + held.bytes_since(wanted);
        }

        let wanted = held.wants[self.coarser];
        let is_still = held.coming.is_none();

        let nearly_wanted = held.wants[self.coarser.saturating_sub(1)];
        let urgency_of = |wanted: u32| Urgency {
            is_for_rays: held.is_wanted_by_rays_alone(held.resident - 1),
            lacking: Reverse(held.resident - wanted),
            stream,
        };
        let urgency = (is_still && wanted < held.resident).then(|| urgency_of(wanted));

        let welcome = (is_still && urgency.is_none() && nearly_wanted < held.resident)
            .then(|| urgency_of(nearly_wanted));
        let unasked = (is_still && wanted > held.resident).then_some(Unasked {
            since: held.asked_at,
            stream,
        });

        if urgency != held.urgency {
            held.urgency.map(|urgency| self.urgent.remove(&urgency));
            self.urgent.extend(urgency);
            held.urgency = urgency;
        }

        if welcome != held.welcome {
            held.welcome.map(|welcome| self.welcome.remove(&welcome));
            self.welcome.extend(welcome);
            held.welcome = welcome;
        }

        if unasked != held.unasked {
            held.unasked.map(|unasked| self.spare.remove(&unasked));
            self.spare.extend(unasked);
            held.unasked = unasked;
        }
    }

    fn looks_at_some(&mut self, most: usize) {
        let some: Vec<u32> = self
            .streams
            .range(self.next..)
            .chain(self.streams.range(..self.next))
            .map(|(stream, _)| *stream)
            .take(most)
            .collect();

        for stream in &some {
            self.looks_at(*stream);
        }

        self.next = some.last().map_or(0, |last| last.wrapping_add(1));
    }

    fn settles_how_coarse(&mut self, grows_to: u64) {
        let fits_in = |room: u64| {
            self.taken
                .iter()
                .position(|taken| *taken <= room)
                .unwrap_or(MOST_COARSER - 1)
        };
        let least = fits_in(grows_to);

        if least > self.coarser {
            self.coarser = least;
        } else {
            self.coarser = self
                .coarser
                .min(fits_in(grows_to - grows_to / KEPT_FOR_COPIES));
        }
    }

    pub const fn waits_for_what_leaves(&mut self, bytes: u64) {
        self.leaving = bytes;
    }

    pub const fn takes_no_more_at_once_than(&mut self, bytes: Option<u64>) {
        self.most_at_once = bytes;
    }

    pub fn passes(&mut self, passed: Duration, room: u64, may_raise: bool) -> Plan {
        self.now += passed;
        self.keeps_shapes_no_finer_than_wanted = false;
        self.plans(LOOKED_AT_IN_A_TURN, room, may_raise)
    }

    pub fn plans_at_once(&mut self, room: u64) -> Plan {
        let all = self.streams.len();
        let coarser = self.coarser;

        self.leaving = 0;
        self.keeps_shapes_no_finer_than_wanted = true;
        self.looks_at_some(all);
        self.settles_how_coarse(room - room / KEPT_FOR_COPIES);

        if self.coarser != coarser {
            self.looks_at_some(all);
        }

        self.plans(0, room, true)
    }

    fn plans(&mut self, looks: usize, room: u64, may_raise: bool) -> Plan {
        let grows_to = room - room / KEPT_FOR_COPIES;

        self.looks_at_some(looks);
        self.settles_how_coarse(grows_to);

        let raises = if may_raise {
            self.raises(grows_to, room)
        } else {
            Vec::new()
        };
        let until = if may_raise && raises.is_empty() {
            grows_to.saturating_sub(self.bytes_of_the_most_urgent())
        } else {
            room
        };

        Plan {
            sheds: self.sheds(until, room),
            raises,
        }
    }

    fn is_a_shape(&self, stream: u32) -> bool {
        self.streams
            .get(&stream)
            .is_some_and(|held| held.kind == Kind::Shape)
    }

    fn bytes_of_the_most_urgent(&self) -> u64 {
        self.urgent
            .first()
            .and_then(|urgency| self.streams.get(&urgency.stream))
            .map_or(0, |held| held.bytes_since(held.wants[self.coarser]))
    }

    fn sheds(&mut self, until: u64, room: u64) -> Vec<Change> {
        let mut left = self.held + self.coming;

        let room_for_copies = room.checked_sub(left + self.leaving);
        let mut shed = 0;
        let mut sheds = Vec::new();

        while left > until
            && shed < MOST_BYTES_SHED_AT_ONCE
            && let Some(Unasked { stream, .. }) = self.spare.pop_first()
        {
            let Some(held) = self.streams.get_mut(&stream) else {
                continue;
            };
            let wanted = held.wants[self.coarser];

            let fits = room_for_copies.is_none_or(|room| shed + held.bytes_since(wanted) <= room);
            let to = if fits { wanted } else { held.tail };

            let bytes = held.bytes_since(to);

            left -= held.bytes_since(held.resident) - bytes;
            shed += bytes;
            held.unasked = None;
            held.coming = Some(to);
            self.coming += bytes;
            sheds.push(Change { stream, to });
        }

        sheds
    }

    fn raises(&mut self, grows_to: u64, room: u64) -> Vec<Change> {
        let nearly = self.coarser.saturating_sub(1);
        let all_urgent = self.urgent.iter().map(|urgency| (*urgency, self.coarser));
        let if_all_have_theirs = self
            .welcome
            .iter()
            .filter(|_| self.urgent.is_empty())
            .filter(|welcome| {
                !self.keeps_shapes_no_finer_than_wanted || !self.is_a_shape(welcome.stream)
            })
            .map(|welcome| (*welcome, nearly));

        let first: Vec<(Urgency, usize)> = all_urgent
            .chain(if_all_have_theirs)
            .take(MOST_RAISED_AT_ONCE)
            .collect();

        let mut raised = 0;
        let mut after = self.held + self.coming;
        let mut raises = Vec::new();

        for (urgency, coarser) in first {
            let stream = urgency.stream;
            let Some(held) = self.streams.get_mut(&stream) else {
                continue;
            };
            let to = held.wants[coarser];

            let bytes = held.bytes_since(to);
            let grown = bytes.saturating_sub(held.bytes_since(held.resident));

            let is_within_the_room =
                after + grown <= grows_to && self.held + self.coming + self.leaving + bytes <= room;
            let is_little_enough = raised == 0 || raised + bytes <= MOST_BYTES_RAISED_AT_ONCE;
            let is_to_be_had = self.most_at_once.is_none_or(|most| raised + bytes <= most);

            if !is_within_the_room || !is_little_enough || !is_to_be_had {
                continue;
            }

            self.urgent.remove(&urgency);
            self.welcome.remove(&urgency);
            held.urgency = None;
            held.welcome = None;
            held.coming = Some(to);
            raised += bytes;
            after += grown;
            self.coming += bytes;
            raises.push(Change { stream, to });
        }

        raises
    }
}

#[cfg(test)]
mod tests;
