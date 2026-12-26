use std::{f32::consts::TAU, ops::RangeInclusive, time::Duration};

use egui::{
    Align, DragValue, Event as Heard, Key, Layout, Modifiers, MouseWheelUnit, Painter, Pos2, Rect,
    RichText, ScrollArea, Slider, Stroke, Ui,
};
use glam::{Vec2, Vec3};

use super::{
    corners::Cornerwork,
    guided::{Guided, Led},
    rooms::Roomwork,
    tiling::Tilework,
};
use crate::{
    aloud,
    bench::Bench,
    camera::Camera,
    corners::corners_are_chosen,
    dragging::{Does, Load, Mark, Would},
    files::Kind,
    glyph::Icon,
    handles::Tool,
    look,
    panels::viewport::Sight,
    pen::AtHand,
    shaping::{ByPressing, Cannot, Land, Sculpt, Shaping, Stroking, Trodden, readied},
    tiling::tiles_are_chosen,
};

const SIDES_OF_A_RING: usize = 96;
const INNER_RING: f32 = 1.0;
const NOTCHES_A_LINE: f32 = 1.0 / 3.0;
const NOTCHES_A_POINT: f32 = 1.0 / 60.0;
const SLIDER: f32 = 84.0;
const SHORTEST_SLIDER: f32 = 24.0;
const ROOM_FOR_ONE_ROW: f32 = 1104.0;
const ROOM_BESIDE_THE_SLIDERS: f32 = 420.0;
const ROOM_FOR_TWO_ROWS: f32 = ROOM_BESIDE_THE_SLIDERS + 3.0 * SHORTEST_SLIDER;
const ROOM_BESIDE_A_SLIDER: f32 = 148.0;
const NAME: egui::Vec2 = egui::vec2(56.0, look::CONTROL);
const PICTURE_FIELD: f32 = 140.0;
const METRES_FIELD: f32 = 56.0;

#[derive(Default)]
pub struct Brushes {
    pub guided: Guided,
    stroking: Option<Stroking>,
    tiles: Tilework,
    corners: Cornerwork,
    pub rooms: Roomwork,
    pub hold_the_wheel: bool,
}

pub struct Pointed {
    pub at: Option<Pos2>,
    pub is_over_it: bool,
    pub clicked: bool,
    pub is_on_a_mark: bool,
}

struct Held {
    pressed: bool,
    down: bool,
    stops: bool,
    inverts: bool,
    smooths: bool,
    presses: Option<f32>,
}

impl Held {
    fn now(ui: &Ui, pen: &AtHand) -> Self {
        ui.input(|input| Self {
            pressed: input.pointer.primary_pressed() && !input.modifiers.alt,
            down: input.pointer.primary_down(),
            stops: input.key_pressed(Key::Escape),
            inverts: input.modifiers.command != pen.erases(),
            presses: pen.presses(),
            smooths: input.modifiers.shift,
        })
    }

    fn by_keys(self, led: Led) -> Self {
        Self {
            pressed: led.begins,
            down: led.is_down,
            stops: led.gives_up,
            presses: None,
            ..self
        }
    }
}

impl Brushes {
    pub const fn are_at_work(&self) -> bool {
        self.stroking.is_some()
            || self.tiles.is_at_work()
            || self.corners.is_at_work()
            || self.rooms.is_at_work()
    }

    pub fn works_while_a_game_plays(bench: &Bench) -> bool {
        bench.tool == Tool::Shape && !corners_are_chosen(bench)
    }

    pub fn hear_the_wheel(&mut self, ui: &Ui, bench: &mut Bench, is_over_it: bool) {
        if bench.tool != Tool::Shape || tiles_are_chosen(bench) || corners_are_chosen(bench) {
            self.hold_the_wheel = false;

            return;
        }

        for (notches, held) in turned(ui) {
            self.hold_the_wheel = is_over_it && (held.ctrl || held.shift);

            if self.hold_the_wheel && held.ctrl {
                bench.shaping.widens(notches);
            } else if self.hold_the_wheel {
                bench.shaping.strengthens(notches);
            }
        }
    }

    pub fn let_go(&mut self, bench: &mut Bench) {
        self.tiles.let_go(bench);
        self.corners.let_go(bench);
        self.rooms.let_go(bench);
        self.lets_go_of_the_ground(bench);
    }

    fn lets_go_of_the_ground(&mut self, bench: &mut Bench) {
        if self.stroking.take().is_some()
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
        (camera, within, below): (&Camera, Rect, Rect),
        pointed: &Pointed,
    ) -> bool {
        if bench.tool == Tool::Rooms && !bench.edits_a_flat_scene() {
            self.tiles.let_go(bench);
            self.corners.let_go(bench);
            self.lets_go_of_the_ground(bench);

            return self.rooms.show(
                ui,
                bench,
                sight,
                (camera, within, below),
                (pointed, &mut self.guided),
            );
        }

        if bench.tool != Tool::Shape {
            self.let_go(bench);

            return false;
        }

        self.rooms.let_go(bench);

        if tiles_are_chosen(bench) {
            self.lets_go_of_the_ground(bench);
            self.corners.let_go(bench);

            return self.tiles.show(
                ui,
                bench,
                sight,
                (camera, within, below),
                (pointed, &mut self.guided),
            );
        }

        self.tiles.let_go(bench);

        if corners_are_chosen(bench) {
            self.lets_go_of_the_ground(bench);

            return self
                .corners
                .show(ui, bench, sight, (camera, within), pointed);
        }

        self.corners.let_go(bench);

        let pen = AtHand::told(ui.ctx());
        let mut held = Held::now(ui, &pen);

        let mut shaping = bench.shaping.held(held.inverts, held.smooths);

        if let Some(stroking) = &self.stroking {
            shaping.does = stroking.sculpt();
        }

        let land = readied(bench, sight.stage, shaping.does);

        match &land {
            Err(_) => self.lets_go_of_the_ground(bench),

            Ok(land) => {
                let trodden = Trodden {
                    land,
                    radius: shaping.radius_on(land),
                };
                let led = self.guided.goes_over(&trodden, camera);

                let met = match led {
                    Some((at, led)) => {
                        held = held.by_keys(led);
                        land.meets(at)
                    }

                    None => pointed
                        .at
                        .filter(|_| pointed.is_over_it || self.are_at_work())
                        .and_then(|pointer| land.under(camera.ray(pointer))),
                };

                let ramped = self.is_ramping();

                if held.pressed
                    && (led.is_some() || pointed.is_over_it)
                    && self.stroking.is_none()
                    && let Some(met) = met
                    && !bench.keeps_the_chosen_still()
                {
                    if let Some(path) = land.of_the_game() {
                        bench.asks_to_hold_whole(path);
                    } else {
                        let begun = Stroking::begun(bench, sight.stage, land, &shaping, met);

                        self.stroking = bench.tried(begun).flatten();
                    }
                }

                if let Some((_, led)) = led
                    && self.is_ramping()
                {
                    held.down = !(ramped && led.begins);
                }

                self.goes_on(bench, land, met, &held, sight.passed);

                if led.is_some() && self.is_ramping() {
                    self.guided.waits();
                }

                if let Some((at, _)) = led {
                    self.guided.is_said_to_be(ui, || {
                        let [x, y, z] = at.to_array().map(aloud::written);
                        let over_a_hole = if land.is_open_at(at) {
                            ", over a hole"
                        } else {
                            ""
                        };

                        format!("{x}, {y}, {z}{over_a_hole}")
                    });
                }

                if let Some(met) = met {
                    let painter = ui.painter_at(within);

                    let presses = held.presses.filter(|_| self.stroking.is_some());
                    let ring = Shaping {
                        across: shaping.across * shaping.by_pressing.wide(presses),
                        ..shaping
                    };

                    paint_the_ring(land, met, (&ring, bench.stamp.sides()), camera, &painter);
                }
            }
        }

        let takes_the_press = land.is_ok();

        bar(
            ui,
            (bench, pen.was_ever),
            below,
            &shaping,
            land.map(|land| (land.begins(), land.ground.lay().rises)),
        );

        takes_the_press
    }

    fn is_ramping(&self) -> bool {
        self.stroking
            .as_ref()
            .is_some_and(|stroking| stroking.sculpt() == Sculpt::Ramp)
    }

    fn goes_on(
        &mut self,
        bench: &mut Bench,
        land: &Land,
        met: Option<Vec3>,
        held: &Held,
        passed: Duration,
    ) {
        let Some(document) = &mut bench.document else {
            return;
        };

        if held.stops
            && let Some(stroking) = self.stroking.take()
        {
            stroking.gives_up(document);
        }

        if let Some(stroking) = &mut self.stroking {
            stroking.is_pressed(held.presses);
            stroking.goes(document, land, met, passed);
        }

        if !held.down {
            self.lets_go_of_the_ground(bench);
        }
    }
}

fn turned(ui: &Ui) -> Vec<(f32, Modifiers)> {
    ui.input(|input| {
        let turned = input.events.iter().filter_map(|event| match event {
            Heard::MouseWheel {
                unit,
                delta,
                modifiers,
                ..
            } => {
                let notches = match unit {
                    MouseWheelUnit::Line => NOTCHES_A_LINE,
                    MouseWheelUnit::Point => NOTCHES_A_POINT,
                    MouseWheelUnit::Page => 1.0,
                };

                Some((delta.y * notches, *modifiers))
            }

            _ => None,
        });

        turned.collect()
    })
}

pub fn shortcuts(bench: &mut Bench, pressed: impl Fn(Key, bool) -> bool) {
    for shifted in [true, false] {
        for sculpt in Sculpt::ALL {
            let (key, is_shifted) = sculpt.key();

            if is_shifted == shifted && pressed(key, shifted) {
                bench.shaping.does = sculpt;
            }
        }
    }

    for (key, steps) in [(Key::OpenBracket, -1.0), (Key::CloseBracket, 1.0)] {
        if pressed(key, true) {
            bench.shaping.strengthens(steps);
        } else if pressed(key, false) {
            bench.shaping.widens(steps);
        }
    }
}

fn around(side: usize, shaping: &Shaping, sides: Vec2) -> Vec2 {
    let turned = side as f32 / SIDES_OF_A_RING as f32 * TAU;
    let circle = Vec2::from_angle(turned);

    if shaping.does != Sculpt::Stamp {
        return circle;
    }

    let square = circle / circle.abs().max_element() * sides;

    Vec2::from_angle(shaping.turned.to_radians()).rotate(square)
}

fn paint_the_ring(
    land: &Land,
    met: Vec3,
    (shaping, sides): (&Shaping, Vec2),
    camera: &Camera,
    painter: &Painter,
) {
    let radius = shaping.radius_on(land);
    let middle = Vec2::new(met.x, met.z);
    let inner = if shaping.does.cuts() || shaping.does == Sculpt::Stamp {
        radius
    } else {
        radius * (1.0 - shaping.softness)
    };

    let rings = [
        (radius, look::RULE + 2.0 * INNER_RING, look::UNDER_ALL, 0.5),
        (radius, look::RULE, look::ACCENT, 1.0),
        (inner, INNER_RING, look::ACCENT, 0.6),
    ];

    for (radius, wide, colour, share) in rings {
        let stroke = Stroke::new(wide, colour.gamma_multiply(share));
        let points: Vec<_> = (0..=SIDES_OF_A_RING)
            .map(|side| land.point(middle + around(side, shaping, sides) * radius))
            .collect();

        for ends in points.windows(2) {
            if let [Some(from), Some(to)] = ends
                && let Some(shown) = camera.shows_line(*from, *to)
            {
                painter.line_segment(shown, stroke);
            }
        }
    }

    if let Some(middle) = land.point(middle).and_then(|middle| camera.shows(middle)) {
        painter.circle_filled(middle, look::RULE, look::ACCENT);
    }
}

fn slides(
    ui: &mut Ui,
    (said, hint): (&str, &str),
    value: &mut f32,
    range: RangeInclusive<f32>,
    (metres, is_stacked): (bool, bool),
) {
    let slider = Slider::new(value, range).logarithmic(metres);
    let slider = if metres {
        slider.suffix(" m").max_decimals(1)
    } else {
        slider
            .custom_formatter(|share, _| format!("{:.0}%", share * 100.0))
            .custom_parser(|text| {
                let percent = text.trim_end_matches('%').trim().parse::<f64>().ok()?;

                Some(percent / 100.0)
            })
    };

    let said = RichText::new(said).color(look::QUIET);

    if is_stacked {
        ui.horizontal(|ui| {
            ui.allocate_ui_with_layout(NAME, Layout::left_to_right(Align::Center), |ui| {
                ui.set_min_size(NAME);
                ui.label(said);
            });
            look::slider(ui, slider).on_hover_text(hint);
        });
    } else {
        ui.label(said);
        look::slider(ui, slider).on_hover_text(hint);
    }
}

fn bar(
    ui: &mut Ui,
    (bench, has_a_pen): (&mut Bench, bool),
    within: Rect,
    shaping: &Shaping,
    land: Result<(bool, f32), Cannot>,
) {
    let rises = land.as_ref().ok().map(|(_, rises)| *rises);
    let said = match land.map(|(begins, _)| begins) {
        Err(cannot) => Some((cannot.to_string(), look::WARNING)),
        Ok(false) => None,

        Ok(true) if shaping.does == Sculpt::Paint => Some((
            "Nothing is painted, so it lies wherever its slope and height allow. The first stroke leaves it only where you paint".to_owned(),
            look::QUIET,
        )),

        Ok(true) if shaping.does.cuts() => Some((
            "The terrain is whole. The first stroke opens it".to_owned(),
            look::QUIET,
        )),

        Ok(true) => Some((
            "Nothing is painted, so it lies wherever its slope and height allow. Strokes take it away".to_owned(),
            look::QUIET,
        )),
    };

    look::over_the_view(ui, "brushes", within, false, |ui| {
        ui.vertical(|ui| {
            let shaped = &mut bench.shaping;

            if within.width() > ROOM_FOR_ONE_ROW {
                ui.spacing_mut().slider_width = SLIDER;
                ui.horizontal(|ui| {
                    brushes(ui, shaped, shaping.does);
                    ui.add_space(look::SPACE);
                    sizes(ui, shaped, shaping.does, false);
                });
            } else if within.width() > ROOM_FOR_TWO_ROWS {
                let room = (within.width() - ROOM_BESIDE_THE_SLIDERS) / 3.0;

                ui.spacing_mut().slider_width = room.clamp(SHORTEST_SLIDER, SLIDER);
                ui.horizontal(|ui| brushes(ui, shaped, shaping.does));
                ui.horizontal(|ui| sizes(ui, shaped, shaping.does, false));
            } else {
                let room = within.width() - ROOM_BESIDE_A_SLIDER;

                ui.spacing_mut().slider_width = room.clamp(SHORTEST_SLIDER, SLIDER);
                ui.horizontal_wrapped(|ui| brushes(ui, shaped, shaping.does));
                sizes(ui, shaped, shaping.does, true);
            }

            if shaping.does.shapes_heights() {
                of_its_kind(ui, bench, shaping.does, rises);
            }

            if has_a_pen {
                ui.horizontal(|ui| of_a_pen(ui, &mut bench.shaping));
            }

            if let Some((said, colour)) = said {
                ui.add(egui::Label::new(RichText::new(said).color(colour)).wrap());
            }
        });
    });
}

fn brushes(ui: &mut Ui, shaping: &mut Shaping, does: Sculpt) {
    ui.spacing_mut().item_spacing.x = look::TIGHT;

    for sculpt in Sculpt::ALL {
        let (key, is_shifted) = sculpt.key();
        let held = if is_shifted { "Shift+" } else { "" };

        if matches!(sculpt, Sculpt::Set | Sculpt::Paint | Sculpt::Pierce) {
            ui.add_space(look::PAD);
        }

        if look::icon_toggle(ui, sculpt.icon(), sculpt.said(), sculpt == does)
            .on_hover_text(format!(
                "{} ({held}{}). By keys, arrows lead it and Space {}",
                sculpt.said(),
                key.symbol_or_name(),
                if sculpt == Sculpt::Ramp {
                    "is pressed at each end"
                } else {
                    "is held"
                }
            ))
            .clicked()
        {
            shaping.does = sculpt;
        }
    }

    ui.spacing_mut().item_spacing.x = look::GAP;
}

fn of_a_pen(ui: &mut Ui, shaping: &mut Shaping) {
    ui.label(RichText::new("Pressing the pen").color(look::QUIET))
        .on_hover_text("What pressing harder makes more of. Its eraser turns the brush round");

    for does in ByPressing::ALL {
        look::choice(ui, &mut shaping.by_pressing, does, does.said());
    }
}

fn sizes(ui: &mut Ui, shaping: &mut Shaping, does: Sculpt, is_stacked: bool) {
    slides(
        ui,
        ("Size", "[ and ], or Ctrl and the wheel"),
        &mut shaping.across,
        Shaping::ACROSS,
        (true, is_stacked),
    );
    ui.add_enabled_ui(
        does.shapes_heights() && !does.is_laid_once() || does.paints(),
        |ui| {
            slides(
                ui,
                (
                    "Strength",
                    "How fast it works. Shift with [ and ], or with the wheel",
                ),
                &mut shaping.strength,
                Shaping::STRENGTH,
                (false, is_stacked),
            );
        },
    );
    ui.add_enabled_ui(!does.cuts() && does != Sculpt::Stamp, |ui| {
        slides(
            ui,
            ("Softness", "How far in from the ring it grows weaker"),
            &mut shaping.softness,
            0.0..=1.0,
            (false, is_stacked),
        );
    });
}

fn counts(
    ui: &mut Ui,
    (said, hint): (&str, &str),
    value: &mut f32,
    range: RangeInclusive<f32>,
    unit: &str,
) {
    let label = ui.label(RichText::new(said).color(look::QUIET));
    let field = DragValue::new(value)
        .range(range)
        .speed(0.1)
        .max_decimals(1)
        .suffix(unit);

    look::number(ui, METRES_FIELD, field)
        .labelled_by(label.id)
        .on_hover_text(hint);
}

fn chooses_a_stamp(ui: &mut Ui, bench: &mut Bench) {
    let label = ui.label(RichText::new("Picture").color(look::QUIET));
    let mut typed = bench.stamp.file.clone();

    let field = ui
        .add(look::field(&mut typed).desired_width(PICTURE_FIELD))
        .labelled_by(label.id)
        .on_hover_text("A picture of heights in the project, white the highest");

    let mut chosen = field.changed().then_some(typed);

    if let Some(load @ Load::File(_)) = bench.dragging.over(ui, field.rect) {
        let would = load
            .refused_by_a_field_of(Kind::Picture)
            .map_or_else(|| Would::Do(Does::Sets("Picture".to_owned())), Would::Not);

        if let Some(Load::File(found)) = bench.dragging.aims(ui, Mark::Around(field.rect), would) {
            chosen = Some(found.file);
        }
    }

    look::icon_menu(ui, Icon::More, "Choose a picture", |ui| {
        ui.set_min_width(look::MENU);
        ScrollArea::vertical()
            .max_height(look::MENU)
            .show(ui, |ui| {
                for found in bench.files.of(Kind::Picture) {
                    if ui
                        .selectable_label(found.file == bench.stamp.file, &found.file)
                        .clicked()
                    {
                        chosen = Some(found.file.clone());
                        ui.close();
                    }
                }
            });
    });

    if let Some(chosen) = chosen {
        bench.stamp.file = chosen;
    }
}

fn of_its_kind(ui: &mut Ui, bench: &mut Bench, does: Sculpt, rises: Option<f32>) {
    ui.horizontal_wrapped(|ui| {
        let shaping = &mut bench.shaping;

        match does {
            Sculpt::Set => counts(
                ui,
                ("Height", "The height above the lowest ground it levels to"),
                &mut shaping.height,
                0.0..=rises.unwrap_or(*Shaping::HEIGHTS.end()),
                " m",
            ),

            Sculpt::Terrace => counts(
                ui,
                (
                    "Step",
                    "How high each terrace is, counted from the lowest ground",
                ),
                &mut shaping.step,
                Shaping::METRES,
                " m",
            ),

            Sculpt::Roughen => counts(
                ui,
                ("Breadth", "How broad the bumps are"),
                &mut shaping.breadth,
                Shaping::METRES,
                " m",
            ),

            Sculpt::Stamp => {
                counts(
                    ui,
                    ("Height", "How high white stands"),
                    &mut shaping.tall,
                    Shaping::METRES,
                    " m",
                );
                counts(
                    ui,
                    ("Turned", "How far the picture is turned"),
                    &mut shaping.turned,
                    Shaping::TURNS,
                    "°",
                );
                chooses_a_stamp(ui, bench);
            }

            _ => {}
        }

        limits(ui, &mut bench.shaping);
    });
}

fn limits(ui: &mut Ui, shaping: &mut Shaping) {
    let label = ui.label(RichText::new("Limit").color(look::QUIET));

    look::switch(ui, &mut shaping.is_limited, "Limit")
        .labelled_by(label.id)
        .on_hover_text("Work only between two heights and two slopes of the ground as it was");

    if !shaping.is_limited {
        return;
    }

    counts(
        ui,
        ("From", "The lowest height worked"),
        &mut shaping.lowest,
        Shaping::HEIGHTS,
        " m",
    );
    counts(
        ui,
        ("To", "The highest height worked"),
        &mut shaping.highest,
        Shaping::HEIGHTS,
        " m",
    );
    counts(
        ui,
        ("Slope from", "The flattest slope worked"),
        &mut shaping.flattest,
        Shaping::SLOPES,
        "°",
    );
    counts(
        ui,
        ("Slope to", "The steepest slope worked"),
        &mut shaping.steepest,
        Shaping::SLOPES,
        "°",
    );
}
