use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
    net::{Ipv4Addr, SocketAddr},
    time::{Duration, Instant},
};

use bevy_ecs::{resource::Resource, world::World};
use laurus_input::Player;
use laurus_net::{
    Asked, Channel, Code, Conditions, Endpoint, Event, Key, Meeting, Path as Way, PeerId,
    PublicKey, Told as ToldByRendezvous,
};
use laurus_scene::Registry;
use laurus_script::{Gives, Refusal, Refuses, Said, Takes, Verb};

use crate::{
    error::{Error, Result},
    game::Bound,
    net::{
        files::{Compared, Differs, FilesPlayed, files_read},
        following::Follower,
        greeting::{Greeting, Unlike},
        hosting::Peer,
        joining::Joined,
        leading::Led,
        rolls::ToldRolls,
        telling::Teller,
    },
    record::Record,
    sketches::the_engine_watches,
};

mod alone;
pub(crate) mod driven;
pub(crate) mod files;
pub(crate) mod following;
pub(crate) mod greeting;
mod hosting;
pub(crate) mod input;
mod joining;
pub(crate) mod jolted;
pub(crate) mod leading;
pub(crate) mod limbs;
pub(crate) mod moves;
mod queued;
mod recorded;
pub(crate) mod riding;
pub(crate) mod righting;
pub(crate) mod rolls;
pub(crate) mod stood;
mod telling;
pub(crate) mod tides;
pub(crate) mod timeline;
pub(crate) mod trodden;
pub(crate) mod unconfirmed;
pub(crate) mod voiced;

pub(crate) use joining::{asked_of_a_frame, asked_of_a_step, what_is_told_is_shown};
pub use telling::Shared;

pub const PORT: u16 = 7337;
const TELLS_EVERY: Duration = Duration::from_millis(49);
const GREETING: u8 = 0;
const CHANGES: u8 = 1;
const WORDS: u8 = 2;
const STEPS: u8 = 3;
const SEAT: u8 = 4;
const MOVES: u8 = 5;
const STANDS: u8 = 6;
const THAT_IS_ALL: u8 = 7;
const LIMBS: u8 = 8;
const DRIVEN: u8 = 9;
const FILES: u8 = 10;
const ROLLS: u8 = 11;
const RECORDED: u8 = 12;
const TIDE: u8 = 13;
const JOLTS: u8 = 14;
const TRACKS: u8 = 15;
const VOICED: u8 = 16;
pub const MOST_WORDS: usize = 4096;
const MOST_HEARD: usize = 256;
pub(crate) const SEED_OF_A_BAD_NETWORK: u64 = 5;
const WATCHED_AS: &str = "network";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Hosts {
        port: u16,
    },
    HostsThisMachine,
    HostsByCode {
        port: u16,
        rendezvous: SocketAddr,
    },
    Joins {
        at: SocketAddr,
        expects: Option<PublicKey>,
    },
    JoinsByCode {
        code: Code,
        rendezvous: SocketAddr,
    },
}

impl Role {
    pub const fn joins(self) -> bool {
        matches!(self, Self::Joins { .. } | Self::JoinsByCode { .. })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Heard {
    pub from: Option<PeerId>,
    pub says: String,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measured {
    pub player: Option<Player>,
    pub there_and_back: Duration,
    pub lost: f32,
}

enum Side {
    Hosts {
        peers: BTreeMap<PeerId, Peer>,
        teller: Box<Teller>,
    },
    Joins(Box<Joined>),
    Seeking,
    Alone {
        was_told: bool,
    },
}

#[derive(Clone, Copy)]
struct Lobby {
    peer: PeerId,
    at: SocketAddr,
    asks: Asked,
}

type SaysCode = Box<dyn Fn(Code) + Send + Sync>;

#[derive(Resource)]
pub struct Net {
    endpoint: Endpoint,
    side: Side,
    lobby: Option<Lobby>,
    code: Option<Code>,
    says_code: Option<SaysCode>,
    heard: Vec<Heard>,
    coming: Vec<Event>,
    going: Vec<String>,
    born: Instant,
    passed: Duration,
    last_told: Option<Duration>,
    unlike: Option<Unlike>,
    is_measured_beside: bool,
}

impl fmt::Display for Measured {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{} ms there and back, {:.1}% lost",
            self.there_and_back.as_millis(),
            self.lost * 100.0
        )
    }
}

fn said(bytes: &[u8]) -> Option<(u8, &[u8])> {
    bytes.split_first().map(|(kind, rest)| (*kind, rest))
}

fn message(kind: u8, bytes: &[u8]) -> Vec<u8> {
    [&[kind][..], bytes].concat()
}

fn whence_one_calls(address: SocketAddr, port: u16) -> SocketAddr {
    match address {
        SocketAddr::V4(at) if at.ip().is_loopback() => SocketAddr::from((*at.ip(), port)),
        SocketAddr::V6(at) if at.ip().is_loopback() => SocketAddr::from((*at.ip(), port)),
        SocketAddr::V4(_) => SocketAddr::from(([0, 0, 0, 0], port)),
        SocketAddr::V6(_) => SocketAddr::from(([0_u16; 8], port)),
    }
}

fn network(source: laurus_net::Error) -> Error {
    Error::Network { source }
}

impl Side {
    fn hosting() -> Self {
        Self::Hosts {
            peers: BTreeMap::new(),
            teller: Box::default(),
        }
    }

    fn joining(server: PeerId) -> Self {
        Self::Joins(Box::new(Joined::with(server)))
    }
}

impl Net {
    pub fn of(role: Role, key: Key) -> Result<Self> {
        let bound_at = match role {
            Role::Hosts { port } => SocketAddr::from(([0, 0, 0, 0], port)),
            Role::HostsThisMachine => SocketAddr::from((Ipv4Addr::LOCALHOST, 0)),
            Role::HostsByCode { port, rendezvous } => whence_one_calls(rendezvous, port),
            Role::Joins { at, .. } => whence_one_calls(at, 0),
            Role::JoinsByCode { rendezvous, .. } => whence_one_calls(rendezvous, 0),
        };
        let mut endpoint = Endpoint::bind(bound_at, key).map_err(network)?;
        let now = Instant::now();

        let (side, lobby) = match role {
            Role::Hosts { .. } | Role::HostsThisMachine => (Side::hosting(), None),

            Role::HostsByCode { rendezvous, .. } => (
                Side::hosting(),
                Some(Lobby {
                    peer: endpoint
                        .calls(Way::Direct(rendezvous), None, now)
                        .map_err(network)?,
                    at: rendezvous,
                    asks: Asked::Host,
                }),
            ),

            Role::Joins { at, expects } => {
                endpoint.takes_callers(false);

                let server = endpoint
                    .calls(Way::Direct(at), expects, now)
                    .map_err(network)?;

                (Side::joining(server), None)
            }

            Role::JoinsByCode { code, rendezvous } => {
                endpoint.takes_callers(false);

                (
                    Side::Seeking,
                    Some(Lobby {
                        peer: endpoint
                            .calls(Way::Direct(rendezvous), None, now)
                            .map_err(network)?,
                        at: rendezvous,
                        asks: Asked::Join(code),
                    }),
                )
            }
        };

        Ok(Self {
            endpoint,
            side,
            lobby,
            code: None,
            says_code: None,
            heard: Vec::new(),
            coming: Vec::new(),
            going: Vec::new(),
            born: now,
            passed: Duration::ZERO,
            last_told: None,
            unlike: None,
            is_measured_beside: false,
        })
    }

    pub fn on_this_machine() -> Result<Self> {
        Self::of(Role::HostsThisMachine, Key::new().map_err(network)?).map(Self::measured_beside)
    }

    pub fn that_joins(host: &Self) -> Result<Self> {
        let role = Role::Joins {
            at: host.address()?,
            expects: Some(host.key()),
        };

        Self::of(role, Key::new().map_err(network)?).map(Self::measured_beside)
    }

    const fn measured_beside(mut self) -> Self {
        self.is_measured_beside = true;

        self
    }

    pub fn over(mut self, conditions: Conditions) -> Self {
        self.goes_over(conditions);

        self
    }

    pub fn goes_over(&mut self, conditions: Conditions) {
        self.goes_over_by(conditions, SEED_OF_A_BAD_NETWORK);
    }

    pub(crate) fn goes_over_by(&mut self, conditions: Conditions, seed: u64) {
        if conditions != Conditions::NONE {
            tracing::warn!(%conditions, "the network is made worse on purpose");
        }

        self.endpoint.worsens(conditions, seed);
    }

    pub fn says_its_code(mut self, says: impl Fn(Code) + Send + Sync + 'static) -> Self {
        self.says_code = Some(Box::new(says));

        self
    }

    pub const fn code(&self) -> Option<Code> {
        self.code
    }

    pub fn address(&self) -> Result<SocketAddr> {
        self.endpoint.address().map_err(network)
    }

    pub const fn key(&self) -> PublicKey {
        self.endpoint.key().public()
    }

    pub fn leaves(&mut self) {
        let now = self.now();

        for peer in self.peers() {
            self.endpoint.leave(peer, now);
        }
    }

    pub const fn hosts(&self) -> bool {
        matches!(self.side, Side::Hosts { .. })
    }

    pub const fn is_joined(&self) -> bool {
        matches!(&self.side, Side::Joins(joined) if joined.is_greeted)
    }

    pub const fn is_unlike(&self) -> Option<Unlike> {
        self.unlike
    }

    pub fn differs(&self) -> BTreeSet<Differs> {
        match &self.side {
            Side::Hosts { peers, .. } => peers
                .values()
                .flat_map(|peer| peer.files.differs.iter().cloned())
                .collect(),
            Side::Joins(joined) => joined.files.differs.clone(),
            Side::Seeking | Side::Alone { .. } => BTreeSet::new(),
        }
    }

    pub fn plays_as(&self) -> Option<Player> {
        match &self.side {
            Side::Hosts { .. } => Some(Player::FIRST),
            Side::Joins(joined) => joined.plays,
            Side::Seeking | Side::Alone { .. } => None,
        }
    }

    pub fn player_of(&self, peer: PeerId) -> Option<Player> {
        match &self.side {
            Side::Hosts { peers, .. } => peers.get(&peer).and_then(|peer| peer.plays),
            Side::Joins(_) | Side::Seeking | Side::Alone { .. } => None,
        }
    }

    pub fn peers(&self) -> Vec<PeerId> {
        match &self.side {
            Side::Hosts { peers, .. } => peers
                .iter()
                .filter(|(_, peer)| peer.is_greeted)
                .map(|(id, _)| *id)
                .collect(),
            Side::Joins(joined) => joined
                .is_greeted
                .then_some(joined.server)
                .into_iter()
                .collect(),
            Side::Seeking | Side::Alone { .. } => Vec::new(),
        }
    }

    pub fn is_told_the_world(&self) -> bool {
        matches!(&self.side, Side::Joins(joined) if joined.is_greeted
            && joined.follower.as_ref().is_some_and(Follower::has_heard_it_all))
    }

    pub fn holds_what_was_told(&self) -> bool {
        self.is_told_the_world() || matches!(self.side, Side::Alone { was_told: true })
    }

    pub fn measured(&self) -> Vec<Measured> {
        self.peers()
            .into_iter()
            .filter_map(|peer| {
                Some(Measured {
                    player: self.player_of(peer),
                    there_and_back: self.endpoint.there_and_back(peer)?,
                    lost: self.endpoint.lost_on_the_way_here(peer)?,
                })
            })
            .collect()
    }

    fn says_how_the_network_is(&self) -> String {
        let measured = self.measured().into_iter().map(|measured| {
            let who = measured
                .player
                .map(|player| format!("player {}: ", player.number()))
                .unwrap_or_default();

            format!("{who}{measured}")
        });

        measured.collect::<Vec<_>>().join("; ")
    }

    fn now(&self) -> Instant {
        self.born + self.passed
    }

    pub fn heard(&self) -> &[Heard] {
        &self.heard
    }

    pub fn says(&mut self, words: &str) {
        self.going.push(words.to_owned());
    }
}

fn turned(endpoint: &mut Endpoint, now: Instant) -> Vec<Event> {
    endpoint.turn(now).unwrap_or_else(|error| {
        tracing::warn!(
            error = &error as &dyn std::error::Error,
            "the network failed a turn"
        );
        Vec::new()
    })
}

pub fn hears(world: &mut World, passed: Duration) {
    let Some(mut net) = world.remove_resource::<Net>() else {
        return;
    };

    net.passed += passed;
    net.heard.clear();
    net.seats_kept(world);

    let now = net.now();
    let mut events = std::mem::take(&mut net.coming);

    events.extend(turned(&mut net.endpoint, now));

    for event in events {
        net.heard_of(event, world);
    }

    net.lets_go_of_who_never_greeted();
    net.joiner_takes_their_seat(world);
    net.knows_in_what_languages_it_is_heard(world);

    if net.joins() {
        world.init_resource::<ToldRolls>();
    } else {
        world.remove_resource::<ToldRolls>();
    }

    world.insert_resource(net);
}

pub fn tells(world: &mut World) {
    let Some(mut net) = world.remove_resource::<Net>() else {
        return;
    };

    let is_due = net
        .last_told
        .is_none_or(|last| net.passed.saturating_sub(last) >= TELLS_EVERY);

    if is_due && net.hosts() {
        net.last_told = Some(net.passed);
        net.tells_what_is_recorded(world);
        net.tells_the_world(world);
    }

    let going = std::mem::take(&mut net.going);

    for words in going {
        for peer in net.peers() {
            net.sends(peer, Channel::Reliable, WORDS, words.as_bytes());
        }
    }

    net.tells_what_files_hold(world);
    net.tells_in_what_languages_it_is_heard(world);
    net.tells_the_steps_taken();

    let now = net.now();
    let coming = turned(&mut net.endpoint, now);

    net.coming.extend(coming);

    if !net.peers().is_empty() && !net.is_measured_beside {
        the_engine_watches(world, WATCHED_AS, || net.says_how_the_network_is());
    }

    world.insert_resource(net);
}

impl Net {
    fn sends(&mut self, peer: PeerId, channel: Channel, kind: u8, bytes: &[u8]) -> bool {
        self.endpoint
            .send(peer, channel, &message(kind, bytes))
            .inspect_err(|error| {
                tracing::debug!(
                    error = error as &dyn std::error::Error,
                    kind,
                    "something waits to be told"
                );
            })
            .is_ok()
    }

    fn heard_of(&mut self, event: Event, world: &mut World) {
        let from = match &event {
            Event::Met { peer, .. } | Event::Heard { peer, .. } | Event::Left { peer, .. } => *peer,
        };

        if self.lobby.as_ref().is_some_and(|lobby| lobby.peer == from) {
            self.rendezvous_heard_of(event);

            return;
        }

        match event {
            Event::Met { peer, .. } => self.is_met(peer, world),

            Event::Left { peer, why } => {
                tracing::info!(?peer, ?why, "left");
                self.is_left(peer, world);
            }

            Event::Heard {
                peer,
                channel,
                bytes,
            } => {
                let Some((kind, rest)) = said(&bytes) else {
                    return;
                };

                if kind == GREETING {
                    self.is_greeted(peer, rest, world);
                } else if self.peers().contains(&peer) {
                    match &self.side {
                        _ if kind == FILES => self.hears_what_files_hold(peer, rest),

                        _ if kind == VOICED => {
                            self.hears_in_what_languages_it_is_heard(peer, rest);
                        }

                        Side::Hosts { .. } => self.host_heard(peer, kind, rest, world),

                        Side::Joins(_) | Side::Seeking | Side::Alone { .. } => {
                            self.joiner_heard((channel, kind), rest, world)
                        }
                    }
                }
            }
        }
    }

    fn is_met(&mut self, peer: PeerId, world: &World) {
        let now = self.now();
        let greeting = Greeting::of(world.resource::<Registry>()).written();

        match &mut self.side {
            Side::Hosts { peers, .. } => {
                peers.insert(peer, Peer::met(self.passed));
            }

            Side::Joins(joined) if joined.server == peer => joined.is_met = true,

            Side::Joins(_) | Side::Seeking | Side::Alone { .. } => {
                self.endpoint.leave(peer, now);

                return;
            }
        }

        self.sends(peer, Channel::Reliable, GREETING, &greeting);
    }

    fn is_left(&mut self, peer: PeerId, world: &mut World) {
        match &mut self.side {
            Side::Hosts { peers, .. } => {
                let controls = &mut world.resource_mut::<Bound>().0;

                if let Some(player) = peers.remove(&peer).and_then(|peer| peer.plays)
                    && controls.plays_from_afar(player)
                {
                    controls.send_away(player);
                }
            }

            Side::Joins(joined) if joined.server == peer => self.goes_on_alone(world),
            Side::Joins(_) | Side::Seeking | Side::Alone { .. } => {}
        }
    }

    fn goes_on_alone(&mut self, world: &mut World) {
        let was_told = self.is_told_the_world();
        let side = std::mem::replace(&mut self.side, Side::Alone { was_told });

        world.resource_mut::<Led>().own = None;
        Led::is_let_go(world);

        if let Side::Joins(joined) = side
            && let Some(follower) = joined.follower
        {
            follower.lets_go(world);
        }
    }

    fn is_greeted(&mut self, peer: PeerId, greeting: &[u8], world: &mut World) {
        let unlike = Greeting::of(world.resource::<Registry>()).unlike(greeting);

        if let Some(unlike) = unlike {
            tracing::warn!(?peer, %unlike, "one who was met plays another game and is not played with");
            self.unlike = Some(unlike);
        }

        match &mut self.side {
            Side::Hosts { peers, .. } => {
                let Some(known) = peers.get_mut(&peer).filter(|known| !known.is_greeted) else {
                    return;
                };

                if unlike.is_none() {
                    known.is_greeted = true;
                    self.is_seated(peer, world);
                }
            }

            Side::Joins(joined) if joined.server == peer => {
                if unlike.is_some() {
                    let now = self.now();

                    self.endpoint.leave(peer, now);
                    self.goes_on_alone(world);
                } else if !joined.is_greeted {
                    joined.is_greeted = true;
                    joined.follower = Some(Follower::of(world));
                    world.resource_mut::<Record>().is_the_hosts();
                }
            }

            Side::Joins(_) | Side::Seeking | Side::Alone { .. } => {}
        }
    }

    fn compared_with(&mut self, with: PeerId) -> Option<&mut Compared> {
        match &mut self.side {
            Side::Hosts { peers, .. } => peers.get_mut(&with).map(|peer| &mut peer.files),
            Side::Joins(joined) => (joined.server == with).then_some(&mut joined.files),
            Side::Seeking | Side::Alone { .. } => None,
        }
    }

    fn tells_what_files_hold(&mut self, world: &World) {
        let Some(played) = world.get_resource::<FilesPlayed>() else {
            return;
        };

        for peer in self.peers() {
            let messages = self
                .compared_with(peer)
                .map(|compared| compared.tells(played))
                .unwrap_or_default();

            for message in messages {
                self.sends(peer, Channel::Reliable, FILES, &message);
            }
        }
    }

    fn hears_what_files_hold(&mut self, from: PeerId, bytes: &[u8]) {
        match (files_read(bytes), self.compared_with(from)) {
            (Ok(files), Some(compared)) => compared.hears(files),
            (Ok(_), None) => {}

            (Err(garbled), _) => {
                tracing::warn!(?from, ?garbled, "what their files hold was not read");
            }
        }
    }

    fn hears_words(&mut self, from: Option<PeerId>, words: &[u8]) {
        if words.len() <= MOST_WORDS
            && self.heard.len() < MOST_HEARD
            && let Ok(says) = str::from_utf8(words)
        {
            self.heard.push(Heard {
                from,
                says: says.to_owned(),
            });
        }
    }
}

impl Net {
    fn rendezvous_heard_of(&mut self, event: Event) {
        let Some(Lobby { peer, at, asks }) = self.lobby else {
            return;
        };

        match event {
            Event::Met { .. } => {
                self.endpoint
                    .send(peer, Channel::Reliable, &asks.written())
                    .ok();
            }

            Event::Heard {
                channel: Channel::Reliable,
                bytes,
                ..
            } => match ToldByRendezvous::read(&bytes) {
                Some(ToldByRendezvous::Hosted(code)) => {
                    tracing::info!(%code, "others find this game by this code");
                    self.code = Some(code);

                    if let Some(says) = &self.says_code {
                        says(code);
                    }
                }

                Some(ToldByRendezvous::NoSuchLobby(code)) => {
                    tracing::warn!(%code, "the rendezvous has no game by this code");
                }

                Some(meet @ ToldByRendezvous::Meet { calls, .. }) => {
                    if calls == matches!(self.side, Side::Seeking)
                        && let Some(meeting) = meet.meeting(at)
                    {
                        self.met_through_rendezvous(&meeting);
                    }
                }

                None => tracing::warn!("the rendezvous told what could not be read"),
            },

            Event::Heard { .. } => {}

            Event::Left { why, .. } => {
                tracing::warn!(?why, "the rendezvous let go");
                self.lobby = None;
            }
        }
    }

    fn met_through_rendezvous(&mut self, meeting: &Meeting) {
        match self.endpoint.meets(meeting, self.now()) {
            Ok(Some(server)) => self.side = Side::joining(server),
            Ok(None) => {}

            Err(error) => tracing::warn!(
                error = &error as &dyn std::error::Error,
                "the one the rendezvous named could not be called"
            ),
        }
    }

    pub const fn joins(&self) -> bool {
        matches!(self.side, Side::Joins(_) | Side::Seeking)
    }
}

fn net_of<'a>(world: &'a mut World) -> std::result::Result<bevy_ecs::world::Mut<'a, Net>, Refusal> {
    world.get_resource_mut::<Net>().ok_or(Refusal::NotConnected)
}

const HEARD: Gives = Gives::List(&Gives::Table(&[
    ("from", Gives::OrNothing(&Gives::Count)),
    ("says", Gives::Text),
]));

pub const VERBS: &[Verb] = &[
    Verb {
        name: "hosts",
        takes: &[],
        gives: Gives::Flag,
        refuses: &[],
        says: "Whether others may join this game.",
        example: "if hosts() {\n    print(\"others may join\");\n}",
        does: |world, _| {
            Ok(Said::Flag(
                world.get_resource::<Net>().is_some_and(Net::hosts),
            ))
        },
    },
    Verb {
        name: "joined",
        takes: &[],
        gives: Gives::Flag,
        refuses: &[],
        says: "Whether this game is another's, joined over the network.",
        example: "if joined() {\n    print(\"a guest here\");\n}",
        does: |world, _| {
            Ok(Said::Flag(
                world.get_resource::<Net>().is_some_and(Net::is_joined),
            ))
        },
    },
    Verb {
        name: "differs",
        takes: &[],
        gives: Gives::List(&Gives::Text),
        refuses: &[],
        says: "What those played with over the network hold written otherwise than here: the scene, its prefabs and its scripts, a sentence each.",
        example: "for what in differs() {\n    print(what);\n}",
        does: |world, _| {
            let differs = world
                .get_resource::<Net>()
                .map(Net::differs)
                .unwrap_or_default();

            Ok(Said::List(
                differs
                    .iter()
                    .map(|differs| Said::Text(differs.to_string()))
                    .collect(),
            ))
        },
    },
    Verb {
        name: "send",
        takes: &[("words", Takes::Text)],
        gives: Gives::Nothing,
        refuses: &[Refuses::TooMany, Refuses::NotConnected],
        says: "Sends words to everyone there: from the host to all who joined, from one who joined to the host.",
        example: "if hosts() || joined() {\n    send(\"ready\");\n}",
        does: |world, call| {
            let words = call.text(0)?;

            if words.len() > MOST_WORDS {
                return Err(Refusal::TooMany {
                    what: "bytes in what is sent",
                    most: MOST_WORDS,
                });
            }

            net_of(world)?.says(words);

            Ok(Said::Nothing)
        },
    },
    Verb {
        name: "heard",
        takes: &[],
        gives: HEARD,
        refuses: &[],
        says: "The words heard this frame, each with who said them: the number of one who joined, or () from the host.",
        example: "for word in heard() {\n    print(word.says);\n}",
        does: |world, _| {
            let heard = world.get_resource::<Net>().map_or_else(Vec::new, |net| {
                net.heard()
                    .iter()
                    .map(|heard| {
                        Said::Table(BTreeMap::from([
                            (
                                "from".to_owned(),
                                heard.from.map_or(Said::Nothing, |from| {
                                    Said::Count(i64::try_from(from.number()).unwrap_or(i64::MAX))
                                }),
                            ),
                            ("says".to_owned(), Said::Text(heard.says.clone())),
                        ]))
                    })
                    .collect()
            });

            Ok(Said::List(heard))
        },
    },
];

#[cfg(test)]
mod tests;
