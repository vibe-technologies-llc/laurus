use std::collections::BTreeMap;

use egui::Stroke;
use laurus_runtime::Stage;
use laurus_scene::Id;

use super::viewport::colour_around;
use crate::{
    bench::Bench,
    camera::Camera,
    curves::{curve_of, goes_along_a_curve},
    look,
    timing::dolly_of,
};

const MOST_DRAWN: usize = 64;

#[derive(Default)]
pub struct Dollies {
    made_of: Option<u64>,
    all: Vec<Id>,
}

impl Dollies {
    pub fn paint(
        &mut self,
        bench: &Bench,
        stage: &Stage,
        camera: &Camera,
        painter: &egui::Painter,
    ) {
        let Some(document) = &bench.document else {
            return;
        };

        if self.made_of != Some(document.revision()) {
            self.made_of = Some(document.revision());
            self.all = document
                .scene()
                .entities
                .iter()
                .filter(|(_, written)| written.parts.keys().any(|part| goes_along_a_curve(part)))
                .map(|(id, _)| id.clone())
                .take(MOST_DRAWN)
                .collect();
        }

        let chosen: BTreeMap<Id, &Id> = bench
            .chosen
            .iter()
            .filter_map(|id| {
                Some((
                    dolly_of(document, id).or_else(|| curve_of(document, id))?,
                    id,
                ))
            })
            .collect();

        for id in &self.all {
            let around = chosen.get(id);

            if around.is_none() && !bench.shows.what_is_not_seen {
                continue;
            }

            let Some(led) = stage.led_by(id) else {
                continue;
            };
            let stroke = match around {
                Some(chosen) => Stroke::new(look::RULE, colour_around(bench, chosen)),
                None => look::hairline(painter.ctx(), look::TEXT.gamma_multiply(0.7)),
            };
            let under = Stroke::new(
                stroke.width + look::RULE,
                look::UNDER_ALL.gamma_multiply(0.5),
            );

            for stroke in [under, stroke] {
                for pair in led.along.windows(2) {
                    if let Some(shown) = camera.shows_line(pair[0], pair[1]) {
                        painter.line_segment(shown, stroke);
                    }
                }
            }
        }
    }
}
