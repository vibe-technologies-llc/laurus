use std::{collections::HashMap, mem};

use bevy_ecs::entity::Entity;
use rapier3d_f64::prelude::ColliderHandle;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum Touching {
    Tiles(Entity),
    Solid(ColliderHandle),
}

type Pair = [Touching; 2];
type Pieces = [ColliderHandle; 2];

#[derive(Default)]
pub struct TilesTouched {
    pieces: HashMap<Pieces, Pair>,
    many: HashMap<Pair, usize>,
    were: Vec<(Pair, bool)>,
}

pub struct Turned {
    pub pair: Pair,
    pub touches: bool,
}

fn in_order(mut pieces: Pieces) -> Pieces {
    pieces.sort_by_key(|piece| piece.into_raw_parts());
    pieces
}

fn tiles_first([one, other]: Pair) -> Pair {
    match (one, other) {
        (Touching::Solid(_), Touching::Tiles(_)) => [other, one],

        (Touching::Tiles(map), Touching::Tiles(beside)) if beside.to_bits() < map.to_bits() => {
            [other, one]
        }

        _ => [one, other],
    }
}

impl TilesTouched {
    pub fn hold(&self, pieces: Pieces) -> bool {
        self.pieces.contains_key(&in_order(pieces))
    }

    fn is_touched(&self, pair: &Pair) -> bool {
        self.many.contains_key(pair)
    }

    fn turns(&mut self, pair: Pair) {
        if self.were.iter().all(|(noted, _)| *noted != pair) {
            self.were.push((pair, self.is_touched(&pair)));
        }
    }

    pub fn begins(&mut self, pieces: Pieces, pair: Pair) {
        let pair = tiles_first(pair);

        self.turns(pair);

        if self.pieces.insert(in_order(pieces), pair).is_none() {
            *self.many.entry(pair).or_default() += 1;
        }
    }

    pub fn ends(&mut self, pieces: Pieces) {
        let Some(pair) = self.pieces.remove(&in_order(pieces)) else {
            return;
        };

        self.turns(pair);

        if let Some(many) = self.many.get_mut(&pair) {
            *many -= 1;

            if *many == 0 {
                self.many.remove(&pair);
            }
        }
    }

    pub fn takes_what_turned(&mut self) -> Vec<Turned> {
        mem::take(&mut self.were)
            .into_iter()
            .map(|(pair, were)| (pair, were, self.is_touched(&pair)))
            .filter(|(_, were, touches)| were != touches)
            .map(|(pair, _, touches)| Turned { pair, touches })
            .collect()
    }
}
