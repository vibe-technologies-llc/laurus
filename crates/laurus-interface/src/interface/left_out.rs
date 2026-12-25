use std::{cmp::Reverse, collections::BinaryHeap};

use bevy_ecs::entity::{Entity, EntityHashMap, EntityHashSet};
use laurus_scene::Id;

use super::gathered::{gone_through, stands_before};

pub(super) const MOST_BLOCKS: usize = 1 << 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LeftOut {
    pub blocks: usize,
    pub most: usize,
}

pub(super) struct Hanging {
    pub of: Entity,
    pub rank: i32,
    pub stands_by: Option<[Id; 2]>,
}

pub(super) fn left_out(
    mut all: Vec<Hanging>,
    held_by: impl Fn(Entity, &EntityHashMap<usize>) -> Option<usize>,
    most: usize,
) -> EntityHashSet {
    all.sort_by(|one, other| {
        stands_before(
            (one.rank, &one.stands_by, one.of),
            (other.rank, &other.stands_by, other.of),
        )
    });

    let places: EntityHashMap<usize> = all
        .iter()
        .enumerate()
        .map(|(place, one)| (one.of, place))
        .collect();
    let the_screen = all.len();
    let mut lists = vec![Vec::new(); all.len() + 1];

    for (place, one) in all.iter().enumerate() {
        lists[held_by(one.of, &places).unwrap_or(the_screen)].push(place);
    }

    let mut longest: BinaryHeap<(usize, Reverse<usize>)> = lists
        .iter()
        .enumerate()
        .filter(|(_, rows)| !rows.is_empty())
        .map(|(list, rows)| (rows.len(), Reverse(list)))
        .collect();
    let mut is_out = vec![false; all.len() + 1];
    let mut left = all.len();

    while left > most
        && let Some((_, Reverse(list))) = longest.pop()
    {
        if is_out[list] {
            continue;
        }

        let Some(last) = lists[list].pop() else {
            continue;
        };

        for one in gone_through(&[last], |block| &lists[block][..]) {
            is_out[one] = true;
            left -= 1;
        }

        longest.push((lists[list].len(), Reverse(list)));
    }

    all.iter()
        .zip(is_out)
        .filter(|(_, is_out)| *is_out)
        .map(|(one, _)| one.of)
        .collect()
}
