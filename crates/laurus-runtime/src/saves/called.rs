use std::{collections::BTreeSet, fs, io, mem, path::Path};

use laurus_scene::{Error, Id, Parts, Registry, Result, Scene, headed, undated};
use toml::{Table, Value};

use super::{
    CHANGES, CLOTHS, DEEPEST_SAID, DRIVING, ENTITY, FILMS, KEPT, KEPT_BEFORE, KIND, LATER, LIMP,
    MIDWAY, MOST_BYTES_OF_A_SAVE, MOVING, REGIONS, SCENE, SCRIPTS, STEPS, TABLE, WALKING, WATCHES,
    changes_in,
};

const NAMED_BY_ENTITY: [&str; 8] = [
    SCRIPTS, MOVING, WALKING, DRIVING, MIDWAY, LIMP, CLOTHS, FILMS,
];

#[derive(Clone, Debug, PartialEq)]
pub struct SaveText {
    scene: String,
    held: Table,
}

fn text_anew(text: &mut String, anew: &impl Fn(&Id) -> Id) {
    if let Some(id) = Id::new(text) {
        *text = anew(&id).to_string();
    }
}

fn said_anew(said: &mut Value, anew: &impl Fn(&Id) -> Id, deep: usize) {
    let Some(deeper) = deep.checked_sub(1) else {
        return;
    };

    match said {
        Value::Array(list) => {
            for said in list {
                said_anew(said, anew, deeper);
            }
        }

        Value::Table(table) => {
            if let Some(Value::String(id)) = table.get_mut(ENTITY) {
                text_anew(id, anew);
            } else if let Some(Value::Table(held)) = table.get_mut(TABLE) {
                every_said_anew(held, anew, deeper);
            }
        }

        _ => {}
    }
}

fn every_said_anew(held: &mut Table, anew: &impl Fn(&Id) -> Id, deep: usize) {
    for (_, said) in held.iter_mut() {
        said_anew(said, anew, deep);
    }
}

fn keys_anew(table: &mut Table, anew: &impl Fn(&Id) -> Id) {
    let held = mem::take(table);

    table.extend(held.into_iter().map(|(mut key, value)| {
        text_anew(&mut key, anew);

        (key, value)
    }));
}

fn section_anew(
    section: &mut Table,
    anew: &impl Fn(&Id) -> Id,
    (after, whole): (&Scene, Option<&Parts>),
    registry: &Registry,
) -> Result<()> {
    let changes = changes_in(section, registry)?;
    let whole = whole.unwrap_or(changes.whole()).clone();

    let changes = changes.called_anew(anew, after).with_whole(whole);

    section.insert(CHANGES.to_owned(), changes.written(registry).into());

    for key in NAMED_BY_ENTITY {
        let Some(Value::Table(table)) = section.get_mut(key) else {
            continue;
        };

        keys_anew(table, anew);

        if key == SCRIPTS {
            for (_, keeps) in table.iter_mut() {
                if let Value::Table(keeps) = keeps {
                    every_said_anew(keeps, anew, DEEPEST_SAID);
                }
            }
        }
    }

    if let Some(Value::Array(later)) = section.get_mut(LATER) {
        for told in later {
            if let Some([_, Value::String(to), _, with_it]) =
                told.as_array_mut().map(Vec::as_mut_slice)
            {
                text_anew(to, anew);
                said_anew(with_it, anew, DEEPEST_SAID);
            }
        }
    }

    Ok(())
}

impl SaveText {
    pub fn opened(path: &Path) -> crate::Result<(String, Self)> {
        let reading = |source| crate::Error::ReadingASave {
            path: path.to_owned(),
            source,
        };
        let bytes = fs::metadata(path).map_err(reading)?.len();

        if bytes > MOST_BYTES_OF_A_SAVE {
            return Err(reading(io::ErrorKind::FileTooLarge.into()));
        }

        let text = fs::read_to_string(path).map_err(reading)?;

        let save = Self::read(&text).map_err(|source| crate::Error::Save {
            path: path.to_owned(),
            source,
        })?;

        Ok((text, save))
    }

    pub fn read(text: &str) -> Result<Self> {
        let mut held = undated(text, KIND, STEPS)?;

        match held.remove(SCENE) {
            Some(Value::String(scene)) => Ok(Self { scene, held }),
            _ => Err(Error::NotOfItsKind { kind: KIND }),
        }
    }

    pub fn scene(&self) -> &str {
        &self.scene
    }

    fn regions(&self) -> impl Iterator<Item = &Table> {
        self.held
            .get(REGIONS)
            .and_then(Value::as_table)
            .into_iter()
            .flatten()
            .filter_map(|(_, section)| section.as_table())
    }

    pub fn names(&self, registry: &Registry) -> Result<BTreeSet<Id>> {
        let mut names = BTreeSet::new();

        for section in [&self.held].into_iter().chain(self.regions()) {
            let changes = changes_in(section, registry)?;

            names.extend(changes.entities().keys().cloned());
            names.extend(changes.gone().iter().cloned());
        }

        Ok(names)
    }

    pub fn made_of(&self, mut scene: Scene, registry: &Registry) -> Result<Scene> {
        let changes = changes_in(&self.held, registry)?;

        scene.whole.clone_from(changes.whole());

        let regions = self
            .regions()
            .map(|section| changes_in(section, registry))
            .collect::<Result<Vec<_>>>()?;

        for changes in [changes].into_iter().chain(regions) {
            scene.entities.retain(|id, _| !changes.gone().contains(id));
            scene.entities.extend(changes.entities().clone());
        }

        Ok(scene)
    }

    pub fn called_anew(
        mut self,
        anew: impl Fn(&Id) -> Id,
        after: &Scene,
        registry: &Registry,
    ) -> Result<Self> {
        let whole = Some(&after.whole);

        section_anew(&mut self.held, &anew, (after, whole), registry)?;

        if let Some(Value::Table(regions)) = self.held.get_mut(REGIONS) {
            keys_anew(regions, &anew);

            for (_, section) in regions.iter_mut() {
                if let Value::Table(section) = section {
                    section_anew(section, &anew, (after, None), registry)?;
                }
            }
        }

        for key in [KEPT, KEPT_BEFORE] {
            if let Some(Value::Table(kept)) = self.held.get_mut(key) {
                every_said_anew(kept, &anew, DEEPEST_SAID);
            }
        }

        if let Some(Value::String(watches)) = self.held.get_mut(WATCHES) {
            text_anew(watches, &anew);
        }

        Ok(self)
    }

    pub fn written(&self) -> String {
        let mut table = self.held.clone();

        table.insert(SCENE.to_owned(), self.scene.as_str().into());

        format!("{}\n{table}", headed(KIND, STEPS))
    }
}

#[cfg(test)]
mod tests {
    use laurus_scene::{Id, Registry, Scene};

    use super::SaveText;

    const SAVE: &str = r#"laurus = "save"
version = 1
scene = "street.toml"
watches = "hut/lamp"
later = [[13.0, "hut/lamp", "later", { table = { of = { entity = "hut/lamp" } } }]]

[changes]
gone = ["hut/lamp/glass"]

[changes.versions]
place = 1

[changes.whole]

[changes.entities.guard]
place.at = [3.0, 4.0, 5.0]

[changes.entities."hut/lamp"]
parent = "hut/shelf"

[kept]
coins = 4
friend = { entity = "hut/lamp" }
said = "hut/lamp"
all = [{ entity = "hut/lamp" }, { entity = "guard" }]

[kept_before]
coins = 3

[scripts."hut/lamp"]
near = { entity = "guard" }
own = { entity = "hut/lamp/wick" }

[films]
"hut/lamp" = 12.25

[regions."hut/lamp/yard"]
moving = { "hut/lamp/yard/ball" = [[1.0, 0.0, 2.0], [0.0, 3.0, 0.0]] }

[regions."hut/lamp/yard".changes]
gone = []

[regions."hut/lamp/yard".changes.versions]

[regions."hut/lamp/yard".changes.whole]

[regions."hut/lamp/yard".changes.entities."hut/lamp/yard/ball"]
parent = "hut/lamp/yard"
"#;

    #[test]
    fn a_save_names_one_called_anew_so_wherever_it_names_an_entity_and_nowhere_else() {
        let registry = Registry::default();
        let [from, to] = ["hut/lamp", "hut/lantern"].map(|text| Id::new(text).expect("an id"));

        let anew = |id: &Id| {
            if *id == from || id.is_in(&from) {
                id.moved(&from, &to).expect("an id")
            } else {
                id.clone()
            }
        };

        let save = SaveText::read(SAVE).expect("a save");
        let mut after = Scene::default();

        for (id, written) in save
            .made_of(Scene::default(), &registry)
            .expect("a scene")
            .entities
        {
            let parent = written.parent.as_ref().map(&anew);

            after
                .entities
                .insert(anew(&id), laurus_scene::Written { parent, ..written });
        }

        let called = save
            .called_anew(anew, &after, &registry)
            .expect("a save, as it was");
        let expected = SAVE
            .replace("hut/lamp", "hut/lantern")
            .replace("said = \"hut/lantern\"", "said = \"hut/lamp\"");

        assert_eq!(called, SaveText::read(&expected).expect("a save"));
        assert_eq!(SaveText::read(&called.written()).expect("a save"), called);
        assert_eq!(called.scene(), "street.toml");
    }
}
