use std::{
    collections::{HashMap, VecDeque},
    net::SocketAddr,
    time::Instant,
};

use crate::{
    endpoint::{Endpoint, Event, Path, PeerId},
    error::{Error, Result},
    key::{Key, PublicKey},
    lobby::{Asked, Code, Told},
    wire::Channel,
};

const MOST_JOINED_OF_A_LOBBY: usize = 64;

struct Met {
    key: PublicKey,
    address: SocketAddr,
}

struct Lobby {
    host: PeerId,
    tokens: VecDeque<u64>,
}

pub struct Rendezvous {
    endpoint: Endpoint,
    met: HashMap<PeerId, Met>,
    lobbies: HashMap<Code, Lobby>,
    hosting: HashMap<PeerId, Code>,
}

fn chance() -> Result<u64> {
    getrandom::u64().map_err(|source| Error::NoChance { source })
}

impl Rendezvous {
    pub fn bind(address: SocketAddr, key: Key) -> Result<Self> {
        Ok(Self {
            endpoint: Endpoint::bind(address, key)?,
            met: HashMap::new(),
            lobbies: HashMap::new(),
            hosting: HashMap::new(),
        })
    }

    pub fn address(&self) -> Result<SocketAddr> {
        self.endpoint.address()
    }

    pub const fn key(&self) -> &Key {
        self.endpoint.key()
    }

    pub fn lobbies(&self) -> usize {
        self.lobbies.len()
    }

    pub fn turn(&mut self, now: Instant) -> Result<()> {
        for event in self.endpoint.turn(now)? {
            match event {
                Event::Met {
                    peer,
                    key,
                    path: Path::Direct(address),
                } => {
                    self.met.insert(peer, Met { key, address });
                }

                Event::Met {
                    peer,
                    path: Path::Relayed { .. },
                    ..
                } => self.endpoint.leave(peer, now),

                Event::Heard {
                    peer,
                    channel: Channel::Reliable,
                    bytes,
                } => {
                    if let Some(asked) = Asked::read(&bytes) {
                        self.asked(peer, asked)?;
                    }
                }

                Event::Heard { .. } => {}

                Event::Left { peer, .. } => self.left(peer),
            }
        }

        Ok(())
    }

    fn tell(&mut self, peer: PeerId, told: &Told) {
        self.endpoint
            .send(peer, Channel::Reliable, &told.written())
            .ok();
    }

    fn asked(&mut self, peer: PeerId, asked: Asked) -> Result<()> {
        match asked {
            Asked::Host => {
                if let Some(code) = self.hosting.get(&peer).copied() {
                    self.tell(peer, &Told::Hosted(code));
                    return Ok(());
                }

                let code = loop {
                    let code = Code::of_chance(chance()?);

                    if !self.lobbies.contains_key(&code) {
                        break code;
                    }
                };

                self.lobbies.insert(
                    code,
                    Lobby {
                        host: peer,
                        tokens: VecDeque::new(),
                    },
                );
                self.hosting.insert(peer, code);
                self.tell(peer, &Told::Hosted(code));
            }

            Asked::Join(code) => {
                let Some(lobby) = self.lobbies.get(&code) else {
                    self.tell(peer, &Told::NoSuchLobby(code));
                    return Ok(());
                };
                let host = lobby.host;
                let (Some(hosting), Some(joining)) = (self.met.get(&host), self.met.get(&peer))
                else {
                    return Ok(());
                };
                let token = chance()?;

                let to_the_host = Told::Meet {
                    address: joining.address,
                    token,
                    calls: false,
                    key: joining.key,
                };
                let to_the_joiner = Told::Meet {
                    address: hosting.address,
                    token,
                    calls: true,
                    key: hosting.key,
                };

                self.endpoint
                    .relays(token, [hosting.address, joining.address]);

                if let Some(lobby) = self.lobbies.get_mut(&code) {
                    lobby.tokens.push_back(token);

                    if lobby.tokens.len() > MOST_JOINED_OF_A_LOBBY
                        && let Some(oldest) = lobby.tokens.pop_front()
                    {
                        self.endpoint.stops_relaying(oldest);
                    }
                }

                self.tell(host, &to_the_host);
                self.tell(peer, &to_the_joiner);
            }
        }

        Ok(())
    }

    fn left(&mut self, peer: PeerId) {
        self.met.remove(&peer);

        if let Some(code) = self.hosting.remove(&peer)
            && let Some(lobby) = self.lobbies.remove(&code)
        {
            for token in lobby.tokens {
                self.endpoint.stops_relaying(token);
            }
        }
    }
}
