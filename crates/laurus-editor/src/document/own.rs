use std::collections::BTreeMap;

use laurus_scene::{EffectFile, MaterialFile, SharedFile};

use super::own_files::{Drafted, OwnFile, OwnFiles, Sides, Stands};
use crate::error::Result;

type SidesByFile<File> = BTreeMap<String, Sides<File>>;

#[derive(Default)]
pub struct Own {
    pub materials: OwnFiles<MaterialFile>,
    pub effects: OwnFiles<EffectFile>,
    pub shared: OwnFiles<SharedFile>,
}

#[derive(Default)]
pub struct OwnBefore {
    materials: BTreeMap<String, MaterialFile>,
    effects: BTreeMap<String, EffectFile>,
    shared: BTreeMap<String, SharedFile>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct OwnSides {
    materials: SidesByFile<MaterialFile>,
    effects: SidesByFile<EffectFile>,
    shared: SidesByFile<SharedFile>,
}

#[derive(Default)]
pub struct TakenUp {
    materials: Vec<(String, MaterialFile)>,
    effects: Vec<(String, EffectFile)>,
    shared: Vec<(String, SharedFile)>,
}

fn goes_on<File: Clone>(all: &mut SidesByFile<File>, with: SidesByFile<File>) {
    for (file, [before, after]) in with {
        all.entry(file)
            .and_modify(|sides| sides[1].clone_from(&after))
            .or_insert([before, after]);
    }
}

fn becomes<File: OwnFile>(
    files: &mut OwnFiles<File>,
    before: &mut BTreeMap<String, File>,
    (file, says): (&str, &File),
) {
    if let Some(was) = files.becomes(file, says) {
        before.entry(file.to_owned()).or_insert(was);
    }
}

fn goes_to<File: OwnFile>(files: &mut OwnFiles<File>, sides: &SidesByFile<File>, after: bool) {
    for (file, sides) in sides {
        files.becomes(file, &sides[usize::from(after)]);
    }
}

fn stand<File>(changed: Vec<Drafted<File>>) -> impl Iterator<Item = Stands> {
    changed.into_iter().map(|drafted| drafted.stands)
}

impl OwnBefore {
    pub fn material(&mut self, own: &mut Own, file: &str, says: &MaterialFile) {
        becomes(&mut own.materials, &mut self.materials, (file, says));
    }

    pub fn effect(&mut self, own: &mut Own, file: &str, says: &EffectFile) {
        becomes(&mut own.effects, &mut self.effects, (file, says));
    }

    pub fn shared_values(&mut self, own: &mut Own, file: &str, says: &SharedFile) {
        becomes(&mut own.shared, &mut self.shared, (file, says));
    }

    pub fn takes_up(&mut self, own: &mut Own, taken_up: &TakenUp) {
        for (file, says) in &taken_up.materials {
            self.material(own, file, says);
        }

        for (file, says) in &taken_up.effects {
            self.effect(own, file, says);
        }

        for (file, says) in &taken_up.shared {
            self.shared_values(own, file, says);
        }
    }
}

impl TakenUp {
    pub fn is_empty(&self) -> bool {
        self.materials.is_empty() && self.effects.is_empty() && self.shared.is_empty()
    }
}

impl OwnSides {
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn len(&self) -> usize {
        self.materials.len() + self.effects.len() + self.shared.len()
    }

    pub fn goes_on_with(&mut self, sides: Self) {
        goes_on(&mut self.materials, sides.materials);
        goes_on(&mut self.effects, sides.effects);
        goes_on(&mut self.shared, sides.shared);
    }

    pub fn leaves_out_what_came_back(&mut self) {
        self.materials.retain(|_, [before, after]| before != after);
        self.effects.retain(|_, [before, after]| before != after);
        self.shared.retain(|_, [before, after]| before != after);
    }
}

impl Own {
    pub fn are_changed(&self) -> bool {
        self.materials.are_changed() || self.effects.are_changed() || self.shared.are_changed()
    }

    pub fn changed_since(&self, before: OwnBefore) -> OwnSides {
        OwnSides {
            materials: self.materials.changed_since(before.materials),
            effects: self.effects.changed_since(before.effects),
            shared: self.shared.changed_since(before.shared),
        }
    }

    pub fn goes_to(&mut self, sides: &OwnSides, after: bool) {
        goes_to(&mut self.materials, &sides.materials, after);
        goes_to(&mut self.effects, &sides.effects, after);
        goes_to(&mut self.shared, &sides.shared, after);
    }

    pub fn are_called(&mut self, before: &Stands, anew: &Stands) {
        self.materials.are_called(before, anew);
        self.effects.are_called(before, anew);
    }

    pub fn are_to_be_looked_at_again(&mut self) -> bool {
        let are_due = [
            self.materials.are_to_be_looked_at_again(),
            self.effects.are_to_be_looked_at_again(),
            self.shared.are_to_be_looked_at_again(),
        ];

        are_due.contains(&true)
    }

    pub fn with_what_was_written_elsewhere(&mut self) -> (TakenUp, Result<()>) {
        let (materials, materials_went) = self.materials.with_what_was_written_elsewhere();
        let (effects, effects_went) = self.effects.with_what_was_written_elsewhere();
        let (shared, shared_went) = self.shared.with_what_was_written_elsewhere();

        (
            TakenUp {
                materials,
                effects,
                shared,
            },
            materials_went.and(effects_went).and(shared_went),
        )
    }

    pub fn changed(&self) -> impl Iterator<Item = Stands> {
        stand(self.materials.changed())
            .chain(stand(self.effects.changed()))
            .chain(stand(self.shared.changed()))
    }

    pub fn write(&mut self) -> Result<()> {
        self.materials.write()?;
        self.effects.write()?;
        self.shared.write()
    }
}
