use std::collections::BTreeMap;

use super::Nodes;
use crate::id::Id;

pub const ACROSS_A_COLUMN: f64 = 248.0;
pub const DOWN_A_ROW: f64 = 40.0;
pub const HEAD: f64 = 72.0;
pub const A_SOCKET: f64 = 20.0;

impl Nodes {
    fn columns(&self) -> BTreeMap<&Id, usize> {
        let mut columns: BTreeMap<&Id, usize> = self.each.keys().map(|id| (id, 0)).collect();

        for _ in 0..self.each.len() {
            let mut has_moved = false;

            for (id, node) in &self.each {
                let before = columns[id] + 1;

                for (_, wire) in node.wires() {
                    if let Some(column) = columns.get_mut(&wire.from)
                        && *column < before
                        && before < self.each.len()
                    {
                        *column = before;
                        has_moved = true;
                    }
                }
            }

            if !has_moved {
                break;
            }
        }

        columns
    }

    pub fn high(&self, id: &Id) -> f64 {
        self.get(id).map_or(HEAD, |node| {
            HEAD + A_SOCKET * node.sockets().len().max(node.outputs().len()) as f64
        })
    }

    pub fn laid(&self) -> BTreeMap<Id, [f64; 2]> {
        let below = self
            .each
            .iter()
            .filter_map(|(id, node)| Some(node.lies?[1] + self.high(id) + DOWN_A_ROW))
            .reduce(f64::max)
            .unwrap_or_default();
        let columns = self.columns();
        let last = columns.values().copied().max().unwrap_or_default();
        let mut downs: BTreeMap<usize, f64> = BTreeMap::new();

        self.each
            .iter()
            .map(|(id, node)| {
                let lies = node.lies.unwrap_or_else(|| {
                    let column = columns[id];
                    let down = downs.entry(column).or_insert(below);

                    let lies = [(last - column) as f64 * ACROSS_A_COLUMN, *down];

                    *down += self.high(id) + DOWN_A_ROW;
                    lies
                });

                (id.clone(), lies)
            })
            .collect()
    }
}
