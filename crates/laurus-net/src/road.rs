use std::{
    collections::BTreeMap,
    io,
    net::{SocketAddr, UdpSocket},
    time::{Duration, Instant},
};

use crate::{
    conditions::Conditions,
    error::{Error, Result},
};

const MOST_HELD: usize = 4096;
const MOST_BYTES_HELD: usize = 4 << 20;
const MOST_HELD_OF_STRANGERS: usize = 64;
const MOST_AHEAD_OF_ITS_TIME: Duration = Duration::from_millis(50);
const APART_FROM_WHAT_GOES: u64 = 0x5851_f42d_4c95_7f2d;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Whose {
    Known,
    Strangers,
}

#[derive(Clone, Debug)]
struct Dice(u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Turn {
    due: Instant,
    number: u64,
}

struct Held {
    address: SocketAddr,
    bytes: Vec<u8>,
    whose: Whose,
}

struct Detour {
    conditions: Conditions,
    dice: Dice,
    began: Option<Instant>,
    held: BTreeMap<Turn, Held>,
    taken: u64,
    bytes: usize,
    of_strangers: usize,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Traffic {
    pub sent: u64,
    pub bytes_sent: u64,
    pub sent_and_lost: u64,
    pub heard: u64,
    pub bytes_heard: u64,
    pub heard_and_lost: u64,
}

#[derive(Clone, Copy)]
enum Dead {
    For(Duration),
    Until(Instant),
}

struct Worse {
    going: Detour,
    coming: Detour,
    turned: Option<Instant>,
    half_a_turn: Duration,
}

pub struct Road {
    socket: UdpSocket,
    worse: Option<Box<Worse>>,
    dead: Option<Dead>,
    traffic: Traffic,
}

impl Dice {
    const fn rolls(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);

        let mixed = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);

        mixed ^ (mixed >> 31)
    }
}

impl Detour {
    const fn over(conditions: Conditions, seed: u64) -> Self {
        Self {
            conditions,
            dice: Dice(seed),
            began: None,
            held: BTreeMap::new(),
            taken: 0,
            bytes: 0,
            of_strangers: 0,
        }
    }

    fn goes_on_over(&mut self, conditions: Conditions, seed: u64) {
        self.conditions = conditions;
        self.dice = Dice(seed);
        self.began = None;
    }

    fn has_room_for(&self, bytes: &[u8], whose: Whose) -> bool {
        self.held.len() < MOST_HELD
            && self.bytes + bytes.len() <= MOST_BYTES_HELD
            && (whose == Whose::Known || self.of_strangers < MOST_HELD_OF_STRANGERS)
    }

    fn how_late(&self, chance: u64) -> Duration {
        let Conditions { delay, jitter, .. } = self.conditions;
        let widest = u64::try_from((jitter * 2).as_micros()).unwrap_or(u64::MAX - 1);

        (delay + Duration::from_micros(chance % (widest + 1))).saturating_sub(jitter)
    }

    fn takes(&mut self, address: SocketAddr, bytes: &[u8], whose: Whose, now: Instant) -> bool {
        let [is_lost, is_twice, late, late_again] = [(); 4].map(|()| self.dice.rolls());
        let began = *self.began.get_or_insert(now);
        let is_out = self
            .conditions
            .outages
            .take_all(now.saturating_duration_since(began));

        if is_out || self.conditions.lost.takes(is_lost) {
            return false;
        }

        let copies = if self.conditions.twice.takes(is_twice) {
            2
        } else {
            1
        };

        for (copy, chance) in [late, late_again].into_iter().take(copies).enumerate() {
            if !self.has_room_for(bytes, whose) {
                return copy > 0;
            }

            let turn = Turn {
                due: now + self.how_late(chance),
                number: self.taken,
            };

            self.taken += 1;
            self.bytes += bytes.len();
            self.of_strangers += usize::from(whose == Whose::Strangers);
            self.held.insert(
                turn,
                Held {
                    address,
                    bytes: bytes.to_vec(),
                    whose,
                },
            );
        }

        true
    }

    fn gives(&mut self, now: Instant) -> Option<(SocketAddr, Vec<u8>)> {
        let first = self.held.first_entry()?;

        if first.key().due > now {
            return None;
        }

        let Held {
            address,
            bytes,
            whose,
        } = first.remove();

        self.bytes -= bytes.len();
        self.of_strangers -= usize::from(whose == Whose::Strangers);

        Some((address, bytes))
    }
}

impl Worse {
    fn turns(&mut self, now: Instant) {
        let since = self
            .turned
            .replace(now)
            .map(|last| now.saturating_duration_since(last))
            .filter(|since| !since.is_zero());

        if let Some(since) = since {
            self.half_a_turn = (since / 2).min(MOST_AHEAD_OF_ITS_TIME);
        }

        for detour in [&mut self.going, &mut self.coming] {
            detour.began.get_or_insert(now);
        }
    }

    fn is_over(&self) -> bool {
        [&self.going, &self.coming]
            .iter()
            .all(|detour| detour.conditions == Conditions::NONE && detour.held.is_empty())
    }
}

impl Drop for Road {
    fn drop(&mut self) {
        if let Some(worse) = &self.worse {
            for held in worse.going.held.values() {
                self.socket.send_to(&held.bytes, held.address).ok();
            }
        }
    }
}

impl Road {
    pub fn bound(address: SocketAddr) -> Result<Self> {
        let socket = UdpSocket::bind(address).map_err(|source| Error::Bind { address, source })?;

        socket
            .set_nonblocking(true)
            .map_err(|source| Error::NotWaiting { source })?;

        Ok(Self {
            socket,
            worse: None,
            dead: None,
            traffic: Traffic::default(),
        })
    }

    pub fn address(&self) -> Result<SocketAddr> {
        self.socket
            .local_addr()
            .map_err(|source| Error::Unbound { source })
    }

    pub fn worsens(&mut self, conditions: Conditions, seed: u64) {
        let seed_of_what_comes = seed ^ APART_FROM_WHAT_GOES;

        if let Some(worse) = &mut self.worse {
            worse.going.goes_on_over(conditions, seed);
            worse.coming.goes_on_over(conditions, seed_of_what_comes);
        } else {
            self.worse = Some(Box::new(Worse {
                going: Detour::over(conditions, seed),
                coming: Detour::over(conditions, seed_of_what_comes),
                turned: None,
                half_a_turn: Duration::ZERO,
            }));
        }

        self.is_as_it_was_once_nothing_is_held();
    }

    pub fn goes_dead(&mut self, lasts: Duration) {
        self.dead = (!lasts.is_zero()).then_some(Dead::For(lasts));
    }

    fn comes_back_if_it_is_time(&mut self, now: Instant) {
        self.dead = match self.dead {
            Some(Dead::For(lasts)) => Some(Dead::Until(now + lasts)),
            Some(Dead::Until(until)) if until > now => Some(Dead::Until(until)),
            Some(Dead::Until(_)) | None => None,
        };
    }

    fn is_as_it_was_once_nothing_is_held(&mut self) {
        self.worse.take_if(|worse| worse.is_over());
    }

    pub fn turns(&mut self, now: Instant) {
        self.is_as_it_was_once_nothing_is_held();
        self.comes_back_if_it_is_time(now);

        if let Some(worse) = &mut self.worse {
            worse.turns(now);
        }
    }

    pub fn is_worse(&self) -> bool {
        self.worse.is_some() || self.dead.is_some()
    }

    pub fn sends(&mut self, to: SocketAddr, bytes: &[u8], whose: Whose, now: Instant) {
        self.traffic.sent += 1;
        self.traffic.bytes_sent += bytes.len() as u64;

        if self.dead.is_some() {
            self.traffic.sent_and_lost += 1;

            return;
        }

        match &mut self.worse {
            None => {
                self.socket.send_to(bytes, to).ok();
            }

            Some(worse) => {
                let is_taken = worse.going.takes(to, bytes, whose, now);

                self.traffic.sent_and_lost += u64::from(!is_taken);
            }
        }
    }

    pub fn sends_what_is_due(&mut self, now: Instant) {
        if let Some(worse) = &mut self.worse {
            while let Some((to, bytes)) = worse.going.gives(now + worse.half_a_turn) {
                self.socket.send_to(&bytes, to).ok();
            }
        }
    }

    pub const fn traffic(&self) -> Traffic {
        self.traffic
    }

    pub fn hears(&mut self, into: &mut [u8]) -> io::Result<(usize, SocketAddr)> {
        let (length, from) = self.socket.recv_from(into)?;

        self.traffic.heard += 1;
        self.traffic.bytes_heard += length as u64;

        Ok((length, from))
    }

    pub fn holds(&mut self, from: SocketAddr, bytes: &[u8], whose: Whose, now: Instant) {
        let is_taken = self.dead.is_none()
            && self
                .worse
                .as_mut()
                .is_some_and(|worse| worse.coming.takes(from, bytes, whose, now));

        self.traffic.heard_and_lost += u64::from(!is_taken);
    }

    pub fn hears_what_is_due(&mut self, now: Instant) -> Option<(SocketAddr, Vec<u8>)> {
        let worse = self.worse.as_mut()?;

        worse.coming.gives(now + worse.half_a_turn)
    }
}

#[cfg(test)]
mod tests;
