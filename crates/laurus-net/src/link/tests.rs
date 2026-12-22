use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

use super::{Heard, Link, Received};
use crate::{
    error::Error,
    wire::{Channel, LARGEST_MESSAGE, PART_BYTES},
};

const A_TURN: Duration = Duration::from_millis(10);
const DATAGRAMS_A_SOCKET_HOLDS: usize = 90;

struct Dice(u64);

impl Dice {
    fn roll(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.0 >> 33
    }

    fn one_in(&mut self, count: u64) -> bool {
        self.roll().is_multiple_of(count)
    }
}

fn heard_by(link: &mut Link, frames: Vec<(u64, Vec<u8>)>, now: Instant) -> Vec<Received> {
    frames
        .into_iter()
        .flat_map(
            |(sequence, plain)| match link.heard(sequence, &plain, now) {
                Heard::Messages(received) | Heard::Closed(received) => received,
                Heard::Replayed | Heard::Nonsense => Vec::new(),
            },
        )
        .collect()
}

fn message(number: usize) -> Vec<u8> {
    let length = match number % 7 {
        0 => 3 * PART_BYTES + 17,
        3 => 0,
        _ => number * 13 % 900,
    };

    (0..length).map(|at| (at + number) as u8).collect()
}

#[test]
fn what_is_sent_on_every_channel_is_heard_on_it() {
    let now = Instant::now();
    let mut one = Link::new();
    let mut other = Link::new();

    one.send(Channel::Unreliable, b"where").expect("sent");
    one.send(Channel::Sequenced, b"forward").expect("sent");
    one.send(Channel::Reliable, &vec![5; 3000]).expect("sent");

    let frames = one.frames(now);
    let heard = heard_by(&mut other, frames, now);

    assert!(heard.contains(&Received {
        channel: Channel::Unreliable,
        bytes: b"where".to_vec()
    }));
    assert!(heard.contains(&Received {
        channel: Channel::Sequenced,
        bytes: b"forward".to_vec()
    }));
    assert!(heard.contains(&Received {
        channel: Channel::Reliable,
        bytes: vec![5; 3000]
    }));
}

#[test]
fn over_a_link_that_drops_and_reorders_what_must_arrive_arrives_whole_and_in_order() {
    let mut now = Instant::now();
    let mut dice = Dice(7);
    let mut one = Link::new();
    let mut other = Link::new();
    let sent: Vec<Vec<u8>> = (0..300).map(message).collect();
    let mut heard = Vec::new();

    for bytes in &sent {
        one.send(Channel::Reliable, bytes).expect("sent");
    }

    for _ in 0..3000 {
        let mut going = one.frames(now);
        let mut coming = other.frames(now);

        going.retain(|_| !dice.one_in(5));
        coming.retain(|_| !dice.one_in(5));

        if going.len() > 1 && dice.one_in(2) {
            going.swap(0, 1);
            going.reverse();
        }

        heard.extend(
            heard_by(&mut other, going, now)
                .into_iter()
                .map(|received| received.bytes),
        );
        heard_by(&mut one, coming, now);
        now += A_TURN;

        if heard.len() == sent.len() {
            break;
        }
    }

    assert_eq!(heard.len(), sent.len());
    assert!(heard == sent);
}

#[test]
fn many_large_messages_arrive_and_little_of_them_twice_where_a_socket_holds_few_datagrams() {
    let mut now = Instant::now();
    let mut one = Link::new();
    let mut other = Link::new();
    let mut heard = 0;
    let mut stale_heard = 0;
    let mut sent = 0;

    for number in 0..16 {
        one.send(Channel::Reliable, &vec![number; 48 << 10])
            .expect("sent");
    }

    assert_eq!(one.bytes_ahead(), 16 * (48 << 10));

    for _ in 0..200 {
        one.send(Channel::Unreliable, b"where").expect("sent");

        let mut going = one.frames(now);

        sent += going.iter().map(|(_, plain)| plain.len()).sum::<usize>();
        going.truncate(DATAGRAMS_A_SOCKET_HOLDS);

        for received in heard_by(&mut other, going, now) {
            match received.channel {
                Channel::Reliable => heard += 1,
                Channel::Unreliable | Channel::Sequenced => stale_heard += 1,
            }
        }

        let coming = other.frames(now);

        heard_by(&mut one, coming, now);
        now += A_TURN;
    }

    assert_eq!(heard, 16);
    assert_eq!(stale_heard, 200);
    assert!(sent < 17 * (48 << 10), "{sent}");
    assert_eq!(one.bytes_ahead(), 0);
}

#[test]
fn what_must_arrive_is_sent_no_more_once_it_is_heard_however_far_the_other_is() {
    for turns_away in [1, 8, 30] {
        let mut now = Instant::now();
        let mut one = Link::new();
        let mut other = Link::new();
        let mut on_the_way = VecDeque::from(vec![(Vec::new(), Vec::new()); turns_away]);
        let mut heard = 0;
        let mut sent = 0;

        for turn in 0..400 {
            if turn < 100 {
                one.send(Channel::Reliable, &[7; 900]).expect("sent");
            }

            let going = one.frames(now);

            if turn >= 300 {
                sent += going.iter().map(|(_, plain)| plain.len()).sum::<usize>();
            }

            on_the_way.push_back((going, other.frames(now)));

            let (going, coming) = on_the_way.pop_front().expect("something");

            heard += heard_by(&mut other, going, now).len();
            heard_by(&mut one, coming, now);
            now += A_TURN;
        }

        assert_eq!(heard, 100);
        assert_eq!(one.bytes_ahead(), 0, "{turns_away}");
        assert!(sent < 900, "{turns_away}: {sent}");
    }
}

#[test]
fn a_frame_heard_twice_is_heard_once() {
    let now = Instant::now();
    let mut one = Link::new();
    let mut other = Link::new();

    one.send(Channel::Unreliable, b"once").expect("sent");

    let frames = one.frames(now);
    let (sequence, plain) = frames[0].clone();

    assert!(
        matches!(other.heard(sequence, &plain, now), Heard::Messages(received) if received.len() == 1)
    );
    assert_eq!(other.heard(sequence, &plain, now), Heard::Replayed);
    assert_eq!(other.heard(0, &plain, now), Heard::Replayed);
}

#[test]
fn a_sequence_at_the_end_of_its_count_is_heard_once_and_what_falls_behind_it_never() {
    let now = Instant::now();
    let mut one = Link::new();
    let mut other = Link::new();

    one.send(Channel::Unreliable, b"last").expect("sent");

    let frames = one.frames(now);
    let (_, plain) = frames[0].clone();

    assert!(matches!(
        other.heard(u64::MAX, &plain, now),
        Heard::Messages(_)
    ));
    assert_eq!(other.heard(u64::MAX, &plain, now), Heard::Replayed);
    assert_eq!(other.heard(1, &plain, now), Heard::Replayed);
}

#[test]
fn what_says_where_one_is_is_heard_only_if_it_is_newer() {
    let now = Instant::now();
    let mut one = Link::new();
    let mut other = Link::new();

    one.send(Channel::Sequenced, b"first").expect("sent");

    let first = one.frames(now);

    one.send(Channel::Sequenced, b"second").expect("sent");

    let second = one.frames(now);
    let late = heard_by(&mut other, second, now);
    let older = heard_by(&mut other, first, now);

    assert_eq!(late.len(), 1);
    assert!(older.is_empty());
}

#[test]
fn a_message_larger_than_a_channel_takes_is_refused() {
    let mut link = Link::new();

    let unreliable = link.send(Channel::Unreliable, &vec![0; PART_BYTES + 1]);
    let reliable = link.send(Channel::Reliable, &vec![0; LARGEST_MESSAGE + 1]);

    assert!(matches!(unreliable, Err(Error::TooLarge { .. })));
    assert!(matches!(reliable, Err(Error::TooLarge { .. })));
    assert!(
        link.send(Channel::Reliable, &vec![0; LARGEST_MESSAGE])
            .is_ok()
    );
}

#[test]
fn a_quiet_link_still_says_it_is_there_and_answers_what_must_arrive() {
    let now = Instant::now();
    let mut one = Link::new();
    let mut other = Link::new();

    assert_eq!(one.frames(now).len(), 1);
    assert!(one.frames(now).is_empty());

    one.send(Channel::Reliable, b"tell me").expect("sent");

    let frames = one.frames(now);

    heard_by(&mut other, frames, now);

    assert_eq!(other.frames(now).len(), 1);
}
