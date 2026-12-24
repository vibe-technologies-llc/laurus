use std::path::PathBuf;

use egui::{Id as Salt, Ui};
use laurus_scene::{Kind, Value};

use super::{DroppedOn, Edited, FieldOfAFile};
use crate::bench::Bench;

pub const NODE: &str = "node";
pub const OF_A_STORY: &str = "of a story";
pub const VOICE: &str = "voice";
pub const PORTRAIT: &str = "portrait";
pub const KEY: &str = "key";
pub const NAMES_AN_EFFECT: &str = "effect";

#[derive(Clone, Copy)]
pub struct Row<'a> {
    pub part: &'static str,
    pub name: &'a str,
    pub said: &'a str,
    pub kind: Kind,
    pub usual: Option<[f64; 2]>,
    pub is_whole: bool,
}

impl Row<'_> {
    pub fn show(&self, ui: &mut Ui, value: &Value, bench: &Bench) -> Option<Value> {
        let edited = Edited {
            part: self.part,
            name: self.name,
            said: self.said,
            kind: self.kind,
            usual: self.usual,
            whole: self.is_whole,
        };

        ui.push_id((self.part, self.name), |ui| edited.show(ui, value, bench))
            .inner
    }
}

pub fn take_what_was_dropped(ui: &Ui) -> Option<(FieldOfAFile, Vec<PathBuf>)> {
    ui.data_mut(|data| data.remove_temp::<DroppedOn>(Salt::NULL))
        .and_then(|DroppedOn(dropped)| dropped)
}
