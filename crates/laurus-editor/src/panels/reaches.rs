use egui::Painter;
use glam::DVec3;
use laurus_runtime::Stage;
use laurus_scene::{COMES_ASKED, Id, Part, Region};

use super::{touch::Drawn, viewport::colour_around};
use crate::{
    bench::Bench,
    camera::Camera,
    document::Document,
    felt::{Lines, round_as_seen},
    look,
};

const MOST_DRAWN: usize = 64;
const OF_WHAT_IS_NOT_CHOSEN: f32 = 0.6;
const TIMES_ITS_REACH_WHERE_IT_GOES: f64 = 1.1;

#[derive(Default)]
pub struct Reaches {
    made_of: Option<u64>,
    all: Vec<(Id, f64)>,
}

fn is_chosen(bench: &Bench, region: &Id) -> bool {
    bench
        .chosen
        .iter()
        .any(|id| id == region || id.is_in(region))
}

impl Reaches {
    fn follow(&mut self, document: &Document) {
        if self.made_of == Some(document.revision()) {
            return;
        }

        self.made_of = Some(document.revision());
        self.all = document
            .scene()
            .entities
            .iter()
            .filter(|(_, written)| written.from.is_some())
            .filter(|(_, written)| written.parts.contains_key(Region::NAME))
            .filter_map(|(id, written)| {
                let region = written.part::<Region>()?;

                (region.comes != COMES_ASKED).then(|| (id.clone(), f64::from(region.reach)))
            })
            .collect();
    }

    pub fn paint(&mut self, bench: &Bench, stage: &Stage, camera: &Camera, painter: &Painter) {
        let Some(document) = &bench.document else {
            return;
        };

        self.follow(document);

        let mut shown: Vec<_> = self
            .all
            .iter()
            .map(|(id, reach)| (id, *reach, is_chosen(bench, id)))
            .filter(|(.., chosen)| *chosen || bench.shows.what_is_not_seen)
            .filter_map(|(id, reach, chosen)| {
                let at = stage.standing_of(id)?.at;

                Some((
                    !chosen,
                    (at.distance(camera.about()) - reach).abs(),
                    id,
                    at,
                    reach,
                ))
            })
            .collect();

        shown.sort_by(|one, other| one.0.cmp(&other.0).then_with(|| one.1.total_cmp(&other.1)));

        let mut drawn = Drawn::seen_by(camera, painter.clip_rect());
        let axis = if stage.flat().is_some() {
            DVec3::Z
        } else {
            DVec3::Y
        };

        for (is_not_chosen, _, id, at, reach) in shown.into_iter().take(MOST_DRAWN) {
            let mut lines = Lines::default();

            round_as_seen(camera, (at, axis), reach, &mut lines.plain);

            let colour = if is_not_chosen {
                look::TEXT.gamma_multiply(OF_WHAT_IS_NOT_CHOSEN)
            } else {
                round_as_seen(
                    camera,
                    (at, axis),
                    reach * TIMES_ITS_REACH_WHERE_IT_GOES,
                    &mut lines.faint,
                );

                colour_around(bench, id)
            };

            drawn.add_lines(lines, colour);
        }

        drawn.paint(painter);
    }
}
