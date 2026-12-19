use std::time::Duration;

use egui::{Align2, FontId, Rect, RichText, ScrollArea, Sense, Ui, vec2};
use laurus_runtime::{Culled, Timed};

use crate::look;

const SHARE_OF_THE_LAST_FRAME: f64 = 0.05;
const TOO_LITTLE_TO_SHOW: f64 = 1e-6;
const PART_OF_A_NAME: f32 = 0.3;
const WIDTH_OF_A_NUMBER: f32 = 76.0;

#[derive(Clone, Debug, PartialEq)]
struct Cost {
    pass: &'static str,
    seconds: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Costs {
    passes: Vec<Cost>,
    culled: Option<Culled>,
}

fn of_one_frame(timed: &[Timed]) -> Vec<Cost> {
    let mut costs: Vec<Cost> = Vec::new();

    for Timed { pass, took } in timed {
        let seconds = Duration::as_secs_f64(took);

        match costs.iter_mut().find(|cost| cost.pass == *pass) {
            Some(cost) => cost.seconds += seconds,
            None => costs.push(Cost { pass, seconds }),
        }
    }

    costs
}

fn milliseconds(seconds: f64) -> String {
    format!("{:.3} ms", seconds * 1e3)
}

impl Costs {
    pub fn hears(&mut self, timed: &[Timed], culled: Option<Culled>) {
        if timed.is_empty() {
            return;
        }

        self.culled = culled;

        let last = of_one_frame(timed);

        for cost in &mut self.passes {
            let took = last
                .iter()
                .find(|one| one.pass == cost.pass)
                .map_or(0.0, |one| one.seconds);

            cost.seconds += (took - cost.seconds) * SHARE_OF_THE_LAST_FRAME;
        }

        let mut follows = 0;

        for cost in last {
            follows = match self.passes.iter().position(|one| one.pass == cost.pass) {
                Some(at) => at + 1,

                None => {
                    self.passes.insert(follows, cost);
                    follows + 1
                }
            };
        }

        self.passes.retain(|cost| cost.seconds > TOO_LITTLE_TO_SHOW);
    }

    fn together(&self) -> f64 {
        self.passes.iter().map(|cost| cost.seconds).sum()
    }

    pub fn show(&self, ui: &mut Ui) {
        if self.passes.is_empty() {
            look::empty(
                ui,
                "Nothing measured yet",
                "The time the device takes over each pass appears here",
            );
            return;
        }

        let together = self.together();
        let most = self
            .passes
            .iter()
            .map(|cost| cost.seconds)
            .fold(0.0, f64::max);

        ui.horizontal(|ui| {
            ui.label(RichText::new("The device, a frame").color(look::QUIET));
            ui.label(RichText::new(milliseconds(together)).strong())
                .on_hover_text("Every pass together, averaged over the last frames");
        });

        if let Some(Culled {
            drawn,
            outside,
            hidden,
        }) = self.culled
        {
            ui.horizontal(|ui| {
                ui.label(RichText::new("What is drawn").color(look::QUIET));
                ui.label(format!(
                    "{drawn}, {outside} outside the view, {hidden} hidden"
                ))
                .on_hover_text("Meshes standing in the world, as the device last judged them");
            });
        }

        ui.separator();

        ui.spacing_mut().item_spacing.y = look::TIGHT;
        ScrollArea::vertical().auto_shrink(false).show_rows(
            ui,
            look::ROW,
            self.passes.len(),
            |ui, rows| {
                for cost in &self.passes[rows] {
                    row(ui, cost, together, most);
                }
            },
        );
    }
}

fn row(ui: &mut Ui, cost: &Cost, together: f64, most: f64) {
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), look::ROW), Sense::hover());
    let name = Rect::from_min_size(
        rect.min,
        vec2((rect.width() * PART_OF_A_NAME).round(), look::ROW),
    );

    let track = Rect::from_min_max(
        name.right_top() + vec2(look::GAP, look::PAD),
        rect.max - vec2(look::PAD + WIDTH_OF_A_NUMBER + look::GAP, look::PAD),
    );
    let length = track.width().max(0.0) * (cost.seconds / most) as f32;

    look::name(ui, name, &look::spoken(cost.pass), look::TEXT);

    let paint = ui.painter();

    if track.is_positive() {
        paint.rect_filled(track, look::TIGHT, look::INPUT);
        paint.rect_filled(
            Rect::from_min_size(track.min, vec2(length, track.height())),
            look::TIGHT,
            look::DOWN,
        );
    }

    paint.text(
        rect.right_center() - vec2(look::PAD, 0.0),
        Align2::RIGHT_CENTER,
        milliseconds(cost.seconds),
        FontId::monospace(look::SMALL_TYPE),
        look::TEXT,
    );
    response.on_hover_text(format!(
        "{:.0} % of what the device does in a frame",
        100.0 * cost.seconds / together
    ));
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use laurus_runtime::Timed;

    use super::Costs;

    fn timed(passes: &[(&'static str, u64)]) -> Vec<Timed> {
        passes
            .iter()
            .map(|(pass, microseconds)| Timed {
                pass,
                took: Duration::from_micros(*microseconds),
            })
            .collect()
    }

    fn names(costs: &Costs) -> Vec<&'static str> {
        costs.passes.iter().map(|cost| cost.pass).collect()
    }

    #[test]
    fn passes_of_one_name_are_one_cost_and_stand_in_the_order_they_run() {
        let mut costs = Costs::default();

        costs.hears(
            &timed(&[("raster", 100), ("light", 500), ("raster", 50)]),
            None,
        );

        assert_eq!(names(&costs), ["raster", "light"]);
        assert!((costs.passes[0].seconds - 150e-6).abs() < 1e-9);
        assert!((costs.together() - 650e-6).abs() < 1e-9);

        costs.hears(
            &timed(&[("raster", 150), ("sky", 10), ("light", 500)]),
            None,
        );

        assert_eq!(names(&costs), ["raster", "sky", "light"]);
    }

    #[test]
    fn a_cost_follows_what_is_measured_and_goes_once_its_pass_no_longer_runs() {
        let mut costs = Costs::default();

        costs.hears(&timed(&[("raster", 100), ("light", 500)]), None);
        costs.hears(&[], None);

        assert_eq!(names(&costs), ["raster", "light"]);

        for _ in 0..200 {
            costs.hears(&timed(&[("raster", 300)]), None);
        }

        assert_eq!(names(&costs), ["raster"]);
        assert!((costs.passes[0].seconds - 300e-6).abs() < 1e-6);
    }
}
