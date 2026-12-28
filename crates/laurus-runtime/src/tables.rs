use std::{
    collections::{BTreeMap, BTreeSet},
    hash::{DefaultHasher, Hash as _, Hasher as _},
    panic,
    sync::{Arc, mpsc::Receiver},
    thread::{Builder, JoinHandle},
};

use bevy_ecs::{entity::Entity, query::Without, world::World as Entities};
use laurus_asset::grading_table;
use laurus_color::{Expects, Grade, Vignette};
use laurus_render::{Grading, Loader, Parcel, ParcelId, TableId, Tables, World};
use laurus_scene::{
    ACES_CCT, DA_VINCI_INTERMEDIATE, EvenAtRest, LOG_C3, LOG_C4, LOG3G10, S_LOG3, V_LOG, View,
};

use crate::{
    error::Error,
    hands::SOON,
    regions::Afar,
    roots::Roots,
    watch::{Eye, Watcher},
};

const BRINGS_TABLES: &str = "laurus-tables";

#[derive(Clone, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
struct Asked {
    file: String,
    expects: Expects,
}

struct Bringer {
    roots: Roots,
    eye: Eye,
}

struct Coming {
    asked: Asked,
    thread: JoinHandle<Result<Parcel, Error>>,
}

pub struct GradingTables {
    bringer: Arc<Bringer>,
    here: BTreeMap<Asked, ParcelId>,
    stale: BTreeSet<Asked>,
    coming: Vec<Coming>,
    left_out: BTreeSet<Asked>,
    missing: BTreeSet<String>,
    worn: BTreeMap<Entity, Asked>,
    written_again: Receiver<String>,
}

pub fn table_of_a_view(view: &View) -> Option<&str> {
    Some(view.table.as_str()).filter(|file| !file.is_empty())
}

fn asked_by(view: &View) -> Option<Asked> {
    let expects = match view.table_expects.as_str() {
        ACES_CCT => Expects::AcesCct,
        LOG_C3 => Expects::LogC3,
        S_LOG3 => Expects::SLog3,
        V_LOG => Expects::VLog,
        LOG_C4 => Expects::LogC4,
        LOG3G10 => Expects::Log3G10,
        DA_VINCI_INTERMEDIATE => Expects::DaVinciIntermediate,
        _ => Expects::FinishedPicture,
    };

    table_of_a_view(view).map(|file| Asked {
        file: file.to_owned(),
        expects,
    })
}

pub fn grading_of(view: &View) -> Grading {
    Grading {
        grade: Grade {
            lift: view.lift,
            gamma: view.gamma,
            gain: view.gain,
            contrast: view.contrast,
            saturation: view.saturation,
            warmth: view.warmth,
            tint: view.tint,
        },
        vignette: Vignette {
            strength: view.vignette,
            reach: view.vignette_reaches,
        },
        tables: asked_by(view).map_or(Tables::NONE, |asked| {
            Tables::of(asked.id(), view.table_shows)
        }),
    }
}

impl Asked {
    fn id(&self) -> TableId {
        let mut hasher = DefaultHasher::new();

        self.hash(&mut hasher);

        TableId(hasher.finish())
    }
}

impl Bringer {
    fn brings(&self, asked: &Asked, mut loader: Loader) -> Result<Parcel, Error> {
        self.eye.on(&asked.file);

        let path = self.roots.found(&asked.file)?;
        let table = grading_table(&path).map_err(|source| Error::Asset { source })?;
        let render = |source| Error::Render { source };

        loader
            .table(asked.id(), &table, asked.expects)
            .map_err(render)?;

        loader.parcel().map_err(render)
    }
}

impl GradingTables {
    pub fn kept_in(roots: Roots, watcher: &Watcher) -> Self {
        let (eye, written_again) = watcher.eye();

        Self {
            bringer: Arc::new(Bringer { roots, eye }),
            here: BTreeMap::new(),
            stale: BTreeSet::new(),
            coming: Vec::new(),
            left_out: BTreeSet::new(),
            missing: BTreeSet::new(),
            worn: BTreeMap::new(),
            written_again,
        }
    }

    pub const fn missing(&self) -> &BTreeSet<String> {
        &self.missing
    }

    pub fn is_bringing(&self) -> Option<&str> {
        self.coming.first().map(|coming| coming.asked.file.as_str())
    }

    pub fn follow(&mut self, entities: &mut Entities, world: &mut World) {
        while let Ok(file) = self.written_again.try_recv() {
            tracing::info!(file, "a grading table was written again");

            let known = self
                .here
                .keys()
                .chain(self.coming.iter().map(|coming| &coming.asked))
                .filter(|asked| asked.file == file)
                .cloned();

            self.stale.extend(known);
            self.left_out.retain(|asked| asked.file != file);
            self.missing.remove(&file);
        }

        let finished: Vec<Coming> = self
            .coming
            .extract_if(.., |coming| coming.thread.is_finished())
            .collect();

        for coming in finished {
            self.arrived(coming, world);
        }

        let mut views = entities.query_filtered::<(Entity, &View), (Without<Afar>, EvenAtRest)>();

        let asked: BTreeMap<Entity, Asked> = views
            .iter(entities)
            .filter_map(|(entity, view)| Some((entity, asked_by(view)?)))
            .collect();

        for one in asked.values() {
            self.sees_to(one, world);
        }

        self.stands_in(&asked, world);
        self.lets_go_of_what_nothing_asks_for(&asked, world);
    }

    pub fn follow_until_all_is_here(&mut self, entities: &mut Entities, world: &mut World) {
        self.follow(entities, world);

        while !self.coming.is_empty() {
            let coming = self.coming.remove(0);

            self.arrived(coming, world);
            self.follow(entities, world);
        }
    }

    fn sees_to(&mut self, asked: &Asked, world: &mut World) {
        let is_coming = self.coming.iter().any(|coming| coming.asked == *asked);
        let is_settled = !self.stale.contains(asked)
            && (self.here.contains_key(asked) || self.left_out.contains(asked));

        if !is_coming && !is_settled {
            self.stale.remove(asked);
            self.sends_for(asked.clone(), world);
        }
    }

    fn stands_in(&mut self, asked: &BTreeMap<Entity, Asked>, world: &mut World) {
        self.worn.retain(|entity, _| asked.contains_key(entity));

        for (entity, now) in asked {
            let is_awaited = !self.here.contains_key(now)
                && self.coming.iter().any(|coming| coming.asked == *now);

            match self.worn.get(entity) {
                Some(had) if is_awaited && self.here.contains_key(had) => {
                    world.stands_in_for(now.id(), had.id());
                }

                _ => {
                    self.worn.insert(*entity, now.clone());
                }
            }
        }
    }

    fn lets_go_of_what_nothing_asks_for(
        &mut self,
        asked: &BTreeMap<Entity, Asked>,
        world: &mut World,
    ) {
        let worn = &self.worn;
        let is_asked = |one: &Asked| asked.values().chain(worn.values()).any(|held| held == one);

        for (_, parcel) in self.here.extract_if(.., |one, _| !is_asked(one)) {
            world.let_go(parcel);
        }

        self.stale.retain(is_asked);
        self.left_out.retain(is_asked);
        self.missing
            .retain(|file| self.left_out.iter().any(|one| one.file == *file));
    }

    fn sends_for(&mut self, asked: Asked, world: &mut World) {
        let bringer = Arc::clone(&self.bringer);
        let loader = world.loader();

        let sent = Builder::new()
            .name(BRINGS_TABLES.to_owned())
            .spawn({
                let asked = asked.clone();

                move || SOON.do_it(|| bringer.brings(&asked, loader))
            })
            .map_err(|source| Error::NoThreadToReadOn { source });

        match sent {
            Ok(thread) => self.coming.push(Coming { asked, thread }),
            Err(error) => self.leaves_out(asked, &error, world),
        }
    }

    fn leaves_out(&mut self, asked: Asked, error: &Error, world: &mut World) {
        tracing::error!(
            error = error as &dyn std::error::Error,
            file = asked.file,
            "a view is graded without its table"
        );

        if let Some(parcel) = self.here.remove(&asked) {
            world.let_go(parcel);
        }

        world.nothing_stands_in_for(asked.id());

        self.missing.insert(asked.file.clone());
        self.left_out.insert(asked);
    }

    fn arrived(&mut self, Coming { asked, thread }: Coming, world: &mut World) {
        let taken = thread
            .join()
            .unwrap_or_else(|why| panic::resume_unwind(why))
            .and_then(|parcel| {
                world
                    .take_in(parcel)
                    .map_err(|source| Error::Render { source })
            });

        match taken {
            Ok(parcel) => {
                if let Some(before) = self.here.insert(asked, parcel) {
                    world.let_go(before);
                }
            }

            Err(error) => self.leaves_out(asked, &error, world),
        }
    }
}

impl Drop for GradingTables {
    fn drop(&mut self) {
        for coming in self.coming.drain(..) {
            coming.thread.join().ok();
        }
    }
}

#[cfg(test)]
mod tests {
    use bevy_ecs::world::World as Entities;
    use laurus_color::Expects;
    use laurus_scene::{Known, Registry, Scene, View};

    use super::asked_by;

    #[test]
    fn each_word_a_scene_may_say_leads_its_table_to_the_space_it_names() {
        let registry = Registry::default();
        let words = [
            ("srgb", Expects::FinishedPicture),
            ("acescct", Expects::AcesCct),
            ("logc3", Expects::LogC3),
            ("slog3", Expects::SLog3),
            ("vlog", Expects::VLog),
            ("logc4", Expects::LogC4),
            ("log3g10", Expects::Log3G10),
            ("davinci", Expects::DaVinciIntermediate),
        ];

        assert_eq!(words.map(|(_, expects)| expects), Expects::ALL);

        for (word, expects) in words {
            let text = format!(
                "laurus = \"scene\"\nversion = 1\n\n[entities.front]\nview = {{ table = \"dusk.cube\", table_expects = \"{word}\" }}\n"
            );
            let scene = Scene::read(&text, &registry).expect(word);
            let mut entities = Entities::new();

            entities.init_resource::<Known>();
            scene.spawned(&mut entities, &registry).expect("a world");

            let mut views = entities.query::<&View>();

            let view = views.single(&entities).expect("one view");

            assert_eq!(
                asked_by(view).map(|asked| asked.expects),
                Some(expects),
                "{word}"
            );
        }
    }
}
