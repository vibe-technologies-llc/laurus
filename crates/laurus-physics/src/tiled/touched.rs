use std::{collections::HashMap, mem};

use bevy_ecs::entity::Entity;
use rapier3d_f64::prelude::ColliderHandle;

use crate::impact::Impact;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum Touching {
    Tiles(Entity),
    Solid(ColliderHandle, Entity),
}

type Pair = [Touching; 2];
type Pieces = [ColliderHandle; 2];

#[derive(Default)]
pub struct TilesTouched {
    pieces: HashMap<Pieces, Pair>,
    many: HashMap<Pair, usize>,
    were: Vec<Noted>,
}

struct Noted {
    pair: Pair,
    was_touched: bool,
    was_taken_away: bool,
    impact: Impact,
}

pub struct Turned {
    pub pair: [Entity; 2],
    pub touches: bool,
    pub was_taken_away: bool,
    pub impact: Impact,
}

impl Touching {
    const fn whose(self) -> Entity {
        match self {
            Self::Tiles(entity) | Self::Solid(_, entity) => entity,
        }
    }
}

fn in_order(mut pieces: Pieces) -> Pieces {
    pieces.sort_by_key(|piece| piece.into_raw_parts());
    pieces
}

fn tiles_first([one, other]: Pair) -> Pair {
    match (one, other) {
        (Touching::Solid(..), Touching::Tiles(_)) => [other, one],

        (Touching::Tiles(map), Touching::Tiles(beside)) if beside.to_bits() < map.to_bits() => {
            [other, one]
        }

        _ => [one, other],
    }
}

impl TilesTouched {
    fn is_touched(&self, pair: &Pair) -> bool {
        self.many.contains_key(pair)
    }

    fn noted(&mut self, pair: Pair) -> &mut Noted {
        let place = self.were.iter().position(|noted| noted.pair == pair);

        let place = place.unwrap_or_else(|| {
            self.were.push(Noted {
                pair,
                was_touched: self.is_touched(&pair),
                was_taken_away: false,
                impact: Impact::default(),
            });

            self.were.len() - 1
        });

        &mut self.were[place]
    }

    pub fn begins(&mut self, pieces: Pieces, pair: Pair, impact: Impact) {
        let in_turn = tiles_first(pair);
        let impact = if in_turn == pair { impact } else { -impact };
        let noted = self.noted(in_turn);

        noted.impact = noted.impact.along_with(impact);

        if self.pieces.insert(in_order(pieces), in_turn).is_none() {
            *self.many.entry(in_turn).or_default() += 1;
        }
    }

    pub fn ends(&mut self, pieces: Pieces, is_taken_away: bool) {
        let Some(pair) = self.pieces.remove(&in_order(pieces)) else {
            return;
        };

        self.noted(pair).was_taken_away = is_taken_away;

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
            .map(|noted| (self.is_touched(&noted.pair), noted))
            .filter(|(touches, noted)| noted.was_touched != *touches)
            .map(|(touches, noted)| Turned {
                pair: noted.pair.map(Touching::whose),
                touches,
                was_taken_away: noted.was_taken_away,
                impact: noted.impact,
            })
            .collect()
    }
}
