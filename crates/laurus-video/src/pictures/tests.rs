use std::{io::Cursor, sync::Arc};

use laurus_core::av1::Kind;

use super::{Pictures, Step, Unfit};
use crate::reading::Reading;

const HIDDEN: &[u8] = include_bytes!("../../tests/hidden.webm");
const GRAINED: &[u8] = include_bytes!("../../tests/grained.webm");

struct Told {
    pictures: Pictures,
    packets: Vec<Vec<u8>>,
}

fn told(film: &'static [u8]) -> Told {
    let mut reading = Reading::of(Box::new(Cursor::new(film)), Some("webm")).expect("a film");
    let mut packets = Vec::new();

    while let Some(packet) = reading.next().expect("a packet") {
        packets.push(packet.data.into_vec());
    }

    Told {
        pictures: Pictures::of(reading.sequence()),
        packets,
    }
}

#[test]
fn every_packet_shows_one_picture_and_those_hidden_are_shown_later_by_name() {
    let Told {
        mut pictures,
        packets,
    } = told(HIDDEN);

    let steps: Vec<Vec<Step>> = packets
        .iter()
        .map(|packet| pictures.steps(packet).expect("steps"))
        .collect();
    let shown = steps.iter().map(|steps| {
        steps
            .iter()
            .filter(|step| match step {
                Step::Begins(_) => false,
                Step::Decodes(coded) => coded.picture.is_shown,
                Step::ShowsAgain(_) => true,
            })
            .count()
    });
    let hidden = steps
        .iter()
        .flatten()
        .filter(|step| matches!(step, Step::Decodes(coded) if !coded.picture.is_shown));
    let again = steps
        .iter()
        .flatten()
        .filter(|step| matches!(step, Step::ShowsAgain(_)));

    assert!(shown.clone().all(|shown| shown == 1));
    assert_eq!(shown.count(), 24);
    assert_eq!(hidden.count(), 10);
    assert_eq!(again.count(), 10);
}

#[test]
fn a_picture_is_kept_where_it_says_and_told_with_what_was_kept_before_it() {
    let Told {
        mut pictures,
        packets,
    } = told(HIDDEN);

    for packet in &packets {
        let steps = pictures.steps(packet).expect("steps");
        let decoded: Vec<_> = steps
            .iter()
            .filter_map(|step| match step {
                Step::Decodes(coded) => Some(coded),
                Step::Begins(_) | Step::ShowsAgain(_) => None,
            })
            .collect();

        assert!(decoded.iter().all(|coded| {
            coded.picture.kind == Kind::Key || coded.before.iter().all(Option::is_some)
        }));
        assert!(decoded.iter().all(|coded| {
            coded
                .before
                .iter()
                .flatten()
                .all(|before| !Arc::ptr_eq(before, &coded.picture))
        }));

        let Some(last) = decoded.last() else {
            continue;
        };

        assert!(pictures.held().iter().enumerate().all(|(slot, held)| {
            let is_the_last = held
                .as_ref()
                .is_some_and(|held| Arc::ptr_eq(held, &last.picture));

            is_the_last == (last.picture.refreshes >> slot & 1 == 1)
        }));
    }
}

#[test]
fn pictures_with_no_sequence_or_cut_short_are_not_told() {
    let Told { packets, .. } = told(GRAINED);
    let begins = || told(GRAINED).pictures;

    let without = begins().steps(&packets[1]).err();
    let half = begins().steps(&packets[0][..packets[0].len() / 2]).err();

    assert_eq!(without, Some(Unfit::WithoutASequence));
    assert_eq!(half, Some(Unfit::EndsEarly));
}
