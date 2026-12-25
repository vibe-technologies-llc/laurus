use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
    net::{Ipv4Addr, SocketAddr},
    sync::Arc,
    time::{Duration, Instant},
};

use bevy_ecs::{resource::Resource, world::World};
use laurus_input::Player;
use laurus_net::{
    Asked, Channel, Code, Conditions, Endpoint, Event, Key, Meeting, Path as Way, PeerId,
    PublicKey, Told as ToldByRendezvous, Traffic, Why,
};
use laurus_script::{Call, Gives, Refusal, Refuses, Said, Takes, Verb};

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
        line::Line,
        rolls::ToldRolls,
        telling::Teller,
        with_others::{Ended, WithOthers},
    },
    players::player_in,
    record::Record,
    regions::AlsoLooked,
    sketches::the_engine_watches,
    talkover::Talkover,
    voices::AlsoHeardIn,
};

mod alone;
pub(crate) mod cut_to;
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
mod line;
pub(crate) mod meets;
pub(crate) mod moves;
mod queued;
mod recorded;
pub(crate) mod riding;
pub(crate) mod righting;
pub(crate) mod rolls;
pub(crate) mod stood;
pub(crate) mod talk;
mod telling;
pub(crate) mod tides;
pub(crate) mod timeline;
pub(crate) mod trodden;
pub(crate) mod unconfirmed;
pub(crate) mod voiced;
pub(crate) mod with_others;

pub fn joins_on_this_machine(host: &mut World, joiner: &mut World, over: Conditions) -> Result<()> {
    if !host.contains_resource::<Net>() {
        host.insert_resource(Net::on_this_machine()?);
    }

    let joins = Net::that_joins(host.resource::<Net>())?.over(over);

    joiner.insert_resource(joins);

    Ok(())
}

pub(crate) use joining::{asked_of_a_frame, asked_of_a_step, what_is_told_is_shown};
pub(crate) use meets::Meets;
pub use meets::Reaches;
pub use telling::Shared;
pub use with_others::{Opens, Whom};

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
const CUTS: u8 = 17;
const TALK: u8 = 18;
const WHO_PLAYS: u8 = 19;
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
    pub player: Option<Player>,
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
    Alone,
}

#[derive(Clone, Copy, Debug, Default, Resource)]
struct WasToldByAHost;

#[derive(Clone, Copy)]
struct Lobby {
    peer: PeerId,
    at: SocketAddr,
    asks: Asked,
}

type SaysCode = Arc<dyn Fn(Code) + Send + Sync>;

#[derive(Resource)]
pub struct Net {
    line: Line,
    role: Role,
    conditions: Option<(Conditions, u64)>,
    side: Side,
    left_behind: Vec<PeerId>,
    lobby: Option<Lobby>,
    code: Option<Code>,
    says_code: Option<SaysCode>,
    heard: Vec<Heard>,
    going: Vec<(Option<PeerId>, String)>,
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
            line: Line::over(endpoint, now),
            role,
            conditions: None,
            side,
            left_behind: Vec::new(),
            lobby,
            code: None,
            says_code: None,
            heard: Vec::new(),
            going: Vec::new(),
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

    pub fn goes_dead(&mut self, lasts: Duration) {
        if !lasts.is_zero() {
            tracing::warn!(?lasts, "the line is cut on purpose");
        }

        self.line.goes_dead(lasts);
    }

    pub(crate) fn goes_over_by(&mut self, conditions: Conditions, seed: u64) {
        if conditions != Conditions::NONE {
            tracing::warn!(%conditions, "the network is made worse on purpose");
        }

        self.conditions = Some((conditions, seed));
        self.line.worsens(conditions, seed);
    }

    pub fn says_its_code(mut self, says: impl Fn(Code) + Send + Sync + 'static) -> Self {
        self.says_code = Some(Arc::new(says));

        self
    }

    pub const fn code(&self) -> Option<Code> {
        self.code
    }

    pub fn address(&self) -> Result<SocketAddr> {
        self.line.address().map_err(network)
    }

    pub fn key(&self) -> PublicKey {
        self.line.key().public()
    }

    pub fn traffic(&self) -> Traffic {
        self.line.traffic()
    }

    pub fn leaves(&mut self) {
        for peer in self.peers() {
            self.line.leave(peer);
        }
    }

    pub(crate) fn line(&self) -> Line {
        self.line.clone()
    }

    pub(crate) fn goes_elsewhere(&self) -> Result<Option<Self>> {
        match &self.side {
            Side::Alone => Ok(None),

            Side::Hosts { peers, .. } => Ok(Some(Self {
                line: self.line.clone(),
                role: self.role,
                conditions: self.conditions,
                side: Side::hosting(),
                left_behind: peers.keys().copied().collect(),
                lobby: self.lobby,
                code: self.code,
                says_code: self.says_code.clone(),
                heard: Vec::new(),
                going: Vec::new(),
                last_told: None,
                unlike: None,
                is_measured_beside: self.is_measured_beside,
            })),

            Side::Joins(_) | Side::Seeking => {
                let mut again = Self::of(self.role, self.line.key())?;

                if let Some((conditions, seed)) = self.conditions {
                    again.goes_over_by(conditions, seed);
                }

                Ok(Some(again))
            }
        }
    }

    pub(crate) fn lets_go_of_who_was_left_behind(&mut self) {
        for peer in std::mem::take(&mut self.left_behind) {
            self.line.leave(peer);
        }
    }

    pub(crate) const fn is_alone(&self) -> bool {
        matches!(self.side, Side::Alone)
    }

    pub(crate) const fn waits_for_its_code(&self) -> bool {
        self.lobby.is_some() && self.code.is_none()
    }

    pub const fn hosts(&self) -> bool {
        matches!(self.side, Side::Hosts { .. })
    }

    pub const fn is_joined(&self) -> bool {
        matches!(&self.side, Side::Joins(joined) if joined.is_greeted)
    }

    pub const fn is_unlike(&self) -> Option<&Unlike> {
        self.unlike.as_ref()
    }

    pub fn differs(&self) -> BTreeSet<Differs> {
        match &self.side {
            Side::Hosts { peers, .. } => peers
                .values()
                .flat_map(|peer| peer.files.differs.iter().cloned())
                .collect(),
            Side::Joins(joined) => joined.files.differs.clone(),
            Side::Seeking | Side::Alone => BTreeSet::new(),
        }
    }

    pub fn plays_as(&self) -> Option<Player> {
        match &self.side {
            Side::Hosts { .. } => Some(Player::FIRST),
            Side::Joins(joined) => joined.plays,
            Side::Seeking | Side::Alone => None,
        }
    }

    pub fn player_of(&self, peer: PeerId) -> Option<Player> {
        match &self.side {
            Side::Hosts { peers, .. } => peers.get(&peer).and_then(|peer| peer.plays),
            Side::Joins(_) | Side::Seeking | Side::Alone => None,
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
            Side::Seeking | Side::Alone => Vec::new(),
        }
    }

    pub fn is_told_the_world(&self) -> bool {
        matches!(&self.side, Side::Joins(joined) if joined.is_greeted
            && joined.follower.as_ref().is_some_and(Follower::has_heard_it_all))
    }

    pub fn measured(&self) -> Vec<Measured> {
        self.peers()
            .into_iter()
            .filter_map(|peer| {
                Some(Measured {
                    player: self.player_of(peer),
                    there_and_back: self.line.there_and_back(peer)?,
                    lost: self.line.lost_on_the_way_here(peer)?,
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

    pub fn heard(&self) -> &[Heard] {
        &self.heard
    }

    pub fn says(&mut self, words: &str) {
        self.going.push((None, words.to_owned()));
    }

    pub fn says_to(&mut self, player: Player, words: &str) -> bool {
        let to = self
            .peers()
            .into_iter()
            .find(|peer| self.plays_there(*peer) == Some(player));

        if to.is_some() {
            self.going.push((to, words.to_owned()));
        }

        to.is_some()
    }

    fn plays_there(&self, peer: PeerId) -> Option<Player> {
        match &self.side {
            Side::Joins(joined) => (joined.server == peer).then_some(Player::FIRST),
            Side::Hosts { .. } | Side::Seeking | Side::Alone => self.player_of(peer),
        }
    }
}

pub fn holds_what_was_told(world: &World) -> bool {
    world.contains_resource::<WasToldByAHost>()
        || world
            .get_resource::<Net>()
            .is_some_and(Net::is_told_the_world)
}

pub fn goes_on_alone(world: &mut World) -> bool {
    let Some(mut net) = world.remove_resource::<Net>() else {
        return false;
    };

    let was_on = !net.is_alone();

    match net.side {
        Side::Hosts { .. } => {
            let controls = &mut world.resource_mut::<Bound>().0;

            for player in controls.who_plays_from_afar() {
                controls.send_away(player);
            }

            net.leaves();
            world.insert_resource(AlsoLooked::default());
            world.resource_mut::<Talkover>().is_alone();
            WithOthers::has_ended(world, Ended::Left);
        }

        Side::Joins(_) | Side::Seeking => {
            net.leaves();
            net.is_let_go(world, Ended::Left);
        }

        Side::Alone => {}
    }

    world.remove_resource::<ToldRolls>();
    world.remove_resource::<AlsoHeardIn>();

    was_on
}

pub fn hears(world: &mut World, passed: Duration) {
    let Some(mut net) = world.remove_resource::<Net>() else {
        return;
    };

    net.lets_go_of_who_was_left_behind();
    net.line.passes(passed);
    world.resource_mut::<Talkover>().passes(passed);
    net.heard.clear();
    net.seats_kept(world);

    let mut events = net.line.takes_what_was_awaited();

    events.extend(net.line.turns());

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

    let passed = net.line.passed();
    let is_due = net
        .last_told
        .is_none_or(|last| passed.saturating_sub(last) >= TELLS_EVERY);

    net.tells_what_files_hold(world);

    if is_due && net.hosts() {
        net.last_told = Some(passed);
        net.tells_what_is_recorded(world);
        net.tells_the_world(world);
    }

    let going = std::mem::take(&mut net.going);

    for (to, words) in going {
        let all = net.peers();

        for peer in all
            .into_iter()
            .filter(|peer| to.is_none_or(|to| to == *peer))
        {
            net.sends(peer, Channel::Reliable, WORDS, words.as_bytes());
        }
    }

    net.tells_in_what_languages_it_is_heard(world);
    net.tells_who_plays();
    net.says_what_was_said(world);
    net.tells_the_steps_taken();

    for event in net.line.turns() {
        net.line.awaits(event);
    }

    if !net.peers().is_empty() && !net.is_measured_beside {
        the_engine_watches(world, WATCHED_AS, || net.says_how_the_network_is());
    }

    world.insert_resource(net);
}

impl Net {
    fn sends(&mut self, peer: PeerId, channel: Channel, kind: u8, bytes: &[u8]) -> bool {
        self.line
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
            if let Some(ended) = self.rendezvous_heard_of(event) {
                self.is_let_go(world, ended);
            }

            return;
        }

        match event {
            Event::Met { peer, key, .. } => self.is_met((peer, key), world),

            Event::Left { peer, why } => {
                tracing::info!(?peer, ?why, "left");
                self.is_left(peer, why, world);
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
                        _ if kind == TALK => self.hears_talk(peer, rest, world),
                        _ if kind == WHO_PLAYS => self.hears_who_plays(rest),

                        _ if kind == VOICED => {
                            self.hears_in_what_languages_it_is_heard(peer, rest);
                        }

                        Side::Hosts { .. } => self.host_heard(peer, kind, rest, world),

                        Side::Joins(_) | Side::Seeking | Side::Alone => {
                            self.joiner_heard((channel, kind), rest, world)
                        }
                    }
                }
            }
        }
    }

    fn is_met(&mut self, (peer, key): (PeerId, PublicKey), world: &World) {
        let at = self.line.passed();
        let greeting = Greeting::of_the_game_in(world).written();

        match &mut self.side {
            Side::Hosts { peers, .. } => {
                peers.insert(peer, Peer::met(at, key));
            }

            Side::Joins(joined) if joined.server == peer => joined.is_met = true,

            Side::Joins(_) | Side::Seeking | Side::Alone => {
                self.line.leave(peer);

                return;
            }
        }

        self.sends(peer, Channel::Reliable, GREETING, &greeting);
    }

    fn is_left(&mut self, peer: PeerId, why: Why, world: &mut World) {
        match &mut self.side {
            Side::Hosts { peers, .. } => {
                let controls = &mut world.resource_mut::<Bound>().0;

                if let Some(player) = peers.remove(&peer).and_then(|peer| peer.plays) {
                    if controls.plays_from_afar(player) {
                        controls.send_away(player);
                    }

                    world.resource_mut::<Talkover>().has_left(player);
                }
            }

            Side::Joins(joined) if joined.server == peer => {
                let ended = Ended::by(why, joined.is_greeted);

                self.is_let_go(world, ended);
            }

            Side::Joins(_) | Side::Seeking | Side::Alone => {}
        }
    }

    fn is_let_go(&mut self, world: &mut World, ended: Ended) {
        if self.is_told_the_world() {
            world.insert_resource(WasToldByAHost);
        }

        let side = std::mem::replace(&mut self.side, Side::Alone);

        WithOthers::has_ended(world, ended);
        world.resource_mut::<Record>().is_ones_own_again();
        world.resource_mut::<Led>().own = None;
        world.resource_mut::<Talkover>().is_alone();
        Led::is_let_go(world);

        if let Side::Joins(joined) = side
            && let Some(follower) = joined.follower
        {
            follower.lets_go(world);
        }
    }

    fn is_greeted(&mut self, peer: PeerId, greeting: &[u8], world: &mut World) {
        let unlike = Greeting::of_the_game_in(world).unlike(greeting);

        if let Some(unlike) = &unlike {
            tracing::warn!(?peer, %unlike, "one who was met plays another game and is not played with");
            WithOthers::differ_in(world, unlike);
            self.unlike = Some(unlike.clone());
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
                if let Some(unlike) = unlike {
                    self.line.leave(peer);
                    self.is_let_go(world, unlike.into());
                } else if !joined.is_greeted {
                    joined.is_greeted = true;
                    joined.follower = Some(Follower::of(world));
                    world.resource_mut::<Record>().is_the_hosts();
                }
            }

            Side::Joins(_) | Side::Seeking | Side::Alone => {}
        }
    }

    fn compared_with(&mut self, with: PeerId) -> Option<&mut Compared> {
        match &mut self.side {
            Side::Hosts { peers, .. } => peers.get_mut(&with).map(|peer| &mut peer.files),
            Side::Joins(joined) => (joined.server == with).then_some(&mut joined.files),
            Side::Seeking | Side::Alone => None,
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
            let player = from.map_or(Some(Player::FIRST), |from| self.player_of(from));

            self.heard.push(Heard {
                from,
                player,
                says: says.to_owned(),
            });
        }
    }
}

impl Net {
    fn rendezvous_heard_of(&mut self, event: Event) -> Option<Ended> {
        let Lobby { peer, at, asks } = self.lobby?;
        let seeks = matches!(self.side, Side::Seeking);

        match event {
            Event::Met { .. } => {
                self.line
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

                    return seeks.then_some(Ended::NoSuchCode);
                }

                Some(meet @ ToldByRendezvous::Meet { calls, .. }) => {
                    if calls == seeks
                        && let Some(meeting) = meet.meeting(at)
                    {
                        return self.met_through_rendezvous(&meeting);
                    }
                }

                None => tracing::warn!("the rendezvous told what could not be read"),
            },

            Event::Heard { .. } => {}

            Event::Left { why, .. } => {
                tracing::warn!(?why, "the rendezvous let go");
                self.lobby = None;
                self.code = None;

                return seeks.then_some(Ended::RendezvousSilent);
            }
        }

        None
    }

    fn met_through_rendezvous(&mut self, meeting: &Meeting) -> Option<Ended> {
        match self.line.meets(meeting) {
            Ok(Some(server)) => {
                self.side = Side::joining(server);

                None
            }

            Ok(None) => None,

            Err(error) => {
                tracing::warn!(
                    error = &error as &dyn std::error::Error,
                    "the one the rendezvous named could not be called"
                );

                matches!(self.side, Side::Seeking).then_some(Ended::NoAnswer)
            }
        }
    }

    pub const fn joins(&self) -> bool {
        matches!(self.side, Side::Joins(_) | Side::Seeking)
    }
}

fn net_of<'a>(world: &'a mut World) -> std::result::Result<bevy_ecs::world::Mut<'a, Net>, Refusal> {
    world.get_resource_mut::<Net>().ok_or(Refusal::NotConnected)
}

fn words_in<'a>(call: &'a Call<'_>) -> std::result::Result<&'a str, Refusal> {
    let words = call.text(0)?;

    if words.len() > MOST_WORDS {
        return Err(Refusal::TooMany {
            what: "bytes in what is sent",
            most: MOST_WORDS,
        });
    }

    Ok(words)
}

const HEARD: Gives = Gives::List(&Gives::Table(&[
    ("from", Gives::OrNothing(&Gives::Count)),
    ("player", Gives::OrNothing(&Gives::Count)),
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
            let words = words_in(call)?;

            net_of(world)?.says(words);

            Ok(Said::Nothing)
        },
    },
    Verb {
        name: "send",
        takes: &[("words", Takes::Text), ("player", Takes::Number)],
        gives: Gives::Flag,
        refuses: &[
            Refuses::TooMany,
            Refuses::NoSuchPlayer,
            Refuses::NotConnected,
        ],
        says: "Sends words to one player alone and says whether they are there to be told: from the host to one who joined, from one who joined to the host, who is player 1.",
        example: "if hosts() && !send(\"your turn\", 2) {\n    print(\"nobody plays as the second\");\n}",
        does: |world, call| {
            let words = words_in(call)?;
            let player = player_in(call, 1)?;

            Ok(Said::Flag(net_of(world)?.says_to(player, words)))
        },
    },
    Verb {
        name: "heard",
        takes: &[],
        gives: HEARD,
        refuses: &[],
        says: "The words heard this frame, each with who said them: the number of one who joined, or () from the host, and as which player they play, or () where they only watch.",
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
                            (
                                "player".to_owned(),
                                heard.player.map_or(Said::Nothing, |player| {
                                    Said::Count(player.number().into())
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
