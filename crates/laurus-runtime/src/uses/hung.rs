use std::{path::Path, sync::Arc};

use laurus_asset::{
    Library, NO_PICTURE, PICTURE_AT_REST, Rig, figure::Figure, files, rig_once_cooked,
};
use laurus_core::is_named_as_a_figure;

use super::Finding;

#[derive(Clone, Debug)]
pub enum Hung {
    Cooked(Arc<Rig>),
    Written(Arc<Figure>),
}

impl Hung {
    pub fn of(path: &Path, library: &Library) -> Option<Self> {
        if is_a_written_figure(path) {
            return Figure::at(path)
                .ok()
                .map(|figure| Self::Written(figure.into()));
        }

        rig_once_cooked(path, library)
            .ok()
            .flatten()
            .map(Self::Cooked)
    }

    pub fn has_a_joint(&self, joint: &str) -> bool {
        match self {
            Self::Cooked(rig) => rig.joint_named(joint).is_some(),
            Self::Written(figure) => figure.joints.contains_key(joint),
        }
    }

    pub fn has_a_shape(&self, shape: &str) -> bool {
        match self {
            Self::Cooked(rig) => rig.morph_named(shape).is_some(),
            Self::Written(_) => false,
        }
    }

    fn has_a_piece(&self, piece: &str) -> bool {
        match self {
            Self::Cooked(rig) => rig.piece_named(piece).is_some(),
            Self::Written(figure) => figure.pieces.contains_key(piece),
        }
    }

    fn has_a_picture(&self, piece: &str, picture: &str) -> bool {
        match self {
            Self::Cooked(rig) => rig
                .piece_named(piece)
                .is_some_and(|piece| rig.pieces[piece].picture_named(picture).is_some()),

            Self::Written(figure) => {
                [PICTURE_AT_REST, NO_PICTURE].contains(&picture)
                    || figure
                        .pieces
                        .get(piece)
                        .is_some_and(|piece| piece.others.contains_key(picture))
            }
        }
    }

    pub fn lacks_of_a_piece(
        &self,
        (piece, picture): (&str, Option<&str>),
        model: &str,
    ) -> Option<Finding> {
        if !self.has_a_piece(piece) {
            return Some(Finding::NoSuchPiece {
                piece: piece.to_owned(),
                model: model.to_owned(),
            });
        }

        picture
            .filter(|picture| !self.has_a_picture(piece, picture))
            .map(|picture| Finding::NoSuchPicture {
                piece: piece.to_owned(),
                picture: picture.to_owned(),
                model: model.to_owned(),
            })
    }
}

pub fn is_a_written_figure(path: &Path) -> bool {
    files::pack_around(path).is_none() && is_named_as_a_figure(path)
}
