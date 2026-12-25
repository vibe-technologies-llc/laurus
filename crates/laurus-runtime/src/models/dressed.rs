use std::collections::{BTreeMap, BTreeSet};

use glam::Vec3;
use laurus_render::{Cut, Fitted, Lent, Material, MeshId, OutfitId, World};
use laurus_scene::{self as scene, Wears};

use super::{Guise, Held, Models, which_is_worn_by};
use crate::{
    askers::{Ask, Askers},
    materials::{Materials, Worn},
};

const CUT_AS_IF: f32 = 0.5;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MadeFor {
    cut: BTreeSet<usize>,
    glowing: BTreeSet<usize>,
}

pub struct Dressed {
    id: OutfitId,
    instead: BTreeMap<MeshId, MeshId>,
    lent: Vec<(usize, Lent)>,
    as_of: u64,
}

impl MadeFor {
    pub fn all_of_one(worn: Option<&Worn>) -> Self {
        const THE_ONLY_ONE: usize = 0;

        let which = |is_so: fn(&Worn) -> bool| {
            worn.filter(|worn| is_so(worn))
                .map(|_| THE_ONLY_ONE)
                .into_iter()
                .collect()
        };

        Self {
            cut: which(|worn| worn.is_cut),
            glowing: which(|worn| worn.glows),
        }
    }

    pub fn cut_as(materials: &[laurus_asset::Material]) -> Self {
        Self {
            cut: materials
                .iter()
                .enumerate()
                .filter(|(_, material)| material.cut != laurus_asset::Cut::Nothing)
                .map(|(number, _)| number)
                .collect(),
            glowing: BTreeSet::new(),
        }
    }

    pub fn does_for(&self, wanted: &Self) -> bool {
        wanted.cut.is_subset(&self.cut) && wanted.glowing.is_subset(&self.glowing)
    }

    pub fn is_nothing(&self) -> bool {
        self.cut.is_empty() && self.glowing.is_empty()
    }

    fn takes(&mut self, other: Self) {
        self.cut.extend(other.cut);
        self.glowing.extend(other.glowing);
    }

    pub fn as_if_worn(&self, materials: &mut [Material]) {
        for number in &self.cut {
            if let Some(material) = materials.get_mut(*number) {
                material.cut = Cut::Below(CUT_AS_IF);
            }
        }

        for number in &self.glowing {
            if let Some(material) = materials.get_mut(*number) {
                material.nits.factor = Vec3::ONE;
            }
        }
    }
}

impl Held {
    fn worn_by_its_slots(
        &self,
        wears: &Wears,
        materials: &Materials,
    ) -> (Vec<(usize, Lent)>, MadeFor) {
        let mut lent = Vec::new();
        let mut wanted = MadeFor::default();

        for number in self.model.slots_of_its_own() {
            let worn = wears
                .on(&self.model.slot(number))
                .and_then(|file| materials.worn(file));
            let Some(worn) = worn else {
                continue;
            };

            lent.push((number, worn.lent));

            if worn.is_cut {
                wanted.cut.insert(number);
            }

            if worn.glows {
                wanted.glowing.insert(number);
            }
        }

        (lent, wanted)
    }

    pub fn lends(&self, wears: &str, materials: &Materials) -> (Vec<(usize, Lent)>, MadeFor) {
        let wears = Wears::read(wears);
        let mut lent = Vec::new();
        let mut wanted = MadeFor::default();

        for (number, material) in self.model.materials.iter().enumerate() {
            let worn = wears
                .on(&self.model.slot(number))
                .and_then(|file| materials.worn(file));
            let (one, is_cut, glows) = match worn {
                Some(worn) => (worn.lent, worn.is_cut, worn.glows),
                None => (
                    Lent::its_own(self.parcel, number as u32),
                    material.cut != laurus_asset::Cut::Nothing,
                    material.glow.factor.iter().any(|glow| *glow > 0.0),
                ),
            };

            lent.push((number, one));

            if is_cut {
                wanted.cut.insert(number);
            }

            if glows {
                wanted.glowing.insert(number);
            }
        }

        (lent, wanted)
    }

    pub(super) fn mesh_lent_to(&self, wears: &str, mesh: MeshId) -> Option<MeshId> {
        if wears.is_empty() {
            return None;
        }

        self.dressed.get(wears)?.instead.get(&mesh).copied()
    }

    fn is_dressed(
        &mut self,
        wears: &str,
        materials: &Materials,
        world: &mut World,
    ) -> laurus_render::Result<bool> {
        let as_of = materials.changes();

        if self
            .dressed
            .get(wears)
            .is_some_and(|dressed| dressed.as_of == as_of)
        {
            return Ok(false);
        }

        let (lent, wanted) = self.worn_by_its_slots(&Wears::read(wears), materials);

        self.wanted_for.takes(wanted);

        if let Some(dressed) = self.dressed.get_mut(wears)
            && dressed.lent == lent
        {
            dressed.as_of = as_of;

            return Ok(false);
        }

        if let Some(before) = self.dressed.remove(wears) {
            world.takes_off(before.id);
        }

        let Fitted { id, instead } = world.puts_on_what_is_lent(self.parcel, &lent)?;

        self.dressed.insert(
            wears.to_owned(),
            Dressed {
                id,
                instead,
                lent,
                as_of,
            },
        );

        Ok(true)
    }
}

impl Models {
    pub(super) fn are_dressed(&mut self, askers: &Askers, world: &mut World) {
        let mut worn = BTreeSet::new();
        let mut is_changed = false;

        for (ask, _) in askers.asks() {
            let Ask::Seen {
                file,
                variant,
                wears,
                shade,
                ..
            } = ask
            else {
                continue;
            };

            if wears.is_empty() {
                continue;
            }

            let Some(held) = self.held.get_mut(file) else {
                continue;
            };
            let asked = shade.asked_of(file, variant);

            let Some(held) =
                which_is_worn_by(held, &asked, shade.guise).and_then(|which| held.get_mut(which))
            else {
                continue;
            };

            match held.is_dressed(wears, &self.materials, world) {
                Ok(is_new) => is_changed |= is_new,

                Err(error) => tracing::error!(
                    error = &error as &dyn std::error::Error,
                    model = file,
                    "a model could not be dressed in the materials it wears"
                ),
            }

            worn.insert((held.parcel, wears.as_str()));
        }

        for held in self.held.values_mut().flatten() {
            let parcel = held.parcel;
            let taken_off = held
                .dressed
                .extract_if(.., |wears, _| !worn.contains(&(parcel, wears.as_str())));

            for (_, dressed) in taken_off {
                world.takes_off(dressed.id);
                is_changed = true;
            }
        }

        self.changes += u64::from(is_changed);
    }

    pub fn slot_of(&self, model: &scene::Model, guise: Guise, part: u32) -> Option<String> {
        let held = self.worn_by(model, guise)?;
        let number = held.placings.get(part as usize)?.material;

        held.model
            .slots_of_its_own()
            .contains(&number)
            .then(|| held.model.slot(number))
    }

    pub fn slots_in(&self, model: &scene::Model, guise: Guise) -> Vec<String> {
        self.worn_by(model, guise).map_or_else(Vec::new, |held| {
            held.model
                .slots_of_its_own()
                .map(|number| held.model.slot(number))
                .collect()
        })
    }
}
