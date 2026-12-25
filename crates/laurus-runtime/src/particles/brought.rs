use std::{
    collections::{BTreeMap, BTreeSet},
    mem, panic,
    sync::{Arc, mpsc::Receiver},
    thread::{Builder, JoinHandle},
};

use bevy_ecs::world::World as Entities;
use laurus_asset::files;
use laurus_scene::{
    Effect, EvenAtRest,
    effect::{EffectFile, others_named_by},
};

use crate::{
    error::{Error, Result},
    particles::effects::{KnownEffect, KnownEffects, an_effect_waits_to_begin},
    roots::Roots,
    watch::{Eye, Watcher},
};

const BRINGS_AN_EFFECT: &str = "laurus-effects";
const MOST_BYTES_OF_AN_EFFECT: u64 = 1 << 20;

struct Coming {
    file: String,
    thread: JoinHandle<Result<KnownEffect>>,
}

pub struct EffectFiles {
    roots: Roots,
    eye: Eye,
    written_again: Receiver<String>,
    coming: Vec<Coming>,
    again: BTreeSet<String>,
    drafts: Arc<BTreeMap<String, EffectFile>>,
    drafted: BTreeSet<String>,
    missing: BTreeSet<String>,
}

fn read_an_effect(roots: &Roots, file: &str) -> Result<EffectFile> {
    let path = roots.found(file)?;
    let reading = |source| Error::ReadingAnEffect {
        path: path.clone(),
        source,
    };

    let bytes = files::bytes_of(&path).map_err(reading)?;

    if bytes > MOST_BYTES_OF_AN_EFFECT {
        return Err(Error::EffectTooLarge { path, bytes });
    }

    let text = files::read_to_string(&path).map_err(reading)?;

    EffectFile::read(&text).map_err(|source| Error::Effect { path, source })
}

fn effect_among(
    file: &str,
    mut read: impl FnMut(&str) -> Result<EffectFile>,
) -> Result<KnownEffect> {
    let nodes = read(file)?.nodes().clone();
    let (others, lacks) = others_named_by(file, &nodes, read);

    for (file, error) in lacks {
        tracing::warn!(
            error = &error as &dyn std::error::Error,
            file,
            "an effect that is part of another is left out"
        );
    }

    Ok(KnownEffect {
        nodes,
        others,
        is_a_draft: false,
    })
}

impl EffectFiles {
    pub fn of(roots: Roots, watcher: &Watcher) -> Self {
        let (eye, written_again) = watcher.eye();

        Self {
            roots,
            eye,
            written_again,
            coming: Vec::new(),
            again: BTreeSet::new(),
            drafts: Arc::default(),
            drafted: BTreeSet::new(),
            missing: BTreeSet::new(),
        }
    }

    pub const fn missing(&self) -> &BTreeSet<String> {
        &self.missing
    }

    pub fn is_bringing(&self) -> Option<&str> {
        self.coming.first().map(|coming| coming.file.as_str())
    }

    pub fn drafts(&mut self, file: &str, draft: Option<EffectFile>) {
        let drafts = Arc::make_mut(&mut self.drafts);

        match draft {
            Some(draft) => drafts.insert(file.to_owned(), draft),
            None => drafts.remove(file),
        };

        self.drafted.insert(file.to_owned());
    }

    fn hears_what_was_written(&mut self, known: &BTreeMap<String, Arc<KnownEffect>>) {
        let mut changed = mem::take(&mut self.drafted);

        while let Ok(written) = self.written_again.try_recv() {
            tracing::info!(file = written, "an effect was written again");
            changed.insert(written);
        }

        for changed in changed {
            let made_with_it = known
                .iter()
                .filter(|(file, effect)| **file == changed || effect.others.contains_key(&changed))
                .map(|(file, _)| file.clone())
                .chain(self.coming.iter().map(|coming| coming.file.clone()));

            self.again.extend(made_with_it);
            self.missing.clear();
        }
    }

    pub fn follow(&mut self, world: &mut Entities) {
        let mut asking = world.query_filtered::<&Effect, EvenAtRest>();

        let asked: BTreeSet<String> = asking
            .iter(world)
            .map(|effect| effect.file.clone())
            .filter(|file| !file.is_empty())
            .collect();
        let is_quiet = asked.is_empty() && self.coming.is_empty();

        if is_quiet && world.resource::<KnownEffects>().0.is_empty() {
            return;
        }

        let mut known = mem::take(&mut world.resource_mut::<KnownEffects>().0);

        self.hears_what_was_written(&known);
        known.retain(|file, _| asked.contains(file));

        let finished: Vec<Coming> = self
            .coming
            .extract_if(.., |coming| coming.thread.is_finished())
            .collect();

        for coming in finished {
            self.arrived(coming, &mut known);
        }

        for file in asked {
            let is_coming = self.coming.iter().any(|coming| coming.file == file);
            let is_wanted = !known.contains_key(&file) && !self.missing.contains(&file);

            if !is_coming && (self.again.remove(&file) || is_wanted) {
                self.sends_for(&file);
            }
        }

        world.resource_mut::<KnownEffects>().0 = known;
    }

    pub fn follow_until_all_is_here(&mut self, world: &mut Entities) -> bool {
        self.follow(world);

        for coming in mem::take(&mut self.coming) {
            let mut known = mem::take(&mut world.resource_mut::<KnownEffects>().0);

            self.arrived(coming, &mut known);
            world.resource_mut::<KnownEffects>().0 = known;
        }

        an_effect_waits_to_begin(world)
    }

    fn sends_for(&mut self, file: &str) {
        let roots = self.roots.clone();
        let eye = self.eye.clone();
        let drafts = Arc::clone(&self.drafts);

        let sent = Builder::new()
            .name(BRINGS_AN_EFFECT.to_owned())
            .spawn({
                let file = file.to_owned();

                move || {
                    let known = effect_among(&file, |file| {
                        eye.on(file);
                        drafts
                            .get(file)
                            .cloned()
                            .map_or_else(|| read_an_effect(&roots, file), Ok)
                    })?;
                    let is_a_draft = known
                        .others
                        .keys()
                        .chain([&file])
                        .any(|file| drafts.contains_key(file));

                    Ok(KnownEffect {
                        is_a_draft,
                        ..known
                    })
                }
            })
            .map_err(|source| Error::NoThreadToReadOn { source });

        match sent {
            Ok(thread) => self.coming.push(Coming {
                file: file.to_owned(),
                thread,
            }),
            Err(error) => self.leaves_out(file, &error),
        }
    }

    fn arrived(
        &mut self,
        Coming { file, thread }: Coming,
        known: &mut BTreeMap<String, Arc<KnownEffect>>,
    ) {
        match thread
            .join()
            .unwrap_or_else(|why| panic::resume_unwind(why))
        {
            Ok(effect) => {
                known.insert(file, Arc::new(effect));
            }

            Err(error) => self.leaves_out(&file, &error),
        }
    }

    fn leaves_out(&mut self, file: &str, error: &Error) {
        tracing::error!(
            error = error as &dyn std::error::Error,
            file,
            "an effect is left out"
        );

        self.missing.insert(file.to_owned());
    }
}

#[cfg(test)]
mod tests {
    use std::{path::Path, thread, time::Duration};

    use laurus_scene::Standing;

    use super::*;
    use crate::game::Game;

    const A_MOMENT: Duration = Duration::from_millis(1);

    fn a_scene_with_a_fire() -> (EffectFiles, Game) {
        let scenes = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenes");
        let roots = Roots::of(&scenes.join("effects.toml"), None, &scenes);
        let files = EffectFiles::of(roots, &Watcher::default());
        let effect = Effect {
            file: "effects/fire.toml".to_owned(),
            ..Effect::default()
        };

        let mut game = Game::default();

        game.world.spawn((Standing::default(), effect));

        (files, game)
    }

    #[test]
    fn an_effect_read_before_it_is_waited_for_has_still_to_begin() {
        let (mut files, mut game) = a_scene_with_a_fire();

        files.follow(&mut game.world);

        while !files
            .coming
            .iter()
            .all(|coming| coming.thread.is_finished())
        {
            thread::sleep(A_MOMENT);
        }

        assert!(files.follow_until_all_is_here(&mut game.world));

        game.advance(Duration::ZERO);

        assert!(files.missing().is_empty());
        assert!(!files.follow_until_all_is_here(&mut game.world));
    }

    #[test]
    fn an_effect_taken_in_before_it_is_waited_for_has_still_to_begin() {
        let (mut files, mut game) = a_scene_with_a_fire();

        while !game
            .world
            .resource::<KnownEffects>()
            .0
            .contains_key("effects/fire.toml")
        {
            files.follow(&mut game.world);
            thread::sleep(A_MOMENT);
        }

        assert!(files.follow_until_all_is_here(&mut game.world));
    }
}
