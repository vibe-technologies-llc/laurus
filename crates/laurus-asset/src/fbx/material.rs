use std::{collections::BTreeMap, sync::Arc};

use fbx_rs::{Material, MaterialMap, Scene, Texture};
use glam::{DMat2, DVec2};

use super::walked::{Moves, Walked};
use crate::{
    brought::{
        beside::{Beside, Found},
        drawn::{Part, Source},
        look::{DrawnOut, Look, Mapped, REFLECTS_AS_GLASS, Relief, Times, shine_as_roughness},
        told::{Laid, Told},
    },
    error::Result,
};

const BLENDER: &str = "Blender";
const HELD_AT_ITS_EDGE: i64 = 1;
const LEANS_FROM: f64 = 1e-4;
const DRAWN_OUT_BY_3DS_MAX: &str = "3dsMax|Parameters|anisotropy";
const NITS_THAT_COUNT_AS_ONE: f32 = 1000.0;
const BEFORE_THE_TEXTURE: DVec2 = DVec2::Y;

#[derive(Clone, Debug, Default)]
pub struct Worn {
    pub index: Option<usize>,
    pub sets: Vec<String>,
}

pub struct Materials<'a> {
    scene: &'a Scene,
    beside: &'a Beside,
    walked: &'a Walked,
    model: &'a str,
    is_of_blender: bool,
    pictures: BTreeMap<usize, Option<Source>>,
    worn: BTreeMap<usize, Worn>,
}

struct Looking<'a, 'b> {
    of: &'b mut Materials<'a>,
    material: &'a Material,
    look: Look,
    sets: Vec<String>,
}

fn upside_down(at: DVec2) -> DVec2 {
    BEFORE_THE_TEXTURE + DVec2::new(at.x, -at.y)
}

fn onto_the_picture(moves: &Moves) -> impl Fn(DVec2) -> DVec2 {
    let [translation, scaling, turns_about, scales_about] = [
        moves.translation,
        moves.scaling,
        moves.turns_about,
        moves.scales_about,
    ]
    .map(DVec2::from);

    let scaling = scaling.map(|part| if part == 0.0 { 1.0 } else { part });
    let turned_back = DMat2::from_angle(-moves.rotation.to_radians());
    let is_swapped = moves.is_swapped;

    move |at| {
        let at = if is_swapped {
            DVec2::new(at.y, at.x)
        } else {
            at
        };
        let turned = turned_back * (at - translation - turns_about) + turns_about;

        (turned - scales_about) * scaling + scales_about
    }
}

fn as_blender_means(moves: Moves) -> Moves {
    Moves {
        rotation: -moves.rotation.to_degrees(),
        ..moves
    }
}

fn laid_by(moves: &Moves, laid: &mut Laid) -> bool {
    let onto = onto_the_picture(moves);
    let of = |at: DVec2| upside_down(onto(upside_down(at)));

    let offset = of(DVec2::ZERO);
    let [right, down] = [DVec2::X, DVec2::Y].map(|way| of(way) - offset);
    let across = right.length();

    if across < f64::EPSILON {
        return false;
    }

    laid.offset = offset.as_vec2().into();
    laid.scale = DVec2::new(across, right.perp_dot(down) / across)
        .as_vec2()
        .into();
    laid.rotation = f64::atan2(-right.y, right.x) as f32;

    right.dot(down).abs() <= LEANS_FROM * across * down.length()
}

impl<'a> Materials<'a> {
    pub fn of(scene: &'a Scene, beside: &'a Beside, walked: &'a Walked, model: &'a str) -> Self {
        let settings = scene.settings();
        let is_of_blender = settings
            .original_application()
            .into_iter()
            .chain([settings.creator()])
            .any(|name| name.contains(BLENDER));

        Self {
            scene,
            beside,
            walked,
            model,
            is_of_blender,
            pictures: BTreeMap::new(),
            worn: BTreeMap::new(),
        }
    }

    pub fn told(&mut self, told: &mut Told, material: Option<usize>) -> Result<Worn> {
        let Some((number, material)) =
            material.and_then(|number| Some((number, self.scene.materials().get(number)?)))
        else {
            return Ok(Worn::default());
        };

        if let Some(worn) = self.worn.get(&number) {
            return Ok(worn.clone());
        }

        let model = self.model;
        let mut looking = Looking {
            look: Look {
                name: (!material.name().is_empty()).then(|| material.name().to_owned()),
                ..Look::default()
            },
            of: self,
            material,
            sets: Vec::new(),
        };

        looking.looks();

        let Looking { look, sets, .. } = looking;

        let worn = Worn {
            index: Some(look.told(told, model)?),
            sets,
        };

        self.worn.insert(number, worn.clone());

        Ok(worn)
    }
}

fn first(map: &MaterialMap) -> f32 {
    map.value[0] as f32
}

fn colour(map: &MaterialMap) -> [f32; 3] {
    let [red, green, blue, _] = map.value.map(|part| part as f32);

    if map.value_components == 1 {
        [red; 3]
    } else {
        [red, green, blue]
    }
}

fn mean([red, green, blue]: [f32; 3]) -> f32 {
    (red + green + blue) / 3.0
}

const fn finite(number: f32) -> f32 {
    if number.is_finite() { number } else { 0.0 }
}

impl Looking<'_, '_> {
    fn source_of(&mut self, number: usize, texture: &Texture) -> Option<Source> {
        if let Some(known) = self.of.pictures.get(&number) {
            return known.clone();
        }

        let mut source =
            (!texture.content().is_empty()).then(|| Source::Within(Arc::from(texture.content())));

        if source.is_none() {
            let written = [
                texture.relative_filename(),
                texture.filename(),
                texture.absolute_filename(),
            ];
            let found = written
                .iter()
                .map(|written| self.of.beside.picture(written))
                .find(|found| *found != Found::Nowhere);
            let named = written
                .iter()
                .find(|written| !written.is_empty())
                .copied()
                .unwrap_or_default();

            match found {
                Some(Found::At(path)) => source = Some(Source::File(path)),

                Some(Found::OfAKindNotRead) => self
                    .look
                    .leaves_out(format!("{named}, a picture of a kind not read")),

                Some(Found::Nowhere) | None => self
                    .look
                    .leaves_out(format!("{named}, which is not beside it")),
            }
        }

        self.of.pictures.insert(number, source.clone());

        source
    }

    fn set_named(&mut self, name: &str) -> usize {
        let known = self.sets.iter().position(|set| set == name);

        known.unwrap_or_else(|| {
            self.sets.push(name.to_owned());

            self.sets.len() - 1
        })
    }

    fn mapped(&mut self, number: usize) -> Option<Mapped> {
        let textures = self.of.scene.textures();
        let texture = textures.get(number)?;

        let shown = if texture.is_layered() {
            self.look
                .leaves_out("all but the first of pictures laid over one another");

            *texture.file_textures().first()?
        } else {
            number
        };
        let texture = textures.get(shown)?;

        let source = self.source_of(shown, texture)?;

        let mut laid = Laid {
            set: self.set_named(texture.uv_set()),
            is_held: texture.wrap().map(|wrap| wrap == HELD_AT_ITS_EDGE),
            ..Laid::default()
        };
        let moves = texture
            .source_id()
            .and_then(|id| self.of.walked.moves.get(&id).copied())
            .map(|moves| {
                if self.of.is_of_blender {
                    as_blender_means(moves)
                } else {
                    moves
                }
            });

        if moves.is_some_and(|moves| !laid_by(&moves, &mut laid)) {
            self.look
                .leaves_out("how far a picture leans as it is laid");
        }

        Some(Mapped::whole(source, laid))
    }

    fn map(&mut self, map: Option<&MaterialMap>) -> Option<Mapped> {
        let number = map.filter(|map| map.texture_enabled)?.texture?;

        self.mapped(number)
    }

    fn factor(&self, name: &str, unsaid: f32) -> f32 {
        self.material
            .pbr_map(name)
            .filter(|map| map.has_value)
            .map_or(unsaid, |map| finite(first(map)))
    }

    fn coloured(&mut self, name: &str, factor: f32, unsaid: [f32; 3]) -> Times<[f32; 3]> {
        let material = self.material;
        let said = material.pbr_map(name);
        let map = self.map(said);

        let of_its_own = match (said, &map) {
            (_, Some(_)) => [1.0; 3],
            (Some(said), None) if said.has_value => colour(said).map(finite),
            _ => unsaid,
        };

        Times {
            factor: of_its_own.map(|part| part * factor),
            map,
        }
    }

    fn measured(&mut self, name: &str, unsaid: f32) -> Times<f32> {
        let material = self.material;
        let map = self.map(material.pbr_map(name));

        Times {
            factor: if map.is_some() {
                1.0
            } else {
                self.factor(name, unsaid)
            },
            map,
        }
    }

    fn is(&self, feature: &str) -> bool {
        self.material
            .feature(feature)
            .is_some_and(|feature| feature.enabled)
    }

    fn property(&self, name: &str) -> Option<f32> {
        self.material
            .source_property(name.as_bytes())
            .map(|property| finite(property.value_real[0] as f32))
    }

    fn looks(&mut self) {
        let lamberts = self
            .material
            .shading_model()
            .eq_ignore_ascii_case("lambert");

        let base = self.measured_factor("base_factor");

        self.look.colour = self.coloured("base_color", base, self.look.colour.factor);
        self.relief();

        if self.is("pbr") {
            self.is_physical();
        } else if self.of.is_of_blender {
            self.is_of_an_older_kind();
            self.is_as_blender_writes_it();
        } else {
            self.is_of_an_older_kind();

            if lamberts {
                self.look.reflects = Times::of(0.0);
                self.look.roughness = Times::of(1.0);
            } else {
                self.shines();
            }
        }

        self.tells_what_covers();
    }

    fn measured_factor(&mut self, name: &str) -> f32 {
        let material = self.material;

        if material
            .pbr_map(name)
            .is_some_and(|map| map.texture.is_some() && map.texture_enabled)
        {
            self.look
                .leaves_out("a picture of how much of its colour is meant");

            return 1.0;
        }

        self.factor(name, 1.0)
    }

    fn relief(&mut self) {
        let material = self.material;
        let normals = self.map(material.pbr_map("normal_map"));

        let bump = material.fbx_map("bump");
        let times = material
            .fbx_map("bump_factor")
            .filter(|map| map.has_value)
            .map_or(1.0, |map| finite(first(map)));

        self.look.relief = match normals {
            Some(normals) => Some((normals, Relief::EitherKind, times)),
            None => self.map(bump).map(|map| (map, Relief::EitherKind, times)),
        };
    }

    fn is_of_an_older_kind(&mut self) {
        let glows = self.factor("emission_factor", 1.0);

        self.look.glow = self.coloured("emission_color", glows, [0.0; 3]);

        for (name, what) in [
            ("reflection_color", "a picture of what it reflects"),
            ("ambient_color", "a picture of its ambient light"),
            ("displacement", "displacement"),
            ("vector_displacement", "displacement"),
        ] {
            if self
                .material
                .fbx_map(name)
                .is_some_and(|map| map.texture.is_some())
            {
                self.look.leaves_out(what);
            }
        }
    }

    fn shines(&mut self) {
        let material = self.material;
        let said = |name: &str| material.fbx_map(name).filter(|map| map.has_value);

        let factor = said("specular_factor").map_or(1.0, first);
        let shine = said("specular_color")
            .map_or([REFLECTS_AS_GLASS; 3], colour)
            .map(|part| finite(part * factor));
        let most = shine.into_iter().fold(0.0, f32::max);

        self.look.reflects = Times::of(most / REFLECTS_AS_GLASS);
        self.look.reflects_in = Times {
            factor: if most > 0.0 {
                shine.map(|part| part / most)
            } else {
                [1.0; 3]
            },
            map: self.map(material.fbx_map("specular_color")),
        };

        let exponent = material.fbx_map("specular_exponent");

        self.look.roughness = match self.map(exponent) {
            Some(mut map) => {
                map.channel.is_turned_over = true;

                Times {
                    factor: 1.0,
                    map: Some(map),
                }
            }

            None => Times::of(
                exponent
                    .filter(|map| map.has_value)
                    .map_or(self.look.roughness.factor, |map| {
                        shine_as_roughness(finite(first(map)))
                    }),
            ),
        };
    }

    fn is_as_blender_writes_it(&mut self) {
        let material = self.material;
        let metal = material.fbx_map("reflection_factor");
        let metal_map = self.map(metal);

        self.look.roughness = self.measured("roughness", self.look.roughness.factor);
        self.look.metalness = Times {
            factor: match (&metal_map, metal) {
                (Some(_), _) => 1.0,
                (None, Some(metal)) => finite(first(metal)),
                (None, None) => 0.0,
            },
            map: metal_map,
        };
    }

    fn is_physical(&mut self) {
        let glows = match self.property("emission_luminance") {
            Some(_) => self.factor("emission_factor", 0.0) / NITS_THAT_COUNT_AS_ONE,
            None => self.factor("emission_factor", 1.0),
        };

        self.look.glow = self.coloured("emission_color", glows, [0.0; 3]);
        self.look.metalness = self.measured("metalness", 0.0);

        let is_as_gloss = self.is("roughness_as_glossiness");
        let named = if is_as_gloss {
            "glossiness"
        } else {
            "roughness"
        };
        let mut rough = self.measured(named, 0.5);

        if is_as_gloss {
            match &mut rough.map {
                Some(map) => map.channel.is_turned_over = true,
                None => rough.factor = 1.0 - rough.factor,
            }
        }

        self.look.roughness = rough;
        self.look.reflects = Times::of(self.factor("specular_factor", 1.0));
        self.look.reflects_in = self.coloured("specular_color", 1.0, [1.0; 3]);

        let index = self.factor("specular_ior", self.look.index);

        if index >= 1.0 {
            self.look.index = index;
        }

        self.look.transmission = self.factor("transmission_factor", 0.0);

        let sheen = self.factor("sheen_factor", 0.0);

        if sheen > 0.0 {
            self.look.sheen = self.coloured("sheen_color", sheen, [1.0; 3]);
            self.look.sheen_roughness = self.factor("sheen_roughness", 0.3);
        }

        self.is_coated();
        self.is_drawn_out();

        for (name, what) in [
            (
                "coat_anisotropy",
                "a highlight of its coat drawn out one way",
            ),
            ("subsurface_factor", "light that seeps under its surface"),
            ("thin_film_factor", "a thin film"),
        ] {
            if self.factor(name, 0.0) > 0.0 {
                self.look.leaves_out(what);
            }
        }

        if self
            .material
            .pbr_map("displacement_map")
            .is_some_and(|map| map.texture.is_some())
        {
            self.look.leaves_out("displacement");
        }
    }

    fn is_coated(&mut self) {
        self.look.coat = self.measured("coat_factor", 0.0);

        if self.look.coat.factor <= 0.0 {
            return;
        }

        let material = self.material;

        self.look.coat_roughness = if self.is("coat_roughness_as_glossiness") {
            let glossy = self.measured("coat_glossiness", 1.0);

            if glossy.map.is_some() {
                self.look.leaves_out("the picture of the gloss of its coat");
            }

            Times::of(1.0 - glossy.factor)
        } else {
            self.measured("coat_roughness", 0.0)
        };
        self.look.coat_relief = self
            .map(material.pbr_map("coat_normal"))
            .map(|map| (map, Relief::EitherKind, 1.0));

        let is_clear = material.pbr_map("coat_color").is_none_or(|said| {
            said.texture.is_none() && (!said.has_value || colour(said) == [1.0; 3])
        });

        if !is_clear {
            self.look.leaves_out("the colour of its coat");
        }
    }

    fn is_drawn_out(&mut self) {
        let said = self.factor("specular_anisotropy", 0.0);
        let counts_down_from_one = self
            .material
            .source_property(DRAWN_OUT_BY_3DS_MAX.as_bytes())
            .is_some();

        self.look.drawn_out = DrawnOut {
            share: if counts_down_from_one {
                1.0 - said
            } else {
                said
            },
            turns: self.factor("specular_rotation", 0.0),
        };

        if ["specular_anisotropy", "specular_rotation"]
            .iter()
            .filter_map(|name| self.material.pbr_map(name))
            .any(|map| map.texture.is_some())
        {
            self.look
                .leaves_out("a picture of how far its highlight is drawn out");
        }
    }

    fn tells_what_covers(&mut self) {
        let material = self.material;

        if self.is("pbr") {
            let said = material.pbr_map("opacity");
            let map = self.map(said);

            self.look.covers = Times {
                factor: match (&map, said) {
                    (None, Some(said)) if said.has_value => finite(mean(colour(said))),
                    _ => 1.0,
                },
                map,
            };
        } else {
            let [clear, how_clear] = ["transparency_color", "transparency_factor"]
                .map(|name| material.fbx_map(name).filter(|map| map.has_value));

            let worked_out = 1.0
                - clear.map_or(1.0, |map| finite(mean(colour(map))))
                    * how_clear.map_or(0.0, |map| finite(first(map)));
            let share = [self.property("Opacity"), Some(worked_out)]
                .into_iter()
                .flatten()
                .find(|share| *share > 0.0 && *share < 1.0);
            let map = ["transparency_color", "transparency_factor"]
                .iter()
                .find_map(|name| self.map(material.fbx_map(name)));

            self.look.covers = Times {
                factor: match &map {
                    Some(_) => 1.0,
                    None => share.unwrap_or(1.0),
                },
                map,
            };
        }

        if let Some(map) = &mut self.look.covers.map
            && map.channel.part == Part::Brightness
        {
            map.channel.part = Part::AlphaOrBrightness;
        }
    }
}

#[cfg(test)]
mod tests {
    use glam::{DVec2, Mat2, Vec2};

    use super::{Laid, Moves, laid_by, onto_the_picture};

    #[test]
    fn a_picture_moved_turned_and_scaled_is_laid_as_the_file_says_seen_from_above() {
        let moves = Moves {
            translation: [0.2, -0.3],
            rotation: 30.0,
            scaling: [0.5, 0.5],
            turns_about: [0.5, 0.5],
            scales_about: [0.1, 0.2],
            is_swapped: false,
        };
        let mut laid = Laid::default();

        assert!(laid_by(&moves, &mut laid));

        for at in [[0.0, 0.0], [1.0, 0.25], [0.3, 0.9]] {
            let [across, up] = at;

            let wanted = onto_the_picture(&moves)(DVec2::new(across, up));

            let below = Vec2::new(across as f32, 1.0 - up as f32) * Vec2::from(laid.scale);
            let turned = Mat2::from_angle(-laid.rotation) * below + Vec2::from(laid.offset);

            assert!(
                (turned.x - wanted.x as f32).abs() < 1e-5,
                "{turned} {wanted}"
            );
            assert!(
                (1.0 - turned.y - wanted.y as f32).abs() < 1e-5,
                "{turned} {wanted}"
            );
        }
    }
}
