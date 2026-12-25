use std::sync::Arc;

use laurus_asset::{Library, Stock, imported, links_of};
use laurus_core::span;
use laurus_scene::{Dress, Moulding};

use crate::{
    error::{Error, Result},
    models::wears,
    roots::Roots,
    watch::Eye,
};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct StockKey {
    pub file: String,
    pub variant: String,
    pub quarters: u8,
}

pub enum Stocked {
    Here(Arc<Stock>),
    Unfit,
}

impl StockKey {
    pub fn of(moulding: &Moulding) -> Option<Self> {
        (!moulding.model.is_empty()).then(|| Self {
            file: moulding.model.clone(),
            variant: moulding.variant.clone(),
            quarters: moulding.quarters(),
        })
    }
}

impl Stocked {
    pub fn stock(&self) -> Option<Arc<Stock>> {
        match self {
            Self::Here(stock) => Some(Arc::clone(stock)),
            Self::Unfit => None,
        }
    }
}

pub fn brought(key: &StockKey, roots: &Roots, library: &Library, eye: &Eye) -> Result<Arc<Stock>> {
    let _brings = span("bring in a model to bend");

    eye.on(&key.file);

    let path = roots.found(&key.file)?;

    eye.on_what_it_links_to(&key.file, links_of(&path).unwrap_or_default());

    let packed = library.of_the_pack_around(&path);
    let asset = |source| Error::Asset { source };

    let mut model = imported(&path, packed.as_ref().unwrap_or(library))
        .map_err(asset)?
        .it;

    wears(
        &mut model,
        &Dress {
            file: key.file.clone(),
            variant: key.variant.clone(),
        },
    );

    let stock = Stock::of(&model, key.quarters).map_err(|source| Error::Unmoulded {
        file: key.file.clone(),
        source,
    })?;

    if !stock.left_behind().is_empty() {
        tracing::warn!(
            file = key.file,
            left = ?stock.left_behind(),
            "a model bent along a curve is taken as it stands; not all of it is carried"
        );
    }

    Ok(Arc::new(stock))
}
