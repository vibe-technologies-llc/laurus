use std::f32::consts::FRAC_PI_2;

use glam::{Mat2, Vec2};
use laurus_core::{MOST_SETS_BESIDE, Sets};

use crate::gltf::{
    document::{Material, TextureInfo},
    seeping::Scatters,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Laying {
    pub set: usize,
    moved: Option<Moved>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Moved {
    turned: Mat2,
    by: Vec2,
}

#[derive(Debug, PartialEq)]
pub struct Layings {
    pub own: Laying,
    pub others: Vec<Laying>,
    pub sets: Sets,
    pub sets_of_the_sheen: [u8; 2],
    pub set_of_what_seeps: u8,
    pub sets_of_the_coat: [u8; 3],
    pub set_of_the_grain: u8,
}

struct Uses<'a> {
    colour: Option<&'a TextureInfo>,
    others: [Option<&'a TextureInfo>; 5],
    of_the_sheen: [Option<TextureInfo>; 2],
    of_what_seeps: Option<TextureInfo>,
    of_the_coat: [Option<TextureInfo>; 3],
    of_the_grain: Option<TextureInfo>,
}

impl Laying {
    const AS_IT_COMES: Self = Self {
        set: 0,
        moved: None,
    };

    pub fn of(texture: &TextureInfo) -> Self {
        let Some(transform) = &texture.extensions.transform else {
            return Self {
                set: texture.tex_coord,
                moved: None,
            };
        };
        let moved = Moved {
            turned: turned_by(-transform.rotation)
                * Mat2::from_diagonal(Vec2::from(transform.scale)),
            by: Vec2::from(transform.offset),
        };

        Self {
            set: transform.tex_coord.unwrap_or(texture.tex_coord),
            moved: (moved.turned != Mat2::IDENTITY || moved.by != Vec2::ZERO).then_some(moved),
        }
    }

    pub fn lays(&self, spots: &[[f32; 2]]) -> Vec<[f32; 2]> {
        spots
            .iter()
            .map(|spot| {
                let spot = self.moved.map_or(*spot, |Moved { turned, by }| {
                    (turned * Vec2::from(*spot) + by).to_array()
                });

                spot.map(|part| if part.is_finite() { part } else { 0.0 })
            })
            .collect()
    }
}

fn turned_by(radians: f32) -> Mat2 {
    let quarters = radians / FRAC_PI_2;
    let nearest = quarters.round();

    if (quarters - nearest).abs() > f32::EPSILON * 4.0 {
        return Mat2::from_angle(radians);
    }

    [
        Mat2::IDENTITY,
        Mat2::from_cols(Vec2::Y, Vec2::NEG_X),
        Mat2::from_diagonal(Vec2::NEG_ONE),
        Mat2::from_cols(Vec2::NEG_Y, Vec2::X),
    ][nearest.rem_euclid(4.0) as usize % 4]
}

impl<'a> Uses<'a> {
    fn of(material: &'a Material) -> Self {
        let Material {
            pbr_metallic_roughness: metal,
            extensions,
            ..
        } = material;

        let (colour, surface) = match &extensions.specular_glossiness {
            Some(gloss) => (&gloss.diffuse_texture, &gloss.specular_glossiness_texture),
            None => (&metal.base_color_texture, &metal.metallic_roughness_texture),
        };

        Self {
            colour: colour.as_ref(),
            others: [
                surface,
                &material.emissive_texture,
                &material.normal_texture,
                &extensions.specular.specular_texture,
                &extensions.specular.specular_color_texture,
            ]
            .map(Option::as_ref),
            of_the_sheen: extensions.textures_of_the_sheen(),
            of_what_seeps: Scatters::of(extensions).and_then(|seeps| seeps.texture_of_the_share),
            of_the_coat: extensions.textures_of_the_coat(),
            of_the_grain: extensions.texture_of_the_grain(),
        }
    }
}

impl Layings {
    pub fn of(material: &Material) -> Self {
        let uses = Uses::of(material);
        let mut all: Vec<Laying> = uses.colour.map(Laying::of).into_iter().collect();

        let mut set_of = |texture: Option<&TextureInfo>| {
            let Some(laying) = texture.map(Laying::of) else {
                return 0;
            };

            match all.iter().position(|held| *held == laying) {
                Some(known) => known as u8,
                None if all.len() > usize::from(MOST_SETS_BESIDE) => 0,

                None => {
                    all.push(laying);

                    (all.len() - 1) as u8
                }
            }
        };

        let sets = uses.others.map(&mut set_of);
        let sets_of_the_sheen = uses
            .of_the_sheen
            .each_ref()
            .map(|texture| set_of(texture.as_ref()));
        let set_of_what_seeps = set_of(uses.of_what_seeps.as_ref());
        let sets_of_the_coat = uses
            .of_the_coat
            .each_ref()
            .map(|texture| set_of(texture.as_ref()));
        let set_of_the_grain = set_of(uses.of_the_grain.as_ref());

        let mut all = all.into_iter();

        Self {
            own: all.next().unwrap_or(Laying::AS_IT_COMES),
            others: all.collect(),
            sets: Sets::of_each(sets),
            sets_of_the_sheen,
            set_of_what_seeps,
            sets_of_the_coat,
            set_of_the_grain,
        }
    }
}
