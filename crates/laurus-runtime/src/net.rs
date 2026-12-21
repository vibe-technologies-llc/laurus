use std::{
    collections::{BTreeMap, BTreeSet},
    net::SocketAddr,
    time::{Duration, Instant},
};

use bevy_ecs::{resource::Resource, world::World};
use laurus_net::{Channel, Endpoint, Event, Key, LARGEST_MESSAGE, Path as Way, PeerId, PublicKey};
use laurus_scene::{Changes, Id, Registry, Scene};
use laurus_script::{Refusal, Said, Takes, Verb};
use toml::Table;

use crate::error::{Error, Result};

pub const PORT: u16 = 7337;
const TELLS_EVERY: Duration = Duration::from_millis(50);
const CHANGES: u8 = 1;
const WORDS: u8 = 2;
pub const MOST_WORDS: usize = 4096;
const MOST_HEARD: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Hosts {
        port: u16,
    },
    Joins {
        at: SocketAddr,
        expects: Option<PublicKey>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Heard {
    pub from: Option<PeerId>,
    pub says: String,
}

enum Side {
    Hosts {
        told: BTreeMap<PeerId, Scene>,
    },
    Joins {
        server: PeerId,
        seen: Scene,
        is_met: bool,
    },
}

#[derive(Resource)]
pub struct Net {
    endpoint: Endpoint,
    side: Side,
    heard: Vec<Heard>,
    coming: Vec<Event>,
    going: Vec<String>,
    last_told: Option<Instant>,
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

fn message(kind: u8, text: &str) -> Vec<u8> {
    [&[kind][..], text.as_bytes()].concat()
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

impl Net {
    pub fn of(role: Role, key: Key) -> Result<Self> {
        let bound_at: SocketAddr = match role {
            Role::Hosts { port } => SocketAddr::from(([0, 0, 0, 0], port)),
            Role::Joins {
                at: SocketAddr::V4(_),
                ..
            } => SocketAddr::from(([0, 0, 0, 0], 0)),
            Role::Joins { .. } => SocketAddr::from(([0_u16; 8], 0)),
        };
        let mut endpoint =
            Endpoint::bind(bound_at, key).map_err(|source| Error::Network { source })?;

        let side = match role {
            Role::Hosts { .. } => Side::Hosts {
                told: BTreeMap::new(),
            },

            Role::Joins { at, expects } => {
                endpoint.takes_callers(false);

                Side::Joins {
                    server: endpoint
                        .calls(Way::Direct(at), expects, Instant::now())
                        .map_err(|source| Error::Network { source })?,
                    seen: Scene::default(),
                    is_met: false,
                }
            }
        };

        Ok(Self {
            endpoint,
            side,
            heard: Vec::new(),
            coming: Vec::new(),
            going: Vec::new(),
            last_told: None,
        })
    }

    pub fn address(&self) -> Result<SocketAddr> {
        self.endpoint
            .address()
            .map_err(|source| Error::Network { source })
    }

    pub const fn hosts(&self) -> bool {
        matches!(self.side, Side::Hosts { .. })
    }

    pub const fn is_joined(&self) -> bool {
        matches!(self.side, Side::Joins { is_met: true, .. })
    }

    pub fn peers(&self) -> Vec<PeerId> {
        match &self.side {
            Side::Hosts { told } => told.keys().copied().collect(),
            Side::Joins { server, is_met, .. } => is_met.then_some(*server).into_iter().collect(),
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

            if let Side::Hosts { told } = &net.side {
                for (peer, before) in told {
                    sent.push((*peer, told_in_pieces(before, &scene, &registry)));
                }
            }

            (scene, sent)
        });
        let (scene, sent) = scene;
        let Net { endpoint, side, .. } = &mut net;

        if let Side::Hosts { told } = side {
            for (peer, pieces) in sent {
                let Some(before) = told.get_mut(&peer) else {
                    continue;
                };

                for piece in pieces {
                    if let Err(error) =
                        endpoint.send(peer, Channel::Reliable, &message(CHANGES, &piece.text))
                    {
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
                .send(peer, Channel::Reliable, &message(WORDS, &words))
                .ok();
        }
    }

    let coming = turned(&mut net.endpoint, now);

    net.coming.extend(coming);
    world.insert_resource(net);
}

impl Net {
    fn heard_of(&mut self, event: Event, world: &mut World) {
        match (&mut self.side, event) {
            (Side::Hosts { told }, Event::Met { peer, .. }) => {
                told.insert(peer, Scene::default());
            }

            (Side::Joins { server, is_met, .. }, Event::Met { peer, .. }) if peer == *server => {
                *is_met = true;
            }

            (side, Event::Left { peer, why }) => {
                tracing::info!(?peer, ?why, "left");

                match side {
                    Side::Hosts { told } => {
                        told.remove(&peer);
                    }

                    Side::Joins { is_met, .. } => *is_met = false,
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

                    (WORDS, side) if rest.len() <= MOST_WORDS && self.heard.len() < MOST_HEARD => {
                        if let Ok(says) = String::from_utf8(rest.to_vec()) {
                            let from = match side {
                                Side::Hosts { .. } => Some(peer),
                                Side::Joins { .. } => None,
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

fn net_of<'a>(world: &'a mut World) -> std::result::Result<bevy_ecs::world::Mut<'a, Net>, Refusal> {
    world.get_resource_mut::<Net>().ok_or(Refusal::NotConnected)
}

pub const VERBS: &[Verb] = &[
    Verb {
        name: "hosts",
        takes: &[],
        does: |world, _| {
            Ok(Said::Flag(
                world.get_resource::<Net>().is_some_and(Net::hosts),
            ))
        },
    },
    Verb {
        name: "joined",
        takes: &[],
        does: |world, _| {
            Ok(Said::Flag(
                world.get_resource::<Net>().is_some_and(Net::is_joined),
            ))
        },
    },
    Verb {
        name: "send",
        takes: &[("words", Takes::Text)],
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
