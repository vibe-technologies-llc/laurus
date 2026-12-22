use std::{
    net::{SocketAddr, UdpSocket},
    time::Duration,
};

use laurus_net::PublicKey;

const LARGEST: usize = 2048;

#[derive(Clone, Copy, Debug)]
pub struct Weather {
    pub delay: Duration,
    pub jitter: Duration,
    pub lost_in_a_thousand: u64,
    pub twice_in_a_thousand: u64,
}

struct Passing {
    due: Duration,
    to_the_host: bool,
    bytes: Vec<u8>,
}

pub struct Middle {
    socket: UdpSocket,
    host: SocketAddr,
    guest: Option<SocketAddr>,
    weather: Weather,
    now: Duration,
    passing: Vec<Passing>,
    dice: u64,
    pub bytes_from_the_host: usize,
    pub bytes_to_the_host: usize,
}

impl Weather {
    pub const FAIR: Self = Self {
        delay: Duration::ZERO,
        jitter: Duration::ZERO,
        lost_in_a_thousand: 0,
        twice_in_a_thousand: 0,
    };
    pub const FOUL: Self = Self {
        delay: Duration::from_millis(90),
        jitter: Duration::from_millis(20),
        lost_in_a_thousand: 50,
        twice_in_a_thousand: 10,
    };
    pub const FAR_OFF: Self = Self {
        delay: Duration::from_millis(150),
        ..Self::FOUL
    };
}

impl Middle {
    pub fn toward((port, _): (u16, PublicKey), weather: Weather) -> Self {
        let socket = UdpSocket::bind(("127.0.0.1", 0)).expect("a socket");

        socket
            .set_nonblocking(true)
            .expect("a socket that waits not");

        Self {
            socket,
            host: ([127, 0, 0, 1], port).into(),
            guest: None,
            weather,
            now: Duration::ZERO,
            passing: Vec::new(),
            dice: 7,
            bytes_from_the_host: 0,
            bytes_to_the_host: 0,
        }
    }

    pub fn port(&self) -> u16 {
        self.socket.local_addr().expect("an address").port()
    }

    pub const fn now(&self) -> Duration {
        self.now
    }

    const fn one_in(&mut self, most: u64) -> u64 {
        self.dice = self
            .dice
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);

        (self.dice >> 33) % most
    }

    fn takes_in(&mut self, from: SocketAddr, bytes: &[u8]) {
        let to_the_host = from != self.host;

        if to_the_host {
            self.guest = Some(from);
            self.bytes_to_the_host += bytes.len();
        } else {
            self.bytes_from_the_host += bytes.len();
        }

        if self.one_in(1000) < self.weather.lost_in_a_thousand {
            return;
        }

        let times = if self.one_in(1000) < self.weather.twice_in_a_thousand {
            2
        } else {
            1
        };

        for _ in 0..times {
            let jitter = self.weather.jitter.as_micros() as u64 + 1;
            let late = Duration::from_micros(self.one_in(jitter));

            self.passing.push(Passing {
                due: self.now + self.weather.delay + late,
                to_the_host,
                bytes: bytes.to_vec(),
            });
        }
    }

    pub fn passes(&mut self, passed: Duration) {
        let mut room = [0; LARGEST];

        while let Ok((length, from)) = self.socket.recv_from(&mut room) {
            self.takes_in(from, &room[..length]);
        }

        self.now += passed;
        self.passing.sort_by_key(|passing| passing.due);

        while self
            .passing
            .first()
            .is_some_and(|passing| passing.due <= self.now)
        {
            let Passing {
                to_the_host, bytes, ..
            } = self.passing.remove(0);
            let to = if to_the_host {
                Some(self.host)
            } else {
                self.guest
            };

            if let Some(to) = to {
                self.socket.send_to(&bytes, to).ok();
            }
        }
    }
}
