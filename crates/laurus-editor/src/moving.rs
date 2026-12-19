use std::{sync::Arc, time::Duration};

use laurus_asset::Rig;
use laurus_runtime::Stage;
use laurus_scene::{Id, Written};

use crate::document::Document;

pub const MOTION: &str = "motion";
pub const MARK: &str = "mark";
pub const GRIP: &str = "grip";
pub const CLIP: &str = "clip";

const JOINT: &str = "joint";
const PACE: &str = "pace";

#[derive(Clone, Debug, PartialEq)]
pub struct Preview {
    pub of: Id,
    pub seconds: f32,
    pub plays: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Moves {
    of: Option<Id>,
    rig: Option<Arc<Rig>>,
}

fn word<'a>(written: &'a Written, part: &str, field: &str) -> Option<&'a str> {
    written.parts.get(part)?.get(field)?.as_str()
}

pub fn is_held_by_a_joint(written: &Written, stage: &Stage) -> bool {
    word(written, GRIP, JOINT)
        .zip(written.parent.as_ref())
        .and_then(|(joint, parent)| stage.rig_of(parent)?.joint_named(joint))
        .is_some()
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
        let of = if has(MOTION) {
            Some(id)
        } else if has(MARK) || has(GRIP) {
            written.parent.as_ref()
        } else {
            None
        };

        Self {
            of: of.cloned(),
            rig: of.and_then(|of| stage.rig_of(of)),
        }
    }

    pub fn names(&self, part: &str, field: &str) -> Vec<&str> {
        let Some(rig) = &self.rig else {
            return Vec::new();
        };

        match (part, field) {
            (MOTION | MARK, CLIP) => rig.clips.iter().map(|clip| clip.name.as_str()).collect(),
            (GRIP, JOINT) => rig.joints.iter().map(|joint| joint.name.as_str()).collect(),
            _ => Vec::new(),
        }
    }

    pub fn lasts(&self, document: &Document) -> Option<f32> {
        let written = document.scene().entities.get(self.of.as_ref()?)?;
        let rig = self.rig.as_ref()?;

        let clip = rig.clip_named(word(written, MOTION, CLIP)?)?;

        Some(rig.clips[clip].seconds)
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
            .get(&self.of)
            .and_then(|written| written.parts.get(MOTION)?.get(PACE))
            .and_then(|pace| pace.as_float().or_else(|| Some(pace.as_integer()? as f64)))
            .map_or(1.0, |pace| pace as f32);

        self.seconds = (self.seconds + pace * passed.as_secs_f32()).rem_euclid(lasts);
    }
}
