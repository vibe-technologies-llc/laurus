use std::{collections::BTreeSet, f32::consts::TAU};

use super::{
    drawn::{Channel, Covers, Drawn, Part, Source},
    told::{Laid, Told},
};
use crate::{
    error::Result,
    gltf::document::{
        AlphaMode, Anisotropy, Bending, Clearcoat, EmissiveStrength, INDEX_OF_GLASS, Material,
        MaterialExtensions, MetallicRoughness, Sheen, Specular, TextureInfo, Transmission,
    },
};

pub const REFLECTS_AS_GLASS: f32 = 0.5;
const GREY: [f32; 3] = [0.8; 3];
const NEITHER_SMOOTH_NOR_ROUGH: f32 = 0.5;
const CUT_BELOW: f32 = 0.5;
const NARROWED_AT_MOST: f32 = 0.9;

#[derive(Clone, Debug, PartialEq)]
pub struct Mapped {
    pub channel: Channel,
    pub laid: Laid,
}

#[derive(Clone, Debug)]
pub struct Times<T> {
    pub factor: T,
    pub map: Option<Mapped>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Relief {
    Normals,
    EitherKind,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DrawnOut {
    pub share: f32,
    pub turns: f32,
}

#[derive(Clone, Debug)]
pub struct Look {
    pub name: Option<String>,
    pub colour: Times<[f32; 3]>,
    pub covers: Times<f32>,
    pub roughness: Times<f32>,
    pub metalness: Times<f32>,
    pub glow: Times<[f32; 3]>,
    pub relief: Option<(Mapped, Relief, f32)>,
    pub reflects: Times<f32>,
    pub reflects_in: Times<[f32; 3]>,
    pub sheen: Times<[f32; 3]>,
    pub sheen_roughness: f32,
    pub coat: Times<f32>,
    pub coat_roughness: Times<f32>,
    pub coat_relief: Option<(Mapped, Relief, f32)>,
    pub drawn_out: DrawnOut,
    pub transmission: f32,
    pub index: f32,
    pub left_out: BTreeSet<String>,
}

pub fn shine_as_roughness(exponent: f32) -> f32 {
    (2.0 / (exponent.max(0.0) + 2.0)).powf(0.25)
}

impl DrawnOut {
    fn as_a_grain(self, roughness: f32) -> (f32, Anisotropy) {
        let narrowed = (1.0 - NARROWED_AT_MOST * share(self.share)).sqrt();
        let along = (roughness * roughness / narrowed).min(1.0);
        let across = roughness * roughness * narrowed;

        let strength = ((along - across) / (1.0 - across)).max(0.0).sqrt();

        (
            narrowed.sqrt(),
            Anisotropy {
                anisotropy_strength: strength,
                anisotropy_rotation: self.turns.rem_euclid(1.0) * TAU,
                anisotropy_texture: None,
            },
        )
    }
}

impl Mapped {
    pub const fn whole(source: Source, laid: Laid) -> Self {
        Self {
            channel: Channel {
                source,
                part: Part::Brightness,
                is_turned_over: false,
            },
            laid,
        }
    }
}

impl<T> Times<T> {
    pub const fn of(factor: T) -> Self {
        Self { factor, map: None }
    }
}

impl Default for Look {
    fn default() -> Self {
        Self {
            name: None,
            colour: Times::of(GREY),
            covers: Times::of(1.0),
            roughness: Times::of(NEITHER_SMOOTH_NOR_ROUGH),
            metalness: Times::of(0.0),
            glow: Times::of([0.0; 3]),
            relief: None,
            reflects: Times::of(1.0),
            reflects_in: Times::of([1.0; 3]),
            sheen: Times::of([0.0; 3]),
            sheen_roughness: NEITHER_SMOOTH_NOR_ROUGH,
            coat: Times::of(0.0),
            coat_roughness: Times::of(0.0),
            coat_relief: None,
            drawn_out: DrawnOut::default(),
            transmission: 0.0,
            index: INDEX_OF_GLASS,
            left_out: BTreeSet::new(),
        }
    }
}

fn as_it_is(told: &mut Told, map: Option<Mapped>) -> Option<TextureInfo> {
    map.map(|Mapped { channel, laid }| told.texture(Drawn::AsItIs(channel.source), &laid, 1.0))
}

fn standing_out(told: &mut Told, relief: Option<(Mapped, Relief, f32)>) -> Option<TextureInfo> {
    let (Mapped { channel, laid }, kind, times) = relief?;

    let drawn = match kind {
        Relief::Normals => Drawn::AsItIs(channel.source),
        Relief::EitherKind => Drawn::ReliefOfEitherKind(channel.source),
    };

    Some(told.texture(drawn, &laid, times))
}

fn share(factor: f32) -> f32 {
    factor.clamp(0.0, 1.0)
}

impl Look {
    pub fn leaves_out(&mut self, what: impl Into<String>) {
        self.left_out.insert(what.into());
    }

    fn keeps_what_can_be_taken_apart(&mut self) {
        let mut left_out = Vec::new();

        for (map, what) in [
            (&mut self.covers.map, "the picture of what it covers"),
            (&mut self.roughness.map, "the picture of its roughness"),
            (&mut self.metalness.map, "the picture of its metalness"),
        ] {
            if map
                .as_ref()
                .is_some_and(|map| !map.channel.source.can_be_taken_apart())
            {
                *map = None;
                left_out.push(what);
            }
        }

        if self.covers.map.is_some()
            && let Some(colour) = &self.colour.map
            && !colour.channel.source.can_be_taken_apart()
        {
            self.covers.map = None;
            left_out.push("the picture of what it covers");
        }

        for what in left_out {
            self.leaves_out(what);
        }
    }

    fn finish(&mut self, told: &mut Told) -> Option<TextureInfo> {
        let rough = self.roughness.map.take();
        let mut metal = self.metalness.map.take();

        if let (Some(rough), Some(other)) = (&rough, &metal)
            && rough.laid != other.laid
        {
            metal = None;
            self.leaves_out(
                "the picture of its metalness, laid otherwise than that of its roughness",
            );
        }

        let laid = rough.as_ref().or(metal.as_ref())?.laid;
        let [rough, metal] = [rough, metal].map(|map| map.map(|map| map.channel));

        let is_as_gltf_has_it = matches!(
            (&rough, &metal),
            (Some(rough), Some(metal))
                if rough.source == metal.source
                    && rough.part == Part::Green
                    && metal.part == Part::Blue
                    && !rough.is_turned_over
                    && !metal.is_turned_over
        );
        let drawn = match rough {
            Some(Channel { source, .. }) if is_as_gltf_has_it => Drawn::AsItIs(source),
            rough => Drawn::Finish { rough, metal },
        };

        Some(told.texture(drawn, &laid, 1.0))
    }

    fn colour(&mut self, told: &mut Told) -> Result<(Option<TextureInfo>, AlphaMode)> {
        let colour = self.colour.map.take();
        let by_its_factor = if self.covers.factor < 1.0 {
            AlphaMode::Blend
        } else {
            AlphaMode::Opaque
        };

        let Some(covers) = self.covers.map.take() else {
            return Ok((as_it_is(told, colour), by_its_factor));
        };

        let alpha_mode = match covers.channel.covers()? {
            Covers::Everything => return Ok((as_it_is(told, colour), by_its_factor)),
            Covers::AllOrNothing if self.covers.factor >= 1.0 => AlphaMode::Mask,
            Covers::AllOrNothing | Covers::ByShares => AlphaMode::Blend,
        };
        let laid = colour.as_ref().map_or(covers.laid, |colour| colour.laid);

        let carries_it_itself = colour.as_ref().is_some_and(|colour| {
            colour.channel.source == covers.channel.source
                && !covers.channel.is_turned_over
                && matches!(covers.channel.part, Part::Alpha)
        });

        if carries_it_itself {
            return Ok((as_it_is(told, colour), alpha_mode));
        }

        let drawn = Drawn::CutOut {
            colour: colour.map(|colour| colour.channel.source),
            covers: covers.channel,
        };

        Ok((Some(told.texture(drawn, &laid, 1.0)), alpha_mode))
    }

    fn grain(&mut self) -> Anisotropy {
        if self.drawn_out.share <= 0.0 {
            return Anisotropy::default();
        }

        let is_all_smooth = self.roughness.factor <= 0.0;
        let roughness = match self.roughness.map {
            Some(_) => NEITHER_SMOOTH_NOR_ROUGH,
            None => share(self.roughness.factor),
        };

        if is_all_smooth {
            return Anisotropy::default();
        }

        let (narrowed, grain) = self.drawn_out.as_a_grain(roughness);

        self.roughness.factor *= narrowed;

        grain
    }

    fn coat(&mut self, told: &mut Told) -> Clearcoat {
        Clearcoat {
            clearcoat_factor: share(self.coat.factor),
            clearcoat_texture: as_it_is(told, self.coat.map.take()),
            clearcoat_roughness_factor: share(self.coat_roughness.factor),
            clearcoat_roughness_texture: as_it_is(told, self.coat_roughness.map.take()),
            clearcoat_normal_texture: standing_out(told, self.coat_relief.take()),
        }
    }

    pub fn told(mut self, told: &mut Told, model: &str) -> Result<usize> {
        self.keeps_what_can_be_taken_apart();

        let (base_color_texture, alpha_mode) = self.colour(told)?;
        let anisotropy = self.grain();
        let metallic_roughness_texture = self.finish(told);
        let normal_texture = standing_out(told, self.relief.take());
        let clearcoat = self.coat(told);

        let [red, green, blue] = self.colour.factor.map(|part| part.max(0.0));
        let brightest = self.glow.factor.into_iter().fold(1.0, f32::max);

        let material = Material {
            pbr_metallic_roughness: MetallicRoughness {
                base_color_factor: [red, green, blue, share(self.covers.factor)],
                base_color_texture,
                metallic_factor: share(self.metalness.factor),
                roughness_factor: share(self.roughness.factor),
                metallic_roughness_texture,
            },
            normal_texture,
            emissive_texture: as_it_is(told, self.glow.map.take()),
            emissive_factor: self.glow.factor.map(|part| part.max(0.0) / brightest),
            alpha_mode,
            alpha_cutoff: CUT_BELOW,
            extensions: MaterialExtensions {
                transmission: Transmission {
                    transmission_factor: share(self.transmission),
                },
                bending: Bending { ior: self.index },
                emissive_strength: EmissiveStrength {
                    emissive_strength: brightest,
                },
                specular: Specular {
                    specular_factor: share(self.reflects.factor),
                    specular_color_factor: self.reflects_in.factor.map(|part| part.max(0.0)),
                    specular_color_texture: as_it_is(told, self.reflects_in.map.take()),
                    ..Specular::default()
                },
                sheen: Sheen {
                    sheen_color_factor: self.sheen.factor.map(share),
                    sheen_color_texture: as_it_is(told, self.sheen.map.take()),
                    sheen_roughness_factor: share(self.sheen_roughness),
                    sheen_roughness_texture: None,
                },
                clearcoat,
                anisotropy,
                ..MaterialExtensions::default()
            },
            name: self.name.take(),
        };

        if !self.left_out.is_empty() {
            tracing::warn!(
                model,
                material = material.name.as_deref().unwrap_or_default(),
                left_out = ?self.left_out,
                "a material says what is not shown"
            );
        }

        told.document.materials.push(material);

        Ok(told.document.materials.len() - 1)
    }
}
