use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    io,
    net::SocketAddr,
    time::{Duration, Instant},
};

use snow::{HandshakeState, StatelessTransportState, params::NoiseParams};

use crate::{
    PATTERN,
    conditions::Conditions,
    error::{Error, Result, noise},
    key::{KEY_BYTES, Key, PublicKey},
    link::{self, Link},
    road::{Road, Traffic, Whose},
    wire::{COOKIE_BYTES, Channel, Datagram, LARGEST_DATAGRAM, SEAL_BYTES},
};

const HANDSHAKE_AGAIN_AFTER: Duration = Duration::from_millis(250);
const GIVES_UP_AFTER: Duration = Duration::from_secs(10);
const PUNCH_GIVES_UP_AFTER: Duration = Duration::from_millis(1500);
const OPENS_FOR: Duration = Duration::from_secs(2);
const OPENS_EVERY: Duration = Duration::from_millis(100);
const COOKIE_LASTS: Duration = Duration::from_secs(30);
const MOST_TAKEN_IN_A_TURN: usize = 4096;
const MOST_MET: usize = 1024;
const OPENING_FILLER: usize = 16;
const TIMES_A_GOODBYE_IS_SAID: usize = 3;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub struct PeerId(u64);

impl PeerId {
    pub const fn number(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub enum Path {
    Direct(SocketAddr),
    Relayed { relay: SocketAddr, token: u64 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    Closed,
    TimedOut,
    NotWhoWasExpected,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    Met {
        peer: PeerId,
        key: PublicKey,
        path: Path,
    },
    Heard {
        peer: PeerId,
        channel: Channel,
        bytes: Vec<u8>,
    },
    Left {
        peer: PeerId,
        why: Why,
    },
}

enum Stage {
    Calling {
        noise: Box<HandshakeState>,
        hello: Vec<u8>,
        cookie: Option<[u8; COOKIE_BYTES]>,
        sent: Option<Instant>,
        otherwise: Option<Path>,
    },
    Answering {
        welcome: Vec<u8>,
        noise: Box<HandshakeState>,
        sent: Instant,
    },
    Open {
        noise: Box<StatelessTransportState>,
        link: Box<Link>,
        finish: Option<Vec<u8>>,
    },
}

pub(crate) struct Peer {
    path: Path,
    mine: u32,
    theirs: u32,
    stage: Stage,
    heard: Instant,
    began: Instant,
    expects: Option<PublicKey>,
}

struct Opening {
    toward: SocketAddr,
    until: Instant,
    last: Option<Instant>,
}

pub struct Endpoint {
    road: Road,
    params: NoiseParams,
    key: Key,
    pub(crate) secret: [u8; KEY_BYTES],
    pub(crate) born: Instant,
    pub(crate) peers: BTreeMap<PeerId, Peer>,
    by_mine: HashMap<u32, PeerId>,
    answering: HashMap<(Path, u32), PeerId>,
    relays: HashMap<u64, [SocketAddr; 2]>,
    openings: Vec<Opening>,
    next_peer: u64,
    takes_callers: bool,
}

fn random_word() -> Result<u32> {
    getrandom::u32().map_err(|source| Error::NoChance { source })
}

fn path_bytes(path: &Path) -> Vec<u8> {
    let mut bytes = Vec::new();
    let address = |into: &mut Vec<u8>, address: &SocketAddr| {
        match address {
            SocketAddr::V4(v4) => into.extend(v4.ip().octets()),
            SocketAddr::V6(v6) => into.extend(v6.ip().octets()),
        }

        into.extend(address.port().to_le_bytes());
    };

    match path {
        Path::Direct(to) => address(&mut bytes, to),

        Path::Relayed { relay, token } => {
            address(&mut bytes, relay);
            bytes.extend(token.to_le_bytes());
        }
    }

    bytes
}

impl Endpoint {
    pub fn bind(address: SocketAddr, key: Key) -> Result<Self> {
        let road = Road::bound(address)?;
        let params = PATTERN.parse().map_err(noise)?;
        let mut secret = [0; KEY_BYTES];

        getrandom::fill(&mut secret).map_err(|source| Error::NoChance { source })?;

        Ok(Self {
            road,
            params,
            key,
            secret,
            born: Instant::now(),
            peers: BTreeMap::new(),
            by_mine: HashMap::new(),
            answering: HashMap::new(),
            relays: HashMap::new(),
            openings: Vec::new(),
            next_peer: 0,
            takes_callers: true,
        })
    }

    pub fn address(&self) -> Result<SocketAddr> {
        self.road.address()
    }

    pub fn worsens(&mut self, conditions: Conditions, seed: u64) {
        self.road.worsens(conditions, seed);
    }

    pub fn goes_dead(&mut self, lasts: Duration) {
        self.road.goes_dead(lasts);
    }

    pub const fn traffic(&self) -> Traffic {
        self.road.traffic()
    }

    pub const fn key(&self) -> &Key {
        &self.key
    }

    pub const fn takes_callers(&mut self, takes: bool) {
        self.takes_callers = takes;
    }

    pub fn met(&self) -> impl Iterator<Item = (PeerId, Path)> + '_ {
        self.peers
            .iter()
            .filter(|(_, peer)| matches!(peer.stage, Stage::Open { .. }))
            .map(|(id, peer)| (*id, peer.path))
    }

    pub fn bytes_ahead(&self, peer: PeerId) -> usize {
        match self.peers.get(&peer).map(|peer| &peer.stage) {
            Some(Stage::Open { link, .. }) => link.bytes_ahead(),
            Some(Stage::Calling { .. } | Stage::Answering { .. }) | None => 0,
        }
    }

    pub fn round_trip(&self, peer: PeerId) -> Option<Duration> {
        match &self.peers.get(&peer)?.stage {
            Stage::Open { link, .. } => Some(link.round_trip()),
            Stage::Calling { .. } | Stage::Answering { .. } => None,
        }
    }

    pub fn there_and_back(&self, peer: PeerId) -> Option<Duration> {
        match &self.peers.get(&peer)?.stage {
            Stage::Open { link, .. } => link.there_and_back(),
            Stage::Calling { .. } | Stage::Answering { .. } => None,
        }
    }

    pub fn lost_on_the_way_here(&self, peer: PeerId) -> Option<f32> {
        match &self.peers.get(&peer)?.stage {
            Stage::Open { link, .. } => Some(link.lost_on_the_way_here()),
            Stage::Calling { .. } | Stage::Answering { .. } => None,
        }
    }

    fn fresh_mine(&self) -> Result<u32> {
        loop {
            let mine = random_word()?;

            if mine != 0 && !self.by_mine.contains_key(&mine) {
                return Ok(mine);
            }
        }
    }

    fn added(&mut self, peer: Peer) -> PeerId {
        let id = PeerId(self.next_peer);

        self.next_peer += 1;
        self.by_mine.insert(peer.mine, id);
        self.peers.insert(id, peer);
        id
    }

    fn builder(&self) -> snow::Builder<'_> {
        snow::Builder::new(self.params.clone())
    }

    fn calling_stage(&self, otherwise: Option<Path>) -> Result<Stage> {
        let mut handshake = self
            .builder()
            .local_private_key(self.key.private())
            .and_then(snow::Builder::build_initiator)
            .map_err(noise)?;
        let mut message = [0; LARGEST_DATAGRAM];

        let length = handshake.write_message(&[], &mut message).map_err(noise)?;

        Ok(Stage::Calling {
            noise: Box::new(handshake),
            hello: message[..length].to_vec(),
            cookie: None,
            sent: None,
            otherwise,
        })
    }

    pub fn calls(
        &mut self,
        path: Path,
        expects: Option<PublicKey>,
        now: Instant,
    ) -> Result<PeerId> {
        self.calls_or_else(path, None, expects, now)
    }

    fn calls_or_else(
        &mut self,
        path: Path,
        otherwise: Option<Path>,
        expects: Option<PublicKey>,
        now: Instant,
    ) -> Result<PeerId> {
        let mine = self.fresh_mine()?;
        let stage = self.calling_stage(otherwise)?;

        Ok(self.added(Peer {
            path,
            mine,
            theirs: 0,
            stage,
            heard: now,
            began: now,
            expects,
        }))
    }

    pub fn meets(&mut self, meeting: &Meeting, now: Instant) -> Result<Option<PeerId>> {
        if meeting.calls {
            let relayed = Path::Relayed {
                relay: meeting.relay,
                token: meeting.token,
            };

            return self
                .calls_or_else(
                    Path::Direct(meeting.address),
                    Some(relayed),
                    meeting.expects,
                    now,
                )
                .map(Some);
        }

        self.openings.push(Opening {
            toward: meeting.address,
            until: now + OPENS_FOR,
            last: None,
        });

        Ok(None)
    }

    pub fn relays(&mut self, token: u64, between: [SocketAddr; 2]) {
        self.relays.insert(token, between);
    }

    pub fn stops_relaying(&mut self, token: u64) {
        self.relays.remove(&token);
    }

    pub fn send(&mut self, peer: PeerId, channel: Channel, bytes: &[u8]) -> Result<()> {
        match &mut self
            .peers
            .get_mut(&peer)
            .ok_or(Error::NoSuchPeer { peer })?
            .stage
        {
            Stage::Open { link, .. } => link.send(channel, bytes),
            Stage::Calling { .. } | Stage::Answering { .. } => Err(Error::NotMetYet { peer }),
        }
    }

    pub fn leave(&mut self, peer: PeerId, now: Instant) {
        let Some(mut gone) = self.peers.remove(&peer) else {
            return;
        };

        self.by_mine.remove(&gone.mine);
        self.answering.retain(|_, answered| *answered != peer);

        if let Stage::Open { noise, link, .. } = &mut gone.stage {
            for _ in 0..TIMES_A_GOODBYE_IS_SAID {
                link.close();

                for (nonce, plain) in link.frames(now) {
                    if let Some(sealed) = sealed_for(gone.theirs, noise, nonce, &plain) {
                        sent_to(&mut self.road, &gone.path, &sealed, Whose::Known, now);
                    }
                }
            }
        }
    }

    pub(crate) fn cookie_for(
        &self,
        path: &Path,
        now: Instant,
        epochs_ago: u64,
    ) -> [u8; COOKIE_BYTES] {
        let epoch = (now.duration_since(self.born).as_secs() / COOKIE_LASTS.as_secs())
            .saturating_sub(epochs_ago);
        let mut said = path_bytes(path);

        said.extend(epoch.to_le_bytes());
        *blake3::keyed_hash(&self.secret, &said).as_bytes()
    }

    fn is_cookie_right(&self, path: &Path, cookie: &[u8; COOKIE_BYTES], now: Instant) -> bool {
        (0..2).any(|ago| self.cookie_for(path, now, ago) == *cookie)
    }

    pub fn turn(&mut self, now: Instant) -> Result<Vec<Event>> {
        let mut events = Vec::new();
        let mut datagram = [0; LARGEST_DATAGRAM + 1];

        self.road.turns(now);

        let known = self.road.is_worse().then(|| self.addresses_known());

        for _ in 0..MOST_TAKEN_IN_A_TURN {
            match self.road.hears(&mut datagram) {
                Ok((length, from)) => {
                    let bytes = &datagram[..length];

                    if let Some(known) = &known {
                        self.road.holds(from, bytes, whose(known, from), now);
                    } else {
                        self.heard(bytes, from, now, &mut events);
                    }
                }

                Err(error) if error.kind() == io::ErrorKind::WouldBlock => break,
                Err(error) if error.kind() == io::ErrorKind::ConnectionReset => {}
                Err(source) => return Err(Error::Receive { source }),
            }
        }

        while let Some((from, bytes)) = self.road.hears_what_is_due(now) {
            self.heard(&bytes, from, now, &mut events);
        }

        self.opens(now);
        self.speaks(now, &mut events);
        self.road.sends_what_is_due(now);

        Ok(events)
    }

    fn addresses_known(&self) -> BTreeSet<SocketAddr> {
        let of_peers = self.peers.values().map(|peer| match peer.path {
            Path::Direct(at) | Path::Relayed { relay: at, .. } => at,
        });

        of_peers
            .chain(self.relays.values().flatten().copied())
            .collect()
    }

    fn opens(&mut self, now: Instant) {
        self.openings.retain(|opening| now < opening.until);

        let due: Vec<SocketAddr> = self
            .openings
            .iter_mut()
            .filter(|opening| {
                opening
                    .last
                    .is_none_or(|last| now.duration_since(last) >= OPENS_EVERY)
            })
            .map(|opening| {
                opening.last = Some(now);
                opening.toward
            })
            .collect();

        for toward in due {
            let mut filler = vec![0; OPENING_FILLER];

            getrandom::fill(&mut filler).ok();

            let mut written = Datagram::Opening.written();

            written.extend(filler);
            self.road.sends(toward, &written, Whose::Known, now);
        }
    }

    fn speaks(&mut self, now: Instant, events: &mut Vec<Event>) {
        let mut gone = Vec::new();
        let mut instead = Vec::new();

        for (id, peer) in &mut self.peers {
            let quiet_for = now.duration_since(peer.heard);

            match &mut peer.stage {
                Stage::Calling {
                    hello,
                    cookie,
                    sent,
                    otherwise,
                    ..
                } => {
                    if let Some(otherwise) = otherwise
                        && now.duration_since(peer.began) >= PUNCH_GIVES_UP_AFTER
                    {
                        instead.push((*id, *otherwise, peer.expects));
                        continue;
                    }

                    if now.duration_since(peer.began) >= GIVES_UP_AFTER {
                        gone.push((*id, Why::TimedOut));
                        continue;
                    }

                    if sent.is_none_or(|sent| now.duration_since(sent) >= HANDSHAKE_AGAIN_AFTER) {
                        *sent = Some(now);

                        let datagram = Datagram::Hello {
                            calling: peer.mine,
                            cookie: *cookie,
                            noise: hello,
                        };

                        sent_to(
                            &mut self.road,
                            &peer.path,
                            &datagram.written(),
                            Whose::Known,
                            now,
                        );
                    }
                }

                Stage::Answering { welcome, sent, .. } => {
                    if quiet_for >= GIVES_UP_AFTER {
                        gone.push((*id, Why::TimedOut));
                    } else if now.duration_since(*sent) >= HANDSHAKE_AGAIN_AFTER {
                        *sent = now;
                        sent_to(&mut self.road, &peer.path, welcome, Whose::Known, now);
                    }
                }

                Stage::Open { noise, link, .. } => {
                    if quiet_for >= GIVES_UP_AFTER {
                        gone.push((*id, Why::TimedOut));
                        continue;
                    }

                    for (nonce, plain) in link.frames(now) {
                        if let Some(sealed) = sealed_for(peer.theirs, noise, nonce, &plain) {
                            sent_to(&mut self.road, &peer.path, &sealed, Whose::Known, now);
                        }
                    }
                }
            }
        }

        for (id, why) in gone {
            self.forget(id);
            events.push(Event::Left { peer: id, why });
        }

        for (id, path, expects) in instead {
            if let Ok(mine) = self.fresh_mine()
                && let Ok(stage) = self.calling_stage(None)
                && let Some(peer) = self.peers.get_mut(&id)
            {
                self.by_mine.remove(&peer.mine);
                self.by_mine.insert(mine, id);
                *peer = Peer {
                    path,
                    mine,
                    theirs: 0,
                    stage,
                    heard: now,
                    began: now,
                    expects,
                };
            }
        }
    }

    fn forget(&mut self, id: PeerId) {
        if let Some(peer) = self.peers.remove(&id) {
            self.by_mine.remove(&peer.mine);
        }

        self.answering.retain(|_, answered| *answered != id);
    }

    pub(crate) fn heard(
        &mut self,
        bytes: &[u8],
        from: SocketAddr,
        now: Instant,
        events: &mut Vec<Event>,
    ) {
        let Some(datagram) = Datagram::read(bytes) else {
            return;
        };

        if let Datagram::Relayed { token, inner } = datagram {
            if let Some(between) = self.relays.get(&token) {
                if let Some(other) = between.iter().find(|end| **end != from)
                    && between.contains(&from)
                {
                    self.road.sends(*other, bytes, Whose::Known, now);
                }

                return;
            }

            let Some(inner_datagram) = Datagram::read(inner) else {
                return;
            };

            if !matches!(inner_datagram, Datagram::Relayed { .. }) {
                self.heard_by_path(
                    inner_datagram,
                    Path::Relayed { relay: from, token },
                    now,
                    events,
                );
            }

            return;
        }

        self.heard_by_path(datagram, Path::Direct(from), now, events);
    }

    fn heard_by_path(
        &mut self,
        datagram: Datagram<'_>,
        path: Path,
        now: Instant,
        events: &mut Vec<Event>,
    ) {
        match datagram {
            Datagram::Hello {
                calling,
                cookie,
                noise,
            } => self.hello(path, calling, cookie, noise, now),

            Datagram::Cookie { calling, cookie } => {
                if let Some(peer) = self.peer_by_mine(calling, &path)
                    && let Stage::Calling {
                        cookie: kept, sent, ..
                    } = &mut peer.stage
                {
                    *kept = Some(cookie);
                    *sent = None;
                }
            }

            Datagram::Welcome {
                calling,
                answering,
                noise,
            } => self.welcomed(path, calling, answering, noise, now, events),

            Datagram::Finish { answering, noise } => {
                self.finished(path, answering, noise, now, events);
            }

            Datagram::Sealed { to, nonce, sealed } => {
                self.unsealed(path, to, nonce, sealed, now, events);
            }

            Datagram::Opening | Datagram::Relayed { .. } => {}
        }
    }

    fn peer_by_mine(&mut self, mine: u32, path: &Path) -> Option<&mut Peer> {
        let id = self.by_mine.get(&mine)?;

        self.peers.get_mut(id).filter(|peer| peer.path == *path)
    }

    fn hello(
        &mut self,
        path: Path,
        calling: u32,
        cookie: Option<[u8; COOKIE_BYTES]>,
        message: &[u8],
        now: Instant,
    ) {
        if let Some(id) = self.answering.get(&(path, calling)) {
            if let Some(peer) = self.peers.get(id)
                && let Stage::Answering { welcome, .. } = &peer.stage
            {
                sent_to(&mut self.road, &path, welcome, Whose::Known, now);
            }

            return;
        }

        if !self.takes_callers || self.peers.len() >= MOST_MET {
            return;
        }

        if !cookie.is_some_and(|cookie| self.is_cookie_right(&path, &cookie, now)) {
            let datagram = Datagram::Cookie {
                calling,
                cookie: self.cookie_for(&path, now, 0),
            };

            sent_to(
                &mut self.road,
                &path,
                &datagram.written(),
                Whose::Strangers,
                now,
            );
            return;
        }

        let Ok(mine) = self.fresh_mine() else {
            return;
        };
        let Ok(mut noise) = self
            .builder()
            .local_private_key(self.key.private())
            .and_then(snow::Builder::build_responder)
        else {
            return;
        };
        let mut payload = [0; LARGEST_DATAGRAM];
        let mut reply = [0; LARGEST_DATAGRAM];

        if noise.read_message(message, &mut payload).is_err() {
            return;
        }

        let Ok(length) = noise.write_message(&[], &mut reply) else {
            return;
        };
        let welcome = Datagram::Welcome {
            calling,
            answering: mine,
            noise: &reply[..length],
        }
        .written();

        sent_to(&mut self.road, &path, &welcome, Whose::Known, now);

        let id = self.added(Peer {
            path,
            mine,
            theirs: calling,
            stage: Stage::Answering {
                welcome,
                noise: Box::new(noise),
                sent: now,
            },
            heard: now,
            began: now,
            expects: None,
        });

        self.answering.insert((path, calling), id);
    }

    fn welcomed(
        &mut self,
        path: Path,
        calling: u32,
        answering: u32,
        message: &[u8],
        now: Instant,
        events: &mut Vec<Event>,
    ) {
        let Some(id) = self.by_mine.get(&calling).copied() else {
            return;
        };
        let Some(peer) = self.peers.get(&id).filter(|peer| peer.path == path) else {
            return;
        };

        match &peer.stage {
            Stage::Open {
                finish: Some(finish),
                ..
            } => {
                sent_to(&mut self.road, &path, finish, Whose::Known, now);
                return;
            }

            Stage::Open { .. } | Stage::Answering { .. } => return,
            Stage::Calling { .. } => {}
        }

        let Some(mut peer) = self.peers.remove(&id) else {
            return;
        };
        let Stage::Calling { mut noise, .. } = peer.stage else {
            return;
        };
        let mut payload = [0; LARGEST_DATAGRAM];
        let mut reply = [0; LARGEST_DATAGRAM];

        let key = noise
            .read_message(message, &mut payload)
            .ok()
            .and_then(|_| noise.get_remote_static())
            .and_then(|key| key.try_into().ok())
            .map(PublicKey);
        let Some(key) = key else {
            peer.stage = Stage::Calling {
                hello: Vec::new(),
                cookie: None,
                sent: Some(now),
                otherwise: None,
                noise,
            };
            self.forget_kept(id, peer.mine);
            return;
        };

        if peer.expects.is_some_and(|expected| expected != key) {
            self.by_mine.remove(&peer.mine);
            events.push(Event::Left {
                peer: id,
                why: Why::NotWhoWasExpected,
            });
            return;
        }

        let written = noise.write_message(&[], &mut reply);
        let (Ok(length), Ok(transport)) = (written, noise.into_stateless_transport_mode()) else {
            self.by_mine.remove(&peer.mine);
            events.push(Event::Left {
                peer: id,
                why: Why::NotWhoWasExpected,
            });
            return;
        };
        let finish = Datagram::Finish {
            answering,
            noise: &reply[..length],
        }
        .written();

        sent_to(&mut self.road, &path, &finish, Whose::Known, now);
        peer.theirs = answering;
        peer.heard = now;
        peer.stage = Stage::Open {
            noise: Box::new(transport),
            link: Box::new(Link::new()),
            finish: Some(finish),
        };
        self.peers.insert(id, peer);
        events.push(Event::Met {
            peer: id,
            key,
            path,
        });
    }

    fn forget_kept(&mut self, id: PeerId, mine: u32) {
        self.by_mine.remove(&mine);
        self.answering.retain(|_, answered| *answered != id);
    }

    fn finished(
        &mut self,
        path: Path,
        answering: u32,
        message: &[u8],
        now: Instant,
        events: &mut Vec<Event>,
    ) {
        let Some(id) = self.by_mine.get(&answering).copied() else {
            return;
        };
        let is_answering = self
            .peers
            .get(&id)
            .is_some_and(|peer| peer.path == path && matches!(peer.stage, Stage::Answering { .. }));

        if !is_answering {
            return;
        }

        let Some(mut peer) = self.peers.remove(&id) else {
            return;
        };
        let Stage::Answering {
            mut noise,
            welcome,
            sent,
        } = peer.stage
        else {
            return;
        };
        let mut payload = [0; LARGEST_DATAGRAM];

        let key = noise
            .read_message(message, &mut payload)
            .ok()
            .and_then(|_| noise.get_remote_static())
            .and_then(|key| key.try_into().ok())
            .map(PublicKey);
        let Some(key) = key else {
            peer.stage = Stage::Answering {
                noise,
                welcome,
                sent,
            };
            self.peers.insert(id, peer);
            return;
        };
        let Ok(transport) = noise.into_stateless_transport_mode() else {
            self.forget_kept(id, peer.mine);
            return;
        };

        peer.heard = now;
        peer.stage = Stage::Open {
            noise: Box::new(transport),
            link: Box::new(Link::new()),
            finish: None,
        };
        self.peers.insert(id, peer);
        events.push(Event::Met {
            peer: id,
            key,
            path,
        });
    }

    fn unsealed(
        &mut self,
        path: Path,
        to: u32,
        nonce: u64,
        sealed: &[u8],
        now: Instant,
        events: &mut Vec<Event>,
    ) {
        let Some(id) = self.by_mine.get(&to).copied() else {
            return;
        };
        let Some(peer) = self.peers.get_mut(&id).filter(|peer| peer.path == path) else {
            return;
        };
        let Stage::Open {
            noise,
            link,
            finish,
        } = &mut peer.stage
        else {
            return;
        };
        let mut plain = vec![0; sealed.len()];

        let Ok(length) = noise.read_message(nonce, sealed, &mut plain) else {
            return;
        };

        let heard = link.heard(nonce, &plain[..length], now);

        let received = match heard {
            link::Heard::Messages(received) => {
                *finish = None;
                peer.heard = now;
                received
            }

            link::Heard::Closed(received) => {
                events.extend(received.into_iter().map(|received| Event::Heard {
                    peer: id,
                    channel: received.channel,
                    bytes: received.bytes,
                }));
                self.forget(id);
                events.push(Event::Left {
                    peer: id,
                    why: Why::Closed,
                });
                return;
            }

            link::Heard::Replayed | link::Heard::Nonsense => return,
        };

        events.extend(received.into_iter().map(|received| Event::Heard {
            peer: id,
            channel: received.channel,
            bytes: received.bytes,
        }));
    }
}

fn whose(known: &BTreeSet<SocketAddr>, address: SocketAddr) -> Whose {
    if known.contains(&address) {
        Whose::Known
    } else {
        Whose::Strangers
    }
}

fn sealed_for(
    theirs: u32,
    noise: &StatelessTransportState,
    nonce: u64,
    plain: &[u8],
) -> Option<Vec<u8>> {
    let mut sealed = vec![0; plain.len() + SEAL_BYTES];

    let length = noise.write_message(nonce, plain, &mut sealed).ok()?;

    Some(
        Datagram::Sealed {
            to: theirs,
            nonce,
            sealed: &sealed[..length],
        }
        .written(),
    )
}

fn sent_to(road: &mut Road, path: &Path, bytes: &[u8], whose: Whose, now: Instant) {
    match path {
        Path::Direct(to) => road.sends(*to, bytes, whose, now),

        Path::Relayed { relay, token } => {
            let wrapped = Datagram::Relayed {
                token: *token,
                inner: bytes,
            }
            .written();

            road.sends(*relay, &wrapped, whose, now);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Meeting {
    pub address: SocketAddr,
    pub relay: SocketAddr,
    pub token: u64,
    pub calls: bool,
    pub expects: Option<PublicKey>,
}

#[cfg(test)]
mod tests;
