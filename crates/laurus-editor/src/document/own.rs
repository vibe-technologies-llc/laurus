use std::collections::BTreeMap;

use laurus_asset::{Figure, Rules};
use laurus_scene::{CastFile, EffectFile, MaterialFile, SharedFile, StoryFile};

use super::own_files::{Drafted, OwnFile, OwnFiles, Sides, Stands};
use crate::error::Result;

type SidesByFile<File> = BTreeMap<String, Sides<File>>;

#[derive(Default)]
pub struct Own {
    pub materials: OwnFiles<MaterialFile>,
    pub effects: OwnFiles<EffectFile>,
    pub shared: OwnFiles<SharedFile>,
    pub stories: OwnFiles<StoryFile>,
    pub casts: OwnFiles<CastFile>,
    pub rules: OwnFiles<Rules>,
    pub figures: OwnFiles<Figure>,
}

#[derive(Default)]
pub struct OwnBefore {
    materials: BTreeMap<String, MaterialFile>,
    effects: BTreeMap<String, EffectFile>,
    shared: BTreeMap<String, SharedFile>,
    stories: BTreeMap<String, StoryFile>,
    casts: BTreeMap<String, CastFile>,
    rules: BTreeMap<String, Rules>,
    figures: BTreeMap<String, Figure>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct OwnSides {
    materials: SidesByFile<MaterialFile>,
    effects: SidesByFile<EffectFile>,
    shared: SidesByFile<SharedFile>,
    stories: SidesByFile<StoryFile>,
    casts: SidesByFile<CastFile>,
    rules: SidesByFile<Rules>,
    figures: SidesByFile<Figure>,
}

#[derive(Default)]
pub struct TakenUp {
    materials: Vec<(String, MaterialFile)>,
    effects: Vec<(String, EffectFile)>,
    shared: Vec<(String, SharedFile)>,
    stories: Vec<(String, StoryFile)>,
    casts: Vec<(String, CastFile)>,
    rules: Vec<(String, Rules)>,
    figures: Vec<(String, Figure)>,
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

    pub fn story(&mut self, own: &mut Own, file: &str, says: &StoryFile) {
        becomes(&mut own.stories, &mut self.stories, (file, says));
    }

    pub fn cast(&mut self, own: &mut Own, file: &str, says: &CastFile) {
        becomes(&mut own.casts, &mut self.casts, (file, says));
    }

    pub fn rules(&mut self, own: &mut Own, file: &str, says: &Rules) {
        becomes(&mut own.rules, &mut self.rules, (file, says));
    }

    pub fn figure(&mut self, own: &mut Own, file: &str, says: &Figure) {
        becomes(&mut own.figures, &mut self.figures, (file, says));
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

        for (file, says) in &taken_up.stories {
            self.story(own, file, says);
        }

        for (file, says) in &taken_up.casts {
            self.cast(own, file, says);
        }

        for (file, says) in &taken_up.rules {
            self.rules(own, file, says);
        }

        for (file, says) in &taken_up.figures {
            self.figure(own, file, says);
        }
    }
}

impl TakenUp {
    pub fn is_empty(&self) -> bool {
        self.materials.is_empty()
            && self.effects.is_empty()
            && self.shared.is_empty()
            && self.stories.is_empty()
            && self.casts.is_empty()
            && self.rules.is_empty()
            && self.figures.is_empty()
    }
}

impl OwnSides {
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn len(&self) -> usize {
        self.materials.len()
            + self.effects.len()
            + self.shared.len()
            + self.stories.len()
            + self.casts.len()
            + self.rules.len()
            + self.figures.len()
    }

    pub fn goes_on_with(&mut self, sides: Self) {
        goes_on(&mut self.materials, sides.materials);
        goes_on(&mut self.effects, sides.effects);
        goes_on(&mut self.shared, sides.shared);
        goes_on(&mut self.stories, sides.stories);
        goes_on(&mut self.casts, sides.casts);
        goes_on(&mut self.rules, sides.rules);
        goes_on(&mut self.figures, sides.figures);
    }

    pub fn leaves_out_what_came_back(&mut self) {
        self.materials.retain(|_, [before, after]| before != after);
        self.effects.retain(|_, [before, after]| before != after);
        self.shared.retain(|_, [before, after]| before != after);
        self.stories.retain(|_, [before, after]| before != after);
        self.casts.retain(|_, [before, after]| before != after);
        self.rules.retain(|_, [before, after]| before != after);
        self.figures.retain(|_, [before, after]| before != after);
    }
}

impl Own {
    pub fn are_changed(&self) -> bool {
        self.materials.are_changed()
            || self.effects.are_changed()
            || self.shared.are_changed()
            || self.stories.are_changed()
            || self.casts.are_changed()
            || self.rules.are_changed()
            || self.figures.are_changed()
    }

    pub fn changed_since(&self, before: OwnBefore) -> OwnSides {
        OwnSides {
            materials: self.materials.changed_since(before.materials),
            effects: self.effects.changed_since(before.effects),
            shared: self.shared.changed_since(before.shared),
            stories: self.stories.changed_since(before.stories),
            casts: self.casts.changed_since(before.casts),
            rules: self.rules.changed_since(before.rules),
            figures: self.figures.changed_since(before.figures),
        }
    }

    pub fn goes_to(&mut self, sides: &OwnSides, after: bool) {
        goes_to(&mut self.materials, &sides.materials, after);
        goes_to(&mut self.effects, &sides.effects, after);
        goes_to(&mut self.shared, &sides.shared, after);
        goes_to(&mut self.stories, &sides.stories, after);
        goes_to(&mut self.casts, &sides.casts, after);
        goes_to(&mut self.rules, &sides.rules, after);
        goes_to(&mut self.figures, &sides.figures, after);
    }

    pub fn are_called(&mut self, before: &Stands, anew: &Stands) {
        self.materials.are_called(before, anew);
        self.effects.are_called(before, anew);
        self.stories.are_called(before, anew);
        self.casts.are_called(before, anew);
        self.figures.are_called(before, anew);
    }

    pub fn are_to_be_looked_at_again(&mut self) -> bool {
        let are_due = [
            self.materials.are_to_be_looked_at_again(),
            self.effects.are_to_be_looked_at_again(),
            self.shared.are_to_be_looked_at_again(),
            self.stories.are_to_be_looked_at_again(),
            self.casts.are_to_be_looked_at_again(),
            self.rules.are_to_be_looked_at_again(),
            self.figures.are_to_be_looked_at_again(),
        ];

        are_due.contains(&true)
    }

    pub fn with_what_was_written_elsewhere(&mut self) -> (TakenUp, Result<()>) {
        let (materials, materials_went) = self.materials.with_what_was_written_elsewhere();
        let (effects, effects_went) = self.effects.with_what_was_written_elsewhere();
        let (shared, shared_went) = self.shared.with_what_was_written_elsewhere();
        let (stories, stories_went) = self.stories.with_what_was_written_elsewhere();
        let (casts, casts_went) = self.casts.with_what_was_written_elsewhere();
        let (rules, rules_went) = self.rules.with_what_was_written_elsewhere();
        let (figures, figures_went) = self.figures.with_what_was_written_elsewhere();

        (
            TakenUp {
                materials,
                effects,
                shared,
                stories,
                casts,
                rules,
                figures,
            },
            materials_went
                .and(effects_went)
                .and(shared_went)
                .and(stories_went)
                .and(casts_went)
                .and(rules_went)
                .and(figures_went),
        )
    }

    pub fn changed(&self) -> impl Iterator<Item = Stands> {
        stand(self.materials.changed())
            .chain(stand(self.effects.changed()))
            .chain(stand(self.shared.changed()))
            .chain(stand(self.stories.changed()))
            .chain(stand(self.casts.changed()))
            .chain(stand(self.rules.changed()))
            .chain(stand(self.figures.changed()))
    }

    pub fn write(&mut self) -> Result<()> {
        self.materials.write()?;
        self.effects.write()?;
        self.shared.write()?;
        self.stories.write()?;
        self.casts.write()?;
        self.rules.write()?;
        self.figures.write()
    }
}
