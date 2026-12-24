use std::{
    net::{SocketAddr, UdpSocket},
    time::Duration,
};

use laurus_net::{Conditions, Outages, PublicKey, Share};

const LARGEST: usize = 2048;

pub const FAIR: Conditions = Conditions::NONE;
pub const FOUL: Conditions = Conditions {
    delay: Duration::from_millis(100),
    jitter: Duration::from_millis(10),
    lost: Share::in_a_thousand(50),
    twice: Share::in_a_thousand(10),
    outages: Outages::NONE,
};
pub const FAR_OFF: Conditions = Conditions {
    delay: Duration::from_millis(160),
    ..FOUL
};

pub const fn with_an_outage(over: Conditions, after: Duration, lasts: Duration) -> Conditions {
    Conditions {
        outages: Outages {
            each_lasts: lasts,
            every: after,
        },
        ..over
    }
}

pub struct Middle {
    socket: UdpSocket,
    host: SocketAddr,
    guest: Option<SocketAddr>,
    now: Duration,
    pub bytes_from_the_host: usize,
}

impl Middle {
    pub fn toward((port, _): (u16, PublicKey)) -> Self {
        let socket = UdpSocket::bind(("127.0.0.1", 0)).expect("a socket");

        socket
            .set_nonblocking(true)
            .expect("a socket that waits not");

        Self {
            socket,
            host: ([127, 0, 0, 1], port).into(),
            guest: None,
            now: Duration::ZERO,
            bytes_from_the_host: 0,
        }
    }

    pub fn port(&self) -> u16 {
        self.socket.local_addr().expect("an address").port()
    }

    pub const fn now(&self) -> Duration {
        self.now
    }

    pub fn passes(&mut self, passed: Duration) {
        self.now += passed;
        self.passes_on();
    }

    pub fn passes_on(&mut self) {
        let mut room = [0; LARGEST];

        while let Ok((length, from)) = self.socket.recv_from(&mut room) {
            let to = if from == self.host {
                self.bytes_from_the_host += length;
                self.guest
            } else {
                self.guest = Some(from);
                Some(self.host)
            };

            if let Some(to) = to {
                self.socket.send_to(&room[..length], to).ok();
            }
        }
    }
}
