use std::{collections::BTreeMap, sync::Arc};

use bevy_ecs::resource::Resource;
use glam::{Mat3, Vec3};
use laurus_asset::{Chip, Cutting, Library, Model, Placing};
use laurus_core::span;
use laurus_physics::{Cast, Cuts, Form, Piece};
use laurus_scene::Dress;
use rayon::prelude::*;

use crate::error::{Error, Result};

#[derive(Clone, Debug, PartialEq)]
pub enum Cut {
    Into(Arc<Vec<Chip>>),
    NotAtAll,
}

#[derive(Clone, Debug, Default, Resource)]
pub struct Cuttings(Arc<BTreeMap<(Dress, Cuts), Cut>>);

impl Cuttings {
    pub fn is(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    pub fn of(&self, dress: Dress, cuts: Cuts) -> Option<&Cut> {
        self.0.get(&(dress, cuts))
    }

    pub fn keep(&mut self, dress: Dress, cuts: Cuts, cut: Cut) {
        Arc::make_mut(&mut self.0).insert((dress, cuts), cut);
    }

    pub fn let_go_but(&mut self, file: &str, is_worn: impl Fn(&str, Cuts) -> bool) {
        let goes = |(of, cuts): &(Dress, Cuts)| of.file == file && !is_worn(&of.variant, *cuts);

        if self.0.keys().any(goes) {
            Arc::make_mut(&mut self.0).retain(|key, _| !goes(key));
        }
    }
}

pub struct Broken {
    pub model: Model,
    pub cut: Cut,
    pub forms: Vec<Form>,
}

fn hull_of(cut: &Model, placings: &[Placing]) -> Form {
    let points = placings
        .iter()
        .flat_map(|placing| {
            let mesh = &cut.meshes[placing.mesh as usize];
            let (corners, _) = mesh.corners.as_chunks();

            corners
                .iter()
                .map(|corner| mesh.grid.unpacked(corner).position)
        })
        .collect();

    Form::cast(
        Cast::Hull,
        &[Piece {
            points,
            triangles: Vec::new(),
            placed: vec![(Mat3::IDENTITY, Vec3::ZERO)],
        }],
    )
}

fn hulls_of(cut: &Model) -> Vec<Form> {
    let mut placings = &cut.placings[..];

    let of_each: Vec<&[Placing]> = cut
        .chips
        .iter()
        .map(|chip| {
            let (own, others) = placings.split_at(chip.placings as usize);

            placings = others;

            own
        })
        .collect();

    of_each
        .into_par_iter()
        .map_init(
            || span("wrap pieces in hulls"),
            |_, placings| hull_of(cut, placings),
        )
        .collect()
}

fn coloured_inside(cut: &mut Model, [red, green, blue]: [f32; 3]) {
    if let Some(inside) = cut.materials.last_mut()
        && inside.transmission <= 0.0
    {
        inside.colour.factor = [red, green, blue, 1.0];
    }
}

pub fn broken(
    whole: Model,
    (file, library): (&str, &Library),
    cuts: Cuts,
    inside: [f32; 3],
) -> Result<Broken> {
    let mut cut = match library.chips_of(&whole, Cutting::into(cuts.pieces, cuts.seed)) {
        Ok(cooked) => cooked.it,

        Err(laurus_asset::Error::Uncut(why)) => {
            tracing::error!(
                error = &why as &dyn std::error::Error,
                file,
                "a model that cannot be cut into pieces never breaks"
            );

            return Ok(Broken {
                model: whole,
                cut: Cut::NotAtAll,
                forms: Vec::new(),
            });
        }

        Err(source) => return Err(Error::Asset { source }),
    };

    coloured_inside(&mut cut, inside);

    Ok(Broken {
        forms: hulls_of(&cut),
        cut: Cut::Into(Arc::new(cut.chips.clone())),
        model: whole.beside_its_chips(cut),
    })
}
