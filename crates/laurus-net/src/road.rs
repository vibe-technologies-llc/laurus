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
    held: BTreeMap<Turn, Held>,
    taken: u64,
    bytes: usize,
    of_strangers: usize,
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
            held: BTreeMap::new(),
            taken: 0,
            bytes: 0,
            of_strangers: 0,
        }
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

    fn takes(&mut self, address: SocketAddr, bytes: &[u8], whose: Whose, now: Instant) {
        let [is_lost, is_twice, late, late_again] = [(); 4].map(|()| self.dice.rolls());

        if self.conditions.lost.takes(is_lost) {
            return;
        }

        let copies = if self.conditions.twice.takes(is_twice) {
            2
        } else {
            1
        };

        for chance in [late, late_again].into_iter().take(copies) {
            if !self.has_room_for(bytes, whose) {
                return;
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
        })
    }

    pub fn address(&self) -> Result<SocketAddr> {
        self.socket
            .local_addr()
            .map_err(|source| Error::Unbound { source })
    }

    pub fn worsens(&mut self, conditions: Conditions, seed: u64) {
        self.worse = (conditions != Conditions::NONE).then(|| {
            Box::new(Worse {
                going: Detour::over(conditions, seed),
                coming: Detour::over(conditions, seed ^ APART_FROM_WHAT_GOES),
                turned: None,
                half_a_turn: Duration::ZERO,
            })
        });
    }

    pub fn turns(&mut self, now: Instant) {
        if let Some(worse) = &mut self.worse {
            worse.turns(now);
        }
    }

    pub const fn is_worse(&self) -> bool {
        self.worse.is_some()
    }

    pub fn sends(&mut self, to: SocketAddr, bytes: &[u8], whose: Whose, now: Instant) {
        match &mut self.worse {
            None => {
                self.socket.send_to(bytes, to).ok();
            }

            Some(worse) => worse.going.takes(to, bytes, whose, now),
        }
    }

    pub fn sends_what_is_due(&mut self, now: Instant) {
        if let Some(worse) = &mut self.worse {
            while let Some((to, bytes)) = worse.going.gives(now + worse.half_a_turn) {
                self.socket.send_to(&bytes, to).ok();
            }
        }
    }

    pub fn hears(&self, into: &mut [u8]) -> io::Result<(usize, SocketAddr)> {
        self.socket.recv_from(into)
    }

    pub fn holds(&mut self, from: SocketAddr, bytes: &[u8], whose: Whose, now: Instant) {
        if let Some(worse) = &mut self.worse {
            worse.coming.takes(from, bytes, whose, now);
        }
    }

    pub fn hears_what_is_due(&mut self, now: Instant) -> Option<(SocketAddr, Vec<u8>)> {
        let worse = self.worse.as_mut()?;

        worse.coming.gives(now + worse.half_a_turn)
    }
}

#[cfg(test)]
mod tests;
