use std::time::{Duration, Instant};

use laurus_fuzz::{Fuzzer, Verdict};

use crate::{
    endpoint::{Endpoint, Path},
    key::{KEY_BYTES, Key},
    link::{Heard, Link},
    lobby::{Asked, Code, Told},
    wire::{COOKIE_BYTES, Channel, Datagram, Frame, LARGEST_MESSAGE, PART_BYTES, Piece},
};

const SEQUENCE_BYTES: usize = 8;
const LENGTH_BYTES: usize = 2;
const A_TURN: Duration = Duration::from_millis(7);

#[derive(Debug)]
enum Refusal {
    NoDatagram,
    NoFrame,
    NoWord,
    NotAKey,
    NothingHeard,
}

fn datagrams() -> Vec<Vec<u8>> {
    let noise = [5; 48];

    [
        Datagram::Hello {
            calling: 3,
            cookie: Some([1; COOKIE_BYTES]),
            noise: &noise,
        },
        Datagram::Cookie {
            calling: 3,
            cookie: [2; COOKIE_BYTES],
        },
        Datagram::Welcome {
            calling: 3,
            answering: 4,
            noise: &noise,
        },
        Datagram::Finish {
            answering: 4,
            noise: &noise,
        },
        Datagram::Sealed {
            to: 4,
            nonce: 9,
            sealed: &noise,
        },
        Datagram::Relayed {
            token: 8,
            inner: &Datagram::Opening.written(),
        },
    ]
    .iter()
    .map(Datagram::written)
    .collect()
}

fn frame() -> Frame {
    Frame {
        ack: 3,
        acks: 0b101,
        pieces: vec![
            Piece::Unreliable(vec![1; 10]),
            Piece::Sequenced {
                number: 2,
                bytes: vec![2; 12],
            },
            Piece::Reliable {
                message: 0,
                part: 0,
                parts: 2,
                bytes: vec![3; PART_BYTES],
            },
            Piece::Reliable {
                message: 0,
                part: 1,
                parts: 2,
                bytes: vec![4; 30],
            },
            Piece::Reliable {
                message: 1,
                part: 0,
                parts: 1,
                bytes: vec![5; 3],
            },
        ],
    }
}

fn record(sequence: u64, plain: &[u8]) -> Vec<u8> {
    let length = u16::try_from(plain.len()).unwrap_or(u16::MAX);

    [
        &sequence.to_le_bytes()[..],
        &length.to_le_bytes(),
        &plain[..usize::from(length)],
    ]
    .concat()
}

fn records(mut bytes: &[u8]) -> impl Iterator<Item = (u64, &[u8])> {
    std::iter::from_fn(move || {
        let (sequence, rest) = bytes.split_first_chunk::<SEQUENCE_BYTES>()?;
        let (length, rest) = rest.split_first_chunk::<LENGTH_BYTES>()?;

        let length = usize::from(u16::from_le_bytes(*length)).min(rest.len());
        let (plain, rest) = rest.split_at(length);

        bytes = rest;
        Some((u64::from_le_bytes(*sequence), plain))
    })
}

#[test]
fn a_datagram_of_any_bytes_is_read_as_it_was_written_or_refused() {
    let seeds = datagrams()
        .into_iter()
        .chain([Datagram::Opening.written(), frame().written()]);

    Fuzzer::of_bytes(seeds).each(|bytes| {
        let datagram = Datagram::read(bytes);
        let frame = Frame::read(bytes);

        if let Some(datagram) = datagram
            && !matches!(datagram, Datagram::Opening)
        {
            assert_eq!(datagram.written(), bytes);
        }

        if let Some(frame) = &frame {
            assert_eq!(Frame::read(&frame.written()).as_ref(), Some(frame));
        }

        match (datagram, frame) {
            (None, None) => Verdict::refused_for(&Refusal::NoDatagram),
            _ => Verdict::Taken,
        }
    });
}

#[test]
fn frames_of_any_bytes_keep_a_link_within_its_bounds() {
    let whole = frame().written();
    let seeds = [
        [record(1, &whole), record(2, &whole), record(1, &whole)].concat(),
        record(5, &Frame::default().written()),
    ];

    Fuzzer::of_bytes(seeds).each(|bytes| {
        let mut link = Link::new();
        let mut now = Instant::now();
        let mut heard_anything = false;

        for (sequence, plain) in records(bytes) {
            now += A_TURN;

            match link.heard(sequence, plain, now) {
                Heard::Messages(received) | Heard::Closed(received) => {
                    heard_anything = true;

                    assert!(
                        received
                            .iter()
                            .all(|received| received.channel != Channel::Reliable
                                || received.bytes.len() <= LARGEST_MESSAGE)
                    );
                }

                Heard::Replayed | Heard::Nonsense => {}
            }

            for (_, frame) in link.frames(now) {
                assert!(Frame::read(&frame).is_some());
            }
        }

        if heard_anything {
            Verdict::Taken
        } else {
            Verdict::refused_for(&Refusal::NoFrame)
        }
    });
}

#[test]
fn what_a_rendezvous_is_asked_and_told_in_any_bytes_is_read_as_it_was_written_or_refused() {
    let code = Code::of_chance(0xfeed);
    let seeds = [
        Asked::Host.written(),
        Asked::Join(code).written(),
        Told::Hosted(code).written(),
        Told::Meet {
            address: "198.51.100.2:5000".parse().expect("an address"),
            token: 6,
            calls: true,
            key: Key::of([9; KEY_BYTES]).public(),
        }
        .written(),
        Told::Meet {
            address: "[2001:db8::7]:5000".parse().expect("an address"),
            token: 6,
            calls: false,
            key: Key::of([9; KEY_BYTES]).public(),
        }
        .written(),
    ];

    Fuzzer::of_bytes(seeds).each(|bytes| {
        let asked = Asked::read(bytes);
        let told = Told::read(bytes);

        if let Some(asked) = asked {
            assert_eq!(asked.written(), bytes);
        }

        if let Some(told) = told {
            assert_eq!(told.written(), bytes);
        }

        if asked.is_some() || told.is_some() {
            Verdict::Taken
        } else {
            Verdict::refused_for(&Refusal::NoWord)
        }
    });
}

#[test]
fn a_key_of_any_bytes_is_a_key_or_refused() {
    Fuzzer::of_bytes([[7; KEY_BYTES]]).each(|bytes| match Key::from_bytes(bytes) {
        Some(key) => {
            assert_eq!(Key::of(*key.private()).public(), key.public());
            Verdict::Taken
        }

        None => Verdict::refused_for(&Refusal::NotAKey),
    });
}

#[test]
fn an_endpoint_given_any_datagram_keeps_no_more_than_one_caller_of_it() {
    let calling = Key::of([3; KEY_BYTES]);
    let mut endpoint = Endpoint::bind(
        "127.0.0.1:0".parse().expect("an address"),
        Key::of([4; KEY_BYTES]),
    )
    .expect("bound");
    let from = "127.0.0.1:9".parse().expect("an address");
    let now = Instant::now();
    let mut handshake = snow::Builder::new(crate::PATTERN.parse().expect("a pattern"))
        .local_private_key(calling.private())
        .and_then(snow::Builder::build_initiator)
        .expect("a handshake");
    let mut first = [0; 128];

    let length = handshake.write_message(&[], &mut first).expect("written");

    endpoint.secret = [0; KEY_BYTES];
    endpoint.born = now;

    let cookie = endpoint.cookie_for(&Path::Direct(from), now, 0);
    let hello = Datagram::Hello {
        calling: 3,
        cookie: Some(cookie),
        noise: &first[..length],
    }
    .written();

    let seeds = datagrams().into_iter().chain([hello]);

    Fuzzer::of_bytes(seeds).each(|bytes| {
        let mut endpoint = Endpoint::bind(
            "127.0.0.1:0".parse().expect("an address"),
            Key::of([4; KEY_BYTES]),
        )
        .expect("bound");
        let mut events = Vec::new();

        endpoint.secret = [0; KEY_BYTES];
        endpoint.born = now;
        endpoint.heard(bytes, from, now, &mut events);
        endpoint.heard(bytes, from, now, &mut events);

        assert!(endpoint.peers.len() <= 1);
        assert!(events.is_empty());

        if Datagram::read(bytes).is_some() {
            Verdict::Taken
        } else {
            Verdict::refused_for(&Refusal::NothingHeard)
        }
    });
}
