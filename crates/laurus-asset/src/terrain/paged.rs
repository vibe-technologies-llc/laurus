use std::{collections::HashSet, sync::Arc};

use laurus_core::span;
use rayon::prelude::*;

const ACROSS_A_PAGE: u32 = 1 << PAGE_BITS;
const PAGE_BITS: u32 = 6;
const KEPT_AT_AN_EDGE: u32 = 8;
const IN_A_PAGE: usize = (ACROSS_A_PAGE * ACROSS_A_PAGE) as usize;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Area {
    pub least: [u32; 2],
    pub most: [u32; 2],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Paged<T> {
    wide: u32,
    deep: u32,
    pages_wide: u32,
    pages: Vec<Arc<[T]>>,
}

impl Area {
    pub const fn whole(wide: u32, deep: u32) -> Self {
        Self {
            least: [0; 2],
            most: [wide.saturating_sub(1), deep.saturating_sub(1)],
        }
    }

    #[must_use]
    pub fn with(self, other: Self) -> Self {
        Self {
            least: [0, 1].map(|axis| self.least[axis].min(other.least[axis])),
            most: [0, 1].map(|axis| self.most[axis].max(other.most[axis])),
        }
    }

    pub fn of_both(one: Option<Self>, other: Option<Self>) -> Option<Self> {
        match (one, other) {
            (Some(one), Some(other)) => Some(one.with(other)),
            (one, other) => one.or(other),
        }
    }

    #[must_use]
    pub fn wider_by(self, by: u32) -> Self {
        Self {
            least: self.least.map(|least| least.saturating_sub(by)),
            most: self.most.map(|most| most.saturating_add(by)),
        }
    }

    pub fn touches(self, other: Self) -> bool {
        (0..2).all(|axis| {
            self.least[axis] <= other.most[axis] && other.least[axis] <= self.most[axis]
        })
    }

    #[must_use]
    pub fn within(self, wide: u32, deep: u32) -> Self {
        let last = [wide, deep].map(|side| side.saturating_sub(1));

        Self {
            least: [0, 1].map(|axis| self.least[axis].min(last[axis])),
            most: [0, 1].map(|axis| self.most[axis].min(last[axis])),
        }
    }

    #[must_use]
    pub fn in_steps_of(self, step: u32) -> Self {
        Self {
            least: self.least.map(|least| least / step),
            most: self.most.map(|most| most / step),
        }
    }

    pub fn holds(self, x: u32, z: u32) -> bool {
        (self.least[0]..=self.most[0]).contains(&x) && (self.least[1]..=self.most[1]).contains(&z)
    }

    pub fn all(self) -> impl Iterator<Item = (u32, u32)> {
        (self.least[1]..=self.most[1])
            .flat_map(move |z| (self.least[0]..=self.most[0]).map(move |x| (x, z)))
    }
}

fn page_of<T: Copy + Default>(
    [wide, deep]: [u32; 2],
    [page_x, page_z]: [u32; 2],
    value: impl Fn(u32, u32) -> T,
) -> Arc<[T]> {
    Area::whole(ACROSS_A_PAGE, ACROSS_A_PAGE)
        .all()
        .map(|(x, z)| (page_x * ACROSS_A_PAGE + x, page_z * ACROSS_A_PAGE + z))
        .map(|(x, z)| {
            if x < wide && z < deep {
                value(x, z)
            } else {
                T::default()
            }
        })
        .collect()
}

impl<T: Copy + Default + PartialEq + Send + Sync> Paged<T> {
    pub fn made(wide: u32, deep: u32, value: impl Fn(u32, u32) -> T + Sync) -> Self {
        let [pages_wide, pages_deep] = [wide, deep].map(|side| side.div_ceil(ACROSS_A_PAGE));

        Self {
            wide,
            deep,
            pages_wide,
            pages: (0..pages_wide * pages_deep)
                .into_par_iter()
                .map_init(
                    || span("fill pages"),
                    |_, page| page_of([wide, deep], [page % pages_wide, page / pages_wide], &value),
                )
                .collect(),
        }
    }

    pub fn filled(wide: u32, deep: u32, value: T) -> Self {
        let [pages_wide, pages_deep] = [wide, deep].map(|side| side.div_ceil(ACROSS_A_PAGE));
        let whole: Arc<[T]> = Arc::from(vec![value; IN_A_PAGE]);

        let pages = Area::whole(pages_wide, pages_deep)
            .all()
            .map(|(x, z)| {
                if (x + 1) * ACROSS_A_PAGE <= wide && (z + 1) * ACROSS_A_PAGE <= deep {
                    Arc::clone(&whole)
                } else {
                    page_of([wide, deep], [x, z], |_, _| value)
                }
            })
            .collect();

        Self {
            wide,
            deep,
            pages_wide,
            pages,
        }
    }

    pub const fn wide(&self) -> u32 {
        self.wide
    }

    pub const fn deep(&self) -> u32 {
        self.deep
    }

    pub fn at(&self, x: u32, z: u32) -> T {
        let [page, within] = self.place_of(x, z);

        self.pages[page][within]
    }

    const fn place_of(&self, x: u32, z: u32) -> [usize; 2] {
        const WITHIN: u32 = ACROSS_A_PAGE - 1;

        [
            ((z >> PAGE_BITS) * self.pages_wide + (x >> PAGE_BITS)) as usize,
            ((z & WITHIN) << PAGE_BITS | (x & WITHIN)) as usize,
        ]
    }

    fn area_of(&self, page: usize) -> Area {
        let least = [
            page as u32 % self.pages_wide * ACROSS_A_PAGE,
            page as u32 / self.pages_wide * ACROSS_A_PAGE,
        ];

        Area {
            least,
            most: least.map(|least| least + ACROSS_A_PAGE - 1),
        }
        .within(self.wide, self.deep)
    }

    #[must_use]
    pub fn with(&self, area: Area, value: impl Fn(u32, u32) -> T + Sync) -> Self {
        let pages: Vec<u32> = area
            .within(self.wide, self.deep)
            .in_steps_of(ACROSS_A_PAGE)
            .all()
            .map(|(x, z)| z * self.pages_wide + x)
            .collect();

        let remade: Vec<(usize, Arc<[T]>)> = pages
            .into_par_iter()
            .map(|page| {
                let page = page as usize;
                let held = self.area_of(page);

                let mut values = self.pages[page].to_vec();

                for (x, z) in held.all().filter(|(x, z)| area.holds(*x, *z)) {
                    values[self.place_of(x, z)[1]] = value(x, z);
                }

                (page, values.into())
            })
            .collect();

        let mut with = self.clone();

        for (page, values) in remade {
            with.pages[page] = values;
        }

        with
    }

    #[must_use]
    pub fn only_at_the_edge(&self, toward: [i32; 2]) -> Self {
        let blank: Arc<[T]> = Arc::from(vec![T::default(); IN_A_PAGE]);
        let across = [self.wide, self.deep];

        let is_at_it = |held: Area| {
            (0..2).all(|axis| match toward[axis] {
                0 => true,
                toward if toward < 0 => held.least[axis] < KEPT_AT_AN_EDGE,
                _ => held.most[axis] + KEPT_AT_AN_EDGE >= across[axis],
            })
        };

        Self {
            pages: self
                .pages
                .iter()
                .enumerate()
                .map(|(page, held)| {
                    Arc::clone(if is_at_it(self.area_of(page)) {
                        held
                    } else {
                        &blank
                    })
                })
                .collect(),
            ..*self
        }
    }

    pub fn differs_in(&self, other: &Self) -> Option<Area> {
        if (self.wide, self.deep) != (other.wide, other.deep) {
            return Some(Area::whole(self.wide, self.deep));
        }

        self.differs_where(
            |page| Arc::ptr_eq(&self.pages[page], &other.pages[page]),
            |page, within| other.pages[page][within],
        )
    }

    pub fn differs_from(&self, value: T) -> Option<Area> {
        self.differs_where(|_| false, |_, _| value)
    }

    fn differs_where(
        &self,
        is_the_same: impl Fn(usize) -> bool + Sync,
        wanted: impl Fn(usize, usize) -> T + Sync,
    ) -> Option<Area> {
        (0..self.pages.len())
            .into_par_iter()
            .filter(|page| !is_the_same(*page))
            .filter_map(|page| {
                self.area_of(page)
                    .all()
                    .filter(|(x, z)| {
                        let [page, within] = self.place_of(*x, *z);

                        self.pages[page][within] != wanted(page, within)
                    })
                    .map(|(x, z)| Area {
                        least: [x, z],
                        most: [x, z],
                    })
                    .reduce(Area::with)
            })
            .reduce_with(Area::with)
    }

    pub fn bytes(&self) -> usize {
        let pages: HashSet<*const T> = self.pages.iter().map(|page| page.as_ptr()).collect();

        self.pages.len() * size_of::<Arc<[T]>>() + pages.len() * IN_A_PAGE * size_of::<T>()
    }

    pub fn bytes_apart(&self, other: &Self) -> usize {
        let held = |paged: &Self| paged.pages.len() * size_of::<Arc<[T]>>();
        let page = IN_A_PAGE * size_of::<T>();

        if self.pages.len() != other.pages.len() {
            return held(self) + held(other) + (self.pages.len() + other.pages.len()) * page;
        }

        let apart = self
            .pages
            .iter()
            .zip(&other.pages)
            .filter(|(one, other)| !Arc::ptr_eq(one, other))
            .count();

        held(self) + held(other) + apart * page * 2
    }
}

#[cfg(test)]
mod tests {
    use super::{Area, Paged};

    const AREA: Area = Area {
        least: [60, 3],
        most: [130, 64],
    };

    #[test]
    fn a_part_made_anew_leaves_the_rest_shared_and_is_found_again() {
        let before = Paged::made(200, 70, |x, z| x * 1000 + z);

        let after = before.with(AREA, |x, z| x + z + 1_000_000);

        for z in 0..70 {
            for x in 0..200 {
                let wanted = if AREA.holds(x, z) {
                    x + z + 1_000_000
                } else {
                    before.at(x, z)
                };

                assert_eq!(after.at(x, z), wanted);
            }
        }

        assert_eq!(after.differs_in(&before), Some(AREA));
        assert_eq!(after.differs_in(&after.clone()), None);
        assert_eq!(after.with(AREA, |x, z| before.at(x, z)), before);
        assert!(after.bytes_apart(&before) < before.bytes_apart(&Paged::filled(1, 1, 0)) * 2);
    }

    #[test]
    fn a_sheet_of_one_value_differs_from_it_only_where_it_was_changed() {
        let filled = Paged::filled(100, 100, 7_u16);
        let area = Area {
            least: [99, 99],
            most: [99, 99],
        };

        assert_eq!(filled.differs_from(7), None);
        assert_eq!(filled.with(area, |_, _| 8).differs_from(7), Some(area));
        assert_eq!(
            filled.differs_in(&Paged::filled(100, 101, 7)),
            Some(Area::whole(100, 100))
        );
        assert_eq!(filled, Paged::made(100, 100, |_, _| 7).with(area, |_, _| 7));
    }
}
