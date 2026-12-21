use std::collections::{BTreeMap, BTreeSet};

use crate::spans::Spans;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Resident {
    pub block: usize,
    pub offset: u64,
    pub bytes: u64,
    pub alignment: u64,
}

#[derive(Clone, Copy)]
pub struct Divided<'a> {
    pub kind: u32,
    pub spans: &'a Spans,
}

fn residents_by_block(movable: &[Resident]) -> BTreeMap<usize, Vec<Resident>> {
    let mut by_block: BTreeMap<usize, Vec<Resident>> = BTreeMap::new();

    for resident in movable.iter().copied().collect::<BTreeSet<_>>() {
        by_block.entry(resident.block).or_default().push(resident);
    }

    by_block
}

fn emptiest_first(
    blocks: &[Option<Divided<'_>>],
    by_block: &BTreeMap<usize, Vec<Resident>>,
) -> Vec<usize> {
    let mut candidates: Vec<(u64, usize)> = by_block
        .iter()
        .filter_map(|(block, residents)| {
            let divided = blocks.get(*block).copied().flatten()?;
            let used = divided.spans.used_bytes();
            let moves_all_of_it =
                residents.iter().map(|resident| resident.bytes).sum::<u64>() == used;

            (moves_all_of_it && divided.spans.is_mostly_empty()).then_some((used, *block))
        })
        .collect();

    candidates.sort_unstable();
    candidates.into_iter().map(|(_, block)| block).collect()
}

pub fn to_empty(blocks: &[Option<Divided<'_>>], movable: &[Resident]) -> BTreeSet<usize> {
    let by_block = residents_by_block(movable);
    let mut free: Vec<Option<Spans>> = blocks
        .iter()
        .map(|block| block.map(|divided| divided.spans.trial()))
        .collect();
    let mut emptied = BTreeSet::new();
    let mut filled = BTreeSet::new();

    for block in emptiest_first(blocks, &by_block) {
        if filled.contains(&block) {
            continue;
        }

        let kind = blocks[block].map(|divided| divided.kind);
        let mut tried: Vec<Option<Spans>> = free
            .iter()
            .map(|spans| spans.as_ref().map(Spans::trial))
            .collect();
        let mut into = BTreeSet::new();

        let fits =
            by_block[&block].iter().all(|resident| {
                let taken = tried.iter_mut().zip(blocks).enumerate().find_map(
                    |(index, (spans, divided))| {
                        let receives = index != block
                            && !emptied.contains(&index)
                            && divided.map(|divided| divided.kind) == kind;
                        let spans = spans.as_mut().filter(|_| receives)?;

                        spans.take(resident.bytes, resident.alignment)?;

                        Some(index)
                    },
                );

                taken.map(|index| into.insert(index)).is_some()
            });

        if fits {
            free = tried;
            emptied.insert(block);
            filled.extend(into);
        }
    }

    emptied
}

#[cfg(test)]
mod tests;
