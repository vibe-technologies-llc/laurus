use egui::{
    ComboBox, DragValue, FontId, Frame, Id as Salt, Key, KeyboardShortcut, Margin, Modifiers, Rect,
    Response, RichText, ScrollArea, Sense, Slider, SliderClamping, Stroke, TextBuffer, TextEdit,
    TextFormat, Ui, UiBuilder, text::LayoutJob, vec2,
};

use crate::{glyph::Icon, graphing::fault_in, look};

const LABEL_SHARE: f32 = 0.4;
const WIDEST_LABEL: f32 = 112.0;
const NUMBER_WIDE: f32 = 52.0;
const ROWS_OF_WORDS: usize = 2;
const SIDE_LEAST: f32 = 160.0;
const SIDE_MOST: f32 = 288.0;
const SIDE_SHARE: f32 = 0.4;
const FIRES: &str = "Fire";
pub const CONDITION: &str = "Condition";

fn parted(rect: Rect) -> [Rect; 2] {
    if rect.width() < rect.height() {
        let side_high = (rect.height() * SIDE_SHARE).max(SIDE_LEAST.min(rect.height() * 0.5));
        let drawn_in = rect.with_max_y(rect.max.y - side_high);

        return [drawn_in, rect.with_min_y(drawn_in.max.y)];
    }

    let side_wide = if rect.width() < SIDE_LEAST * 2.0 {
        rect.width() * 0.5
    } else {
        (rect.width() * SIDE_SHARE).clamp(SIDE_LEAST, SIDE_MOST)
    };
    let drawn_in = rect.with_max_x(rect.max.x - side_wide);

    [drawn_in, rect.with_min_x(drawn_in.max.x)]
}

pub fn drawn_and_its_side(ui: &mut Ui) -> [Ui; 2] {
    let rect = ui.available_rect_before_wrap();
    let [drawn_in, side_in] = parted(rect);

    ui.allocate_rect(rect, Sense::hover());
    look::rule_over(ui, side_in);
    ui.painter().vline(
        side_in.min.x,
        side_in.y_range(),
        look::hairline(ui.ctx(), look::UNDER_ALL),
    );

    [drawn_in, side_in].map(|within| ui.new_child(UiBuilder::new().max_rect(within)))
}

pub fn scrolled(ui: &mut Ui, salt: &str, shows: impl FnOnce(&mut Ui, f32)) {
    ScrollArea::vertical()
        .id_salt(salt)
        .auto_shrink(false)
        .show(ui, |ui| {
            Frame::new()
                .inner_margin(Margin::symmetric(look::PAD as i8, look::SMALL as i8))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = look::SMALL;

                    let wide = (ui.available_width() * LABEL_SHARE).min(WIDEST_LABEL);

                    shows(ui, wide);
                });
        });
}

pub fn title(ui: &mut Ui, said: &str) {
    ui.horizontal(|ui| {
        ui.add(egui::Label::new(look::title(said)).truncate());
    });
}

pub fn titled(ui: &mut Ui, headed: (Icon, &str), deletes: &str) -> bool {
    titled_with(ui, headed, deletes, |_| {})
}

pub fn titled_with(
    ui: &mut Ui,
    (icon, said): (Icon, &str),
    deletes: &str,
    more: impl FnOnce(&mut Ui),
) -> bool {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = look::TIGHT;

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let is_deleted = look::icon_button(ui, Icon::Delete, deletes)
                .on_hover_text(deletes)
                .clicked();

            more(ui);

            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = look::GAP;
                ui.add(
                    egui::Button::new(icon.toned(look::QUIET))
                        .frame(false)
                        .sense(Sense::hover()),
                );
                ui.add(egui::Label::new(look::title(said)).truncate());
            });

            is_deleted
        })
        .inner
    })
    .inner
}

pub fn row<Shown>(
    ui: &mut Ui,
    label: &str,
    wide: f32,
    shows: impl FnOnce(&mut Ui) -> Shown,
) -> Shown {
    row_called(ui, (label, label), wide, shows)
}

pub fn row_called<Shown>(
    ui: &mut Ui,
    (label, name): (&str, &str),
    wide: f32,
    shows: impl FnOnce(&mut Ui) -> Shown,
) -> Shown {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = look::GAP;

        let (rect, response) = ui.allocate_exact_size(vec2(wide, look::CONTROL), Sense::hover());

        if look::name(ui, rect, label, look::QUIET) {
            response.on_hover_text(label);
        }

        ui.name_inputs(name, shows)
    })
    .inner
}

pub fn told(ui: &mut Ui, label: &str, wide: f32, said: &str) {
    row(ui, label, wide, |ui| {
        ui.add(egui::Label::new(RichText::new(said).color(look::TEXT)).truncate());
    });
}

pub fn aside(ui: &mut Ui, said: &str) {
    ui.add(egui::Label::new(RichText::new(said).color(look::DIM)).truncate());
}

fn fault(ui: &mut Ui, said: &str) {
    ui.label(RichText::new(said).small().color(look::WRONG));
}

fn typed_in(
    ui: &mut Ui,
    salt: Salt,
    held: &str,
    is_wrong: impl Fn(&str) -> bool,
    edit: impl FnOnce(&mut Ui, &mut String) -> Response,
) -> (String, Option<String>) {
    let mut typed = ui
        .data(|data| data.get_temp::<String>(salt))
        .unwrap_or_else(|| held.to_owned());

    let response = edit(ui, &mut typed);
    let (is_given_up, is_given) = ui.input(|input| {
        (
            input.key_pressed(egui::Key::Escape),
            input.key_pressed(egui::Key::Enter),
        )
    });

    if response.lost_focus() && is_given && is_wrong(&typed) {
        response.request_focus();
        ui.data_mut(|data| data.insert_temp(salt, typed.clone()));

        return (typed, None);
    }

    if !response.has_focus() {
        ui.data_mut(|data| data.remove_temp::<String>(salt));

        let given = (response.lost_focus() && !is_given_up && typed != held && !is_wrong(&typed))
            .then(|| typed.clone());

        return (typed, given);
    }

    ui.data_mut(|data| data.insert_temp(salt, typed.clone()));

    (typed, None)
}

pub fn name_row(
    ui: &mut Ui,
    salt: Salt,
    wide: f32,
    held: &str,
    why_not: impl Fn(&str) -> Option<String>,
) -> Option<String> {
    name_row_called(ui, (salt, "Name"), wide, held, why_not)
}

pub fn name_row_called(
    ui: &mut Ui,
    (salt, name): (Salt, &str),
    wide: f32,
    held: &str,
    why_not: impl Fn(&str) -> Option<String>,
) -> Option<String> {
    let (typed, given) = typed_in(
        ui,
        salt,
        held,
        |typed| why_not(typed).is_some(),
        |ui, typed| {
            let colour = why_not(typed).map(|_| look::WRONG);

            row_called(ui, ("Name", name), wide, |ui| {
                ui.add(
                    look::field(typed)
                        .text_color_opt(colour)
                        .desired_width(f32::INFINITY),
                )
            })
        },
    );

    if let Some(why) = why_not(&typed) {
        fault(ui, &why);
    }

    given
}

pub fn words_called(
    ui: &mut Ui,
    (salt, name): (Salt, &str),
    held: &str,
    of_nothing: &str,
) -> Option<String> {
    const BEGINS_A_LINE: KeyboardShortcut = KeyboardShortcut::new(Modifiers::SHIFT, Key::Enter);

    let mut typed = ui
        .data(|data| data.get_temp::<String>(salt))
        .unwrap_or_else(|| held.to_owned());

    let framed = Frame::new()
        .fill(look::INPUT)
        .corner_radius(look::ROUND)
        .inner_margin(Margin::symmetric(look::SMALL as i8, look::TIGHT as i8))
        .show(ui, |ui| {
            ui.add(
                TextEdit::multiline(&mut typed)
                    .id(salt)
                    .frame(Frame::NONE)
                    .margin(Margin::ZERO)
                    .return_key(BEGINS_A_LINE)
                    .desired_rows(ROWS_OF_WORDS)
                    .desired_width(f32::INFINITY)
                    .hint_text(of_nothing),
            )
        });
    let response = framed.inner;

    look::ring(ui, &response, framed.response.rect);
    look::named_as(ui, &response, egui::Role::MultilineTextInput, name);

    let (is_given_up, is_given) = ui.input(|input| {
        (
            input.key_pressed(Key::Escape),
            input.key_pressed(Key::Enter) && !input.modifiers.shift,
        )
    });
    let is_done = response.lost_focus() || response.has_focus() && is_given;

    if response.has_focus() && !is_given {
        ui.data_mut(|data| data.insert_temp(salt, typed));

        return None;
    }

    ui.data_mut(|data| data.remove_temp::<String>(salt));

    if is_given {
        response.surrender_focus();
    }

    (is_done && !is_given_up && typed != held).then_some(typed)
}

fn condition_laid_out(ui: &Ui, text: &dyn TextBuffer, wrap: f32) -> std::sync::Arc<egui::Galley> {
    let text = text.as_str();
    let font = FontId::proportional(look::BODY);
    let plain = TextFormat::simple(font.clone(), look::TEXT);
    let wrong = TextFormat {
        color: look::WRONG,
        underline: Stroke::new(1.0, look::WRONG),
        ..TextFormat::simple(font, look::WRONG)
    };
    let mut job = LayoutJob::default();

    match fault_in(text).map(|fault| fault.at) {
        Some(at) if text.is_char_boundary(at.start) && text.is_char_boundary(at.end) => {
            job.append(&text[..at.start], 0.0, plain.clone());
            job.append(&text[at.clone()], 0.0, wrong);
            job.append(&text[at.end..], 0.0, plain);
        }

        _ => job.append(text, 0.0, plain),
    }

    job.wrap.max_width = wrap;
    ui.painter().layout_job(job)
}

pub fn condition_row(ui: &mut Ui, salt: Salt, wide: f32, held: &str) -> Option<String> {
    condition_row_called(ui, (salt, CONDITION), wide, held)
}

pub fn condition_row_called(
    ui: &mut Ui,
    (salt, name): (Salt, &str),
    wide: f32,
    held: &str,
) -> Option<String> {
    let (typed, given) = typed_in(
        ui,
        salt,
        held,
        |typed| fault_in(typed).is_some(),
        |ui, typed| {
            row(ui, CONDITION, wide, |ui| {
                let response = ui.add(
                    look::field(typed)
                        .hint_text("Always")
                        .layouter(&mut condition_laid_out)
                        .desired_width(f32::INFINITY),
                );

                look::named_as(ui, &response, egui::Role::TextInput, name);
                response
            })
        },
    );

    if let Some(found) = fault_in(&typed) {
        fault(ui, &found.why.to_string());
    }

    given
}

pub fn choose(
    ui: &mut Ui,
    salt: &str,
    held: &mut String,
    choices: &[&str],
    of_nothing: &str,
) -> Response {
    let choices: Vec<[&str; 2]> = choices.iter().map(|choice| [*choice; 2]).collect();

    choose_among(ui, salt, held, &choices, of_nothing)
}

pub fn choose_among(
    ui: &mut Ui,
    salt: &str,
    held: &mut String,
    choices: &[[&str; 2]],
    of_nothing: &str,
) -> Response {
    ui.spacing_mut().button_padding.x = look::SMALL;

    let said = |choice: &str| {
        let said = choices
            .iter()
            .find(|[of, _]| *of == choice)
            .map_or(choice, |[_, said]| said);

        if choice.is_empty() {
            RichText::new(of_nothing).color(look::DIM)
        } else {
            RichText::new(said)
        }
    };

    let mut response = ComboBox::from_id_salt(salt)
        .icon(look::chevron)
        .width(ui.available_width())
        .truncate()
        .selected_text(said(held))
        .show_ui(ui, |ui| {
            look::long_menu(ui, |ui| {
                let mut picked = None;

                for [choice, _] in choices {
                    if ui.selectable_label(held == choice, said(choice)).clicked() {
                        picked = Some((*choice).to_owned());
                    }
                }

                picked
            })
        });

    if let Some(Some(picked)) = response.inner.take() {
        *held = picked;
        response.response.mark_changed();
    }

    response.response
}

pub fn slid_or_typed(ui: &mut Ui, name: &str, number: &mut f32, [least, most]: [f32; 2]) -> bool {
    ui.spacing_mut().slider_width =
        (ui.available_width() - NUMBER_WIDE - look::GAP).max(look::CONTROL);

    let slid = look::slider(
        ui,
        Slider::new(number, least..=most)
            .show_value(false)
            .clamping(SliderClamping::Never),
    );

    look::named_as(ui, &slid, egui::Role::Slider, name);

    let typed = look::number(
        ui,
        NUMBER_WIDE,
        DragValue::new(number).speed(0.01).max_decimals(2),
    )
    .accessible_name(name);

    slid.changed() || typed.changed()
}

pub fn fires(ui: &mut Ui, name: &str) -> bool {
    let fired = ui.button(FIRES);

    look::named(ui, &fired, &format!("{FIRES} {name}"));
    fired.clicked()
}
