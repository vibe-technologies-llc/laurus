use std::time::Duration;

use egui::{Color32, Rect, Role, Sense, Slider, TextureId, Ui, UiBuilder, Vec2, pos2, vec2};
use glam::{DVec3, Vec3};
use laurus_platform::Size;
use laurus_runtime::{EffectAlone, EyeId, SeenAlone};

use crate::{
    aloud, face::pixels_of, glyph::Icon, look, noding::KnownEffect,
    panels::inspector::material::name_of,
};

pub const BEGINS_AGAIN: &str = "Play it from its beginning";
pub const PLAYS: &str = "Let it play";
pub const PAUSES: &str = "Hold it still";
pub const ITS_TIME: &str = "Where it stands in its time";
const NOTHING_PLAYS: &str = "Nothing plays yet";
const HOW_IT_IS_TURNED: &str =
    "Drag to turn it, scroll to go nearer, double-click to see all of it";

const EYE: EyeId = EyeId(u64::MAX - 64);
const WHOLE: Rect = Rect {
    min: pos2(0.0, 0.0),
    max: pos2(1.0, 1.0),
};
pub const BAR: f32 = 28.0;
const TIME_WIDE: f32 = 76.0;
const LEAST_WIDE_FOR_THE_TIME: f32 = 220.0;
const LEAST_SIDE_SEEN: f32 = 24.0;

const FIELD: f32 = 40.0;
const ROOM_AROUND: f64 = 1.15;
const RADIANS_A_POINT: f32 = 0.01;
const RADIANS_A_STEP: f32 = 0.12;
const STEEPEST: f32 = 1.45;
const NEARER_A_STEP: f64 = 0.85;
const NEARER_A_POINT: f64 = 0.0025;
const NEAREST: f64 = 0.05;
const FARTHEST: f64 = 2_000.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Orbit {
    pub about: DVec3,
    turned: f32,
    raised: f32,
    away: f64,
}

#[derive(Default)]
pub struct Playing {
    alone: EffectAlone,
    file: Option<String>,
    number: u64,
    orbit: Orbit,
    seen: Option<SeenAlone>,
}

impl Default for Orbit {
    fn default() -> Self {
        Self {
            about: DVec3::new(0.0, 0.5, 0.0),
            turned: 0.0,
            raised: 0.15,
            away: 3.0,
        }
    }
}

impl Orbit {
    pub fn around_all_of(alone: &EffectAlone) -> Self {
        let mut orbit = Self::default();

        if let Some(reaches) = alone.where_it_is_mostly_seen() {
            orbit.sees_all_of(reaches);
        }

        orbit
    }

    pub fn metres_seen_down(&self) -> f64 {
        self.away * metres_down_a_metre_away()
    }

    pub fn sees_metres_down(&mut self, metres: f64) {
        self.away = (metres / metres_down_a_metre_away()).clamp(NEAREST, FARTHEST);
    }

    fn toward(&self) -> Vec3 {
        let (up, level) = self.raised.sin_cos();
        let (aside, ahead) = self.turned.sin_cos();

        Vec3::new(-aside * level, -up, -ahead * level)
    }

    fn from(&self) -> DVec3 {
        self.about - self.toward().as_dvec3() * self.away
    }

    pub fn sees_in(&self, size: Size) -> SeenAlone {
        SeenAlone {
            eye: EYE,
            from: self.from(),
            toward: self.toward(),
            vertical_field: FIELD.to_radians(),
            size,
        }
    }

    fn turns(&mut self, by: Vec2) {
        self.turned -= by.x;
        self.raised = (self.raised + by.y).clamp(-STEEPEST, STEEPEST);
    }

    fn goes_nearer(&mut self, share: f64) {
        self.away = (self.away * share).clamp(NEAREST, FARTHEST);
    }

    fn sees_all_of(&mut self, [least, most]: [DVec3; 2]) {
        let half_across = ((most - least).length() * 0.5).max(NEAREST);
        let half_field = f64::from(FIELD).to_radians() * 0.5;

        self.about = (least + most) * 0.5;
        self.away = (half_across * ROOM_AROUND / half_field.sin()).clamp(NEAREST, FARTHEST);
    }
}

fn metres_down_a_metre_away() -> f64 {
    2.0 * (f64::from(FIELD).to_radians() * 0.5).tan()
}

fn written(seconds: f64) -> String {
    format!("{seconds:.1}")
}

impl Playing {
    pub fn what_is_seen(&self) -> Option<(&EffectAlone, SeenAlone)> {
        self.seen.map(|seen| (&self.alone, seen))
    }

    pub const fn is_out_of_sight(&mut self) {
        self.seen = None;
    }

    #[cfg(test)]
    pub const fn alone(&self) -> &EffectAlone {
        &self.alone
    }

    pub fn follows(&mut self, file: &str, known: &KnownEffect) {
        if self.file.as_deref() != Some(file) {
            *self = Self {
                file: Some(file.to_owned()),
                ..Self::default()
            };
        }

        if self.number == known.number {
            return;
        }

        self.number = known.number;

        let Ok(flows) = &known.flows else {
            return;
        };
        let was_nothing = self.alone.is_nothing();

        self.alone.is_of(flows.clone());

        if was_nothing {
            self.sees_all_of_it();
        }
    }

    fn sees_all_of_it(&mut self) {
        if let Some(reaches) = self.alone.where_it_is_mostly_seen() {
            self.orbit.sees_all_of(reaches);
        }
    }

    pub fn show(&mut self, ui: &mut Ui) {
        let whole = ui.max_rect();
        let bar = whole.with_min_y((whole.max.y - BAR).max(whole.min.y));

        let picture = whole.with_max_y(bar.min.y);

        ui.allocate_rect(whole, Sense::hover());
        self.picture(ui, picture);

        let mut bar = ui.new_child(
            UiBuilder::new()
                .max_rect(bar.shrink2(vec2(look::GAP, 0.0)))
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );

        self.bar(&mut bar);
    }

    fn picture(&mut self, ui: &mut Ui, rect: Rect) {
        let named = self.file.as_deref().map_or_else(String::new, |file| {
            format!("{}, as it plays", name_of(file))
        });
        let response = ui.interact(
            rect,
            ui.scope_id().with("the effect that plays"),
            Sense::CLICK | Sense::DRAG,
        );
        let stop = aloud::stop(ui, rect, "where the effect plays", &named);

        look::named_as(ui, &response, Role::Image, &named);
        ui.painter().rect_filled(rect, 0.0, look::UNDER_ALL);

        self.is_turned(ui, &response, &stop);
        self.alone
            .goes_on(ui.input(|input| Duration::from_secs_f32(input.stable_dt)));

        let pixels_a_point = ui.ctx().pixels_per_point();
        let any_size = Size {
            width: u32::MAX,
            height: u32::MAX,
        };
        let is_seen = rect.width().min(rect.height()) >= LEAST_SIDE_SEEN;

        if !is_seen || self.alone.is_nothing() {
            self.is_out_of_sight();
            look::name(
                ui,
                rect.shrink(look::PAD),
                if is_seen { NOTHING_PLAYS } else { "" },
                look::DIM,
            );
        } else {
            self.seen = Some(
                self.orbit
                    .sees_in(pixels_of(rect, pixels_a_point, any_size).size),
            );
            ui.painter()
                .image(TextureId::User(EYE.0), rect, WHOLE, Color32::WHITE);
        }

        aloud::ring(ui, &stop, rect);
        response.on_hover_text(HOW_IT_IS_TURNED);
    }

    fn is_turned(&mut self, ui: &Ui, response: &egui::Response, stop: &egui::Response) {
        if response.clicked() || response.drag_started() {
            aloud::is_pressed_into(stop);
        }

        if response.dragged() {
            self.orbit.turns(response.drag_delta() * RADIANS_A_POINT);
        }

        if response.contains_pointer() {
            let scrolled = ui.input_mut(|input| {
                let scrolled = input.smooth_scroll_delta.y;
                let pinched = input.zoom_delta();

                input.smooth_scroll_delta = Vec2::ZERO;

                f64::from(scrolled) * NEARER_A_POINT + f64::from(pinched).ln()
            });

            if scrolled != 0.0 {
                self.orbit.goes_nearer((-scrolled).exp());
            }
        }

        let pressed = aloud::pressed(ui, stop);
        let steps = pressed.goes.and(pressed.adds);

        if steps.are_any() {
            self.orbit
                .turns(vec2(steps.right as f32, steps.down as f32) * -RADIANS_A_STEP);
        }

        let nearer = pressed.zooms - pressed.pages;

        if nearer != 0 {
            self.orbit.goes_nearer(NEARER_A_STEP.powi(nearer));
        }

        if response.double_clicked() || pressed.ends_at.is_some() {
            self.sees_all_of_it();
        }

        if pressed.opens {
            self.alone.pauses(!self.alone.is_paused());
        }
    }

    fn bar(&mut self, ui: &mut Ui) {
        let is_paused = self.alone.is_paused();
        let told_for = self.alone.is_told_for();
        let ends = self.alone.ends();
        let (icon, said) = if is_paused {
            (Icon::Play, PLAYS)
        } else {
            (Icon::Pause, PAUSES)
        };

        ui.spacing_mut().item_spacing.x = look::TIGHT;

        ui.add_enabled_ui(!self.alone.is_nothing(), |ui| {
            if look::icon_button(ui, Icon::Refresh, BEGINS_AGAIN)
                .on_hover_text(BEGINS_AGAIN)
                .clicked()
            {
                self.alone.begins_again();
            }

            if look::icon_button(ui, icon, said)
                .on_hover_text(said)
                .clicked()
            {
                self.alone.pauses(!is_paused);
            }

            let says_the_time = ui.available_width() >= LEAST_WIDE_FOR_THE_TIME - 2.0 * BAR;
            let beside = if says_the_time { TIME_WIDE } else { 0.0 };
            let mut seconds = self.alone.seconds().min(told_for);

            ui.spacing_mut().slider_width = (ui.available_width() - beside - look::GAP).max(1.0);

            let slid = look::slider(
                ui,
                Slider::new(&mut seconds, 0.0..=told_for)
                    .show_value(false)
                    .step_by(0.0),
            );

            look::named_as(ui, &slid, Role::Slider, ITS_TIME);

            if slid.changed() || slid.is_pointer_button_down_on() {
                self.alone.stands_at(seconds);
            }

            if says_the_time {
                let (room, _) = ui
                    .allocate_exact_size(vec2(ui.available_width(), look::CONTROL), Sense::hover());
                let at = written(self.alone.seconds());

                let said = if ends {
                    format!("{at} of {} s", written(told_for))
                } else {
                    format!("{at} s")
                };

                look::figure(ui, room, &said, look::QUIET);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_plays_is_seen_from_far_enough_to_hold_all_it_reaches() {
        let mut orbit = Orbit::default();

        orbit.sees_all_of([DVec3::new(-2.0, 0.0, -2.0), DVec3::new(2.0, 6.0, 2.0)]);

        let toward = orbit.toward().as_dvec3();
        let half_field = f64::from(FIELD).to_radians() * 0.5;

        for x in [-2.0, 2.0] {
            for y in [0.0, 6.0] {
                for z in [-2.0, 2.0] {
                    let way = (DVec3::new(x, y, z) - orbit.from()).normalize();

                    assert!(way.dot(toward).acos() < half_field);
                }
            }
        }
    }

    #[test]
    fn it_is_turned_about_without_ever_going_over_its_top() {
        let mut orbit = Orbit::default();

        let away = orbit.away;

        orbit.turns(vec2(3.0, 40.0));

        assert_eq!(orbit.raised, STEEPEST);
        assert!((orbit.from().distance(orbit.about) - away).abs() < 1e-6);
    }
}
