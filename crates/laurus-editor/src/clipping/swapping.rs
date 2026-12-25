use laurus_asset::{NO_PICTURE, PICTURE_AT_REST, Rig};
use laurus_core::MOST_PIECES_OF_A_FIGURE;
use laurus_scene::{Key, Keyed, KeyedPiece, Keys, MadeClip, Onward, Swapped};

use super::{
    keying::{key_at, moves_to},
    thousandths,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wears {
    pub order: i32,
    pub picture: String,
}

pub fn puts_a_swap(keys: &mut Keys, at: f64, is: Keyed) {
    let at = moves_to(at);

    if let Some(there) = key_at(keys, thousandths(at)) {
        keys.take(there);
    }

    keys.put(Key {
        at,
        is,
        goes: Onward::Holds,
    });
}

pub fn piece_keyed<'a>(clip: &'a mut MadeClip, piece: &str) -> Option<&'a mut KeyedPiece> {
    if !clip.pieces.contains_key(piece) && clip.pieces.len() >= MOST_PIECES_OF_A_FIGURE {
        return None;
    }

    Some(clip.pieces.entry(piece.to_owned()).or_default())
}

fn held_at(clip: &MadeClip, (piece, swapped): (&str, Swapped), at: f64) -> Option<Keyed> {
    let keys = clip.pieces.get(piece)?.keys(swapped);

    keys.iter()
        .take_while(|key| key.at <= at)
        .last()
        .or_else(|| keys.get(0))
        .map(|key| key.is.clone())
}

pub fn pictures_of(rig: &Rig, piece: &str) -> Vec<String> {
    rig.piece_named(piece)
        .into_iter()
        .flat_map(|at| &rig.pieces[at].pictures)
        .map(|picture| picture.name.clone())
        .chain([NO_PICTURE.to_owned()])
        .collect()
}

pub fn wears_at(clip: &MadeClip, rig: &Rig, piece: &str, at: f64) -> Wears {
    let at_rest = rig
        .piece_named(piece)
        .map_or(0, |piece| rig.pieces[piece].order);

    Wears {
        order: match held_at(clip, (piece, Swapped::Order), at) {
            Some(Keyed::Number(order)) => order as i32,
            _ => at_rest,
        },
        picture: match held_at(clip, (piece, Swapped::Picture), at) {
            Some(Keyed::Text(picture)) => picture.to_string(),
            _ => PICTURE_AT_REST.to_owned(),
        },
    }
}

pub fn swaps_an_order(clip: &mut MadeClip, piece: &str, at: f64, order: i32) {
    swaps(
        clip,
        (piece, Swapped::Order),
        at,
        Keyed::Number(order.into()),
    );
}

pub fn swaps_a_picture(clip: &mut MadeClip, piece: &str, at: f64, picture: &str) {
    swaps(
        clip,
        (piece, Swapped::Picture),
        at,
        Keyed::Text(picture.into()),
    );
}

fn swaps(clip: &mut MadeClip, (piece, swapped): (&str, Swapped), at: f64, is: Keyed) {
    if swapped.may_be(&is)
        && let Some(keyed) = piece_keyed(clip, piece)
    {
        puts_a_swap(keyed.keys_mut(swapped), at, is);
    }
}

pub fn wears_on(clip: &mut MadeClip, rig: &Rig, piece: &str, at: f64) {
    let Wears { order, picture } = wears_at(clip, rig, piece, at);

    let is_keyed = |swapped| {
        clip.pieces
            .get(piece)
            .is_some_and(|keyed| keyed.keys(swapped).count() > 0)
    };
    let [has_orders, has_pictures] = Swapped::ALL.map(is_keyed);

    if has_orders || !has_pictures {
        swaps_an_order(clip, piece, at, order);
    }

    if has_pictures || !has_orders {
        swaps_a_picture(clip, piece, at, &picture);
    }
}
