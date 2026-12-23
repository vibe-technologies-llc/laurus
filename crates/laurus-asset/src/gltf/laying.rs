use std::f32::consts::FRAC_PI_2;

use glam::{Mat2, Vec2};
use laurus_core::Sets;

use crate::gltf::document::{Material, TextureInfo};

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
}

struct Uses<'a> {
    colour: Option<&'a TextureInfo>,
    others: [Option<&'a TextureInfo>; 5],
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
        }
    }
}

impl Layings {
    pub fn of(material: &Material) -> Self {
        let uses = Uses::of(material);
        let mut all: Vec<Laying> = uses.colour.map(Laying::of).into_iter().collect();

        let sets = uses.others.map(|texture| {
            texture.map(Laying::of).map_or(0, |laying| {
                let known = all.iter().position(|held| *held == laying);

                known.unwrap_or_else(|| {
                    all.push(laying);

                    all.len() - 1
                }) as u8
            })
        });
        let mut all = all.into_iter();

        Self {
            own: all.next().unwrap_or(Laying::AS_IT_COMES),
            others: all.collect(),
            sets: Sets::of_each(sets),
        }
    }
}
