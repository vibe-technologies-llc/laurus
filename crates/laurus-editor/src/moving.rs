use std::{sync::Arc, time::Duration};

use laurus_asset::Rig;
use laurus_runtime::Stage;
use laurus_scene::{Id, Written};

use crate::document::Document;

pub const MODEL: &str = "model";
pub const VARIANT: &str = "variant";
pub const MOTION: &str = "motion";
pub const MARK: &str = "mark";
pub const GRIP: &str = "grip";
pub const PIN: &str = "pin";
pub const CLIP: &str = "clip";

pub const OVER: &str = "over";
pub const GAIT: &str = "gait";
pub const GAZE: &str = "gaze";
pub const REACH: &str = "reach";
pub const FOOT: &str = "foot";
pub const SWING: &str = "swing";
pub const MORPH: &str = "morph";
pub const SPACE: &str = "space";
pub const REPERTOIRE: &str = "repertoire";
pub const STATE: &str = "state";
pub const WAY: &str = "way";
pub const VALUE: &str = "value";
const ACT: &str = "act";
const OF: &str = "of";
const FILE: &str = "file";

const NEXT: &str = "next";
const CLIPS_OF: &str = "clips_of";
const CARRIES: &str = "carries";
const JOINT: &str = "joint";
const HIPS: &str = "hips";
const TO: &str = "to";
const ROOT: &str = "root";
const NAME: &str = "name";
const PACE: &str = "pace";
const PLAYS: &str = "plays";
const FROM: &str = "from";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Looked {
    pub of: Id,
    pub clip: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Preview {
    pub looked: Looked,
    pub seconds: f32,
    pub plays: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Moves {
    of: Option<Id>,
    looked: Option<Looked>,
    rig: Option<Arc<Rig>>,
    clips: Option<Arc<Rig>>,
    variants: Arc<[String]>,
}

fn word<'a>(written: &'a Written, part: &str, field: &str) -> Option<&'a str> {
    written.parts.get(part)?.get(field)?.as_str()
}

pub fn names_a_joint(written: &Written) -> bool {
    written.parent.is_some() && word(written, GRIP, JOINT).is_some()
}

pub fn is_held_by_a_joint(written: &Written, stage: &Stage) -> bool {
    word(written, GRIP, JOINT)
        .zip(written.parent.as_ref())
        .and_then(|(joint, parent)| stage.rig_of(parent)?.joint_named(joint))
        .is_some()
}

fn figure_over_the_cloth_of<'a>(document: &'a Document, pin: &'a Written) -> Option<&'a Id> {
    let cloth = pin.parent.as_ref()?;

    document.scene().entities.get(cloth)?.parent.as_ref()
}

fn is_a_layer(written: &Written) -> bool {
    written.parts.contains_key(OVER) && written.parts.contains_key(MOTION)
}

fn figure_under<'a>(document: &'a Document, moves: &'a Id) -> &'a Id {
    let written = document.scene().entities.get(moves);

    written
        .filter(|written| is_a_layer(written))
        .and_then(|written| written.parent.as_ref())
        .unwrap_or(moves)
}

fn marked_in<'a>(mark: &'a Written, clips: &Rig, plays: Option<&str>) -> Option<&'a str> {
    word(mark, MARK, CLIP)
        .filter(|clip| Some(*clip) != plays)
        .filter(|clip| clips.clip_named(clip).is_some())
}

impl Moves {
    pub fn of(document: &Document, stage: &Stage, foremost: Option<&Id>) -> Self {
        let Some(id) = foremost else {
            return Self::default();
        };
        let Some(written) = document.scene().entities.get(id) else {
            return Self::default();
        };

        let has = |part: &str| written.parts.contains_key(part);
        let of = if [
            MARK, GRIP, OVER, GAIT, GAZE, REACH, FOOT, SWING, SPACE, REPERTOIRE, STATE, WAY, VALUE,
            MORPH,
        ]
        .into_iter()
        .any(has)
        {
            written.parent.as_ref()
        } else if has(PIN) {
            figure_over_the_cloth_of(document, written)
        } else if has(MOTION) {
            Some(id)
        } else {
            None
        };

        let acts = word(written, ACT, OF).and_then(Id::new).and_then(|of| {
            of.may_mean_to(Some(id))
                .find(|of| document.scene().entities.contains_key(of))
        });
        let moves = if is_a_layer(written) {
            Some(id)
        } else {
            of.or(acts.as_ref())
        };
        let of = of.or(acts.as_ref()).map(|of| figure_under(document, of));

        let rig = of.and_then(|of| stage.rig_of(of));
        let moved = if has(MOTION) {
            Some(written)
        } else {
            moves.and_then(|moves| document.scene().entities.get(moves))
        };
        let clips_of = moved
            .and_then(|moved| word(moved, MOTION, CLIPS_OF))
            .filter(|file| !file.is_empty());

        let variants = word(written, MODEL, FILE)
            .map(|file| stage.variants_in(file))
            .unwrap_or_default();
        let clips = clips_of.map_or_else(|| rig.clone(), |file| stage.rig_in(file));

        let plays = moved.and_then(|moved| word(moved, MOTION, CLIP));
        let marked = clips
            .as_ref()
            .filter(|_| has(MARK))
            .and_then(|clips| marked_in(written, clips, plays));

        Self {
            variants,
            of: of.cloned(),
            looked: moves.map(|moves| Looked {
                of: moves.clone(),
                clip: marked.map(str::to_owned),
            }),
            rig,
            clips,
        }
    }

    pub fn names(&self, part: &str, field: &str) -> Vec<&str> {
        if (part, field) == (MODEL, VARIANT) {
            return self.variants.iter().map(String::as_str).collect();
        }

        let (Some(rig), Some(clips)) = (&self.rig, &self.clips) else {
            return Vec::new();
        };

        match (part, field) {
            (MOTION | MARK | GAIT | ACT, CLIP) | (MOTION, NEXT) | (STATE, PLAYS) | (OVER, FROM) => {
                clips.clips.iter().map(|clip| clip.name.as_str()).collect()
            }

            (GRIP | OVER | GAZE | REACH | FOOT | SWING | PIN, JOINT)
            | (FOOT, HIPS)
            | (SWING, TO)
            | (REPERTOIRE, ROOT)
            | (MOTION, CARRIES) => rig.joints.iter().map(|joint| joint.name.as_str()).collect(),

            (MORPH, NAME) => {
                let mut names: Vec<&str> =
                    rig.morphs.iter().map(|morph| morph.name.as_str()).collect();

                names.sort_unstable();
                names.dedup();
                names
            }

            _ => Vec::new(),
        }
    }

    pub fn lasts(&self, document: &Document) -> Option<f32> {
        let looked = self.looked.as_ref()?;
        let written = document.scene().entities.get(&looked.of)?;

        let clip = looked
            .clip
            .as_deref()
            .or_else(|| word(written, MOTION, CLIP))?;

        self.seconds_of(clip)
    }

    pub fn seconds_of(&self, clip: &str) -> Option<f32> {
        let rig = self.clips.as_ref()?;

        Some(rig.clips[rig.clip_named(clip)?].seconds)
    }

    pub const fn looked(&self) -> Option<&Looked> {
        self.looked.as_ref()
    }

    pub const fn whose(&self) -> Option<&Id> {
        self.of.as_ref()
    }
}

impl Preview {
    pub fn goes_on(&mut self, document: &Document, lasts: f32, passed: Duration) {
        if !self.plays || lasts <= 0.0 {
            return;
        }

        let pace = document
            .scene()
            .entities
            .get(&self.looked.of)
            .and_then(|written| written.parts.get(MOTION)?.get(PACE))
            .and_then(|pace| pace.as_float().or_else(|| Some(pace.as_integer()? as f64)))
            .map_or(1.0, |pace| pace as f32);

        self.seconds = (self.seconds + pace * passed.as_secs_f32()).rem_euclid(lasts);
    }
}
