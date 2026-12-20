use std::cmp::Reverse;

use super::plan::Lived;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lying {
    pub stretch: usize,
    pub offset: u64,
    pub bytes: u64,
}

impl Lying {
    pub const fn end(self) -> u64 {
        self.offset.saturating_add(self.bytes)
    }

    pub const fn meets(self, other: Self) -> bool {
        self.stretch == other.stretch && self.offset < other.end() && other.offset < self.end()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wanted {
    pub lived: Lived,
    pub bytes: u64,
    pub alignment: u64,
    pub kind: u32,
}

impl Wanted {
    pub fn in_whole_pages_of(self, granularity: u64) -> Self {
        let page = granularity.max(1);

        Self {
            bytes: self.bytes.next_multiple_of(page),
            alignment: self.alignment.max(page),
            ..self
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Extent {
    pub kind: u32,
    pub bytes: u64,
    pub alignment: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Placing {
    pub lies: Vec<Lying>,
    pub stretches: Vec<Extent>,
}

fn lowest_gap_for(wanted: Wanted, alive_beside_it: impl Iterator<Item = Lying>) -> u64 {
    let mut offset: u64 = 0;
    let mut taken: Vec<Lying> = alive_beside_it.collect();

    taken.sort_by_key(|lying| lying.offset);

    for other in taken {
        if offset.saturating_add(wanted.bytes) <= other.offset {
            break;
        }

        offset = offset.max(other.end().next_multiple_of(wanted.alignment));
    }

    offset
}

impl Placing {
    pub fn of(wanted: &[Wanted], most: u64) -> Self {
        let mut placed: Vec<(usize, Lying)> = Vec::with_capacity(wanted.len());
        let mut stretches: Vec<Extent> = Vec::new();
        let mut largest_first: Vec<usize> = (0..wanted.len()).collect();

        largest_first.sort_by_key(|index| {
            let Wanted { lived, bytes, .. } = wanted[*index];

            (Reverse(bytes), lived.first, *index)
        });

        for index in largest_first {
            let one = wanted[index];

            let found = stretches.iter().enumerate().find_map(|(stretch, extent)| {
                if extent.kind != one.kind {
                    return None;
                }

                let alive_beside_it = placed
                    .iter()
                    .filter(|(other, lying)| {
                        lying.stretch == stretch && wanted[*other].lived.meets(one.lived)
                    })
                    .map(|(_, lying)| *lying);
                let offset = lowest_gap_for(one, alive_beside_it);

                (offset.checked_add(one.bytes)? <= most).then_some(Lying {
                    stretch,
                    offset,
                    bytes: one.bytes,
                })
            });

            let lying = found.unwrap_or_else(|| {
                stretches.push(Extent {
                    kind: one.kind,
                    bytes: 0,
                    alignment: 1,
                });

                Lying {
                    stretch: stretches.len() - 1,
                    offset: 0,
                    bytes: one.bytes,
                }
            });
            let extent = &mut stretches[lying.stretch];

            extent.bytes = extent.bytes.max(lying.end());
            extent.alignment = extent.alignment.max(one.alignment);
            placed.push((index, lying));
        }

        placed.sort_by_key(|(index, _)| *index);

        Self {
            lies: placed.into_iter().map(|(_, lying)| lying).collect(),
            stretches,
        }
    }
}

#[cfg(test)]
mod tests;
