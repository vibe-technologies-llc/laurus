use std::{
    io,
    net::{SocketAddr, UdpSocket},
    thread,
    time::{Duration, Instant},
};

use super::{Endpoint, Event, Meeting, Path, PeerId, Why};
use crate::{
    conditions::{Conditions, Share},
    key::Key,
    lobby::{Asked, Told},
    rendezvous::Rendezvous,
    wire::{Channel, Datagram, LARGEST_DATAGRAM},
};

const A_TURN: Duration = Duration::from_millis(5);
const MOST_TURNS: usize = 4000;
const FRAMES_OF_VOICES: usize = 100;
const A_FRAME_OF_A_VOICE: Duration = Duration::from_millis(20);
const SEALED: u8 = 5;

fn loopback() -> SocketAddr {
    "127.0.0.1:0".parse().expect("an address")
}

fn endpoint() -> Endpoint {
    Endpoint::bind(loopback(), Key::new().expect("a key")).expect("bound")
}

fn address(endpoint: &Endpoint) -> SocketAddr {
    endpoint.address().expect("an address")
}

struct Clock(Instant);

impl Clock {
    fn new() -> Self {
        Self(Instant::now())
    }

    fn tick(&mut self) -> Instant {
        thread::sleep(Duration::from_micros(200));
        self.0 += A_TURN;
        self.0
    }
}

struct Dice(u64);

impl Dice {
    fn one_in(&mut self, count: u64) -> bool {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33).is_multiple_of(count)
    }
}

struct Middle {
    socket: UdpSocket,
    server: SocketAddr,
    client: Option<SocketAddr>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Fate {
    Passes,
    Altered,
}

impl Middle {
    fn toward(server: SocketAddr) -> Self {
        let socket = UdpSocket::bind(loopback()).expect("bound");

        socket.set_nonblocking(true).expect("not waiting");
        Self {
            socket,
            server,
            client: None,
        }
    }

    fn address(&self) -> SocketAddr {
        self.socket.local_addr().expect("an address")
    }

    fn passes(&mut self, mut fate: impl FnMut(&[u8]) -> Fate) {
        let mut datagram = [0; LARGEST_DATAGRAM + 1];

        loop {
            let (length, from) = match self.socket.recv_from(&mut datagram) {
                Ok(heard) => heard,
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => break,
                Err(error) => panic!("{error}"),
            };
            let mut bytes = datagram[..length].to_vec();
            let to = if from == self.server {
                let Some(client) = self.client else {
                    continue;
                };

                client
            } else {
                self.client = Some(from);
                self.server
            };

            match fate(&bytes) {
                Fate::Passes => {
                    self.socket.send_to(&bytes, to).ok();
                }

                Fate::Altered => {
                    if let Some(last) = bytes.last_mut() {
                        *last ^= 0x40;
                    }

                    self.socket.send_to(&bytes, to).ok();
                }
            }
        }
    }
}

fn met_in(events: &[Event]) -> Option<PeerId> {
    events.iter().find_map(|event| match event {
        Event::Met { peer, .. } => Some(*peer),
        _ => None,
    })
}

fn heard_in(events: &[Event], on: Channel) -> Vec<Vec<u8>> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::Heard { channel, bytes, .. } if *channel == on => Some(bytes.clone()),
            _ => None,
        })
        .collect()
}

fn both_meet(
    caller: &mut Endpoint,
    callee: &mut Endpoint,
    clock: &mut Clock,
    mut between: impl FnMut(),
) -> (PeerId, PeerId) {
    let mut calling = None;
    let mut called = None;

    for _ in 0..MOST_TURNS {
        let now = clock.tick();

        between();
        calling = calling.or(met_in(&caller.turn(now).expect("a turn")));
        between();
        called = called.or(met_in(&callee.turn(now).expect("a turn")));

        if let (Some(calling), Some(called)) = (calling, called) {
            return (calling, called);
        }
    }

    panic!("the two never met");
}

#[test]
fn two_endpoints_meet_and_hear_each_other_on_every_channel() {
    let mut clock = Clock::new();
    let mut caller = endpoint();
    let mut callee = endpoint();

    let callee_key = callee.key().public();
    let caller_key = caller.key().public();

    let calling = caller
        .calls(Path::Direct(address(&callee)), Some(callee_key), clock.0)
        .expect("calling");
    let (met, called) = both_meet(&mut caller, &mut callee, &mut clock, || {});

    assert_eq!(met, calling);

    caller
        .send(met, Channel::Unreliable, b"here")
        .expect("sent");
    caller
        .send(met, Channel::Sequenced, b"facing north")
        .expect("sent");
    caller
        .send(met, Channel::Reliable, &vec![9; 20_000])
        .expect("sent");
    callee
        .send(called, Channel::Reliable, b"welcome")
        .expect("sent");

    let mut heard_by_callee = Vec::new();
    let mut heard_by_caller = Vec::new();

    for _ in 0..200 {
        let now = clock.tick();

        heard_by_caller.extend(caller.turn(now).expect("a turn"));
        heard_by_callee.extend(callee.turn(now).expect("a turn"));
    }

    assert_eq!(heard_in(&heard_by_callee, Channel::Unreliable), [b"here"]);
    assert_eq!(
        heard_in(&heard_by_callee, Channel::Sequenced),
        [b"facing north"]
    );
    assert_eq!(
        heard_in(&heard_by_callee, Channel::Reliable),
        [vec![9; 20_000]]
    );
    assert_eq!(heard_in(&heard_by_caller, Channel::Reliable), [b"welcome"]);
    assert!(caller.round_trip(met).is_some());
    assert_eq!(callee.met().count(), 1);
    assert_eq!(caller_key, caller.key().public());
}

fn all_that_must_arrive_arrives(
    (caller, callee): (&mut Endpoint, &mut Endpoint),
    calls_at: SocketAddr,
    mut between: impl FnMut(),
) {
    let mut clock = Clock::new();

    let sent: Vec<Vec<u8>> = (0..60_u8)
        .map(|number| vec![number; usize::from(number) * 97 % 3000])
        .collect();

    caller
        .calls(Path::Direct(calls_at), None, clock.0)
        .expect("calling");

    let (met, _) = both_meet(caller, callee, &mut clock, &mut between);

    for bytes in &sent {
        caller.send(met, Channel::Reliable, bytes).expect("sent");
    }

    let mut heard = Vec::new();

    for _ in 0..MOST_TURNS {
        let now = clock.tick();

        caller.turn(now).expect("a turn");
        between();
        heard.extend(heard_in(
            &callee.turn(now).expect("a turn"),
            Channel::Reliable,
        ));
        between();

        if heard.len() == sent.len() {
            break;
        }
    }

    assert!(heard == sent, "{} of {} heard", heard.len(), sent.len());
}

fn all_that_must_arrive_arrives_over(conditions: Conditions) {
    let mut caller = endpoint();
    let mut callee = endpoint();

    let at = address(&callee);

    caller.worsens(conditions, 3);
    all_that_must_arrive_arrives((&mut caller, &mut callee), at, || {});
}

#[test]
fn what_must_arrive_arrives_whole_and_in_order_over_a_network_that_drops_and_reorders() {
    all_that_must_arrive_arrives_over(Conditions {
        delay: Duration::from_millis(30),
        jitter: Duration::from_millis(30),
        lost: Share::in_a_thousand(200),
        ..Conditions::NONE
    });
}

#[test]
fn a_datagram_heard_twice_is_heard_once() {
    all_that_must_arrive_arrives_over(Conditions {
        twice: Share::ALL,
        ..Conditions::NONE
    });
}

#[test]
fn what_must_arrive_arrives_over_every_kind_of_network_there_is_a_name_for() {
    for (_, conditions) in Conditions::KINDS {
        all_that_must_arrive_arrives_over(conditions);
    }
}

#[test]
fn a_datagram_altered_on_the_way_is_dropped_and_the_link_goes_on() {
    let mut caller = endpoint();
    let mut callee = endpoint();
    let mut dice = Dice(11);

    let mut middle = Middle::toward(address(&callee));

    let at = middle.address();

    all_that_must_arrive_arrives((&mut caller, &mut callee), at, || {
        middle.passes(|bytes| {
            if bytes.first() == Some(&SEALED) && dice.one_in(3) {
                Fate::Altered
            } else {
                Fate::Passes
            }
        });
    });
}

#[test]
fn an_endpoint_measures_the_network_it_was_given_as_it_would_a_real_one() {
    let mut clock = Clock::new();
    let mut caller = endpoint();
    let mut callee = endpoint();

    caller.worsens(
        Conditions {
            delay: Duration::from_millis(100),
            jitter: Duration::from_millis(10),
            lost: Share::in_a_thousand(100),
            ..Conditions::NONE
        },
        5,
    );
    caller
        .calls(Path::Direct(address(&callee)), None, clock.0)
        .expect("calling");

    let (met, called) = both_meet(&mut caller, &mut callee, &mut clock, || {});

    for _ in 0..1000 {
        let now = clock.tick();

        caller.send(met, Channel::Reliable, b"step").expect("sent");
        callee
            .send(called, Channel::Reliable, b"told")
            .expect("sent");
        caller.turn(now).expect("a turn");
        callee.turn(now).expect("a turn");
    }

    for (endpoint, peer) in [(&caller, met), (&callee, called)] {
        let round_trip = endpoint.round_trip(peer).expect("met").as_secs_f64();
        let lost = endpoint.lost_on_the_way_here(peer).expect("met");

        let measured = endpoint.there_and_back(peer).expect("met").as_secs_f64();

        assert!((0.19..0.225).contains(&round_trip), "{round_trip}");
        assert!((0.19..0.215).contains(&measured), "{measured}");
        assert!((lost - 0.1).abs() < 0.04, "{lost}");
    }
}

#[test]
fn strangers_who_flood_an_endpoint_made_worse_neither_fill_it_nor_part_it_from_who_it_met() {
    const OF_A_FLOOD: usize = 200;

    let mut clock = Clock::new();
    let mut caller = endpoint();
    let mut callee = endpoint();
    let stranger = UdpSocket::bind(loopback()).expect("bound");
    let hello = Datagram::Hello {
        calling: 7,
        cookie: None,
        noise: &[0; 32],
    }
    .written();

    callee.worsens(Conditions::POOR, 9);
    caller
        .calls(Path::Direct(address(&callee)), None, clock.0)
        .expect("calling");

    let (met, _) = both_meet(&mut caller, &mut callee, &mut clock, || {});
    let mut heard = 0;

    for turn in 0..400 {
        let now = clock.tick();

        if turn < 200 {
            caller.send(met, Channel::Reliable, b"step").expect("sent");
        }

        for _ in 0..OF_A_FLOOD {
            stranger.send_to(&hello, address(&callee)).ok();
        }

        caller.turn(now).expect("a turn");
        heard += heard_in(&callee.turn(now).expect("a turn"), Channel::Reliable).len();
    }

    assert_eq!(heard, 200);
    assert_eq!(callee.peers.len(), 1);
}

#[test]
fn a_caller_without_a_cookie_is_given_one_and_nothing_is_kept_of_it() {
    let mut clock = Clock::new();
    let mut callee = endpoint();
    let stranger = UdpSocket::bind(loopback()).expect("bound");
    let hello = Datagram::Hello {
        calling: 7,
        cookie: None,
        noise: &[0; 32],
    };
    let mut answer = [0; LARGEST_DATAGRAM];

    stranger
        .set_read_timeout(Some(Duration::from_secs(2)))
        .expect("a timeout");
    stranger
        .send_to(&hello.written(), address(&callee))
        .expect("sent");
    stranger
        .send_to(b"nothing of ours", address(&callee))
        .expect("sent");

    for _ in 0..20 {
        let events = callee.turn(clock.tick()).expect("a turn");

        assert!(events.is_empty());
    }

    let (length, _) = stranger.recv_from(&mut answer).expect("an answer");

    assert!(matches!(
        Datagram::read(&answer[..length]),
        Some(Datagram::Cookie { calling: 7, .. })
    ));
    assert!(callee.peers.is_empty());
}

#[test]
fn a_caller_expecting_another_key_leaves_before_anything_is_said() {
    let mut clock = Clock::new();
    let mut caller = endpoint();
    let mut callee = endpoint();
    let someone_else = Key::new().expect("a key").public();

    let calling = caller
        .calls(Path::Direct(address(&callee)), Some(someone_else), clock.0)
        .expect("calling");
    let mut left = None;

    for _ in 0..200 {
        let now = clock.tick();

        for event in caller.turn(now).expect("a turn") {
            if let Event::Left { peer, why } = event {
                left = Some((peer, why));
            }

            assert!(!matches!(event, Event::Met { .. }));
        }

        callee.turn(now).expect("a turn");
    }

    assert_eq!(left, Some((calling, Why::NotWhoWasExpected)));
}

#[test]
fn one_who_leaves_is_heard_to_and_one_who_falls_silent_times_out() {
    let mut clock = Clock::new();
    let mut caller = endpoint();
    let mut callee = endpoint();
    let mut silent = endpoint();

    caller
        .calls(Path::Direct(address(&callee)), None, clock.0)
        .expect("calling");

    let (met, called) = both_meet(&mut caller, &mut callee, &mut clock, || {});

    caller.leave(met, clock.0);

    let mut why = None;

    for _ in 0..50 {
        for event in callee.turn(clock.tick()).expect("a turn") {
            if let Event::Left { peer, why: said } = event {
                assert_eq!(peer, called);

                why = Some(said);
            }
        }
    }

    assert_eq!(why, Some(Why::Closed));

    silent
        .calls(Path::Direct(address(&callee)), None, clock.0)
        .expect("calling");

    let (_, quiet) = both_meet(&mut silent, &mut callee, &mut clock, || {});
    let later = clock.0 + Duration::from_secs(11);
    let events = callee.turn(later).expect("a turn");

    assert!(events.contains(&Event::Left {
        peer: quiet,
        why: Why::TimedOut,
    }));
}

struct Relayed {
    relay: Endpoint,
    caller: Endpoint,
    callee: Endpoint,
    calling: PeerId,
    events: (Vec<Event>, Vec<Event>),
    _shut: UdpSocket,
}

fn met_through_a_relay(clock: &mut Clock, token: u64) -> Relayed {
    let mut relay = endpoint();
    let mut caller = endpoint();
    let mut callee = endpoint();
    let shut = UdpSocket::bind(loopback()).expect("bound");

    relay.relays(token, [address(&caller), address(&callee)]);

    let meeting = Meeting {
        address: shut.local_addr().expect("an address"),
        relay: address(&relay),
        token,
        calls: true,
        expects: Some(callee.key().public()),
    };
    let calling = caller
        .meets(&meeting, clock.0)
        .expect("met")
        .expect("calling");
    let mut events = (Vec::new(), Vec::new());

    for _ in 0..MOST_TURNS {
        let now = clock.tick();

        events.0.extend(caller.turn(now).expect("a turn"));

        assert!(relay.turn(now).expect("a turn").is_empty());

        events.1.extend(callee.turn(now).expect("a turn"));

        if met_in(&events.0).is_some() && met_in(&events.1).is_some() {
            break;
        }
    }

    Relayed {
        relay,
        caller,
        callee,
        calling,
        events,
        _shut: shut,
    }
}

#[test]
fn two_whose_direct_way_is_shut_speak_through_a_relay_that_cannot_read_them() {
    let mut clock = Clock::new();
    let token = 41;

    let Relayed {
        relay,
        callee,
        calling,
        events,
        ..
    } = met_through_a_relay(&mut clock, token);

    let relayed = Path::Relayed {
        relay: address(&relay),
        token,
    };

    assert!(events.0.contains(&Event::Met {
        peer: calling,
        key: callee.key().public(),
        path: relayed,
    }));
    assert!(relay.peers.is_empty());
}

#[test]
fn a_relay_lets_the_voices_of_eight_who_speak_at_once_through() {
    const VOICES: usize = 8;
    const BYTES_OF_A_VOICE: usize = 160;

    let mut clock = Clock::new();

    let Relayed {
        mut relay,
        mut caller,
        mut callee,
        calling,
        ..
    } = met_through_a_relay(&mut clock, 41);
    let mut heard = 0;

    for _ in 0..FRAMES_OF_VOICES {
        for voice in 0..VOICES {
            caller
                .send(
                    calling,
                    Channel::Unreliable,
                    &[voice as u8; BYTES_OF_A_VOICE],
                )
                .expect("sent");
        }

        for _ in 0..A_FRAME_OF_A_VOICE.div_duration_f32(A_TURN) as usize {
            let now = clock.tick();

            caller.turn(now).expect("a turn");
            relay.turn(now).expect("a turn");
            heard += callee
                .turn(now)
                .expect("a turn")
                .iter()
                .filter(|event| matches!(event, Event::Heard { bytes, .. } if bytes.len() == BYTES_OF_A_VOICE))
                .count();
        }
    }

    assert!(heard >= VOICES * (FRAMES_OF_VOICES - 5), "{heard}");
}

#[test]
fn two_meet_through_a_rendezvous_by_a_code_and_then_speak_directly() {
    let mut clock = Clock::new();
    let mut rendezvous = Rendezvous::bind(loopback(), Key::new().expect("a key")).expect("bound");

    let at = rendezvous.address().expect("an address");
    let expected = rendezvous.key().public();
    let mut host = endpoint();
    let mut joiner = endpoint();

    let to_the_rendezvous = [
        host.calls(Path::Direct(at), Some(expected), clock.0)
            .expect("calling"),
        joiner
            .calls(Path::Direct(at), Some(expected), clock.0)
            .expect("calling"),
    ];
    let mut told: [Vec<Told>; 2] = [Vec::new(), Vec::new()];
    let mut asked_to_join = false;
    let mut meetings: [Option<PeerId>; 2] = [None, None];

    host.send(
        to_the_rendezvous[0],
        Channel::Reliable,
        &Asked::Host.written(),
    )
    .ok();

    for _ in 0..MOST_TURNS {
        let now = clock.tick();

        rendezvous.turn(now).expect("a turn");

        for (side, endpoint) in [&mut host, &mut joiner].into_iter().enumerate() {
            for event in endpoint.turn(now).expect("a turn") {
                match event {
                    Event::Met { peer, .. } if peer == to_the_rendezvous[side] => {
                        if side == 0 {
                            endpoint
                                .send(peer, Channel::Reliable, &Asked::Host.written())
                                .ok();
                        }
                    }

                    Event::Met { peer, path, .. } => {
                        assert!(matches!(path, Path::Direct(_)));

                        meetings[side] = Some(peer);
                    }

                    Event::Heard { peer, bytes, .. } if peer == to_the_rendezvous[side] => {
                        let said = Told::read(&bytes).expect("told");

                        if let Some(meeting) = said.meeting(at) {
                            endpoint.meets(&meeting, now).expect("met");
                        }

                        told[side].push(said);
                    }

                    _ => {}
                }
            }
        }

        if !asked_to_join && let Some(Told::Hosted(code)) = told[0].first().copied() {
            asked_to_join = joiner
                .send(
                    to_the_rendezvous[1],
                    Channel::Reliable,
                    &Asked::Join(code).written(),
                )
                .is_ok();
        }

        if meetings.iter().all(Option::is_some) {
            break;
        }
    }

    let [Some(hosted), Some(joined)] = meetings else {
        panic!("the two never met: {told:?}");
    };

    host.send(hosted, Channel::Reliable, b"hello")
        .expect("sent");

    let mut heard = Vec::new();

    for _ in 0..100 {
        let now = clock.tick();

        host.turn(now).expect("a turn");
        heard.extend(heard_in(
            &joiner.turn(now).expect("a turn"),
            Channel::Reliable,
        ));
        rendezvous.turn(now).expect("a turn");
    }

    assert!(heard.contains(&b"hello".to_vec()));
    assert_eq!(rendezvous.lobbies(), 1);
    assert!(joiner.met().any(|(peer, _)| peer == joined));
}

#[test]
fn one_who_leaves_and_is_gone_at_once_is_still_heard_to_over_a_network_made_worse() {
    let mut clock = Clock::new();
    let mut caller = endpoint();
    let mut callee = endpoint();

    caller.worsens(
        Conditions {
            delay: Duration::from_millis(100),
            ..Conditions::NONE
        },
        1,
    );
    caller
        .calls(Path::Direct(address(&callee)), None, clock.0)
        .expect("calling");

    let (met, called) = both_meet(&mut caller, &mut callee, &mut clock, || {});

    caller.leave(met, clock.0);
    drop(caller);

    let events = callee.turn(clock.tick()).expect("a turn");

    assert!(events.contains(&Event::Left {
        peer: called,
        why: Why::Closed,
    }));
}

#[test]
fn a_goodbye_is_heard_though_the_network_loses_one_datagram_in_twenty() {
    for seed in 0..64 {
        let mut clock = Clock::new();
        let mut caller = endpoint();
        let mut callee = endpoint();

        caller
            .calls(Path::Direct(address(&callee)), None, clock.0)
            .expect("calling");

        let (met, called) = both_meet(&mut caller, &mut callee, &mut clock, || {});

        caller.worsens(
            Conditions {
                lost: Share::in_a_thousand(50),
                ..Conditions::NONE
            },
            seed,
        );
        caller.leave(met, clock.0);
        drop(caller);

        let events = callee.turn(clock.tick()).expect("a turn");

        assert!(
            events.contains(&Event::Left {
                peer: called,
                why: Why::Closed,
            }),
            "{seed}"
        );
    }
}
