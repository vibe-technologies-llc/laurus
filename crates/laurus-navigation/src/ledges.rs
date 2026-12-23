use glam::{DVec2, DVec3};
use rerecast::Heightfield;

use crate::{
    link::{By, End, Sought},
    stride::Cells,
    tile::{Side, Tile},
};

pub(crate) const LEAPT_ACROSS_AT_MOST: f64 = 4.0;
pub const DROPPED_AT_MOST: f64 = 10.0;
pub(crate) const VAULTED_AT_MOST: f64 = 1.4;
pub(crate) const THICKEST_THAT_IS_VAULTED: f64 = 1.5;
pub(crate) const DROPPED_PAST_THE_EDGE: f64 = 0.75;
pub(crate) const ROOM_OVER_A_LEAP: f64 = 0.8;
const SHARE_OF_THE_HEIGHT_OVER_A_VAULT: f64 = 0.65;
pub(crate) const METRES_BETWEEN: f64 = 1.0;
const SHORTEST_SIDE: f64 = 0.25;
const ONE_KIND_WITHIN: f64 = 0.6;
const HEADED_ALIKE: f64 = 0.7;
pub(crate) const MOST_IN_A_TILE: usize = 256;
const FOUND_WITHIN: f64 = 0.35;

type Cell = [i32; 2];

#[derive(Clone, Copy, Debug)]
struct Filled {
    bottom: i32,
    top: i32,
    is_walkable: bool,
}

pub(crate) struct Columns {
    all: Spans,
    loose: Spans,
}

struct Spans {
    wide: Cell,
    begins: Vec<u32>,
    filled: Vec<Filled>,
}

#[derive(Clone, Copy)]
struct Over {
    ground: Option<Filled>,
    roof: i32,
}

struct Walker<'a> {
    columns: &'a Columns,
    cells: &'a Cells,
    origin: DVec3,
    around: Vec<Cell>,
}

struct Passed {
    stands_on: Option<Filled>,
    lowest: i32,
    highest: i32,
    roof: i32,
}

struct Going {
    lowest: i32,
    highest: i32,
    roof: i32,
    drops: Option<Landing>,
}

#[derive(Clone, Copy)]
struct Landing {
    at: DVec2,
    height: i32,
}

impl Columns {
    pub fn of(heights: &Heightfield, loose: &Heightfield) -> Self {
        let [all, loose] = [heights, loose].map(Spans::of);

        Self { all, loose }
    }

    fn over(&self, cell: Cell, highest: i32) -> Option<Over> {
        self.all.over(cell, highest)
    }

    fn is_loose_between(&self, cell: Cell, [lowest, highest]: [i32; 2]) -> bool {
        self.loose.at(cell).is_some_and(|column| {
            column
                .iter()
                .any(|filled| filled.top > lowest && filled.bottom <= highest)
        })
    }
}

impl Spans {
    fn of(heights: &Heightfield) -> Self {
        let wide = [heights.width, heights.height].map(i32::from);

        let mut begins = Vec::with_capacity(heights.spans.len() + 1);
        let mut filled = Vec::with_capacity(heights.spans.len());

        for column in &heights.spans {
            begins.push(filled.len() as u32);

            let mut next = *column;

            while let Some(key) = next {
                let span = heights.span(key);

                filled.push(Filled {
                    bottom: span.min.into(),
                    top: span.max.into(),
                    is_walkable: span.area.is_walkable(),
                });
                next = span.next;
            }
        }

        begins.push(filled.len() as u32);

        Self {
            wide,
            begins,
            filled,
        }
    }

    fn at(&self, [x, z]: Cell) -> Option<&[Filled]> {
        let [wide, deep] = self.wide;

        if !(0..wide).contains(&x) || !(0..deep).contains(&z) {
            return None;
        }

        let index = (x + z * wide) as usize;
        let [begins, ends] = [self.begins[index], self.begins[index + 1]];

        self.filled.get(begins as usize..ends as usize)
    }

    fn over(&self, cell: Cell, highest: i32) -> Option<Over> {
        let column = self.at(cell)?;
        let above = column.partition_point(|filled| filled.top <= highest);

        Some(Over {
            ground: above.checked_sub(1).map(|index| column[index]),
            roof: column.get(above).map_or(i32::MAX, |filled| filled.bottom),
        })
    }
}

fn around_a_foot(radius: u16) -> Vec<Cell> {
    let reach = i32::from(radius) + 1;

    (-reach..=reach)
        .flat_map(|z| (-reach..=reach).map(move |x| [x, z]))
        .filter(|[x, z]| x * x + z * z <= reach * reach)
        .collect()
}

impl Walker<'_> {
    fn cell(&self, at: DVec2) -> Cell {
        let border = f64::from(self.cells.border) * self.cells.across;

        ((at + border) / self.cells.across)
            .to_array()
            .map(|along| along.floor() as i32)
    }

    fn climb(&self) -> i32 {
        self.cells.climb.into()
    }

    fn tall(&self) -> i32 {
        self.cells.height.into()
    }

    fn rises(&self, metres: f64) -> i32 {
        (metres / self.cells.rise).round() as i32
    }

    fn stands_at(&self, at: DVec2, height: i32, highest: i32) -> bool {
        let [x, z] = self.cell(at);

        self.around.iter().all(|[aside, along]| {
            self.columns
                .over([x + aside, z + along], highest)
                .is_some_and(|over| {
                    let is_level = over
                        .ground
                        .is_some_and(|ground| (ground.top - height).abs() <= self.climb());

                    is_level && over.roof - height >= self.tall()
                })
        })
    }

    fn passes(&self, at: DVec2, aside: DVec2, from: i32, highest: i32) -> Option<Passed> {
        let crouched = (f64::from(self.tall()) * SHARE_OF_THE_HEIGHT_OVER_A_VAULT) as i32;
        let half = i32::from(self.cells.radius);

        let mut passed = Passed {
            stands_on: self.columns.over(self.cell(at), highest)?.ground,
            lowest: i32::MAX,
            highest: i32::MIN,
            roof: i32::MAX,
        };

        for cells in -half..=half {
            let beside = at + aside * f64::from(cells) * self.cells.across;
            let over = self.columns.over(self.cell(beside), highest)?;
            let top = over.ground.map_or(i32::MIN / 2, |ground| ground.top);
            let is_loose = self
                .columns
                .is_loose_between(self.cell(beside), [from + self.climb(), highest]);

            if is_loose || over.roof < (from + self.tall()).max(top + crouched) {
                return None;
            }

            passed.lowest = passed.lowest.min(top);
            passed.highest = passed.highest.max(top);
            passed.roof = passed.roof.min(over.roof);
        }

        Some(passed)
    }

    fn end(&self, landing: Landing) -> End {
        let level = f64::from(self.cells.climb + 2) * self.cells.rise;

        End {
            at: self.origin
                + DVec3::new(
                    landing.at.x,
                    f64::from(landing.height) * self.cells.rise,
                    landing.at.y,
                ),
            across: FOUND_WITHIN,
            below: level,
            above: level,
        }
    }

    fn found_past(&self, side: [DVec3; 2], share: f64, toward: DVec2) -> Vec<Sought> {
        let local = side[0].lerp(side[1], share) - self.origin;
        let begins = DVec2::new(local.x, local.z);
        let near = self.rises(local.y);

        let Some(ground) = self
            .columns
            .over(self.cell(begins), near + self.climb())
            .and_then(|over| over.ground)
            .filter(|ground| (ground.top - near).abs() <= self.climb() + 1)
        else {
            return Vec::new();
        };

        let from = ground.top;
        let highest = from + self.rises(VAULTED_AT_MOST);
        let wide = f64::from(self.cells.radius) * self.cells.across;
        let aside = toward.perp();
        let deepest = from - self.rises(DROPPED_AT_MOST) - self.climb();
        let steps = (LEAPT_ACROSS_AT_MOST / self.cells.across) as u32;

        let start = Landing {
            at: begins,
            height: from,
        };
        let sought = |to: Landing, by: By, over: i32| Sought {
            from: self.end(start),
            to: self.end(to),
            by,
            over: f64::from(over.max(0)) * self.cells.rise,
            costs: 0.0,
            goes_back: false,
            in_front_at: None,
        };

        let mut going = Going {
            lowest: from,
            highest: from,
            roof: i32::MAX,
            drops: None,
        };
        let mut found = Vec::new();

        for step in 1..=steps {
            let far = f64::from(step) * self.cells.across;
            let at = begins + toward * far;
            let Some(passed) = self.passes(at, aside, from, highest) else {
                break;
            };

            going.lowest = going.lowest.min(passed.lowest);
            going.highest = going.highest.max(passed.highest);
            going.roof = going.roof.min(passed.roof);

            let Some(lands_on) = passed.stands_on.filter(|ground| ground.is_walkable) else {
                continue;
            };
            let height = lands_on.top;

            if far < wide * 2.0 || height < deepest || !self.stands_at(at, height, highest) {
                continue;
            }

            let landing = Landing { at, height };
            let climb = self.climb();
            let rises = height - from;

            let is_over_a_gap = going.lowest < from.min(height) - climb;
            let is_over_something = going.highest > from.max(height) + climb;
            let has_room_to_leap = going.roof.saturating_sub(from + self.tall())
                >= self.rises(ROOM_OVER_A_LEAP) + rises.max(0);

            if rises < -climb && !is_over_something && !is_over_a_gap {
                if going.drops.is_none() && far <= wide * 2.0 + DROPPED_PAST_THE_EDGE {
                    going.drops = Some(landing);
                }

                continue;
            }

            if is_over_something {
                let is_thin = far <= wide * 2.0 + THICKEST_THAT_IS_VAULTED;

                if is_thin && !is_over_a_gap && rises.abs() <= climb {
                    found.push(sought(landing, By::Vault, going.highest - from));
                }

                break;
            }

            if is_over_a_gap {
                if has_room_to_leap {
                    found.push(sought(landing, By::Leap, rises));
                }

                break;
            }

            if rises > climb {
                found.push(sought(landing, By::Vault, rises));

                break;
            }
        }

        found.extend(going.drops.map(|landing| sought(landing, By::Drop, 0)));
        found
    }
}

fn is_told_already(told: &[Sought], another: &Sought) -> bool {
    let heads = |sought: &Sought| {
        let along = sought.to.at - sought.from.at;

        DVec2::new(along.x, along.z).normalize_or_zero()
    };

    told.iter().any(|sought| {
        sought.by == another.by
            && sought.from.at.distance(another.from.at) < ONE_KIND_WITHIN
            && heads(sought).dot(heads(another)) > HEADED_ALIKE
    })
}

pub(crate) fn past_the_ledges_of(
    tile: &Tile,
    columns: &Columns,
    cells: &Cells,
    origin: DVec3,
) -> Vec<Sought> {
    let walker = Walker {
        columns,
        cells,
        origin,
        around: around_a_foot(cells.radius),
    };
    let mut told: Vec<Sought> = Vec::new();

    for (index, polygon) in tile.polygons.iter().enumerate() {
        for (side, _) in polygon
            .sides
            .iter()
            .enumerate()
            .filter(|(_, side)| **side == Side::Wall)
        {
            let ends = tile.side(index as u32, side);
            let along = ends[1] - ends[0];
            let along = DVec2::new(along.x, along.z);
            let length = along.length();

            if length < SHORTEST_SIDE {
                continue;
            }

            let out = along.perp() / length;
            let inward = polygon.middle - ends[0];

            let toward = if DVec2::new(inward.x, inward.z).dot(out) > 0.0 {
                -out
            } else {
                out
            };
            let felt = (length / METRES_BETWEEN).ceil().max(1.0) as u32;

            for number in 0..felt {
                let share = (f64::from(number) + 0.5) / f64::from(felt);

                for sought in walker.found_past(ends, share, toward) {
                    if !is_told_already(&told, &sought) {
                        told.push(sought);
                    }
                }

                if told.len() >= MOST_IN_A_TILE {
                    told.truncate(MOST_IN_A_TILE);

                    return told;
                }
            }
        }
    }

    told
}
