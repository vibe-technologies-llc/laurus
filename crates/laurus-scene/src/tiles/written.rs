use std::{
    fmt,
    sync::{Arc, OnceLock},
};

use crate::{
    error::Result,
    tiles::Tiles,
    value::{Holds, Value},
};

#[derive(Default)]
struct Both {
    text: OnceLock<String>,
    grid: OnceLock<Tiles>,
}

#[derive(Clone, Default)]
pub struct WrittenTiles(Arc<Both>);

impl WrittenTiles {
    pub fn text(&self) -> &str {
        self.0
            .text
            .get_or_init(|| self.0.grid.get().map(Tiles::written).unwrap_or_default())
    }

    pub fn grid(&self) -> Result<Tiles> {
        if let Some(grid) = self.0.grid.get() {
            return Ok(grid.clone());
        }

        let read = Tiles::read(self.text())?;

        Ok(self.0.grid.get_or_init(|| read).clone())
    }

    pub fn is_the_same_as(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl PartialEq for WrittenTiles {
    fn eq(&self, other: &Self) -> bool {
        let are_grids_unlike = || {
            self.0
                .grid
                .get()
                .zip(other.0.grid.get())
                .is_some_and(|(one, other)| one != other)
        };

        self.is_the_same_as(other) || !are_grids_unlike() && self.text() == other.text()
    }
}

impl fmt::Debug for WrittenTiles {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.text(), formatter)
    }
}

impl From<String> for WrittenTiles {
    fn from(text: String) -> Self {
        Self(Arc::new(Both {
            text: OnceLock::from(text),
            grid: OnceLock::new(),
        }))
    }
}

impl From<&str> for WrittenTiles {
    fn from(text: &str) -> Self {
        text.to_owned().into()
    }
}

impl From<Tiles> for WrittenTiles {
    fn from(grid: Tiles) -> Self {
        Self(Arc::new(Both {
            text: OnceLock::new(),
            grid: OnceLock::from(grid),
        }))
    }
}

impl Holds for WrittenTiles {
    fn shown(&self) -> Value {
        Value::Text(self.text().to_owned())
    }

    fn taken(value: &Value) -> Option<Self> {
        match value {
            Value::Text(text) => Some(text.as_str().into()),
            _ => None,
        }
    }
}
