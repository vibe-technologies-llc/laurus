use std::{
    collections::{BTreeMap, BTreeSet},
    net::SocketAddr,
    time::{Duration, Instant},
};

use bevy_ecs::{resource::Resource, world::World};
use laurus_input::{Controls, FromAfar, Input, Player, Word};
use laurus_net::{
    Asked, Channel, Code, Endpoint, Event, Key, LARGEST_MESSAGE, Meeting, Path as Way, PeerId,
    PublicKey, Told as ToldByRendezvous,
};
use laurus_scene::{Changes, Id, Registry, Scene};
use laurus_script::{Gives, Refusal, Refuses, Said, Takes, Verb};
use toml::Table;

use crate::{
    error::{Error, Result},
    game::Bound,
    net::input::{Holds, seat_read, seat_written},
    person::ON_FOOT,
    verbs::SCRIPTED,
};

pub(crate) mod input;

pub const PORT: u16 = 7337;
const TELLS_EVERY: Duration = Duration::from_millis(50);
const HOLDS_TOLD_EVERY: Duration = Duration::from_millis(4);
const CHANGES: u8 = 1;
const WORDS: u8 = 2;
const HOLDS: u8 = 3;
const SEAT: u8 = 4;
pub const MOST_WORDS: usize = 4096;
const MOST_HEARD: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Hosts {
        port: u16,
    },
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Heard {
    pub from: Option<PeerId>,
    pub says: String,
}

struct Peer {
    told: Scene,
    plays: Option<Player>,
    holds: Holds,
}

enum Side {
    Hosts {
        peers: BTreeMap<PeerId, Peer>,
    },
    Joins {
        server: PeerId,
        seen: Scene,
        is_met: bool,
        plays: Option<Player>,
        presses: BTreeMap<Word, u8>,
        holds: Holds,
        has_said_what_is_left_out: bool,
    },
    Seeking,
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
    last_told: Option<Instant>,
    holds_told_last: Option<Instant>,
}

#[derive(Debug)]
pub(crate) enum Unread {
    Text,
    Table,
    Changes,
}

fn said(bytes: &[u8]) -> Option<(u8, &[u8])> {
    bytes.split_first().map(|(kind, rest)| (*kind, rest))
}

fn message(kind: u8, bytes: &[u8]) -> Vec<u8> {
    [&[kind][..], bytes].concat()
}

fn presses_anew(before: &Holds, now: &Holds) -> bool {
    now.iter()
        .any(|(action, from)| before.get(action).map_or(0, |before| before.presses) != from.presses)
}

fn changed_between(before: &Scene, after: &Scene) -> BTreeSet<Id> {
    before
        .entities
        .keys()
        .chain(after.entities.keys())
        .filter(|id| before.entities.get(*id) != after.entities.get(*id))
        .cloned()
        .collect()
}

fn partly(before: &Scene, after: &Scene, ids: &[Id]) -> Scene {
    let mut partly = before.clone();

    partly.whole.clone_from(&after.whole);

    for id in ids {
        match after.entities.get(id) {
            Some(written) => {
                partly.entities.insert(id.clone(), written.clone());
            }

            None => {
                partly.entities.remove(id);
            }
        }
    }

    partly
}

pub(crate) struct Told {
    pub(crate) text: String,
    of: Vec<Id>,
}

pub(crate) fn told_in_pieces(before: &Scene, after: &Scene, registry: &Registry) -> Vec<Told> {
    let changed: Vec<Id> = changed_between(before, after).into_iter().collect();
    let mut pieces = Vec::new();
    let mut waiting = vec![changed.as_slice()];
    let mut was = before.clone();

    if changed.is_empty() && before.whole == after.whole {
        return pieces;
    }

    while let Some(ids) = waiting.pop() {
        let next = partly(&was, after, ids);
        let text = Changes::between(&was, &next).written(registry).to_string();

        if text.len() < LARGEST_MESSAGE {
            pieces.push(Told {
                text,
                of: ids.to_vec(),
            });
            was = next;
        } else if ids.len() > 1 {
            let (first, second) = ids.split_at(ids.len() / 2);

            waiting.push(second);
            waiting.push(first);
        } else {
            tracing::warn!(entity = ?ids.first(), "an entity is larger than a message and is not told");
        }
    }

    pieces
}

pub(crate) fn followed(
    seen: &Scene,
    text: &[u8],
    world: &mut World,
) -> std::result::Result<Scene, Unread> {
    let text = std::str::from_utf8(text).map_err(|_| Unread::Text)?;
    let table: Table = text.parse().map_err(|_| Unread::Table)?;

    world.resource_scope(|world, registry: bevy_ecs::world::Mut<'_, Registry>| {
        let next = Changes::read(table, &registry)
            .and_then(|changes| changes.made_to(seen.clone()))
            .map_err(|_| Unread::Changes)?;
        let changed = changed_between(seen, &next);

        next.followed_by(world, &registry, &changed)
            .map_err(|_| Unread::Changes)?;

        if next.whole != seen.whole {
            next.whole_followed_by(world, &registry)
                .map_err(|_| Unread::Changes)?;
        }

        Ok(next)
    })
}

fn unspecified_toward(address: SocketAddr, port: u16) -> SocketAddr {
    match address {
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
        }
    }

    fn joining(server: PeerId) -> Self {
        Self::Joins {
            server,
            seen: Scene::default(),
            is_met: false,
            plays: None,
            presses: BTreeMap::new(),
            holds: Holds::new(),
            has_said_what_is_left_out: false,
        }
    }
}

impl Net {
    pub fn of(role: Role, key: Key) -> Result<Self> {
        let bound_at = match role {
            Role::Hosts { port } => SocketAddr::from(([0, 0, 0, 0], port)),
            Role::HostsByCode { port, rendezvous } => unspecified_toward(rendezvous, port),
            Role::Joins { at, .. } => unspecified_toward(at, 0),
            Role::JoinsByCode { rendezvous, .. } => unspecified_toward(rendezvous, 0),
        };
        let mut endpoint = Endpoint::bind(bound_at, key).map_err(network)?;
        let now = Instant::now();

        let (side, lobby) = match role {
            Role::Hosts { .. } => (Side::hosting(), None),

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
            last_told: None,
            holds_told_last: None,
        })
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

    pub const fn hosts(&self) -> bool {
        matches!(self.side, Side::Hosts { .. })
    }

    pub const fn is_joined(&self) -> bool {
        matches!(self.side, Side::Joins { is_met: true, .. })
    }

    pub fn plays_as(&self) -> Option<Player> {
        match &self.side {
            Side::Hosts { .. } => Some(Player::FIRST),
            Side::Joins { plays, .. } => *plays,
            Side::Seeking => None,
        }
    }

    pub fn player_of(&self, peer: PeerId) -> Option<Player> {
        match &self.side {
            Side::Hosts { peers } => peers.get(&peer).and_then(|peer| peer.plays),
            Side::Joins { .. } | Side::Seeking => None,
        }
    }

    pub fn peers(&self) -> Vec<PeerId> {
        match &self.side {
            Side::Hosts { peers } => peers.keys().copied().collect(),
            Side::Joins { server, is_met, .. } => is_met.then_some(*server).into_iter().collect(),
            Side::Seeking => Vec::new(),
        }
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

pub fn hears(world: &mut World) {
    let Some(mut net) = world.remove_resource::<Net>() else {
        return;
    };

    net.heard.clear();
    net.seats_kept(world);

    let mut events = std::mem::take(&mut net.coming);

    events.extend(turned(&mut net.endpoint, Instant::now()));

    for event in events {
        net.heard_of(event, world);
    }

    world.insert_resource(net);
}

pub fn tells(world: &mut World) {
    let Some(mut net) = world.remove_resource::<Net>() else {
        return;
    };
    let now = Instant::now();

    let is_due = net
        .last_told
        .is_none_or(|last| now.duration_since(last) >= TELLS_EVERY);

    if is_due && net.hosts() {
        net.last_told = Some(now);

        let scene = world.resource_scope(|world, registry: bevy_ecs::world::Mut<'_, Registry>| {
            let scene = Scene::of(world, &registry);
            let mut sent = Vec::new();

            if let Side::Hosts { peers } = &net.side {
                for (id, peer) in peers {
                    sent.push((*id, told_in_pieces(&peer.told, &scene, &registry)));
                }
            }

            (scene, sent)
        });
        let (scene, sent) = scene;
        let Net { endpoint, side, .. } = &mut net;

        if let Side::Hosts { peers } = side {
            for (peer, pieces) in sent {
                let Some(before) = peers.get_mut(&peer).map(|peer| &mut peer.told) else {
                    continue;
                };

                for piece in pieces {
                    if let Err(error) = endpoint.send(
                        peer,
                        Channel::Reliable,
                        &message(CHANGES, piece.text.as_bytes()),
                    ) {
                        tracing::debug!(
                            error = &error as &dyn std::error::Error,
                            "what changed waits to be told"
                        );
                        break;
                    }

                    *before = partly(before, &scene, &piece.of);
                }
            }
        }
    }

    let going = std::mem::take(&mut net.going);

    for words in going {
        for peer in net.peers() {
            net.endpoint
                .send(peer, Channel::Reliable, &message(WORDS, words.as_bytes()))
                .ok();
        }
    }

    net.tells_what_is_held(now);

    let coming = turned(&mut net.endpoint, now);

    net.coming.extend(coming);
    world.insert_resource(net);
}

impl Net {
    fn heard_of(&mut self, event: Event, world: &mut World) {
        let from = match &event {
            Event::Met { peer, .. } | Event::Heard { peer, .. } | Event::Left { peer, .. } => *peer,
        };

        if self.lobby.as_ref().is_some_and(|lobby| lobby.peer == from) {
            self.rendezvous_heard_of(event);

            return;
        }

        match (&mut self.side, event) {
            (Side::Hosts { peers }, Event::Met { peer, .. }) => {
                let plays = world.resource_mut::<Bound>().0.seat_one_from_afar();

                said_who_plays(peer, plays);
                self.endpoint
                    .send(
                        peer,
                        Channel::Reliable,
                        &message(SEAT, &seat_written(plays)),
                    )
                    .ok();
                peers.insert(
                    peer,
                    Peer {
                        told: Scene::default(),
                        plays,
                        holds: Holds::new(),
                    },
                );
            }

            (Side::Joins { server, is_met, .. }, Event::Met { peer, .. }) if peer == *server => {
                *is_met = true;
            }

            (side, Event::Left { peer, why }) => {
                tracing::info!(?peer, ?why, "left");

                match side {
                    Side::Hosts { peers } => {
                        let controls = &mut world.resource_mut::<Bound>().0;

                        if let Some(player) = peers.remove(&peer).and_then(|peer| peer.plays)
                            && controls.plays_from_afar(player)
                        {
                            controls.send_away(player);
                        }
                    }

                    Side::Joins { is_met, plays, .. } => {
                        *is_met = false;
                        *plays = None;
                    }

                    Side::Seeking => {}
                }
            }

            (side, Event::Heard { peer, bytes, .. }) => {
                let Some((kind, rest)) = said(&bytes) else {
                    return;
                };

                match (kind, side) {
                    (CHANGES, Side::Joins { server, seen, .. }) if peer == *server => {
                        match followed(seen, rest, world) {
                            Ok(next) => *seen = next,

                            Err(unread) => {
                                tracing::warn!(?unread, "what the server told was not followed")
                            }
                        }
                    }

                    (HOLDS, Side::Hosts { peers }) => match input::read(rest) {
                        Ok(holds) => {
                            if let Some(known) = peers.get_mut(&peer) {
                                let controls = &mut world.resource_mut::<Bound>().0;

                                if known.plays.is_none() && presses_anew(&known.holds, &holds) {
                                    known.plays = controls.seat_one_from_afar();

                                    if known.plays.is_some() {
                                        said_who_plays(peer, known.plays);
                                        self.endpoint
                                            .send(
                                                peer,
                                                Channel::Reliable,
                                                &message(SEAT, &seat_written(known.plays)),
                                            )
                                            .ok();
                                    }
                                }

                                if let Some(player) = known.plays {
                                    controls.hear_from_afar(player, holds.clone());
                                }

                                known.holds = holds;
                            }
                        }

                        Err(garbled) => {
                            tracing::warn!(
                                ?peer,
                                ?garbled,
                                "what one who joined holds was not read"
                            );
                        }
                    },

                    (SEAT, Side::Joins { server, plays, .. }) if peer == *server => {
                        match seat_read(rest) {
                            Ok(seat) => {
                                *plays = seat;

                                match seat {
                                    Some(player) => tracing::info!(
                                        player = player.number(),
                                        "the host plays what is held here as this player"
                                    ),
                                    None => tracing::info!(
                                        "the host has no room for another player; what is held here plays nothing"
                                    ),
                                }
                            }

                            Err(garbled) => {
                                tracing::warn!(?garbled, "the seat the host told was not read");
                            }
                        }
                    }

                    (WORDS, side) if rest.len() <= MOST_WORDS && self.heard.len() < MOST_HEARD => {
                        if let Ok(says) = String::from_utf8(rest.to_vec()) {
                            let from = match side {
                                Side::Hosts { .. } => Some(peer),
                                Side::Joins { .. } | Side::Seeking => None,
                            };

                            self.heard.push(Heard { from, says });
                        }
                    }

                    _ => {}
                }
            }

            (_, Event::Met { peer, .. }) => self.endpoint.leave(peer, Instant::now()),
        }
    }
}

fn said_who_plays(peer: PeerId, plays: Option<Player>) {
    match plays {
        Some(player) => tracing::info!(?peer, player = player.number(), "joined and plays"),
        None => tracing::info!(
            ?peer,
            "joined past the most players the game asks for, and plays nothing until there is room and they press"
        ),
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
        match self.endpoint.meets(meeting, Instant::now()) {
            Ok(Some(server)) => self.side = Side::joining(server),
            Ok(None) => {}

            Err(error) => tracing::warn!(
                error = &error as &dyn std::error::Error,
                "the one the rendezvous named could not be called"
            ),
        }
    }

    pub const fn joins(&self) -> bool {
        matches!(self.side, Side::Joins { .. } | Side::Seeking)
    }

    fn seats_kept(&mut self, world: &mut World) {
        let Side::Hosts { peers } = &mut self.side else {
            return;
        };
        let controls = &mut world.resource_mut::<Bound>().0;

        for (id, peer) in peers.iter_mut() {
            if let Some(player) = peer.plays
                && !controls.plays_from_afar(player)
            {
                peer.plays = None;
                tracing::info!(
                    peer = ?id,
                    player = player.number(),
                    "one who joined was let go by the game and plays nothing until they press"
                );
                self.endpoint
                    .send(*id, Channel::Reliable, &message(SEAT, &seat_written(None)))
                    .ok();
            }
        }

        let held: BTreeSet<Player> = peers.values().filter_map(|peer| peer.plays).collect();

        for stray in controls.who_plays_from_afar() {
            if !held.contains(&stray) {
                controls.send_away(stray);
            }
        }
    }

    fn holds_what_was_asked(&mut self, asked: &[Word], input: &Input) {
        let Side::Joins { presses, holds, .. } = &mut self.side else {
            return;
        };

        presses.retain(|action, _| asked.contains(action));
        *holds = asked
            .iter()
            .map(|action| {
                let now = input.now(action);
                let count = presses.entry(action.clone()).or_default();

                *count = count.wrapping_add(u8::from(now.pressed));

                (
                    action.clone(),
                    FromAfar {
                        held: now.held,
                        presses: *count,
                        by: now.by,
                    },
                )
            })
            .collect();
    }

    fn tells_what_is_held(&mut self, now: Instant) {
        let Side::Joins {
            server,
            is_met: true,
            holds,
            has_said_what_is_left_out,
            ..
        } = &mut self.side
        else {
            return;
        };

        if self
            .holds_told_last
            .is_some_and(|last| now.duration_since(last) < HOLDS_TOLD_EVERY)
        {
            return;
        }

        let written = input::written(holds);

        if written.left_out > 0 && !*has_said_what_is_left_out {
            *has_said_what_is_left_out = true;
            tracing::warn!(
                left_out = written.left_out,
                "some actions are not told to the host: their names are too long, or there are too many"
            );
        }

        self.holds_told_last = Some(now);
        self.endpoint
            .send(*server, Channel::Sequenced, &message(HOLDS, &written.bytes))
            .ok();
    }
}

fn actions_of(controls: &Controls, context: &str) -> Vec<Word> {
    controls
        .context(context)
        .into_iter()
        .flat_map(|context| context.actions())
        .map(|action| Word::from(action.to_owned()))
        .collect()
}

pub(crate) fn asked_here(
    world: &mut World,
    since: fn(&mut Controls) -> Input,
    tells_it: bool,
) -> Input {
    let input = since(&mut world.resource_mut::<Bound>().0);

    if !world.get_resource::<Net>().is_some_and(Net::joins) {
        return input;
    }

    let controls = &world.resource::<Bound>().0;
    let asked = actions_of(controls, SCRIPTED);
    let walked = if controls.is_in(ON_FOOT) {
        actions_of(controls, ON_FOOT)
    } else {
        Vec::new()
    };

    if tells_it {
        world
            .resource_mut::<Net>()
            .holds_what_was_asked(&asked, &input);
    }

    input.kept(|action| {
        !asked
            .iter()
            .chain(&walked)
            .any(|of_the_game| of_the_game == action)
    })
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
