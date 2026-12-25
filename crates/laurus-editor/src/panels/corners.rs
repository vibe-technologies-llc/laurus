use egui::{Frame, Key, Margin, Painter, Pos2, Rect, RichText, Sense, Stroke, Ui, UiBuilder};
use glam::Vec2;

use super::{shaping::Pointed, viewport::Sight};
use crate::{
    bench::Bench,
    camera::Camera,
    corners::{Corners, Does, Pulling, chosen, met, stands},
    look,
    shaping::Cannot,
};

const ACROSS_A_CORNER: f32 = 5.0;
const REACHES_A_CORNER: f32 = 10.0;
const REACHES_A_SIDE: f32 = 7.0;
const HOW: &str =
    "Drag a corner, or a side to add one. Shift adds one anywhere or takes one out, Ctrl snaps";

#[derive(Default)]
pub struct Cornerwork {
    pulling: Option<Pulling>,
}

struct Held {
    pressed: bool,
    down: bool,
    stops: bool,
    snaps: bool,
    counts: bool,
}

impl Held {
    fn now(ui: &Ui) -> Self {
        ui.input(|input| Self {
            pressed: input.pointer.primary_pressed() && !input.modifiers.alt,
            down: input.pointer.primary_down(),
            stops: input.key_pressed(Key::Escape),
            snaps: input.modifiers.command,
            counts: input.modifiers.shift,
        })
    }
}

fn would_do(
    corners: &Corners,
    shown: impl Fn(Vec2) -> Option<Pos2>,
    (pointer, at): (Pos2, Vec2),
    counts: bool,
) -> Option<Does> {
    let off = |corner: Vec2| shown(corner).map_or(f32::INFINITY, |corner| corner.distance(pointer));

    let nearest = corners
        .all()
        .iter()
        .enumerate()
        .map(|(corner, at)| (corner, off(*at)))
        .filter(|(_, off)| *off <= REACHES_A_CORNER)
        .min_by(|(_, one), (_, other)| one.total_cmp(other));
    let is_on_a_side = || {
        corners
            .nearest_side(at)
            .is_some_and(|(_, near)| off(near) <= REACHES_A_SIDE)
    };

    let does = match nearest {
        Some((corner, _)) if counts => Does::TakesOut(corner),
        Some((corner, _)) => Does::Moves(corner),

        None if counts || corners.are_too_few() || is_on_a_side() => {
            Does::Adds(corners.would_go(at))
        }

        None => return None,
    };

    corners.may(does).then_some(does)
}

impl Cornerwork {
    pub const fn is_at_work(&self) -> bool {
        self.pulling.is_some()
    }

    pub fn let_go(&mut self, bench: &mut Bench) {
        if self.pulling.take().is_some()
            && let Some(document) = &mut bench.document
        {
            document.lets_go();
        }
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        bench: &mut Bench,
        sight: &Sight<'_>,
        (camera, within): (&Camera, Rect),
        pointed: &Pointed,
    ) -> bool {
        let held = Held::now(ui);
        let standing = bench
            .foremost
            .as_ref()
            .and_then(|id| sight.stage.standing_of(id));
        let chosen = chosen(bench, standing);
        let mut takes_the_press = self.is_at_work();

        match &chosen {
            Err(_) => self.let_go(bench),

            Ok(cornered) => {
                let standing = self
                    .pulling
                    .as_ref()
                    .map_or(cornered.standing, |pulling| *pulling.standing());
                let shown = |corner: Vec2| camera.shows(stands(&standing, cornered.lies, corner));

                let at = pointed
                    .at
                    .filter(|_| pointed.is_over_it || self.is_at_work())
                    .and_then(|pointer| {
                        Some((pointer, met(&standing, cornered.lies, camera.ray(pointer))?))
                    });
                let does = at
                    .filter(|_| !self.is_at_work())
                    .and_then(|at| would_do(&cornered.corners, shown, at, held.counts));

                if held.pressed
                    && pointed.is_over_it
                    && self.pulling.is_none()
                    && let (Some(does), Some((_, at))) = (does, at)
                    && !bench.stays_where_it_is(&cornered.id)
                {
                    self.pulling = Pulling::begun(cornered, bench.hand(), does, at);
                }

                takes_the_press |= does.is_some() || self.is_at_work();
                self.goes_on(bench, at.map(|(_, at)| (at, held.snaps)), &held);

                let (corners, holds) = match &self.pulling {
                    Some(pulling) => (pulling.corners(), pulling.pulls().map(Does::Moves)),
                    None => (&cornered.corners, does),
                };

                paint(
                    corners,
                    (holds, at.map(|(_, at)| at)),
                    |corner| camera.shows(stands(&standing, cornered.lies, corner)),
                    &ui.painter_at(within),
                );
            }
        }

        bar(ui, within, chosen.as_ref().err());

        takes_the_press
    }

    fn goes_on(&mut self, bench: &mut Bench, to: Option<(Vec2, bool)>, held: &Held) {
        let Some(document) = &mut bench.document else {
            return;
        };

        if held.stops
            && let Some(pulling) = self.pulling.take()
        {
            pulling.gives_up(document);
        }

        if let Some(pulling) = &mut self.pulling {
            pulling.goes(document, to, bench.steps);
        }

        if !held.down {
            self.let_go(bench);
        }
    }
}

fn paint(
    corners: &Corners,
    (does, at): (Option<Does>, Option<Vec2>),
    shown: impl Fn(Vec2) -> Option<Pos2>,
    painter: &Painter,
) {
    let under = Stroke::new(look::RULE + 2.0, look::UNDER_ALL.gamma_multiply(0.5));
    let over = Stroke::new(look::RULE, look::ACCENT);

    for stroke in [under, over] {
        for [from, to] in corners.sides() {
            if let (Some(from), Some(to)) = (shown(from), shown(to)) {
                painter.line_segment([from, to], stroke);
            }
        }
    }

    for (corner, at) in corners.all().iter().enumerate() {
        let Some(at) = shown(*at) else {
            continue;
        };

        let (filled, stroke) = match does {
            Some(Does::Moves(held)) if held == corner => (look::ACCENT, look::UNDER_ALL),
            Some(Does::TakesOut(held)) if held == corner => (look::WARNING, look::UNDER_ALL),
            _ => (look::UNDER_ALL, look::ACCENT),
        };

        painter.circle(at, ACROSS_A_CORNER, filled, Stroke::new(look::RULE, stroke));
    }

    if let Some(Does::Adds(_)) = does
        && let Some(at) = at.and_then(shown)
    {
        painter.circle(
            at,
            ACROSS_A_CORNER,
            look::ACCENT.gamma_multiply(0.5),
            Stroke::new(look::RULE, look::ACCENT),
        );
    }
}

fn bar(ui: &mut Ui, within: Rect, cannot: Option<&Cannot>) {
    let (said, colour) = cannot.map_or_else(
        || (HOW.to_owned(), look::QUIET),
        |cannot| (cannot.to_string(), look::WARNING),
    );
    let id = ui.scope_id().with("corners");
    let before = ui.data(|data| data.get_temp::<Rect>(id));

    if let Some(before) = before {
        ui.interact(before, id, Sense::CLICK | Sense::DRAG);
    }

    let within = within.shrink(look::PAD);
    let shown = ui.scope_builder(UiBuilder::new().max_rect(within), |ui| {
        Frame::popup(ui.style())
            .inner_margin(Margin::symmetric(look::PAD as i8, look::SMALL as i8))
            .show(ui, |ui| ui.label(RichText::new(said).color(colour)))
            .response
            .rect
    });

    ui.data_mut(|data| data.insert_temp(id, shown.inner));
}
