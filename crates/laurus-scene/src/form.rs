use std::collections::BTreeMap;

use toml::Table;

use crate::tiles::WrittenTiles;

#[derive(Clone, Debug, Default)]
pub struct Grids(pub BTreeMap<String, WrittenTiles>);

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Form {
    pub table: Table,
    pub grids: Grids,
}

impl PartialEq for Grids {
    fn eq(&self, other: &Self) -> bool {
        self.0.len() == other.0.len()
            && self
                .0
                .iter()
                .zip(&other.0)
                .all(|((field, one), (as_field, other))| field == as_field && one.lies_as(other))
    }
}

impl Form {
    pub fn of_text(table: Table) -> Self {
        Self {
            table,
            grids: Grids::default(),
        }
    }

    #[must_use]
    pub fn as_text(mut self) -> Table {
        for (field, grid) in self.grids.0 {
            self.table.insert(field, grid.text().into());
        }

        self.table
    }
}
