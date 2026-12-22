use crate::{
    error::{Error, Part, Result},
    gltf::{
        document::{AlphaMode, Document, Mapping, Primitive},
        laying::{Laying, Layings},
        shape::Dressing,
    },
    model::{Material, Variant, Worn},
    rig::name_short_enough_to_keep,
    tidied::Layers,
};

pub struct Dressed<'a> {
    pub materials: &'a [Material],
    pub layings: &'a [Layings],
    pub alpha_modes: &'a [AlphaMode],
}

#[derive(PartialEq)]
struct CookedFor<'a> {
    own: &'a Laying,
    others: &'a [Laying],
    relief_is_read_by: Option<u8>,
    layers: Layers,
    is_opaque: bool,
}

pub struct Asked<'a> {
    pub mesh: usize,
    pub primitive: &'a Primitive,
    pub material: u32,
    pub stands_in: bool,
}

struct Change {
    variant: usize,
    of: usize,
    material: u32,
    as_asked: usize,
}

#[derive(Default)]
pub struct Varied {
    changes: Vec<Change>,
}

impl<'a> Dressed<'a> {
    pub fn dressing(&self, material: u32) -> Dressing<'a> {
        Dressing {
            alpha_mode: self.alpha_modes[material as usize],
            layings: &self.layings[material as usize],
        }
    }

    fn cooked_for(&self, number: u32) -> CookedFor<'a> {
        let material = &self.materials[number as usize];
        let Dressing {
            alpha_mode,
            layings,
        } = self.dressing(number);

        CookedFor {
            own: &layings.own,
            others: &layings.others,
            relief_is_read_by: material.relief.texture.map(|_| material.sets.relief),
            layers: Layers::of(material),
            is_opaque: alpha_mode == AlphaMode::Opaque,
        }
    }
}

impl Varied {
    pub fn asks(
        &mut self,
        document: &Document,
        dressed: &Dressed<'_>,
        base: usize,
        asked: &mut Vec<Asked<'_>>,
    ) -> Result<()> {
        let Asked {
            mesh,
            primitive,
            material: own,
            ..
        } = asked[base];
        let mut cooked: Vec<(CookedFor<'_>, usize)> = vec![(dressed.cooked_for(own), base)];

        for Mapping { material, variants } in &primitive.extensions.variants.mappings {
            let missing = |part, index| Error::Missing { part, index };

            if *material >= document.materials.len() {
                return Err(missing(Part::Material, *material));
            }

            if let Some(variant) = variants
                .iter()
                .find(|variant| **variant >= document.extensions.variants.variants.len())
            {
                return Err(missing(Part::Variant, *variant));
            }

            let number = *material as u32;

            if number == own || variants.is_empty() {
                continue;
            }

            let wanted = dressed.cooked_for(number);
            let alike = cooked.iter().find(|(cooked, _)| *cooked == wanted);

            let as_asked = match alike {
                Some((_, at)) => *at,

                None => {
                    asked.push(Asked {
                        mesh,
                        primitive,
                        material: number,
                        stands_in: true,
                    });
                    cooked.push((wanted, asked.len() - 1));

                    asked.len() - 1
                }
            };

            self.changes.extend(variants.iter().map(|variant| Change {
                variant: *variant,
                of: base,
                material: number,
                as_asked,
            }));
        }

        Ok(())
    }

    pub fn variants(&self, document: &Document, numbers: &[[Option<usize>; 2]]) -> Vec<Variant> {
        let mut variants: Vec<Variant> = document
            .extensions
            .variants
            .variants
            .iter()
            .zip(1..)
            .map(|(variant, number)| Variant {
                name: variant
                    .name
                    .as_deref()
                    .map_or_else(|| format!("variant {number}"), name_short_enough_to_keep),
                worn: Vec::new(),
            })
            .collect();

        for change in &self.changes {
            let worn = &mut variants[change.variant].worn;
            let Some(mesh) = numbers[change.of][0].map(|mesh| mesh as u32) else {
                continue;
            };

            if worn.iter().all(|worn| worn.mesh != mesh) {
                worn.push(Worn {
                    mesh,
                    material: change.material,
                    instead: numbers[change.as_asked][1].map(|instead| instead as u32),
                });
            }
        }

        variants
    }
}
