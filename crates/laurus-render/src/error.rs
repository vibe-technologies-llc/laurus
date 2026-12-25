use laurus_platform::Size;

use crate::{
    overlay::SheetId,
    reconstructor::{ReconstructedBy, Unreconstructed},
};

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Vulkan(#[from] laurus_vk::Error),
    #[error("the pixels asked for are of no display that can be encoded for")]
    NoDisplay,
    #[error("number {index} names nothing the world holds")]
    NotOfThisWorld { index: u32 },
    #[error("a tail of {tail:?} is not what is left of {size:?} with {left_out} levels left out")]
    NotTheTailOfIt {
        size: Size,
        left_out: u32,
        tail: Size,
    },
    #[error("what was loaded for another world is given to this one")]
    OfAnotherWorld,
    #[error("{given} materials are given for what has {held}")]
    NotSoManyMaterials { given: usize, held: usize },
    #[error(
        "ground is dressed in what its covers are dressed in, and has no materials to be given"
    )]
    GroundIsNotRedressed,
    #[error("a mesh of {corners} corners says what holds {holds} of them")]
    NotHeldEverywhere { holds: usize, corners: usize },
    #[error("morph {morph} is not one of a mesh of {corners} corners")]
    MorphOfAnotherMesh { morph: usize, corners: usize },
    #[error("{bytes} bytes stand beside the corners of a mesh that needs {wanted}")]
    NotBesideEveryCorner { bytes: usize, wanted: usize },
    #[error("{parts} parts do not make up a mesh of {corners} corners and {indices} indices")]
    PartsAreNotTheWhole {
        parts: usize,
        corners: usize,
        indices: usize,
    },
    #[error("a mesh of {corners} corners is drawn from corner {corner}")]
    NoSuchCorner { corner: u32, corners: usize },
    #[error("the colours of a grading table have no matrix to them")]
    NoTable,
    #[error("a bed is given nothing that grows in it")]
    NothingGrowsInTheBed,
    #[error("{asked} instances are to be traced and a ray tells {most} apart")]
    TooManyStand { asked: u64, most: u32 },
    #[error("{by} does not reconstruct here: {why}")]
    NotReconstructedBy {
        by: ReconstructedBy,
        why: Unreconstructed,
    },
    #[error("a film was asked to stop before its picture was clean")]
    Stopped,
    #[error("a film is told by a sequence before its pictures are decoded")]
    NoFilmBegun,
    #[error("the samples of a picture are not as many as {width} by {height} needs")]
    NotAsManySamples { width: u32, height: u32 },
    #[error("a material is given values of {words} words, and holds at most {most}")]
    TooManyValues { words: usize, most: usize },
    #[error("the code of the materials does not go into the engine's own programs")]
    NotJoined {
        #[source]
        source: laurus_vk::code::Refused,
    },
    #[error("a view of no pixels sees nothing")]
    NothingToSee,
    #[error("nothing was put up as the sheet {}", sheet.0)]
    NoSuchSheet { sheet: SheetId },
    #[error("{indices} indices from {first_index} are drawn of an overlay that has {held}")]
    PieceOutOfItsIndices {
        first_index: u32,
        indices: u32,
        held: usize,
    },
}

impl Error {
    pub const fn is_device_lost(&self) -> bool {
        matches!(self, Self::Vulkan(error) if error.is_device_lost())
    }
}

#[cfg(test)]
mod tests {
    use super::Error;

    #[test]
    fn error_stays_small_enough_for_result_large_err() {
        assert!(size_of::<Error>() <= 128, "{}", size_of::<Error>());
    }
}
