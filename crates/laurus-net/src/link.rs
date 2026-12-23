use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    time::{Duration, Instant},
};

use crate::{
    error::{Error, Result},
    wire::{Channel, Frame, LARGEST_MESSAGE, PART_BYTES, Piece, ROOM_FOR_PIECES},
};

const FIRST_SEQUENCE: u64 = 1;
const ACKS_KEPT: u64 = 64;
const REPLAY_WINDOW: u64 = 1024;
const WORDS_OF_THE_WINDOW: usize = (REPLAY_WINDOW / 64) as usize;
const FIRST_ROUND_TRIP: Duration = Duration::from_millis(100);
const SOONEST_RESEND: Duration = Duration::from_millis(20);
const LATEST_RESEND: Duration = Duration::from_secs(1);
const LATEST_RESEND_OF_A_LITTLE: Duration = Duration::from_millis(150);
const BYTES_THAT_ARE_A_LITTLE: usize = 4 * PART_BYTES;
const RESENT_AFTER_ROUND_TRIPS: f64 = 1.5;
const ROUND_TRIP_HEEDS_THE_NEWEST_BY: f64 = 0.125;
const A_LATE_ACK_IS_HEEDED_FOR: Duration = Duration::from_secs(4);
const KEEPS_ALIVE_EVERY: Duration = Duration::from_millis(250);
const MESSAGES_AHEAD_TAKEN: u64 = 1024;
const MOST_BYTES_WAITING: usize = 4 * LARGEST_MESSAGE;
const MAY_STILL_COME: u64 = 32;
const LOSS_IS_LOOKED_FOR_AMONG: u64 = 512;
const MEASURED_BY_THE_LAST: usize = 16;
const MOST_IN_FLIGHT: usize = ACKS_KEPT as usize;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Received {
    pub channel: Channel,
    pub bytes: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Heard {
    Messages(Vec<Received>),
    Closed(Vec<Received>),
    Replayed,
    Nonsense,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Window {
    highest: u64,
    seen: [u64; WORDS_OF_THE_WINDOW],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct PartOf {
    message: u64,
    part: u16,
}

struct Flight {
    sent: Instant,
    parts: Vec<Piece>,
    is_sent_again: bool,
}

#[derive(Default)]
struct Measured {
    waits_for: Option<(u64, Instant)>,
    took: VecDeque<Duration>,
}

struct Assembly {
    parts: Vec<Option<Vec<u8>>>,
    have: usize,
}

pub struct Link {
    next_sequence: u64,
    window: Window,
    flights: BTreeMap<u64, Flight>,
    in_flight: usize,
    unheard: BTreeSet<PartOf>,
    waiting: VecDeque<Piece>,
    unreliable: VecDeque<Vec<u8>>,
    sequenced: Option<(u64, Vec<u8>)>,
    next_message: u64,
    next_sequenced: u64,
    delivered_up_to: u64,
    assembling: BTreeMap<u64, Assembly>,
    bytes_waiting: usize,
    bytes_ahead: usize,
    last_sequenced: u64,
    round_trip: Duration,
    measured: Measured,
    owes_an_ack: bool,
    closes: bool,
    last_sent: Option<Instant>,
}

impl Window {
    const fn new() -> Self {
        Self {
            highest: 0,
            seen: [0; WORDS_OF_THE_WINDOW],
        }
    }

    fn bit(sequence: u64) -> (usize, u64) {
        let at = sequence % REPLAY_WINDOW;

        ((at / 64) as usize, 1 << (at % 64))
    }

    fn takes(&mut self, sequence: u64) -> bool {
        if sequence == 0 || sequence.saturating_add(REPLAY_WINDOW) <= self.highest {
            return false;
        }

        if sequence > self.highest {
            let forgotten = (sequence - self.highest).min(REPLAY_WINDOW);

            for gone in 1..=forgotten {
                let (word, bit) = Self::bit(self.highest + gone);

                self.seen[word] &= !bit;
            }

            self.highest = sequence;
        }

        let (word, bit) = Self::bit(sequence);

        let was_seen = self.seen[word] & bit != 0;

        self.seen[word] |= bit;
        !was_seen
    }

    fn has_seen(&self, sequence: u64) -> bool {
        if sequence == 0
            || sequence > self.highest
            || sequence.saturating_add(REPLAY_WINDOW) <= self.highest
        {
            return false;
        }

        let (word, bit) = Self::bit(sequence);

        self.seen[word] & bit != 0
    }

    fn lost(&self) -> f32 {
        let newest = self.highest.saturating_sub(MAY_STILL_COME);
        let among = newest.min(LOSS_IS_LOOKED_FOR_AMONG);

        let lost = (0..among)
            .filter(|back| !self.has_seen(newest - back))
            .count();

        lost as f32 / among.max(1) as f32
    }

    fn acks(&self) -> u64 {
        (1..=ACKS_KEPT)
            .filter(|back| self.highest > *back && self.has_seen(self.highest - back))
            .fold(0, |acks, back| acks | 1 << (back - 1))
    }
}

impl Measured {
    fn is_sent(&mut self, sequence: u64, now: Instant) {
        self.waits_for.get_or_insert((sequence, now));
    }

    fn is_acked(&mut self, ack: u64, is_acked: impl Fn(u64) -> bool, now: Instant) {
        let Some((sequence, sent)) = self.waits_for.filter(|(sequence, _)| *sequence <= ack) else {
            return;
        };

        self.waits_for = None;

        if is_acked(sequence) {
            self.took.push_back(now.duration_since(sent));
        }

        if self.took.len() > MEASURED_BY_THE_LAST {
            self.took.pop_front();
        }
    }
}

impl PartOf {
    const fn told_by(piece: &Piece) -> Option<Self> {
        match piece {
            Piece::Reliable { message, part, .. } => Some(Self {
                message: *message,
                part: *part,
            }),
            Piece::Unreliable(_) | Piece::Sequenced { .. } | Piece::Close => None,
        }
    }
}

impl Link {
    pub fn new() -> Self {
        Self {
            next_sequence: FIRST_SEQUENCE,
            window: Window::new(),
            flights: BTreeMap::new(),
            in_flight: 0,
            unheard: BTreeSet::new(),
            waiting: VecDeque::new(),
            unreliable: VecDeque::new(),
            sequenced: None,
            next_message: 0,
            next_sequenced: 1,
            delivered_up_to: 0,
            assembling: BTreeMap::new(),
            bytes_waiting: 0,
            bytes_ahead: 0,
            last_sequenced: 0,
            round_trip: FIRST_ROUND_TRIP,
            measured: Measured::default(),
            owes_an_ack: false,
            closes: false,
            last_sent: None,
        }
    }

    pub const fn round_trip(&self) -> Duration {
        self.round_trip
    }

    pub fn there_and_back(&self) -> Option<Duration> {
        let mut took: Vec<Duration> = self.measured.took.iter().copied().collect();

        took.sort_unstable();

        took.get(took.len() / 2).copied()
    }

    pub fn lost_on_the_way_here(&self) -> f32 {
        self.window.lost()
    }

    pub const fn bytes_ahead(&self) -> usize {
        self.bytes_ahead
    }

    pub fn send(&mut self, channel: Channel, bytes: &[u8]) -> Result<()> {
        let most = match channel {
            Channel::Unreliable | Channel::Sequenced => PART_BYTES,
            Channel::Reliable => LARGEST_MESSAGE,
        };

        if bytes.len() > most {
            return Err(Error::TooLarge {
                length: bytes.len(),
                most,
            });
        }

        match channel {
            Channel::Unreliable => self.unreliable.push_back(bytes.to_vec()),

            Channel::Sequenced => {
                self.sequenced = Some((self.next_sequenced, bytes.to_vec()));
                self.next_sequenced += 1;
            }

            Channel::Reliable => {
                let parts = bytes.len().div_ceil(PART_BYTES).max(1);
                let message = self.next_message;

                self.next_message += 1;
                self.bytes_ahead += bytes.len();

                for part in 0..parts {
                    let begins = part * PART_BYTES;
                    let ends = (begins + PART_BYTES).min(bytes.len());

                    let part = u16::try_from(part).unwrap_or(u16::MAX);

                    self.unheard.insert(PartOf { message, part });
                    self.waiting.push_back(Piece::Reliable {
                        message,
                        part,
                        parts: u16::try_from(parts).unwrap_or(u16::MAX),
                        bytes: bytes[begins..ends].to_vec(),
                    });
                }
            }
        }

        Ok(())
    }

    pub fn close(&mut self) {
        self.closes = true;
    }

    fn resend_after(&self) -> Duration {
        let latest = if self.bytes_ahead <= BYTES_THAT_ARE_A_LITTLE {
            LATEST_RESEND_OF_A_LITTLE
        } else {
            LATEST_RESEND
        };

        self.round_trip
            .mul_f64(RESENT_AFTER_ROUND_TRIPS)
            .clamp(SOONEST_RESEND, latest)
    }

    fn lost(&mut self, now: Instant) {
        let after = self.resend_after();
        let mut lost = Vec::new();

        for flight in self.flights.values_mut() {
            if !flight.is_sent_again && now.duration_since(flight.sent) >= after {
                flight.is_sent_again = true;
                self.in_flight -= 1;
                lost.extend(flight.parts.iter().cloned());
            }
        }

        self.flights.retain(|_, flight| {
            !flight.is_sent_again || now.duration_since(flight.sent) < A_LATE_ACK_IS_HEEDED_FOR
        });

        for part in lost.into_iter().rev() {
            if self.is_unheard(&part) {
                self.waiting.push_front(part);
            }
        }
    }

    fn is_unheard(&self, piece: &Piece) -> bool {
        PartOf::told_by(piece).is_some_and(|part| self.unheard.contains(&part))
    }

    fn sends_what_must_arrive(&self) -> bool {
        (self.closes || self.in_flight < MOST_IN_FLIGHT) && !self.waiting.is_empty()
    }

    fn has_more(&self) -> bool {
        self.sends_what_must_arrive()
            || !self.unreliable.is_empty()
            || self.sequenced.is_some()
            || self.closes
    }

    pub fn frames(&mut self, now: Instant) -> Vec<(u64, Vec<u8>)> {
        self.lost(now);

        let is_quiet_too_long = self
            .last_sent
            .is_none_or(|last| now.duration_since(last) >= KEEPS_ALIVE_EVERY);
        let mut frames = Vec::new();

        while self.has_more() || (frames.is_empty() && (self.owes_an_ack || is_quiet_too_long)) {
            let mut frame = Frame {
                ack: self.window.highest,
                acks: self.window.acks(),
                pieces: Vec::new(),
            };
            let mut room = ROOM_FOR_PIECES;
            let mut reliable = Vec::new();

            if let Some((number, bytes)) = self.sequenced.take() {
                let piece = Piece::Sequenced { number, bytes };

                room -= piece.room();
                frame.pieces.push(piece);
            }

            let takes_what_must_arrive = self.sends_what_must_arrive();

            while let Some(part) = self.waiting.front().filter(|_| takes_what_must_arrive) {
                if !self.is_unheard(part) {
                    self.waiting.pop_front();

                    continue;
                }

                if part.room() > room {
                    break;
                }

                room -= part.room();

                if let Some(part) = self.waiting.pop_front() {
                    reliable.push(part.clone());
                    frame.pieces.push(part);
                }
            }

            while let Some(bytes) = self.unreliable.front() {
                let piece = Piece::Unreliable(bytes.clone());

                if piece.room() > room {
                    break;
                }

                room -= piece.room();
                self.unreliable.pop_front();
                frame.pieces.push(piece);
            }

            if self.closes && self.waiting.is_empty() {
                frame.pieces.push(Piece::Close);
                self.closes = false;
            }

            let sequence = self.next_sequence;

            self.next_sequence += 1;
            self.measured.is_sent(sequence, now);

            if !reliable.is_empty() {
                self.in_flight += 1;
                self.flights.insert(
                    sequence,
                    Flight {
                        sent: now,
                        parts: reliable,
                        is_sent_again: false,
                    },
                );
            }

            frames.push((sequence, frame.written()));
        }

        if !frames.is_empty() {
            self.owes_an_ack = false;
            self.last_sent = Some(now);
        }

        frames
    }

    fn acked(&mut self, ack: u64, acks: u64, now: Instant) {
        let is_acked = |sequence: u64| {
            sequence == ack
                || (sequence < ack
                    && ack - sequence <= ACKS_KEPT
                    && acks & 1 << (ack - sequence - 1) != 0)
        };

        self.measured.is_acked(ack, is_acked, now);

        let acked: Vec<u64> = self
            .flights
            .range(..=ack)
            .map(|(sequence, _)| *sequence)
            .filter(|sequence| is_acked(*sequence))
            .collect();

        for sequence in acked {
            let Some(flight) = self.flights.remove(&sequence) else {
                continue;
            };

            if !flight.is_sent_again {
                self.in_flight -= 1;
            }

            for piece in &flight.parts {
                if PartOf::told_by(piece).is_some_and(|part| self.unheard.remove(&part)) {
                    self.bytes_ahead -= piece.length();
                }
            }

            if sequence == ack {
                let took = now.duration_since(flight.sent);

                self.round_trip = self
                    .round_trip
                    .mul_f64(1.0 - ROUND_TRIP_HEEDS_THE_NEWEST_BY)
                    + took.mul_f64(ROUND_TRIP_HEEDS_THE_NEWEST_BY);
            }
        }
    }

    fn assembled(&mut self, message: u64, part: u16, parts: u16, bytes: Vec<u8>) -> bool {
        let is_in_reach = message >= self.delivered_up_to
            && message < self.delivered_up_to + MESSAGES_AHEAD_TAKEN;

        if !is_in_reach {
            return true;
        }

        let assembly = self.assembling.entry(message).or_insert_with(|| Assembly {
            parts: vec![None; usize::from(parts)],
            have: 0,
        });

        if assembly.parts.len() != usize::from(parts) {
            return false;
        }

        let Some(slot) = assembly.parts.get_mut(usize::from(part)) else {
            return false;
        };

        if slot.is_none() {
            if self.bytes_waiting + bytes.len() > MOST_BYTES_WAITING {
                return false;
            }

            self.bytes_waiting += bytes.len();
            *slot = Some(bytes);
            assembly.have += 1;
        }

        true
    }

    fn delivered(&mut self, into: &mut Vec<Received>) {
        while let Some(assembly) = self.assembling.get(&self.delivered_up_to) {
            if assembly.have != assembly.parts.len() {
                break;
            }

            let Some(assembly) = self.assembling.remove(&self.delivered_up_to) else {
                break;
            };
            let bytes: Vec<u8> = assembly.parts.into_iter().flatten().flatten().collect();

            self.bytes_waiting -= bytes.len();
            self.delivered_up_to += 1;
            into.push(Received {
                channel: Channel::Reliable,
                bytes,
            });
        }
    }

    pub fn heard(&mut self, sequence: u64, plain: &[u8], now: Instant) -> Heard {
        let Some(frame) = Frame::read(plain) else {
            return Heard::Nonsense;
        };

        if !self.window.takes(sequence) {
            return Heard::Replayed;
        }

        self.acked(frame.ack, frame.acks, now);

        let mut received = Vec::new();
        let mut is_closed = false;

        for piece in frame.pieces {
            match piece {
                Piece::Unreliable(bytes) => received.push(Received {
                    channel: Channel::Unreliable,
                    bytes,
                }),

                Piece::Sequenced { number, bytes } => {
                    if number > self.last_sequenced {
                        self.last_sequenced = number;
                        received.push(Received {
                            channel: Channel::Sequenced,
                            bytes,
                        });
                    }
                }

                Piece::Reliable {
                    message,
                    part,
                    parts,
                    bytes,
                } => {
                    self.owes_an_ack = true;

                    if !self.assembled(message, part, parts, bytes) {
                        return Heard::Nonsense;
                    }
                }

                Piece::Close => is_closed = true,
            }
        }

        self.delivered(&mut received);

        if is_closed {
            Heard::Closed(received)
        } else {
            Heard::Messages(received)
        }
    }
}

#[cfg(test)]
mod tests;
