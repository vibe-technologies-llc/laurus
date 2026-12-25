use std::{
    collections::BTreeMap,
    net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket},
};

use bevy_ecs::{resource::Resource, world::World};
use laurus_net::{Code, Why};
use laurus_script::{Call, Gives, Refusal, Said, Takes, Verb};

use crate::{
    course::{Wish, is_wished},
    net::{
        Net, PORT,
        greeting::{DiffersIn, Unlike},
    },
};

const NOWHERE_ANYONE_IS: (Ipv4Addr, u16) = (Ipv4Addr::new(192, 0, 2, 1), 9);
const MILLISECONDS: f64 = 1000.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Opens {
    AtAPort(u16),
    ByCode,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Whom {
    At(SocketAddr),
    ByCode(Code),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ended {
    NotToBeHad,
    NotAPort,
    NotAnAddress,
    PortTaken,
    NotOpened,
    NoRendezvous,
    RendezvousSilent,
    NoSuchCode,
    NoAnswer,
    NewerRelease,
    OlderRelease,
    AnotherGame,
    OtherMods,
    NoSuchScene,
    HostLeft,
    Lost,
    Left,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tries {
    ToHost,
    ToJoin,
}

#[derive(Clone, Debug, Default, Resource)]
pub struct WithOthers {
    is_to_be_had: bool,
    tries: Option<Tries>,
    ended: Option<Ended>,
    mods_that_differ: Vec<DiffersIn>,
}

impl Whom {
    pub fn read(text: &str) -> Option<Self> {
        let text = text.trim();
        let address = text
            .parse()
            .ok()
            .or_else(|| Some(SocketAddr::new(text.parse::<IpAddr>().ok()?, PORT)));

        match address {
            Some(at) => {
                let is_of_one = !at.ip().is_unspecified() && !at.ip().is_multicast();

                (is_of_one && at.port() != 0).then_some(Self::At(at))
            }

            None => Code::read(text).map(Self::ByCode),
        }
    }
}

impl From<Unlike> for Ended {
    fn from(unlike: Unlike) -> Self {
        match unlike {
            Unlike::Protocol { theirs, ours } if theirs > ours => Self::NewerRelease,
            Unlike::Protocol { .. } => Self::OlderRelease,
            Unlike::Mods(_) => Self::OtherMods,
            Unlike::Parts | Unlike::Garbled => Self::AnotherGame,
        }
    }
}

impl Ended {
    pub const fn by(why: Why, was_answered: bool) -> Self {
        match why {
            Why::Closed if was_answered => Self::HostLeft,
            Why::TimedOut if was_answered => Self::Lost,
            Why::Closed | Why::TimedOut | Why::NotWhoWasExpected => Self::NoAnswer,
        }
    }

    pub const fn word(self) -> &'static str {
        match self {
            Self::NotToBeHad => "not-to-be-had",
            Self::NotAPort => "not-a-port",
            Self::NotAnAddress => "not-an-address",
            Self::PortTaken => "port-taken",
            Self::NotOpened => "not-opened",
            Self::NoRendezvous => "no-rendezvous",
            Self::RendezvousSilent => "rendezvous-silent",
            Self::NoSuchCode => "no-such-code",
            Self::NoAnswer => "no-answer",
            Self::NewerRelease => "newer-release",
            Self::OlderRelease => "older-release",
            Self::AnotherGame => "another-game",
            Self::OtherMods => "other-mods",
            Self::NoSuchScene => "no-such-scene",
            Self::HostLeft => "host-left",
            Self::Lost => "lost",
            Self::Left => "left",
        }
    }
}

impl WithOthers {
    pub fn may_be_played(world: &mut World) {
        world.get_resource_or_init::<Self>().is_to_be_had = true;
    }

    pub fn why_ended(world: &World) -> Option<&'static str> {
        world.get_resource::<Self>()?.ended.map(Ended::word)
    }

    pub fn has_ended(world: &mut World, ended: Ended) {
        let mut stands = world.get_resource_or_init::<Self>();

        stands.tries = None;
        stands.ended = Some(ended);
    }

    pub fn differ_in(world: &mut World, unlike: &Unlike) {
        world.get_resource_or_init::<Self>().mods_that_differ = match unlike {
            Unlike::Mods(differ) => differ.clone(),
            Unlike::Protocol { .. } | Unlike::Parts | Unlike::Garbled => Vec::new(),
        };
    }

    #[cfg(test)]
    pub fn mods_that_differ(&self) -> &[DiffersIn] {
        &self.mods_that_differ
    }

    pub fn tries_no_more(world: &mut World) {
        world.get_resource_or_init::<Self>().tries = None;
    }
}

fn tries(world: &mut World, tries: Tries, wish: Wish) -> Said {
    let is_heard = is_wished(world, wish);
    let mut stands = world.resource_mut::<WithOthers>();

    if !stands.is_to_be_had {
        stands.ended = Some(Ended::NotToBeHad);
    } else if is_heard {
        stands.tries = Some(tries);
        stands.ended = None;
    }

    Said::Nothing
}

fn is_refused(world: &mut World, ended: Ended) -> Said {
    let mut stands = world.resource_mut::<WithOthers>();

    stands.ended = Some(if stands.is_to_be_had {
        ended
    } else {
        Ended::NotToBeHad
    });

    Said::Nothing
}

fn port_in(call: &Call<'_>) -> Result<Option<u16>, Refusal> {
    let number = call.number(0)?;
    let is_a_port = number.fract() == 0.0 && (1.0..=f64::from(u16::MAX)).contains(&number);

    Ok(is_a_port.then_some(number as u16))
}

fn stands(world: &World) -> &'static str {
    let net = world.get_resource::<Net>();

    if net.is_some_and(Net::hosts) {
        return "hosting";
    }

    if net.is_some_and(Net::is_joined) {
        return "joined";
    }

    if net.is_some_and(Net::joins) {
        return "joining";
    }

    match world.resource::<WithOthers>().tries {
        Some(Tries::ToHost) => "hosting",
        Some(Tries::ToJoin) => "joining",
        None => "alone",
    }
}

fn where_this_machine_is_reached() -> Option<IpAddr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;

    socket.connect(NOWHERE_ANYONE_IS).ok()?;

    Some(socket.local_addr().ok()?.ip())
}

fn address_to_join_by(net: &Net) -> Option<SocketAddr> {
    let bound = net.address().ok()?;

    if bound.ip().is_unspecified() {
        where_this_machine_is_reached().map(|ip| SocketAddr::new(ip, bound.port()))
    } else {
        Some(bound)
    }
}

fn who_is_there(net: &Net) -> Vec<Said> {
    net.peers()
        .into_iter()
        .map(|peer| {
            let player = net
                .plays_there(peer)
                .map_or(Said::Nothing, |player| Said::Count(player.number().into()));
            let milliseconds = net.line.there_and_back(peer).map_or(Said::Nothing, |took| {
                Said::Number(took.as_secs_f64() * MILLISECONDS)
            });
            let lost = net.line.lost_on_the_way_here(peer).map_or(0.0, f64::from);

            Said::Table(BTreeMap::from([
                ("player".to_owned(), player),
                ("milliseconds".to_owned(), milliseconds),
                ("lost".to_owned(), Said::Number(lost)),
            ]))
        })
        .collect()
}

fn said_of_a_mod(differs: &DiffersIn) -> Said {
    let release = |release: &Option<String>| release.clone().map_or(Said::Nothing, Said::Text);

    Said::Table(BTreeMap::from([
        ("name".to_owned(), Said::Text(differs.name.clone())),
        ("there".to_owned(), release(&differs.theirs)),
        ("here".to_owned(), release(&differs.ours)),
    ]))
}

const MODS_THAT_DIFFER: Gives = Gives::List(&Gives::Table(&[
    ("name", Gives::Text),
    ("there", Gives::OrNothing(&Gives::Text)),
    ("here", Gives::OrNothing(&Gives::Text)),
]));

const THERE: Gives = Gives::List(&Gives::Table(&[
    ("player", Gives::OrNothing(&Gives::Count)),
    ("milliseconds", Gives::OrNothing(&Gives::Number)),
    ("lost", Gives::Number),
]));

pub const VERBS: &[Verb] = &[
    Verb {
        name: "host",
        takes: &[],
        gives: Gives::Nothing,
        refuses: &[],
        says: "Opens the game that is played to others at the engine's usual port, 7337, once the frame is done; the world goes on as it is. What is played with others already is left first. `network` says how it stands, and `network_ended` why it did not come to it.",
        example: "if network() == \"alone\" {\n    host();\n}",
        does: |world, _| {
            Ok(tries(
                world,
                Tries::ToHost,
                Wish::Host(Opens::AtAPort(PORT)),
            ))
        },
    },
    Verb {
        name: "host",
        takes: &[("port", Takes::Number)],
        gives: Gives::Nothing,
        refuses: &[],
        says: "Opens the game that is played to others at a port of this machine, from 1 to 65535, once the frame is done.",
        example: "host(7400);",
        does: |world, call| {
            Ok(match port_in(call)? {
                Some(port) => tries(world, Tries::ToHost, Wish::Host(Opens::AtAPort(port))),
                None => is_refused(world, Ended::NotAPort),
            })
        },
    },
    Verb {
        name: "host_by_code",
        takes: &[],
        gives: Gives::Nothing,
        refuses: &[],
        says: "Opens the game that is played to others by a code, which the rendezvous the person has set gives and `code_to_join_by` says once it is there. Where none is set, `network_ended` is \"no-rendezvous\".",
        example: "host_by_code();",
        does: |world, _| Ok(tries(world, Tries::ToHost, Wish::Host(Opens::ByCode))),
    },
    Verb {
        name: "join",
        takes: &[("whom", Takes::Text)],
        gives: Gives::Nothing,
        refuses: &[],
        says: "Joins the game of another, by the address of its host, with a port or without one, or by its code. This scene goes on until the host has answered; then the scene the host plays is opened, found in this project by its name. Where it comes to nothing one stays here and `network_ended` says why.",
        example: "join(\"192.0.2.4:7337\");",
        does: |world, call| {
            Ok(match Whom::read(call.text(0)?) {
                Some(whom) => tries(world, Tries::ToJoin, Wish::Join(whom)),
                None => is_refused(world, Ended::NotAnAddress),
            })
        },
    },
    Verb {
        name: "go_on_alone",
        takes: &[],
        gives: Gives::Nothing,
        refuses: &[],
        says: "Leaves the game played with others once the frame is done, or gives up hosting or joining one, and goes on alone in the world as it is. Who hosts sends everybody away by it. To go back to a menu go on alone first and then to its scene, or who joined joins again from there.",
        example: "go_on_alone();\ngo_to(\"menu.toml\");",
        does: |world, _| {
            let is_with_others = world.contains_resource::<Net>();

            if is_with_others || world.resource::<WithOthers>().is_to_be_had {
                is_wished(world, Wish::GoOnAlone);
            }

            Ok(Said::Nothing)
        },
    },
    Verb {
        name: "network",
        takes: &[],
        gives: Gives::Text,
        refuses: &[],
        says: "How the game stands with others: \"alone\", \"hosting\", \"joining\" while the host is asked and its scene opened, or \"joined\".",
        example: "switch network() {\n    \"hosting\" => print(\"others may join\"),\n    \"joining\" => print(\"asking the host\"),\n    \"joined\" => print(\"a guest here\"),\n    _ => print(\"alone\"),\n}",
        does: |world, _| Ok(Said::Text(stands(world).to_owned())),
    },
    Verb {
        name: "network_ended",
        takes: &[],
        gives: Gives::OrNothing(&Gives::Text),
        refuses: &[],
        says: "Why the last game with others, or the last try at one, came to its end, or () where none did: \"not-to-be-had\" where nobody plays in a window of their own, \"not-a-port\", \"not-an-address\", \"port-taken\", \"not-opened\", \"no-rendezvous\", \"rendezvous-silent\", \"no-such-code\", \"no-answer\", \"newer-release\" and \"older-release\" of the host's game, \"another-game\", \"other-mods\" where one plays with mods the other does not, which `mods_that_differ` names, \"no-such-scene\" where this project lacks the host's, \"host-left\", \"lost\" where the line went dead, or \"left\" by `go_on_alone`.",
        example: "switch network_ended() {\n    () => {}\n    \"no-answer\" => print(\"nobody answers there\"),\n    \"host-left\" => print(\"the host has left\"),\n    _ => print(\"something else ended it\"),\n}",
        does: |world, _| {
            let ended = world.resource::<WithOthers>().ended;

            Ok(ended.map_or(Said::Nothing, |ended| Said::Text(ended.word().to_owned())))
        },
    },
    Verb {
        name: "mods_that_differ",
        takes: &[],
        gives: MODS_THAT_DIFFER,
        refuses: &[],
        says: "The mods in which this game and the last one it was not to be played with differ, for who hosts as for who joined: the name of each and its release there and here, \"\" where it says none and () where it is not played. The same release in both is another file, or stands at another place in the order.",
        example: "for one in mods_that_differ() {\n    print(`${one.name}: ${one.there} there, ${one.here} here`);\n}",
        does: |world, _| {
            let differ = &world.resource::<WithOthers>().mods_that_differ;

            Ok(Said::List(differ.iter().map(said_of_a_mod).collect()))
        },
    },
    Verb {
        name: "code_to_join_by",
        takes: &[],
        gives: Gives::OrNothing(&Gives::Text),
        refuses: &[],
        says: "The code others join this game by, or () where it is not hosted by one or the rendezvous has not said it yet.",
        example: "let code = code_to_join_by();\n\nif code != () {\n    print(code);\n}",
        does: |world, _| {
            let code = world.get_resource::<Net>().and_then(Net::code);

            Ok(code.map_or(Said::Nothing, |code| Said::Text(code.to_string())))
        },
    },
    Verb {
        name: "address_to_join_by",
        takes: &[],
        gives: Gives::OrNothing(&Gives::Text),
        refuses: &[],
        says: "The address and port others on the same network join this game by, or () where it is not hosted. From beyond a router it is another, which only the router knows.",
        example: "let address = address_to_join_by();\n\nif address != () {\n    print(address);\n}",
        does: |world, _| {
            let address = world
                .get_resource::<Net>()
                .filter(|net| net.hosts())
                .and_then(address_to_join_by);

            Ok(address.map_or(Said::Nothing, |address| Said::Text(address.to_string())))
        },
    },
    Verb {
        name: "who_is_there",
        takes: &[],
        gives: THERE,
        refuses: &[],
        says: "Everyone this game is played with over the network, for the host all who joined and for one who joined the host: as which player they play, or () where they only watch, how many milliseconds it takes there and back, or () until it is known, and the share of what they send that is lost, from 0 to 1.",
        example: "for one in who_is_there() {\n    print(`player ${one.player}: ${one.milliseconds} ms, ${one.lost * 100.0}% lost`);\n}",
        does: |world, _| {
            Ok(Said::List(
                world
                    .get_resource::<Net>()
                    .map(who_is_there)
                    .unwrap_or_default(),
            ))
        },
    },
];

#[cfg(test)]
mod tests {
    use laurus_net::Code;

    use super::Whom;

    #[test]
    fn whom_one_joins_is_an_address_with_a_port_or_without_one_or_a_code() {
        let at = |address: &str| Some(Whom::At(address.parse().expect("an address")));

        assert_eq!(Whom::read(" 192.0.2.4:9000 "), at("192.0.2.4:9000"));
        assert_eq!(Whom::read("192.0.2.4"), at("192.0.2.4:7337"));
        assert_eq!(Whom::read("::1"), at("[::1]:7337"));
        assert_eq!(Whom::read("k7qm2x"), Code::read("K7QM2X").map(Whom::ByCode));
    }

    #[test]
    fn what_is_the_address_of_nobody_is_not_joined() {
        for wrong in [
            "",
            "nowhere",
            "example.com:7337",
            "0.0.0.0:7337",
            "192.0.2.4:0",
            "224.0.0.1:7337",
            "192.0.2.4:70000",
            "../town.toml",
        ] {
            assert_eq!(Whom::read(wrong), None, "{wrong}");
        }
    }
}
