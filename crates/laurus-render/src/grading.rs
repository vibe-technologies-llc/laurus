use laurus_color::{Expects, Grade, GradingTable, Matrix, Primaries, Runs, Vignette};
use laurus_vk::Placed;

use crate::shaders;

pub const MOST_TABLES: usize = 4;

const BYTES_OF_A_WORD: u64 = 4;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub struct TableId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq)]
struct Share {
    of: TableId,
    share: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tables([Option<Share>; MOST_TABLES]);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grading {
    pub grade: Grade,
    pub vignette: Vignette,
    pub tables: Tables,
}

pub(crate) struct Laid {
    nodes: Placed,
    shown: shaders::LaidTable,
}

impl Default for Grading {
    fn default() -> Self {
        Self::NONE
    }
}

impl Tables {
    pub const NONE: Self = Self([None; MOST_TABLES]);

    pub fn of(of: TableId, share: f32) -> Self {
        let mut tables = Self::NONE;

        tables.0[0] = (share > 0.0).then_some(Share { of, share });

        tables
    }

    pub fn shares(&self) -> impl Iterator<Item = (TableId, f32)> + '_ {
        self.0.iter().flatten().map(|one| (one.of, one.share))
    }

    #[must_use]
    pub fn between(self, to: Self, share: f32) -> Self {
        let mut mixed: Vec<Share> = Vec::with_capacity(MOST_TABLES * 2);

        for (tables, weighs) in [(self, 1.0 - share), (to, share)] {
            for (of, share) in tables.shares() {
                let share = share * weighs;

                match mixed.iter_mut().find(|one| one.of == of) {
                    Some(one) => one.share += share,
                    None => mixed.push(Share { of, share }),
                }
            }
        }

        mixed.retain(|one| one.share > 0.0);
        mixed.sort_by(|one, other| other.share.total_cmp(&one.share));

        let mut heaviest = mixed.into_iter();

        Self([(); MOST_TABLES].map(|()| heaviest.next()))
    }
}

impl Grading {
    pub const NONE: Self = Self {
        grade: Grade::NEUTRAL,
        vignette: Vignette::NONE,
        tables: Tables::NONE,
    };

    #[must_use]
    pub fn between(self, to: Self, share: f32) -> Self {
        Self {
            grade: self.grade.between(to.grade, share),
            vignette: self.vignette.between(to.vignette, share),
            tables: self.tables.between(to.tables, share),
        }
    }

    pub(crate) fn shown<'w>(
        &self,
        white: Option<f32>,
        table: impl Fn(TableId) -> Option<&'w Laid>,
    ) -> Option<shaders::Grade> {
        let Self {
            grade, vignette, ..
        } = *self;
        let mut laid = [shaders::LaidTable::ZEROED; MOST_TABLES];
        let mut tables = 0;

        for (of, share) in self.tables.shares() {
            if let Some(found) = table(of) {
                laid[tables] = shaders::LaidTable {
                    share,
                    at: found.first_word(),
                    ..found.shown
                };
                tables += 1;
            }
        }

        if grade == Grade::NEUTRAL && vignette.strength == 0.0 && tables == 0 {
            return None;
        }

        let balanced = grade.balance()?;
        let balanced = match white {
            Some(kelvin) => balanced * Primaries::WORKING.seen_under(f64::from(kelvin))?,
            None => balanced,
        };

        Some(shaders::Grade {
            balanced: in_columns(balanced),
            lift: grade.lifted_to().map(|lift| lift as f32),
            contrast: grade.contrast,
            gain: grade.gain,
            saturation: grade.saturation,
            inverse_gamma: grade.gamma.map(f32::recip),
            vignette: vignette.strength,
            reach: vignette.reach,
            is_graded: 1,
            is_made: u32::from(grade != Grade::NEUTRAL || white.is_some()),
            tables: tables as u32,
            laid,
        })
    }
}

impl Laid {
    pub fn of(table: &GradingTable, expects: Expects, nodes: Placed) -> Option<Self> {
        let laid = table.laid_for(expects)?;
        let [from, up_to] = table.reads();
        let single = |light: [f64; 3]| light.map(|part| part as f32);

        let shown = shaders::LaidTable {
            into_it: in_columns(laid.into_it),
            out_of_it: in_columns(laid.out_of_it),
            from,
            up_to,
            least: single(laid.least),
            most: single(laid.most),
            is_of_a_finished_picture: u32::from(laid.curve.is_none()),
            runs_through_a_cube: u32::from(table.runs() == Runs::ThroughACube),
            across: table.across(),
            ..shaders::LaidTable::ZEROED
        };
        let shown = match table.curve() {
            None => shown,

            Some(first) => {
                let [curve_from, curve_up_to] = first.reads();

                shaders::LaidTable {
                    curve_from,
                    curve_up_to,
                    curve_across: first.across(),
                    ..shown
                }
            }
        };
        let shown = match laid.curve {
            None => shown,
            Some(curve) => shaders::LaidTable {
                cut: curve.cut as f32,
                a: curve.a as f32,
                b: curve.b as f32,
                c: curve.c as f32,
                d: curve.d as f32,
                e: curve.e as f32,
                f: curve.f as f32,
                ..shown
            },
        };

        Some(Self { nodes, shown })
    }

    fn first_word(&self) -> u32 {
        (self.nodes.offset() / BYTES_OF_A_WORD) as u32
    }
}

pub(crate) fn in_columns(matrix: Matrix) -> [[f32; 3]; 3] {
    let [first, second, third] = matrix.rows;

    [0, 1, 2].map(|column| [first[column], second[column], third[column]].map(|part| part as f32))
}

#[cfg(test)]
mod tests {
    use laurus_color::{Grade, Vignette};

    use super::{Grading, TableId, Tables};

    fn shares(tables: Tables) -> Vec<(u64, f32)> {
        tables
            .shares()
            .map(|(TableId(of), share)| (of, share))
            .collect()
    }

    #[test]
    fn two_tables_are_eased_by_mixing_what_they_give_and_one_with_itself_stays_whole() {
        let [one, other] = [1, 2].map(|of| Tables::of(TableId(of), 1.0));

        assert_eq!(shares(one.between(other, 0.25)), [(1, 0.75), (2, 0.25)]);
        assert_eq!(shares(one.between(one, 0.25)), [(1, 1.0)]);
        assert_eq!(shares(one.between(Tables::NONE, 0.75)), [(1, 0.25)]);
        assert_eq!(shares(one.between(other, 0.0)), [(1, 1.0)]);
        assert_eq!(shares(one.between(other, 1.0)), [(2, 1.0)]);
        assert_eq!(Tables::of(TableId(1), 0.0), Tables::NONE);
    }

    #[test]
    fn of_more_tables_than_are_mixed_at_once_the_faintest_is_left_out() {
        let pair =
            |of: u64| Tables::of(TableId(of), 1.0).between(Tables::of(TableId(of + 1), 1.0), 0.4);

        let mixed = pair(1)
            .between(pair(3), 0.45)
            .between(Tables::of(TableId(5), 1.0), 0.3);

        assert_eq!(
            shares(mixed).iter().map(|(of, _)| *of).collect::<Vec<_>>(),
            [5, 1, 3, 2]
        );
    }

    #[test]
    fn what_asks_for_nothing_is_shown_by_nothing_and_an_ease_ends_at_nothing() {
        let graded = Grading {
            grade: Grade {
                saturation: 0.3,
                ..Grade::NEUTRAL
            },
            vignette: Vignette {
                strength: 0.4,
                reach: 0.7,
            },
            tables: Tables::NONE,
        };
        let awaited = Grading {
            tables: Tables::of(TableId(9), 1.0),
            ..Grading::NONE
        };
        let ended = graded.between(Grading::NONE, 1.0);

        assert!(Grading::NONE.shown(Some(2800.0), |_| None).is_none());
        assert!(awaited.shown(None, |_| None).is_none());
        assert!(ended.shown(None, |_| None).is_none());
        assert!(graded.between(ended, 0.5).shown(None, |_| None).is_some());
    }
}
