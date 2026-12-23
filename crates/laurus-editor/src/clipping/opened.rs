use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use laurus_asset::Rig;
use laurus_runtime::{Error as OfTheEngine, Stage};
use laurus_scene::{Began, Id, MadeClip, folder_of_the_clips_of};

use super::{Opened, Whose, keying::moments_of};
use crate::{bench::Bench, document::Document, moving::MODEL};

const FILE: &str = "file";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Named {
    pub name: String,
    pub is_broken: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub whose: Whose,
    pub named: String,
    pub depth: u16,
    pub moments: Vec<f64>,
    pub is_gone: bool,
}

pub struct Sheet {
    pub opened: Opened,
    pub clip: Option<Arc<MadeClip>>,
    pub rig: Arc<Rig>,
    pub lasts: f64,
    pub gone: BTreeSet<String>,
    pub refused: Option<Arc<OfTheEngine>>,
}

pub fn stands_with_joints(document: &Document, stage: &Stage, id: &Id) -> Option<String> {
    let file = document
        .scene()
        .entities
        .get(id)?
        .parts
        .get(MODEL)?
        .get(FILE)?
        .as_str()?;

    let rig = stage.clips_of(file)?.as_it_came();

    (!rig.joints.is_empty()).then(|| file.to_owned())
}

pub fn is_broken(stage: &Stage, opened: &Opened) -> bool {
    stage
        .clips_of(&opened.model)
        .and_then(|clips| clips.written().get(&opened.clip))
        .is_some_and(Result::is_err)
}

pub fn names_made_of(document: &Document, stage: &Stage, model: &str) -> Vec<Named> {
    let mut names: BTreeMap<String, bool> = stage
        .clips_of(model)
        .into_iter()
        .flat_map(|clips| clips.written())
        .map(|(name, clip)| (name.clone(), clip.is_err()))
        .collect();

    let held = document
        .clips_held_over()
        .remove(&folder_of_the_clips_of(model));

    for (name, held) in held.into_iter().flatten() {
        if held.is_some() {
            names.insert(name, false);
        } else {
            names.remove(&name);
        }
    }

    names
        .into_iter()
        .map(|(name, is_broken)| Named { name, is_broken })
        .collect()
}

fn lasts_at_least(clip: &MadeClip) -> f64 {
    match &clip.origin {
        Began::Nothing { lasts } => *lasts,
        Began::Clip(taken) => taken
            .ends
            .map_or(1.0, |ends| (ends - taken.begins) / taken.pace),
    }
}

impl Sheet {
    pub fn of(bench: &Bench, stage: &Stage) -> Option<Self> {
        let opened = bench.clipping.opened.clone()?;
        let clip = bench
            .document
            .as_ref()?
            .clip(&opened.file())
            .map(Arc::clone);
        let clips = stage.clips_of(&opened.model)?;

        let written = clips
            .written()
            .get(&opened.clip)
            .filter(|_| clip.is_none())
            .and_then(|written| written.as_ref().err());
        let laid = clips.laid(&opened.clip);
        let made = laid.and_then(|laid| laid.as_ref().ok());

        let refused = written.or_else(|| laid?.as_ref().err()).cloned();

        let lasts = made
            .map(|made| f64::from(made.clip.seconds))
            .or_else(|| clip.as_deref().map(lasts_at_least))
            .unwrap_or_default();

        Some(Self {
            gone: made.map(|made| made.gone.clone()).unwrap_or_default(),
            rig: Arc::clone(clips.as_it_came()),
            opened,
            clip,
            lasts,
            refused,
        })
    }

    pub fn moments(&self) -> Vec<f64> {
        self.clip
            .as_ref()
            .map(|clip| moments_of(clip, &Whose::All))
            .unwrap_or_default()
    }

    pub fn rows(&self, only_keyed: bool, chosen: Option<&str>) -> Vec<Row> {
        let Some(clip) = &self.clip else {
            return Vec::new();
        };

        let mut depths: Vec<u16> = Vec::with_capacity(self.rig.joints.len());

        for joint in &self.rig.joints {
            let above = joint
                .under
                .and_then(|under| depths.get(under as usize))
                .map_or(0, |above| above + 1);

            depths.push(above);
        }

        let row = |joint: &str, depth: u16, is_gone: bool| {
            let whose = Whose::Joint(joint.to_owned());

            Row {
                moments: moments_of(clip, &whose),
                whose,
                named: joint.to_owned(),
                depth,
                is_gone,
            }
        };
        let of_all = Row {
            whose: Whose::All,
            named: "All joints".to_owned(),
            depth: 0,
            moments: moments_of(clip, &Whose::All),
            is_gone: false,
        };

        let there = self
            .joints_in_order()
            .into_iter()
            .filter(|joint| {
                let name = &self.rig.joints[*joint].name;

                !only_keyed || clip.joints.contains_key(name) || chosen == Some(name)
            })
            .map(|joint| {
                let depth = if only_keyed { 0 } else { depths[joint] };

                row(&self.rig.joints[joint].name, depth, false)
            });
        let gone = clip
            .joints
            .keys()
            .filter(|joint| self.rig.joint_named(joint).is_none())
            .map(|joint| row(joint, 0, true));

        [of_all].into_iter().chain(there).chain(gone).collect()
    }

    fn joints_in_order(&self) -> Vec<usize> {
        let joints = &self.rig.joints;
        let mut below: Vec<Vec<usize>> = vec![Vec::new(); joints.len()];
        let mut left = Vec::new();

        for (at, joint) in joints.iter().enumerate().rev() {
            match joint.under.map(|under| under as usize) {
                Some(under) if under < at => below[under].push(at),
                _ => left.push(at),
            }
        }

        let mut ordered = Vec::with_capacity(joints.len());

        while let Some(joint) = left.pop() {
            ordered.push(joint);
            left.append(&mut below[joint]);
        }

        ordered
    }
}
