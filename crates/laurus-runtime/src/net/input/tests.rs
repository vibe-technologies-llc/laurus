use laurus_input::{FromAfar, Player, Word};

use super::{FARTHEST, Garbled, Holds, MOST_ACTIONS, ROOM, read, seat_read, seat_written, written};

fn holds(actions: &[(&str, FromAfar)]) -> Holds {
    actions
        .iter()
        .map(|(action, from)| (Word::from((*action).to_owned()), *from))
        .collect()
}

const fn hop(held: bool, presses: u8, by: [f32; 2]) -> FromAfar {
    FromAfar { held, presses, by }
}

fn entry(name: &[u8], flags: u8, presses: u8, by: &[f32]) -> Vec<u8> {
    let mut entry = vec![u8::try_from(name.len()).expect("a short name")];

    entry.extend_from_slice(name);
    entry.extend_from_slice(&[flags, presses]);

    for part in by {
        entry.extend_from_slice(&part.to_le_bytes());
    }

    entry
}

fn message(entries: &[Vec<u8>]) -> Vec<u8> {
    let mut message = vec![u8::try_from(entries.len()).expect("few entries")];

    for entry in entries {
        message.extend_from_slice(entry);
    }

    message
}

#[test]
fn what_is_held_is_read_back_as_it_was_written() {
    let held = holds(&[
        ("hop", hop(true, 7, [0.0; 2])),
        ("go", hop(true, 1, [-0.5, 0.25])),
        ("pace", hop(false, 255, [0.0; 2])),
    ]);

    let written = written(&held);

    assert_eq!(written.left_out, 0);
    assert_eq!(read(&written.bytes), Ok(held));
}

#[test]
fn what_cannot_be_told_is_left_out_and_what_is_beyond_bounds_is_brought_within_them() {
    let long = "a".repeat(65);
    let many: Vec<String> = (0..=MOST_ACTIONS).map(|n| format!("a{n}")).collect();
    let mut beyond = holds(&[
        ("far", hop(true, 0, [f32::INFINITY, -1.0e9])),
        ("lost", hop(true, 0, [f32::NAN, 0.0])),
        ("Not A Word", hop(true, 0, [0.0; 2])),
    ]);

    beyond.insert(Word::from(long), hop(true, 0, [0.0; 2]));

    let read_back = read(&written(&beyond).bytes).expect("what was written");
    let crowded = written(
        &many
            .iter()
            .map(|name| (Word::from(name.clone()), hop(true, 1, [0.5, 0.5])))
            .collect(),
    );

    assert_eq!(written(&beyond).left_out, 2);
    assert_eq!(read_back.len(), 2);
    assert_eq!(read_back["far"].by, [0.0, -FARTHEST]);
    assert_eq!(read_back["lost"].by, [0.0; 2]);
    assert!(crowded.left_out > 0);
    assert!(crowded.bytes.len() <= ROOM);
    assert!(read(&crowded.bytes).is_ok());
}

#[test]
fn broken_input_is_refused_for_what_is_wrong_with_it() {
    let hop = entry(b"hop", 1, 0, &[]);
    let refused = [
        (vec![0; ROOM + 1], Garbled::TooLong { bytes: ROOM + 1 }),
        (Vec::new(), Garbled::Short),
        (vec![1, 3, b'h'], Garbled::Short),
        (vec![65], Garbled::TooMany { actions: 65 }),
        (
            message(&[entry(b"", 0, 0, &[])]),
            Garbled::NameLength { bytes: 0 },
        ),
        (
            message(&[entry(&[b'a'; 65], 0, 0, &[])]),
            Garbled::NameLength { bytes: 65 },
        ),
        (message(&[entry(b"Hop", 0, 0, &[])]), Garbled::NotAWord),
        (
            message(&[entry(&[0xff, 0xfe], 0, 0, &[])]),
            Garbled::NotAWord,
        ),
        (message(&[hop.clone(), hop.clone()]), Garbled::Twice),
        (message(&[entry(b"hop", 4, 0, &[])]), Garbled::Flags(4)),
        (
            message(&[entry(b"go", 2, 0, &[f32::NAN, 0.0])]),
            Garbled::NotFinite,
        ),
        (
            message(&[entry(b"go", 2, 0, &[0.0, 2.0e4])]),
            Garbled::TooFar,
        ),
        (message(&[entry(b"go", 2, 0, &[0.0])]), Garbled::Short),
        (
            [message(&[hop]), vec![9]].concat(),
            Garbled::Trailing { bytes: 1 },
        ),
    ];

    for (bytes, garbled) in refused {
        assert_eq!(read(&bytes), Err(garbled), "{bytes:?}");
    }
}

#[test]
fn a_seat_is_read_back_and_one_that_is_no_player_is_refused() {
    let two = Player::numbered(2);

    assert_eq!(seat_read(&seat_written(two)), Ok(two));
    assert_eq!(seat_read(&seat_written(None)), Ok(None));
    assert_eq!(seat_read(&[9]), Err(Garbled::NoSuchPlayer(9)));
    assert_eq!(seat_read(&[]), Err(Garbled::Short));
    assert_eq!(seat_read(&[1, 1]), Err(Garbled::Trailing { bytes: 1 }));
}
