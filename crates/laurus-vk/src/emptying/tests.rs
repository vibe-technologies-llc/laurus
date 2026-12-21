use std::collections::BTreeSet;

use super::{Divided, Resident, to_empty};
use crate::spans::Spans;

const BLOCK: u64 = 1000;
const ALIGNMENT: u64 = 10;

struct Held {
    spans: Spans,
    residents: Vec<Resident>,
}

fn holding(block: usize, sizes: &[u64]) -> Held {
    let mut spans = Spans::of(BLOCK);

    let residents = sizes
        .iter()
        .map(|bytes| {
            let span = spans.take(*bytes, ALIGNMENT).expect("room in the block");

            Resident {
                block,
                offset: span.offset(),
                bytes: span.bytes(),
                alignment: ALIGNMENT,
            }
        })
        .collect();

    Held { spans, residents }
}

fn of_one_kind(held: &[Held]) -> Vec<Option<Divided<'_>>> {
    held.iter()
        .map(|held| {
            Some(Divided {
                kind: 0,
                spans: &held.spans,
            })
        })
        .collect()
}

fn all_of(held: &[Held]) -> Vec<Resident> {
    held.iter()
        .flat_map(|held| held.residents.iter().copied())
        .collect()
}

#[test]
fn a_block_holding_one_small_thing_among_freed_ones_is_emptied_into_another() {
    let held = [holding(0, &[600]), holding(1, &[100])];

    let emptied = to_empty(&of_one_kind(&held), &all_of(&held));

    assert_eq!(emptied, BTreeSet::from([1]));
}

#[test]
fn a_block_holding_anything_that_cannot_be_moved_is_left() {
    let held = [holding(0, &[600]), holding(1, &[100, 50])];

    let movable = &held[1].residents[..1];

    assert!(to_empty(&of_one_kind(&held), movable).is_empty());
}

#[test]
fn a_block_a_quarter_used_or_more_is_left() {
    let held = [holding(0, &[300]), holding(1, &[250])];

    let emptied = to_empty(&of_one_kind(&held), &held[1].residents);

    assert!(emptied.is_empty());
}

#[test]
fn what_has_nowhere_else_to_go_stays_where_it_is() {
    let full = [holding(0, &[950]), holding(1, &[100])];
    let alone = [holding(0, &[100])];

    assert!(to_empty(&of_one_kind(&full), &all_of(&full)).is_empty());
    assert!(to_empty(&of_one_kind(&alone), &all_of(&alone)).is_empty());
}

#[test]
fn two_mostly_empty_blocks_are_not_emptied_into_each_other() {
    let held = [holding(0, &[150]), holding(1, &[100])];

    let emptied = to_empty(&of_one_kind(&held), &all_of(&held));

    assert_eq!(emptied, BTreeSet::from([1]));
}

#[test]
fn the_room_one_move_takes_is_not_counted_on_by_another() {
    let held = [holding(0, &[700]), holding(1, &[200]), holding(2, &[150])];

    let emptied = to_empty(&of_one_kind(&held), &all_of(&held));

    assert_eq!(emptied, BTreeSet::from([2]));
}

#[test]
fn nothing_is_moved_into_a_block_of_another_kind_or_one_that_is_not_divided() {
    let held = [holding(0, &[100]), holding(1, &[]), holding(2, &[])];

    let blocks = [
        Some(Divided {
            kind: 0,
            spans: &held[0].spans,
        }),
        Some(Divided {
            kind: 1,
            spans: &held[1].spans,
        }),
        None,
    ];

    assert!(to_empty(&blocks, &all_of(&held)).is_empty());
}

#[test]
fn a_thing_named_twice_is_counted_once() {
    let held = [holding(0, &[600]), holding(1, &[100])];

    let twice = [held[1].residents.clone(), held[1].residents.clone()].concat();

    assert_eq!(to_empty(&of_one_kind(&held), &twice), BTreeSet::from([1]));
}

#[test]
fn every_thing_of_a_block_must_find_room_elsewhere_for_it_to_be_emptied() {
    let held = [holding(0, &[880]), holding(1, &[100, 100])];

    let emptied = to_empty(&of_one_kind(&held), &all_of(&held));

    assert!(emptied.is_empty());
}
