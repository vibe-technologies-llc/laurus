use std::{
    collections::BTreeMap,
    net::{SocketAddr, UdpSocket},
    time::{Duration, Instant},
};

use super::{Detour, MOST_BYTES_HELD, MOST_HELD, MOST_HELD_OF_STRANGERS, Road, Whose};
use crate::{
    conditions::{Conditions, Outages, Share},
    wire::LARGEST_DATAGRAM,
};

const MANY: u32 = 40_000;
const A_WHILE: Duration = Duration::from_secs(10);

fn somewhere() -> SocketAddr {
    "192.0.2.1:7337".parse().expect("an address")
}

fn how_late_each_comes(conditions: Conditions, seed: u64) -> BTreeMap<u32, Vec<Duration>> {
    let mut detour = Detour::over(conditions, seed);
    let mut late: BTreeMap<u32, Vec<Duration>> = BTreeMap::new();
    let began = Instant::now();

    for number in 0..MANY {
        let now = began + Duration::from_millis(5) * number;

        detour.takes(somewhere(), &number.to_le_bytes(), Whose::Known, now);

        while let Some(due) = detour.held.keys().next().map(|turn| turn.due) {
            let (_, bytes) = detour.gives(due).expect("one is due");
            let which = u32::from_le_bytes(bytes.try_into().expect("a number"));

            late.entry(which).or_default().push(due - now);
        }
    }

    late
}

fn share_of_many(count: usize) -> f64 {
    count as f64 / f64::from(MANY)
}

#[test]
fn every_datagram_comes_as_late_as_is_said_and_the_jitter_lies_evenly_about_it() {
    let conditions = Conditions {
        delay: Duration::from_millis(60),
        jitter: Duration::from_millis(25),
        ..Conditions::NONE
    };

    let late: Vec<f64> = how_late_each_comes(conditions, 1)
        .into_values()
        .flatten()
        .map(|late| late.as_secs_f64() * 1e3)
        .collect();
    let mean = late.iter().sum::<f64>() / late.len() as f64;
    let sooner = late.iter().filter(|late| **late < 47.5).count();

    assert_eq!(late.len(), MANY as usize);
    assert!(late.iter().all(|late| (35.0..=85.0).contains(late)));
    assert!((mean - 60.0).abs() < 0.5, "{mean}");
    assert!((share_of_many(sooner) - 0.25).abs() < 0.01, "{sooner}");
}

#[test]
fn as_many_are_lost_and_as_many_come_twice_as_is_said() {
    let conditions = Conditions {
        lost: Share::in_a_thousand(50),
        twice: Share::in_a_thousand(200),
        ..Conditions::NONE
    };

    let came = how_late_each_comes(conditions, 1);
    let lost = share_of_many(MANY as usize - came.len());
    let twice = came.values().filter(|copies| copies.len() == 2).count() as f64 / came.len() as f64;

    assert!((lost - 0.05).abs() < 0.005, "{lost}");
    assert!((twice - 0.2).abs() < 0.01, "{twice}");
}

#[test]
fn the_same_seed_does_the_same_again_and_another_does_otherwise() {
    let first = how_late_each_comes(Conditions::FAR, 1);

    assert_eq!(first, how_late_each_comes(Conditions::FAR, 1));
    assert_ne!(first, how_late_each_comes(Conditions::FAR, 2));
}

fn order_of_a_hundred(conditions: Conditions) -> Vec<u8> {
    let mut detour = Detour::over(conditions, 1);
    let began = Instant::now();

    for number in 0..100 {
        let now = began + Duration::from_millis(1) * u32::from(number);

        detour.takes(somewhere(), &[number], Whose::Known, now);
    }

    std::iter::from_fn(|| detour.gives(began + A_WHILE))
        .map(|(_, bytes)| bytes[0])
        .collect()
}

#[test]
fn a_delay_keeps_the_order_and_a_jitter_does_not() {
    let delayed = Conditions {
        delay: Duration::from_millis(80),
        ..Conditions::NONE
    };
    let jittered = Conditions {
        jitter: Duration::from_millis(20),
        ..delayed
    };
    let in_order: Vec<u8> = (0..100).collect();

    let mut overtaken = order_of_a_hundred(jittered);

    assert_eq!(order_of_a_hundred(delayed), in_order);
    assert_ne!(overtaken, in_order);

    overtaken.sort_unstable();

    assert_eq!(overtaken, in_order);
}

#[test]
fn what_is_held_is_bounded_under_a_flood_and_strangers_leave_room_for_who_is_known() {
    let mut detour = Detour::over(Conditions::FAR, 1);
    let now = Instant::now();

    for _ in 0..MANY {
        detour.takes(somewhere(), &[0; 100], Whose::Strangers, now);
    }

    assert_eq!(detour.held.len(), MOST_HELD_OF_STRANGERS);

    for _ in 0..MANY {
        detour.takes(somewhere(), &[0; 100], Whose::Known, now);
    }

    assert_eq!(detour.held.len(), MOST_HELD);

    while detour.gives(now + A_WHILE).is_some() {}

    assert_eq!((detour.bytes, detour.of_strangers), (0, 0));

    for _ in 0..MANY {
        detour.takes(somewhere(), &[0; LARGEST_DATAGRAM], Whose::Known, now);
    }

    assert!(detour.bytes <= MOST_BYTES_HELD);
    assert!(detour.bytes > MOST_BYTES_HELD - LARGEST_DATAGRAM);
}

#[test]
fn an_outage_takes_all_that_is_sent_or_heard_in_it_and_nothing_before_or_after() {
    let conditions = Conditions {
        outages: Outages {
            each_lasts: Duration::from_millis(150),
            every: Duration::from_secs(4),
        },
        ..Conditions::NONE
    };

    let came = how_late_each_comes(conditions, 1);
    let lost: Vec<u32> = (0..2000)
        .filter(|number| !came.contains_key(number))
        .collect();
    let as_said: Vec<u32> = (800..830).chain(1600..1630).collect();

    assert_eq!(lost, as_said);
}

#[test]
fn a_network_changed_while_it_is_played_over_still_gives_what_it_held() {
    let there = UdpSocket::bind("127.0.0.1:0").expect("a socket");
    let mut road = Road::bound("127.0.0.1:0".parse().expect("an address")).expect("a road");
    let to = there.local_addr().expect("an address");
    let now = Instant::now();
    let far = Conditions {
        delay: Duration::from_millis(150),
        ..Conditions::NONE
    };

    there
        .set_nonblocking(true)
        .expect("a socket that waits not");
    road.worsens(far, 1);
    road.turns(now);
    road.sends(to, b"held", Whose::Known, now);
    road.worsens(Conditions::NONE, 1);

    assert!(road.is_worse());

    road.sends_what_is_due(now + far.delay);
    road.turns(now + far.delay);

    assert_eq!(there.recv(&mut [0; 8]).ok(), Some(4));
    assert!(!road.is_worse());
}

#[test]
fn a_network_left_as_it_is_sends_every_datagram_at_once_as_it_was_given() {
    let there = UdpSocket::bind("127.0.0.1:0").expect("a socket");
    let mut road = Road::bound("127.0.0.1:0".parse().expect("an address")).expect("a road");
    let to = there.local_addr().expect("an address");
    let now = Instant::now();
    let sent: Vec<Vec<u8>> = (0..50_u8)
        .map(|number| vec![number; usize::from(number) * 20])
        .collect();

    road.worsens(Conditions::POOR, 1);
    road.worsens(Conditions::NONE, 1);

    for bytes in &sent {
        road.sends(to, bytes, Whose::Known, now);
    }

    let heard: Vec<Vec<u8>> = (0..sent.len())
        .map(|_| {
            let mut room = [0; LARGEST_DATAGRAM];

            let length = there.recv(&mut room).expect("a datagram");

            room[..length].to_vec()
        })
        .collect();

    assert!(!road.is_worse());
    assert_eq!(heard, sent);
    assert!(there.set_nonblocking(true).is_ok() && there.recv(&mut [0; 8]).is_err());
}

fn heard_by(listens: &UdpSocket) -> Vec<u8> {
    let mut datagram = [0; 16];
    let mut heard = Vec::new();

    while let Ok(length) = listens.recv(&mut datagram) {
        heard.extend_from_slice(&datagram[..length]);
    }

    heard
}

#[test]
fn a_line_cut_takes_all_both_ways_for_as_long_as_it_was_said_and_comes_back() {
    let listens = UdpSocket::bind("127.0.0.1:0").expect("a socket");
    let mut road = Road::bound("127.0.0.1:0".parse().expect("an address")).expect("a road");
    let to = listens.local_addr().expect("an address");
    let began = Instant::now();
    let at = |milliseconds| began + Duration::from_millis(milliseconds);

    listens
        .set_read_timeout(Some(Duration::from_millis(100)))
        .expect("a wait that ends");

    road.turns(at(0));
    road.goes_dead(Duration::from_secs(1));

    assert!(road.is_worse());

    road.turns(at(16));
    road.sends(to, b"a", Whose::Known, at(16));
    road.holds(to, b"b", Whose::Known, at(16));
    road.turns(at(1000));
    road.sends(to, b"c", Whose::Known, at(1000));

    assert!(road.is_worse());
    assert_eq!(road.hears_what_is_due(at(1000)), None);

    road.turns(at(1016));
    road.sends(to, b"d", Whose::Known, at(1016));

    assert!(!road.is_worse());
    assert_eq!(heard_by(&listens), b"d");

    road.goes_dead(Duration::from_secs(1));
    road.goes_dead(Duration::ZERO);

    assert!(!road.is_worse());
}
