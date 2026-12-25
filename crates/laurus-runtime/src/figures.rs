use bevy_ecs::{entity::Entity, world::World};
use glam::{DVec3, Vec3};
use laurus_asset::{
    NO_PICTURE, Rig, Spread, WornByAPiece, depths, moved_and_shown, seen_from_behind,
};
use laurus_scene::{Figure, Part, Standing};
use laurus_script::{
    Call, Gives, Refusal, Refuses, Said, Takes, Verb, a_script_put, a_script_wrote,
};

use crate::{
    motion::{Posture, rig_of},
    placed::slabs::{METRES_A_LEVEL, levels_of},
    sprites::METRES_A_LAYER,
};

pub const VERBS: &[Verb] = &[
    Verb {
        name: "show_piece",
        takes: &[
            ("figure", Takes::Entity),
            ("piece", Takes::Text),
            ("picture", Takes::Text),
        ],
        gives: Gives::Nothing,
        refuses: &[Refuses::Gone, Refuses::NoSuchPiece, Refuses::NoSuchPicture],
        says: "Shows one of its pictures on a piece of a figure whatever its clips say: itself is the one it rests with, nothing hides the piece, and an empty text gives it back to the clips.",
        example: "let figure = make();\n\nfigure.model = #{ file: \"person.figure\" };\nshow_piece(figure, \"hand\", \"open\");\nshow_piece(figure, \"hand\", \"\");",
        does: show_piece,
    },
    Verb {
        name: "piece_shows",
        takes: &[("figure", Takes::Entity), ("piece", Takes::Text)],
        gives: Gives::OrNothing(&Gives::Text),
        refuses: &[],
        says: "The name of the picture a piece of a figure shows now, itself for the one it rests with and nothing for a hidden one, or () where its model has no such piece or is still on its way.",
        example: "if piece_shows(find(\"guard\"), \"hand\") == \"open\" {\n    print(\"it waves\");\n}",
        does: piece_shows,
    },
];

const METRES_A_LEVEL_AMONG_TILES: f32 = 1.0 / 16_384.0;

#[derive(Clone, Copy, Debug, Default)]
pub struct CutOut<'a> {
    pub part: Option<&'a Figure>,
    pub among: Option<f64>,
    pub is_flat: bool,
    pub slab: Option<u32>,
}

pub struct LaidOut {
    pub rows: Vec<[[f32; 4]; 3]>,
    pub moved: DVec3,
}

pub fn worn_by_hand(rig: &Rig, part: &Figure, worn: &mut [WornByAPiece]) {
    for (piece, picture) in part.each_shown() {
        let Some(at) = rig.piece_named(piece) else {
            continue;
        };

        if let (Some(worn), Some(shown)) = (worn.get_mut(at), rig.pieces[at].picture_named(picture))
        {
            worn.picture = shown;
        }
    }
}

fn worn_now(world: &World, entity: Entity, rig: &Rig) -> Vec<WornByAPiece> {
    let mut worn = world
        .get::<Posture>(entity)
        .map(|posture| posture.worn().to_vec())
        .filter(|worn| worn.len() == rig.pieces.len())
        .unwrap_or_else(|| rig.worn_at_rest());

    if let Some(part) = world.get::<Figure>(entity) {
        worn_by_hand(rig, part, &mut worn);
    }

    worn
}

fn piece_shows(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    let entity = call.entity(0)?;
    let name = call.text(1)?;

    let shown = rig_of(world, call)?.and_then(|rig| {
        let at = rig.piece_named(name)?;
        let worn = worn_now(world, entity, &rig)[at];

        let shown = match worn.picture {
            Some(picture) => &rig.pieces[at].pictures.get(picture as usize)?.name,
            None => NO_PICTURE,
        };

        Some(shown.to_owned())
    });

    Ok(shown.map_or(Said::Nothing, Said::Text))
}

fn show_piece(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    let entity = call.entity(0)?;
    let [piece, picture] = [call.text(1)?, call.text(2)?];

    world.get_entity(entity).map_err(|_| Refusal::Gone)?;

    if let Some(rig) = rig_of(world, call)? {
        let known = rig.piece_named(piece).ok_or_else(|| Refusal::NoSuchPiece {
            name: piece.to_owned(),
        })?;

        if !picture.is_empty() && rig.pieces[known].picture_named(picture).is_none() {
            return Err(Refusal::NoSuchPicture {
                piece: piece.to_owned(),
                name: picture.to_owned(),
            });
        }
    }

    match world.get_mut::<Figure>(entity) {
        Some(mut figure) => {
            let shows = figure.showing(piece, picture);

            if figure.shows != shows {
                figure.shows = shows;
                a_script_wrote(world, entity, Figure::NAME, &["shows"]);
            }
        }

        None => {
            let figure = Figure::default();
            let shows = figure.showing(piece, picture);

            world.entity_mut(entity).insert(Figure { shows, ..figure });
            a_script_put(world, entity, Figure::NAME);
        }
    }

    Ok(Said::Nothing)
}

impl CutOut<'_> {
    pub fn laid(
        &self,
        rig: &Rig,
        posture: Option<&Posture>,
        standing: &Standing,
    ) -> Option<LaidOut> {
        if rig.pieces.is_empty() {
            return None;
        }

        let at_rest = rig.worn_at_rest();
        let mut worn = posture
            .map(|posture| posture.worn().to_vec())
            .filter(|worn| worn.len() == at_rest.len())
            .unwrap_or_else(|| at_rest.clone());

        if let Some(part) = self.part {
            worn_by_hand(rig, part, &mut worn);
        }

        let outward = standing.turned.z_axis;
        let size = outward.length().max(f32::MIN_POSITIVE);
        let is_behind = self.is_flat && outward.z < 0.0;

        let spread = match self.among {
            Some(_) => Spread::Among {
                level: METRES_A_LEVEL_AMONG_TILES / size,
            },

            None => Spread::Within {
                layer: self.deep(rig.pieces.len()) as f32 / size,
            },
        };

        let mut rows = match posture
            .map(Posture::stood)
            .filter(|stands| !stands.is_empty())
        {
            Some(stands) => rig.bends(0, stands),
            None => rig.bends(0, &rig.stands(&[])),
        };

        moved_and_shown(
            &mut rows,
            &rig.pieces,
            &worn,
            &depths(&at_rest, &worn, spread),
        );

        if is_behind {
            seen_from_behind(&mut rows);
        }

        Some(LaidOut {
            rows,
            moved: self.moved(standing, outward / size),
        })
    }

    fn moved(&self, standing: &Standing, outward: Vec3) -> DVec3 {
        if let Some(nearer) = self.among {
            return DVec3::Z * (nearer - standing.at.z);
        }

        let toward = if self.is_flat {
            DVec3::Z
        } else {
            outward.as_dvec3()
        };
        let layer = self.part.map_or(0, |part| part.layer);
        let level = self.slab.filter(|_| self.is_flat).unwrap_or(0);

        toward * (f64::from(layer) * METRES_A_LAYER + f64::from(level) * METRES_A_LEVEL)
    }

    fn deep(&self, pieces: usize) -> f64 {
        match self.slab.filter(|_| self.is_flat) {
            Some(_) => f64::from(levels_of(pieces)) * METRES_A_LEVEL,
            None => METRES_A_LAYER,
        }
    }
}

#[cfg(test)]
pub mod tests;
