use std::path::Path;

use egui::{
    Align2, Context, FontId, Id, Key, Modifiers, Rect, ScrollArea, Sense, Ui, UiBuilder, vec2,
};
use tracing::Level;

use crate::{
    bench::{Ask, Bench},
    glyph::Icon,
    look::{self, Marked},
    memory::{Memory, Vantage},
    popup,
};

pub const NAMED: &str = "Places of the eye";
pub const RENAMES: &str = "Rename";
pub const REMOVES: &str = "Remove";
pub const NONE_IS_KEPT: &str = "No place is kept in this scene";
pub const NEW_NAME: &str = "New name of the place";

#[derive(Default)]
pub struct Places {
    is_open: bool,
    at: usize,
    renaming: Option<Renaming>,
    scrolls: bool,
}

struct Renaming {
    of: String,
    typed: String,
}

enum Deed {
    Goes(String),
    Renames(String),
    Removes(String),
    Becomes(String, String),
}

fn key_said(vantage: &Vantage) -> String {
    vantage
        .key
        .map_or_else(String::new, |key| format!("Alt+{key}"))
}

impl Places {
    pub const fn is_open(&self) -> bool {
        self.is_open
    }

    pub fn opens(&mut self) {
        *self = Self {
            is_open: true,
            scrolls: true,
            ..Self::default()
        };
    }

    pub fn closes(&mut self) {
        *self = Self::default();
    }

    fn hears_the_keys(&mut self, ui: &Ui, vantages: &[Vantage]) -> Option<Deed> {
        if self.renaming.is_some() {
            if ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape)) {
                self.renaming = None;
            }

            return None;
        }

        let pressed = |key| ui.input_mut(|input| input.count_and_consume_key(Modifiers::NONE, key));
        let steps = pressed(Key::ArrowDown) as isize - pressed(Key::ArrowUp) as isize;
        let last = vantages.len().saturating_sub(1) as isize;

        self.at = (self.at as isize + steps).clamp(0, last) as usize;
        self.scrolls |= steps != 0;

        let name = vantages.get(self.at)?.name.clone();

        if pressed(Key::Enter) > 0 {
            Some(Deed::Goes(name))
        } else if pressed(Key::F2) > 0 {
            Some(Deed::Renames(name))
        } else if pressed(Key::Delete) > 0 {
            Some(Deed::Removes(name))
        } else {
            None
        }
    }

    fn row(&mut self, ui: &mut Ui, at: usize, vantage: &Vantage) -> Option<Deed> {
        let (rect, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), look::ROW), Sense::click());
        let marked = if at == self.at {
            Marked::Foremost
        } else {
            Marked::Not
        };
        let side = rect.height();

        let slot = |from_the_end: f32| {
            Rect::from_min_size(
                egui::pos2(rect.right() - side * from_the_end, rect.top()),
                vec2(side, side),
            )
        };

        look::band(ui, &response, marked);

        if let Some(renaming) = self.renaming.as_mut().filter(|_| at == self.at) {
            let field = ui
                .scope_builder(
                    UiBuilder::new().max_rect(rect.shrink2(vec2(look::SPACE, 0.0))),
                    |ui| {
                        let field = ui.add(
                            look::field(&mut renaming.typed)
                                .id(Id::unique("renames a place"))
                                .desired_width(f32::INFINITY),
                        );

                        look::named_as(ui, &field, egui::Role::TextInput, NEW_NAME);
                        field
                    },
                )
                .inner;

            if field.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter)) {
                return Some(Deed::Becomes(renaming.of.clone(), renaming.typed.clone()));
            }

            if field.lost_focus() {
                self.renaming = None;
            } else {
                field.request_focus();
            }

            return None;
        }

        let key = key_said(vantage);
        let told = if key.is_empty() {
            vantage.name.clone()
        } else {
            format!("{}, {key}", vantage.name)
        };

        look::named(ui, &response, &told);

        let within = rect.shrink2(vec2(look::SPACE, 0.0));
        let shown = ui.painter().text(
            egui::pos2(slot(2.0).left() - look::SPACE, rect.center().y),
            Align2::RIGHT_CENTER,
            key,
            FontId::proportional(look::SMALL_TYPE),
            look::QUIET,
        );

        look::name(
            ui,
            within.with_max_x(shown.left() - look::SPACE),
            &vantage.name,
            look::TEXT,
        );

        let mut deed = None;

        ui.push_id(&vantage.name, |ui| {
            for (from_the_end, icon, said, does) in [
                (
                    2.0,
                    Icon::Edit,
                    RENAMES,
                    Deed::Renames(vantage.name.clone()),
                ),
                (
                    1.0,
                    Icon::Delete,
                    REMOVES,
                    Deed::Removes(vantage.name.clone()),
                ),
            ] {
                let named = format!("{said} {}", vantage.name);
                let button = look::icon_within_a_stop(ui, slot(from_the_end), (icon, &named), true);

                if button.on_hover_text(&named).clicked() {
                    deed = Some(does);
                }
            }
        });

        deed.or_else(|| response.clicked().then(|| Deed::Goes(vantage.name.clone())))
    }

    fn rows(&mut self, ui: &mut Ui, high: f32, vantages: &[Vantage]) -> Option<Deed> {
        if vantages.is_empty() {
            look::quiet(ui, NONE_IS_KEPT);

            return None;
        }

        let mut scroll = ScrollArea::vertical()
            .id_salt("places")
            .max_height(high)
            .auto_shrink([false, true]);
        let mut deed = None;

        ui.spacing_mut().item_spacing.y = 0.0;

        if std::mem::take(&mut self.scrolls) {
            let offset = self.at as f32 * look::ROW - (high - look::ROW) * 0.5;

            scroll = scroll.vertical_scroll_offset(offset.max(0.0));
        }

        scroll.show_rows(ui, look::ROW, vantages.len(), |ui, rows| {
            for at in rows {
                if let Some(done) = self.row(ui, at, &vantages[at]) {
                    self.at = at;
                    deed = Some(done);
                }
            }
        });

        deed
    }

    fn does(&mut self, deed: Deed, scene: &Path, bench: &mut Bench, memory: &mut Memory) {
        match deed {
            Deed::Goes(name) => {
                self.closes();
                bench.asks.push(Ask::GoToPlace(name));
            }

            Deed::Renames(name) => {
                self.renaming = Some(Renaming {
                    typed: name.clone(),
                    of: name,
                });
            }

            Deed::Removes(name) => {
                memory.removes_a_place(scene, &name);
                bench.tried(memory.keep());
            }

            Deed::Becomes(name, anew) => {
                self.renaming = None;

                match memory.renames_a_place(scene, &name, &anew) {
                    Ok(()) => {
                        bench.tried(memory.keep());
                    }

                    Err(unkept) => bench.messages.say(Level::WARN, unkept.to_string()),
                }
            }
        }
    }

    pub fn show(&mut self, context: &Context, bench: &mut Bench, memory: &mut Memory) {
        if !self.is_open {
            return;
        }

        let Some(scene) = bench
            .document
            .as_ref()
            .map(|document| document.path().to_owned())
        else {
            self.closes();

            return;
        };
        let vantages = memory.vantages(&scene).to_vec();

        let modal = popup::over_the_bar(context, NAMED, |ui, room| {
            let pressed = self.hears_the_keys(ui, &vantages);

            self.rows(ui, room.high, &vantages).or(pressed)
        });
        let closes = modal.should_close();

        if let Some(deed) = modal.inner {
            self.does(deed, &scene, bench, memory);
        } else if closes {
            self.closes();
        }
    }
}

#[cfg(test)]
mod tests;
