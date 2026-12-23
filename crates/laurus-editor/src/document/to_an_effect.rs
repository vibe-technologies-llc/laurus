use std::{collections::BTreeMap, fmt};

use laurus_runtime::Lane;
use laurus_scene::{Effect, EffectFile, Id, Part, Particles, Written, effect::Unsaid};
use laurus_script::quoted_in;

use super::{Document, Texts, calling::Calling};

const PLAYS_AN_EFFECT: &str = "make an effect of particles";
const SCRIPT: &str = "script";
const FILE: &str = "file";
const SPLASHES: &str = "splashes";
const OF: &str = "of";
const SETS: &str = "sets";
const PLAYS: &str = "plays";
const REACHES_THE_PART: &str = ".particles";
const LETS_GO_AT_ONCE: &str = "burst(";

#[derive(Clone, Debug, PartialEq)]
pub enum Forgone {
    ByTheEffect(Unsaid),
    SplashOf { whose: Id },
    ALane { lane: Id, sets: String },
    AScriptReaches { file: String, line: usize },
    AScriptLetsGo { file: String, line: usize },
}

impl fmt::Display for Forgone {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ByTheEffect(unsaid) => unsaid.fmt(formatter),

            Self::SplashOf { whose } => write!(
                formatter,
                "The particles of {whose} let these go where they strike, and find none in an effect"
            ),

            Self::ALane { lane, sets } => write!(
                formatter,
                "{lane} sets {sets} along a cutscene, and finds none in an effect"
            ),

            Self::AScriptReaches { file, line } => write!(
                formatter,
                "{file}, line {line}, reaches its particles, and finds none in an effect"
            ),

            Self::AScriptLetsGo { file, line } => write!(
                formatter,
                "{file}, line {line}, lets so many go at once; an effect lets go what it says itself, so many times"
            ),
        }
    }
}

fn forgone_at(file: &str, line: usize, text: &str) -> Option<Forgone> {
    let file = file.to_owned();

    if text.contains(REACHES_THE_PART) {
        Some(Forgone::AScriptReaches { file, line })
    } else if text.contains(LETS_GO_AT_ONCE) {
        Some(Forgone::AScriptLetsGo { file, line })
    } else {
        None
    }
}

fn sets_whether_it_plays(sets: &str) -> bool {
    sets.split_once('.') == Some((Particles::NAME, PLAYS))
}

impl Document {
    pub fn may_play_an_effect_instead(&self, id: &Id) -> bool {
        self.scene.entities.get(id).is_some_and(|written| {
            written.parts.contains_key(Particles::NAME) && !written.parts.contains_key(Effect::NAME)
        })
    }

    fn naming<'a>(
        &'a self,
        id: &'a Id,
        (part, field): (&'a str, &'a str),
    ) -> impl Iterator<Item = (&'a Id, &'a Written)> {
        let calling = Calling::of(&self.scene, &self.registry, id, id);

        self.scene.entities.iter().filter(move |(asking, written)| {
            calling.named_in(&written.parts).any(|(of, key, said)| {
                (of, key) == (part, field)
                    && calling.means(Some(asking), &said).as_ref() == Some(id)
            })
        })
    }

    fn lanes_of_the_particles_of<'a>(
        &'a self,
        id: &'a Id,
    ) -> impl Iterator<Item = (&'a Id, &'a str)> {
        self.naming(id, (Lane::NAME, OF))
            .filter_map(|(lane, written)| {
                let sets = written.parts.get(Lane::NAME)?.get(SETS)?.as_str()?;

                (sets.split_once('.')?.0 == Particles::NAME).then_some((lane, sets))
            })
    }

    fn forgone_by_scripts(&self, id: &Id, texts: &Texts) -> Vec<Forgone> {
        let calling = Calling::of(&self.scene, &self.registry, id, id);
        let mut each: BTreeMap<(&str, usize), Forgone> = BTreeMap::new();

        for (carrier, written) in &self.scene.entities {
            let texts = written
                .parts
                .get(SCRIPT)
                .and_then(|script| script.get(FILE)?.as_str())
                .and_then(|script| texts.get(script));

            for (file, text) in texts.into_iter().flatten() {
                let names_it = || {
                    quoted_in(text)
                        .iter()
                        .filter_map(|quoted| Id::new(&quoted.text))
                        .any(|said| calling.means(Some(carrier), &said).as_ref() == Some(id))
                };

                if carrier != id && !names_it() {
                    continue;
                }

                let forgone = text
                    .lines()
                    .enumerate()
                    .filter_map(|(at, line)| Some((at + 1, forgone_at(file, at + 1, line)?)));

                each.extend(forgone.map(|(line, forgone)| ((file.as_str(), line), forgone)));
            }
        }

        each.into_values().collect()
    }

    pub fn forgone_by_an_effect(&self, id: &Id, texts: &Texts) -> Vec<Forgone> {
        let particles = self
            .scene
            .entities
            .get(id)
            .and_then(Written::part::<Particles>);
        let unsaid = particles
            .iter()
            .flat_map(EffectFile::leaves_unsaid)
            .map(Forgone::ByTheEffect);
        let splashes = self
            .naming(id, (Particles::NAME, SPLASHES))
            .map(|(whose, _)| Forgone::SplashOf {
                whose: whose.clone(),
            });
        let lanes = self
            .lanes_of_the_particles_of(id)
            .filter(|(_, sets)| !sets_whether_it_plays(sets))
            .map(|(lane, sets)| Forgone::ALane {
                lane: lane.clone(),
                sets: sets.to_owned(),
            });

        unsaid
            .chain(splashes)
            .chain(lanes)
            .chain(self.forgone_by_scripts(id, texts))
            .collect()
    }

    pub fn plays_an_effect_instead(&mut self, id: &Id, file: &str) {
        let Some(particles) = self
            .scene
            .entities
            .get(id)
            .and_then(Written::part::<Particles>)
        else {
            return;
        };
        let effect = Effect {
            file: file.to_owned(),
            plays: particles.plays,
            number: particles.number,
            ..Effect::default()
        };
        let lanes: Vec<Id> = self
            .lanes_of_the_particles_of(id)
            .filter(|(_, sets)| sets_whether_it_plays(sets))
            .map(|(lane, _)| lane.clone())
            .collect();

        self.edit(PLAYS_AN_EFFECT, None, |editing| {
            if let Some(written) = editing.entity(id) {
                written.parts.remove(Particles::NAME);
                written
                    .parts
                    .insert(Effect::NAME.to_owned(), effect.written());
            }

            for lane in &lanes {
                if let Some(lane) = editing
                    .entity(lane)
                    .and_then(|written| written.parts.get_mut(Lane::NAME))
                {
                    lane.insert(SETS.to_owned(), format!("{}.{PLAYS}", Effect::NAME).into());
                }
            }
        });
    }
}
