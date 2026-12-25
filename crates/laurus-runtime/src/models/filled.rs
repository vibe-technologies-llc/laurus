use laurus_asset::Model;
use laurus_physics::{Hollow, Innards, MOST_NODES_OF_A_SOFT_ONE};

use super::woven::{Laid, is_posed};

#[derive(Clone, Copy, Debug, PartialEq, thiserror::Error)]
pub enum NotSoft {
    #[error("its corners are held by joints, and what is soft is held by its own innards alone")]
    IsPosed,
    #[error("it cannot be filled out")]
    Hollow {
        #[source]
        source: Hollow,
    },
}

pub fn filled(model: &mut Model, fine: u32) -> Result<Innards, NotSoft> {
    if is_posed(model) {
        return Err(NotSoft::IsPosed);
    }

    let laid = Laid::of(model);
    let innards = Innards::of(&laid.points, &laid.triangles, fine)
        .map_err(|source| NotSoft::Hollow { source })?;

    laid.hangs_by(model, innards.holds().iter().copied());

    Ok(innards)
}

const _: () = assert!(MOST_NODES_OF_A_SOFT_ONE <= u16::MAX as usize);
