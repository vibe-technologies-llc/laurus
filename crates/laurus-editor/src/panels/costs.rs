use std::time::Duration;

use egui::{Label, Rect, RichText, ScrollArea, Sense, Ui, vec2};
use laurus_runtime::{Culled, Rays, Timed};

use crate::{aloud, glyph::Icon, look};

const SHARE_OF_THE_LAST_FRAME: f64 = 0.05;
const TOO_LITTLE_TO_SHOW: f64 = 1e-6;
const PART_OF_A_NAME: f32 = 0.3;
const WIDTH_OF_A_NUMBER: f32 = 64.0;
const LEAST_OF_A_FIGURE: f32 = 176.0;
const MILLION: f64 = 1e6;

#[derive(Clone, Debug, PartialEq)]
struct Cost {
    pass: &'static str,
    seconds: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Cast {
    mean: f64,
    most: f64,
    total: f64,
}

struct Figure {
    said: String,
    of: &'static str,
    beside: String,
    hint: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Costs {
    pub is_shown: bool,
    passes: Vec<Cost>,
    culled: Option<Culled>,
    rays: Option<Cast>,
}

impl Cast {
    fn of(rays: Rays) -> Self {
        Self {
            mean: f64::from(rays.mean()),
            most: f64::from(rays.most),
            total: f64::from(rays.total),
        }
    }

    fn follows(self, rays: Rays) -> Self {
        let last = Self::of(rays);

        Self {
            mean: self.mean + (last.mean - self.mean) * SHARE_OF_THE_LAST_FRAME,
            most: self.most + (last.most - self.most) * SHARE_OF_THE_LAST_FRAME,
            total: self.total + (last.total - self.total) * SHARE_OF_THE_LAST_FRAME,
        }
    }
}

fn counted(number: f64) -> String {
    if number >= MILLION {
        format!("{:.2} million", number / MILLION)
    } else {
        format!("{number:.0}")
    }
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

pub fn milliseconds(seconds: f64) -> String {
    format!("{:.3} ms", seconds * 1e3)
}

impl Costs {
    pub fn hears(&mut self, timed: &[Timed], culled: Option<Culled>, rays: Option<Rays>) {
        if timed.is_empty() {
            return;
        }

        self.culled = culled;
        self.rays = rays.map(|rays| match self.rays {
            Some(cast) => cast.follows(rays),
            None => Cast::of(rays),
        });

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

    fn figures(&self, ui: &mut Ui, together: f64) {
        let mut told = vec![Figure {
            said: milliseconds(together),
            of: "GPU frame",
            beside: format!("{:.0} a second at most", 1.0 / together),
            hint: "Every pass together, averaged over the last frames".to_owned(),
        }];

        if let Some(Culled {
            drawn,
            outside,
            hidden,
            clusters,
        }) = self.culled
        {
            told.push(Figure {
                said: drawn.to_string(),
                of: "Meshes drawn",
                beside: format!("{outside} outside the view, {hidden} hidden"),
                hint: format!(
                    "Meshes standing in the world, as the GPU last judged them, {} clusters of {} triangles among them",
                    clusters.drawn,
                    counted(clusters.triangles.into())
                ),
            });
        }

        if let Some(Cast { mean, most, total }) = self.rays {
            told.push(Figure {
                said: format!("{mean:.1}"),
                of: "Rays a pixel",
                beside: format!("{} at most, {} together", counted(most), counted(total)),
                hint: "Rays the path tracer cast from each pixel it traced, and all of them, in the last frames".to_owned(),
            });
        }

        let room = ui.available_width() - 2.0 * look::PAD;
        let fit = ((room + look::PAD) / (LEAST_OF_A_FIGURE + look::PAD)).floor();
        let columns = (fit as usize).clamp(1, told.len());

        let across = (room + look::PAD) / columns as f32 - look::PAD;

        ui.add_space(look::SMALL);

        for line in told.chunks(columns) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = look::PAD;
                ui.add_space(look::PAD - ui.spacing().item_spacing.x + look::PAD);

                for figure in line {
                    figure.show(ui, across.floor());
                }
            });
            ui.add_space(look::PAD);
        }
    }

    pub fn show(&mut self, ui: &mut Ui) {
        self.is_shown = true;

        ui.spacing_mut().item_spacing.y = 0.0;

        if self.passes.is_empty() {
            look::nothing(
                ui,
                Icon::Gauge,
                "Nothing measured yet",
                "What each pass of a frame takes is told here as the view is drawn",
            );
            return;
        }

        let together = self.together();
        let most = self
            .passes
            .iter()
            .map(|cost| cost.seconds)
            .fold(0.0, f64::max);

        self.figures(ui, together);
        look::rule(ui);

        ScrollArea::vertical().auto_shrink(false).show_rows(
            ui,
            look::ROW,
            self.passes.len(),
            |ui, rows| {
                aloud::scrolls(ui, "Passes of a frame");

                for cost in &self.passes[rows] {
                    row(ui, cost, together, most);
                }
            },
        );
    }
}

impl Figure {
    fn show(&self, ui: &mut Ui, across: f32) {
        look::card()
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.set_width(across - 2.0 * look::PAD);
                ui.vertical(|ui| {
                    ui.add(Label::new(look::eyebrow(self.of)).truncate());
                    ui.add(
                        Label::new(
                            RichText::new(&self.said)
                                .size(look::TITLE)
                                .family(look::medium()),
                        )
                        .truncate(),
                    );
                    ui.add(
                        Label::new(RichText::new(&self.beside).small().color(look::DIM)).truncate(),
                    );
                });
            })
            .response
            .on_hover_text(&self.hint);
    }
}

fn row(ui: &mut Ui, cost: &Cost, together: f64, most: f64) {
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), look::ROW), Sense::hover());
    let within = rect.shrink2(vec2(look::PAD, 0.0));
    let name = within.with_max_x(within.left() + (within.width() * PART_OF_A_NAME).round());
    let number = within.with_min_x(within.right() - WIDTH_OF_A_NUMBER);

    let track = Rect::from_center_size(rect.center(), vec2(0.0, look::SMALL))
        .with_min_x(name.right() + look::GAP)
        .with_max_x(number.left() - look::GAP);

    look::name(ui, name, &look::spoken(cost.pass), look::TEXT);
    look::share(ui, track, (cost.seconds / most) as f32);
    look::figure(ui, number, &milliseconds(cost.seconds), look::TEXT);

    let told = format!("{:.0}% of the GPU frame", 100.0 * cost.seconds / together);

    aloud::line(
        ui,
        &response,
        &format!(
            "{}\n{}\n{told}",
            look::spoken(cost.pass),
            milliseconds(cost.seconds)
        ),
    );
    response.on_hover_text(told);
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use laurus_runtime::{Rays, Timed};

    use super::{Costs, counted};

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
    fn rays_are_counted_in_millions_once_there_are_that_many() {
        assert_eq!(counted(4608.0), "4608");
        assert_eq!(counted(9_216_000.0), "9.22 million");
    }

    #[test]
    fn rays_heard_are_smoothed_while_they_come_and_forgotten_once_they_stop() {
        let mut costs = Costs::default();
        let once = |total| Rays {
            total,
            most: 4,
            pixels: 100,
        };

        costs.hears(&timed(&[("light", 100)]), None, Some(once(200)));

        let first = costs.rays.expect("rays heard");

        assert_eq!(first.mean, 2.0);

        costs.hears(&timed(&[("light", 100)]), None, Some(once(400)));

        let second = costs.rays.expect("rays heard");

        assert!(second.mean > 2.0 && second.mean < 4.0);

        costs.hears(&timed(&[("light", 100)]), None, None);

        assert_eq!(costs.rays, None);
    }

    #[test]
    fn passes_of_one_name_are_one_cost_and_stand_in_the_order_they_run() {
        let mut costs = Costs::default();

        costs.hears(
            &timed(&[("raster", 100), ("light", 500), ("raster", 50)]),
            None,
            None,
        );

        assert_eq!(names(&costs), ["raster", "light"]);
        assert!((costs.passes[0].seconds - 150e-6).abs() < 1e-9);
        assert!((costs.together() - 650e-6).abs() < 1e-9);

        costs.hears(
            &timed(&[("raster", 150), ("sky", 10), ("light", 500)]),
            None,
            None,
        );

        assert_eq!(names(&costs), ["raster", "sky", "light"]);
    }

    #[test]
    fn a_cost_follows_what_is_measured_and_goes_once_its_pass_no_longer_runs() {
        let mut costs = Costs::default();

        costs.hears(&timed(&[("raster", 100), ("light", 500)]), None, None);
        costs.hears(&[], None, None);

        assert_eq!(names(&costs), ["raster", "light"]);

        for _ in 0..200 {
            costs.hears(&timed(&[("raster", 300)]), None, None);
        }

        assert_eq!(names(&costs), ["raster"]);
        assert!((costs.passes[0].seconds - 300e-6).abs() < 1e-6);
    }
}
