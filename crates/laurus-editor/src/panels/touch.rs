use egui::{Color32, Painter, Rect, Stroke};
use laurus_render::Standing as InTheWorld;
use laurus_runtime::{Felt, Stage};
use laurus_scene::{Id, Written};

use super::viewport::{MOST_OUTLINED, SHARE_OF_WHAT_IS_HIDDEN, colour_around};
use crate::{
    bench::Bench,
    camera::Camera,
    document::Document,
    face::stands_in_the_world,
    felt::{Lines, Sliced, lines_of},
    look,
};

const FELT: [&str; 9] = [
    "solid", "walker", "hinge", "rail", "socket", "weld", "rope", "spring", "pin",
];
const MOST_FELT: usize = 256;
const FARTHEST_FELT: f64 = 100.0;
const OF_WHAT_IS_NOT_CHOSEN: f32 = 0.6;
const OF_A_FAINT_LINE: f32 = 0.45;

#[derive(Default)]
pub struct AllFelt {
    made_of: Option<u64>,
    ids: Vec<Id>,
}

pub struct Drawn<'a> {
    camera: &'a Camera,
    within: Rect,
    inks: Vec<Color32>,
    sliced: Sliced,
}

fn is_felt(written: &Written) -> bool {
    FELT.iter().any(|part| written.parts.contains_key(*part))
}

impl<'a> Drawn<'a> {
    pub fn seen_by(camera: &'a Camera, within: Rect) -> Self {
        Self {
            camera,
            within,
            inks: Vec::new(),
            sliced: Sliced::default(),
        }
    }

    fn add(&mut self, felt: &Felt, colour: Color32) {
        self.add_lines(lines_of(felt, self.camera), colour);
    }

    pub fn add_lines(&mut self, lines: Lines, colour: Color32) {
        for (lines, colour) in [
            (lines.faint, colour.gamma_multiply(OF_A_FAINT_LINE)),
            (lines.plain, colour),
        ] {
            let ink = self.inks.len();

            self.inks.push(colour);

            for line in lines {
                self.sliced.add(self.camera, self.within, line, ink);
            }
        }
    }

    pub fn paint(self, painter: &Painter) {
        for slice in self.sliced.slices() {
            let within = stands_in_the_world(
                painter.ctx(),
                self.within,
                InTheWorld {
                    ahead: slice.ahead,
                    left_behind: SHARE_OF_WHAT_IS_HIDDEN,
                },
            );
            let painter = painter.with_clip_rect(within);

            for run in slice.runs {
                painter.line(run.through, Stroke::new(look::RULE, self.inks[run.inked]));
            }
        }
    }
}

impl AllFelt {
    pub fn follow(&mut self, document: &Document) {
        if self.made_of == Some(document.revision()) {
            return;
        }

        self.made_of = Some(document.revision());
        self.ids = document
            .scene()
            .entities
            .iter()
            .filter(|(_, written)| is_felt(written))
            .map(|(id, _)| id.clone())
            .collect();
    }

    fn nearest_not_chosen(&self, bench: &Bench, stage: &Stage, camera: &Camera) -> Vec<&Id> {
        let mut near: Vec<(f64, &Id)> = self
            .ids
            .iter()
            .filter(|id| !bench.chosen.contains(*id))
            .filter_map(|id| Some((stage.standing_of(id)?.at.distance(camera.at), id)))
            .filter(|(away, _)| *away <= FARTHEST_FELT)
            .collect();

        near.sort_by(|(one, _), (other, _)| one.total_cmp(other));
        near.truncate(MOST_FELT);

        near.into_iter().map(|(_, id)| id).collect()
    }

    pub fn paint(&self, bench: &Bench, stage: &Stage, camera: &Camera, painter: &Painter) {
        let mut drawn = Drawn::seen_by(camera, painter.clip_rect());
        let neutral = look::TEXT.gamma_multiply(OF_WHAT_IS_NOT_CHOSEN);

        if bench.shows_what_is_felt {
            for id in self.nearest_not_chosen(bench, stage, camera) {
                drawn.add(&stage.felt_alone(id), neutral);
            }
        }

        let touches: Vec<_> = bench
            .chosen
            .iter()
            .take(MOST_OUTLINED)
            .map(|id| (id, stage.touch_of(id)))
            .collect();

        if !bench.shows_what_is_felt {
            for (_, touch) in &touches {
                drawn.add(&touch.held_with, neutral);
            }
        }

        for (id, touch) in &touches {
            drawn.add(&touch.own, colour_around(bench, id));
        }

        drawn.paint(painter);
    }
}
