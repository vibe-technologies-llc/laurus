use std::{iter, sync::Arc};

use egui::{
    Align, Align2, Button, Color32, Context, CornerRadius, CursorIcon, DragValue, FontData,
    FontDefinitions, FontFamily, FontId, FontTweak, Frame, Galley, IntoAtoms, Key, Layout, Margin,
    Modifiers, Painter, Rect, Response, RichText, Role, ScrollArea, Sense, Shadow, Slider, Stroke,
    StrokeKind, Style, TextBuffer, TextEdit, TextStyle, TextWrapMode, Theme, Ui, Vec2, Visuals,
    WidgetInfo, WidgetText,
    containers::menu::SubMenuButton,
    epaint::text::{LayoutJob, TextWrapping, VariationCoords},
    style::{HandleShape, Selection, WidgetVisuals},
    text::{CCursor, CCursorRange},
    text_edit::TextEditState,
    vec2,
};
use laurus_platform::frame;
use laurus_script::Sort;

use crate::glyph::Icon;

mod blank;
mod pieces;
mod sheet;

pub use blank::{Blank, blank, nothing};
pub use pieces::{
    Offered, card, eyebrow, fit_beside_each_other, icon_seen_when, icon_within_a_stop,
    number_between, offer, over_the_view, segments, switch, wide_beside_each_other,
};
pub use sheet::rounds_off;

const INTER: &[u8] = include_bytes!("../fonts/InterVariable.ttf");
const JETBRAINS_MONO: &[u8] = include_bytes!("../fonts/JetBrainsMono-Regular.ttf");
const WEIGHT: &str = "wght";
const MEDIUM: &str = "medium";
const STRONG: &str = "strong";
const WEIGHTS: [(&str, f32); 3] = [("regular", 400.0), (MEDIUM, 500.0), (STRONG, 600.0)];

const fn rgb(red: u8, green: u8, blue: u8) -> Color32 {
    Color32::from_rgb(red, green, blue)
}

const fn as_the_frame_has([red, green, blue]: [u8; 3]) -> Color32 {
    rgb(red, green, blue)
}

pub const UNDER_ALL: Color32 = as_the_frame_has(frame::GROUND);
pub const WINDOW: Color32 = as_the_frame_has(frame::GROUND_BEHIND_OTHERS);
pub const INPUT: Color32 = rgb(13, 13, 13);
pub const PANEL: Color32 = rgb(23, 23, 23);
pub const PRESSED: Color32 = as_the_frame_has(frame::PRESSED);
pub const RAISED: Color32 = as_the_frame_has(frame::RAISED);
pub const HOVERED: Color32 = rgb(44, 44, 44);
pub const CHOSEN: Color32 = rgb(54, 54, 54);
pub const LINE: Color32 = as_the_frame_has(frame::LINE);
pub const BORDER: Color32 = rgb(66, 66, 66);
pub const TEXT: Color32 = as_the_frame_has(frame::TEXT);
pub const QUIET: Color32 = as_the_frame_has(frame::QUIET);
pub const DIM: Color32 = as_the_frame_has(frame::DIM);
pub const BRIGHT: Color32 = Color32::WHITE;
pub const ACCENT: Color32 = rgb(186, 157, 255);
pub const HIGHLIGHT: Color32 = rgb(220, 189, 255);
pub const DOWN: Color32 = rgb(157, 122, 231);
pub const SUCCESS: Color32 = rgb(124, 213, 145);
pub const WARNING: Color32 = rgb(246, 166, 93);
pub const WRONG: Color32 = as_the_frame_has(frame::WRONG);
pub const AXES: [Color32; 3] = [rgb(253, 114, 115), rgb(119, 209, 99), rgb(99, 177, 249)];
pub const KEYWORD: Color32 = rgb(228, 164, 226);
pub const VERB: Color32 = rgb(113, 203, 239);
pub const HOOK: Color32 = rgb(130, 219, 201);
pub const HANDLE: Color32 = rgb(242, 172, 202);
pub const PART: Color32 = rgb(120, 214, 222);
pub const QUOTED: Color32 = rgb(199, 212, 127);
pub const NUMBER: Color32 = rgb(233, 198, 125);

pub const TIGHT: f32 = 2.0;
pub const SMALL: f32 = 4.0;
pub const GAP: f32 = 6.0;
pub const PAD: f32 = 8.0;
pub const SPACE: f32 = 12.0;
pub const INDENT: f32 = 16.0;
pub const CONTROL: f32 = 24.0;
pub const ROW: f32 = 24.0;
pub const SECTION: f32 = 32.0;
pub const TAB: f32 = 36.0;
pub const BAR: f32 = frame::HIGH;
pub const WINDOW_CONTROL: f32 = frame::A_CONTROL_IS_WIDE;
pub const STATUS: f32 = 28.0;
pub const MENU: f32 = 340.0;
const TALLEST_THAT_OPENS_OVER: f32 = 640.0;
pub const DIALOG: f32 = 440.0;
pub const WIDE_DIALOG: f32 = 760.0;
pub const ICON: f32 = 16.0;
pub const BOX: f32 = 16.0;
pub const SMALL_TYPE: f32 = 11.0;
pub const BODY: f32 = frame::LETTERS_ARE_HIGH;
const LINES_SHOWN: usize = 6;
pub const CODE: f32 = 12.0;
pub const HEADING: f32 = 15.0;
pub const TITLE: f32 = 20.0;
pub const DISPLAY: f32 = 28.0;
pub const RULE: f32 = 2.0;
pub const GUTTER: f32 = 4.0;
const MOVES_FOR: f32 = 0.1;
pub const SHEET: f32 = 8.0;
pub const ROUND: CornerRadius = CornerRadius::same(5);
pub const NESTED: CornerRadius = CornerRadius::same(4);
pub const FLOATS: CornerRadius = CornerRadius::same(8);
pub const GLASS: Color32 = Color32::from_rgba_premultiplied(21, 21, 21, 236);

const UNDER_A_FLOAT: Shadow = Shadow {
    offset: [0, 8],
    blur: 24,
    spread: 0,
    color: Color32::from_black_alpha(140),
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Marked {
    Not,
    Chosen,
    Foremost,
}

pub const fn of_code(sort: Sort) -> Color32 {
    match sort {
        Sort::Keyword => KEYWORD,
        Sort::Name => TEXT,
        Sort::Verb => VERB,
        Sort::Hook => HOOK,
        Sort::Handle => HANDLE,
        Sort::Part => PART,
        Sort::Text => QUOTED,
        Sort::Number => NUMBER,
        Sort::Operator | Sort::Punctuation => QUIET,
        Sort::Remark => DIM,
    }
}

pub fn code(size: f32) -> FontId {
    FontId::monospace(size)
}

pub fn hair(context: &Context) -> f32 {
    let pixels = context.pixels_per_point();

    pixels.floor().max(1.0) / pixels
}

pub fn hairline(context: &Context, colour: Color32) -> Stroke {
    Stroke::new(hair(context), colour)
}

pub fn medium() -> FontFamily {
    FontFamily::Name(MEDIUM.into())
}

pub fn strong() -> FontFamily {
    FontFamily::Name(STRONG.into())
}

pub fn title(text: impl Into<String>) -> RichText {
    RichText::new(text).family(strong()).color(TEXT)
}

fn widget(fill: Color32, line: Stroke, text: Color32) -> WidgetVisuals {
    WidgetVisuals {
        bg_fill: fill,
        weak_bg_fill: fill,
        bg_stroke: line,
        corner_radius: ROUND,
        fg_stroke: Stroke::new(1.0, text),
        expansion: 0.0,
    }
}

fn visuals(hair: f32) -> Visuals {
    let line = |colour| Stroke::new(hair, colour);
    let mut visuals = Visuals::dark();

    visuals.panel_fill = PANEL;
    visuals.window_fill = PRESSED;
    visuals.window_stroke = line(BORDER);
    visuals.window_corner_radius = FLOATS;
    visuals.window_shadow = UNDER_A_FLOAT;
    visuals.popup_shadow = UNDER_A_FLOAT;
    visuals.menu_corner_radius = FLOATS;
    visuals.extreme_bg_color = INPUT;
    visuals.faint_bg_color = RAISED;
    visuals.hyperlink_color = TEXT;
    visuals.warn_fg_color = WARNING;
    visuals.error_fg_color = WRONG;
    visuals.weak_text_color = Some(DIM);
    visuals.disabled_alpha = 0.5;
    visuals.slider_trailing_fill = true;
    visuals.handle_shape = HandleShape::Circle;
    visuals.indent_has_left_vline = false;
    visuals.collapsing_header_frame = false;
    visuals.text_cursor.stroke = line(ACCENT);
    visuals.selection = Selection {
        bg_fill: ACCENT.gamma_multiply(0.32),
        stroke: line(ACCENT),
    };

    visuals.widgets.noninteractive = widget(PANEL, line(LINE), TEXT);
    visuals.widgets.inactive = widget(RAISED, Stroke::NONE, TEXT);
    visuals.widgets.hovered = widget(HOVERED, Stroke::NONE, BRIGHT);
    visuals.widgets.active = widget(PRESSED, line(ACCENT), BRIGHT);
    visuals.widgets.open = widget(HOVERED, Stroke::NONE, BRIGHT);

    visuals
}

fn style(style: &mut Style, hair: f32) {
    style.text_styles = [
        (TextStyle::Small, FontId::proportional(SMALL_TYPE)),
        (TextStyle::Body, FontId::proportional(BODY)),
        (TextStyle::Button, FontId::new(BODY, medium())),
        (TextStyle::Heading, FontId::new(HEADING, strong())),
        (TextStyle::Monospace, FontId::monospace(CODE)),
    ]
    .into();
    style.drag_value_text_style = TextStyle::Body;

    style.visuals = visuals(hair);
    style.spacing.item_spacing = vec2(GAP, SMALL);
    style.spacing.button_padding = vec2(PAD, TIGHT);
    style.spacing.interact_size = vec2(CONTROL, CONTROL);
    style.spacing.indent = INDENT;
    style.spacing.icon_spacing = GAP;
    style.spacing.icon_width = BOX;
    style.spacing.icon_width_inner = PAD;
    style.spacing.menu_margin = Margin::same(GAP as i8);
    style.spacing.window_margin = Margin::same(16);
    style.spacing.combo_width = CONTROL;
    style.spacing.combo_height = MENU;
    style.spacing.default_area_size.y = TALLEST_THAT_OPENS_OVER;
    style.spacing.slider_rail_height = SMALL;
    style.spacing.scroll.floating_allocated_width = PAD;
    style.spacing.scroll.floating_width = SMALL;
    style.spacing.scroll.bar_width = GAP;
    style.spacing.scroll.dormant_handle_opacity = 0.32;
    style.spacing.scroll.fade.strength = 0.0;
    style.interaction.selectable_labels = false;
    style.animation_time = MOVES_FOR;
}

fn fonts() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    let behind = |fonts: &FontDefinitions, family: &FontFamily| {
        fonts.families.get(family).cloned().unwrap_or_default()
    };

    let behind_words = behind(&fonts, &FontFamily::Proportional);
    let behind_code = behind(&fonts, &FontFamily::Monospace);

    for (name, weight) in WEIGHTS {
        let weighed = FontTweak {
            coords: VariationCoords::new([(WEIGHT, weight)]),
            ..FontTweak::default()
        };
        let family = if weight == WEIGHTS[0].1 {
            FontFamily::Proportional
        } else {
            FontFamily::Name(name.into())
        };

        fonts.font_data.insert(
            name.to_owned(),
            Arc::new(FontData::from_static(INTER).tweak(weighed)),
        );
        fonts.families.insert(
            family,
            std::iter::once(name.to_owned())
                .chain(behind_words.iter().cloned())
                .collect(),
        );
    }

    fonts.font_data.insert(
        "code".to_owned(),
        Arc::new(FontData::from_static(JETBRAINS_MONO)),
    );
    fonts.families.insert(
        FontFamily::Monospace,
        std::iter::once("code".to_owned())
            .chain(behind_code)
            .collect(),
    );

    fonts
}

pub fn dressed(context: &Context) {
    context.set_fonts(fonts());
    context.set_theme(Theme::Dark);
    context.all_styles_mut(|all| style(all, 1.0));
}

pub fn fitted(context: &Context, pixels_a_point: f32) {
    let hair = pixels_a_point.floor().max(1.0) / pixels_a_point;
    let fits = context.global_style().visuals.window_stroke.width == hair;

    if !fits {
        context.all_styles_mut(|all| all.visuals = visuals(hair));
    }
}

pub fn moves(context: &Context, does_move: bool) {
    let takes = if does_move { MOVES_FOR } else { 0.0 };

    if context.global_style().animation_time != takes {
        context.all_styles_mut(|all| all.animation_time = takes);
    }
}

pub fn primary(ui: &mut Ui, enabled: bool, button: Button<'_>) -> Response {
    ui.scope(|ui| {
        let widgets = &mut ui.visuals_mut().widgets;

        widgets.inactive = if enabled {
            widget(ACCENT, Stroke::NONE, UNDER_ALL)
        } else {
            widget(RAISED, Stroke::NONE, DIM)
        };
        widgets.hovered = widget(HIGHLIGHT, Stroke::NONE, UNDER_ALL);
        widgets.active = widget(DOWN, Stroke::NONE, UNDER_ALL);

        ui.visuals_mut().disabled_alpha = 1.0;
        ui.add_enabled(enabled, button)
    })
    .inner
}

pub fn flatten(ui: &mut Ui) {
    let widgets = &mut ui.visuals_mut().widgets;

    widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
    widgets.hovered.weak_bg_fill = HOVERED;
}

pub fn lift(ui: &mut Ui) {
    let inactive = &mut ui.visuals_mut().widgets.inactive;

    inactive.weak_bg_fill = CHOSEN;
    inactive.fg_stroke.color = BRIGHT;
}

pub fn flat<Shown>(ui: &mut Ui, shows: impl FnOnce(&mut Ui) -> Shown) -> Shown {
    ui.scope(|ui| {
        flatten(ui);
        shows(ui)
    })
    .inner
}

pub fn among_choices(ui: &mut Ui) {
    ui.visuals_mut().selection = Selection {
        bg_fill: CHOSEN,
        stroke: Stroke::new(1.0, BRIGHT),
    };
}

pub fn toggle<'a>(ui: &mut Ui, is_on: bool, atoms: impl IntoAtoms<'a>) -> Response {
    ui.scope(|ui| {
        among_choices(ui);
        ui.add(Button::selectable(is_on, atoms))
    })
    .inner
}

pub fn choice<'a, Value: PartialEq>(
    ui: &mut Ui,
    current: &mut Value,
    this: Value,
    atoms: impl IntoAtoms<'a>,
) -> Response {
    let mut response = toggle(ui, *current == this, atoms);

    if response.clicked() && *current != this {
        *current = this;
        response.mark_changed();
    }

    response
}

pub fn slider(ui: &mut Ui, slider: Slider<'_>) -> Response {
    ui.scope(|ui| {
        ui.spacing_mut().interact_size.y = BOX;

        let visuals = ui.visuals_mut();

        visuals.selection.bg_fill = QUIET;
        visuals.widgets.inactive.bg_fill = BORDER;
        visuals.widgets.hovered.bg_fill = TEXT;
        visuals.widgets.active.bg_fill = BRIGHT;

        without_its_unit_for_a_name(ui.add(slider))
    })
    .inner
}

fn without_its_unit_for_a_name(response: Response) -> Response {
    response
        .ctx
        .accesskit_node_builder(response.id, |node| node.clear_label());

    response
}

pub fn number(ui: &mut Ui, width: f32, field: DragValue<'_>) -> Response {
    ui.scope(|ui| {
        let widgets = &mut ui.visuals_mut().widgets;

        widgets.inactive.weak_bg_fill = INPUT;
        widgets.hovered.weak_bg_fill = RAISED;
        widgets.active.weak_bg_fill = INPUT;
        number_as_it_is(ui, width, field)
    })
    .inner
}

fn number_as_it_is(ui: &mut Ui, width: f32, field: DragValue<'_>) -> Response {
    let leading = Layout::left_to_right(Align::Center).with_main_align(Align::Min);

    ui.allocate_ui_with_layout(vec2(width, CONTROL), leading, |ui| {
        ui.spacing_mut().button_padding.x = SMALL;

        without_its_unit_for_a_name(ui.add(field.min_size(vec2(width, CONTROL)).clip_text(true)))
    })
    .inner
}

pub fn turn(ui: &Ui, at: egui::Pos2, colour: Color32, is_open: bool) {
    let icon = if is_open { Icon::Open } else { Icon::Closed };

    icon.paint(ui.painter(), at, colour);
}

pub fn chevron(ui: &Ui, rect: Rect, visuals: &WidgetVisuals, _is_open: bool) {
    Icon::Open.paint(ui.painter(), rect.center(), visuals.fg_stroke.color);
}

#[cfg(test)]
#[derive(Clone, Default)]
pub struct Named(pub Vec<(String, Rect)>);

pub fn named(ui: &Ui, response: &Response, name: &str) {
    named_as(ui, response, Role::Button, name);
}

pub fn named_as(ui: &Ui, response: &Response, role: Role, name: &str) {
    response.widget_info(|| WidgetInfo::labeled(role, ui.is_enabled(), name));

    #[cfg(test)]
    keeps_the_name(ui, name, response.rect);
}

#[cfg(test)]
fn keeps_the_name(ui: &Ui, name: &str, rect: Rect) {
    ui.data_mut(|data| {
        data.get_temp_mut_or_default::<Named>(egui::Id::NULL)
            .0
            .push((name.to_owned(), rect));
    });
}

fn held(ui: &Ui, response: &Response, is_on: bool) -> (Color32, Color32) {
    if !ui.is_enabled() {
        (Color32::TRANSPARENT, DIM.gamma_multiply(0.5))
    } else if response.is_pointer_button_down_on() {
        (PRESSED, BRIGHT)
    } else if is_on {
        (CHOSEN, BRIGHT)
    } else if response.hovered() {
        (HOVERED, BRIGHT)
    } else {
        (Color32::TRANSPARENT, QUIET)
    }
}

fn icon_in(ui: &mut Ui, icon: Icon, name: &str, is_on: bool) -> Response {
    painted_in(ui, name, is_on, |painter, rect, colour| {
        icon.paint(painter, rect.center(), colour);
    })
}

pub fn painted_in(
    ui: &mut Ui,
    name: &str,
    is_on: bool,
    paints: impl FnOnce(&Painter, Rect, Color32),
) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(CONTROL, CONTROL), Sense::click());
    let (fill, colour) = held(ui, &response, is_on);

    ui.painter().rect_filled(rect, ROUND, fill);
    paints(ui.painter(), rect, colour);
    ring(ui, &response, rect);
    named(ui, &response, name);

    response
}

pub fn icon_button(ui: &mut Ui, icon: Icon, name: &str) -> Response {
    icon_in(ui, icon, name, false)
}

pub fn icon_toggle(ui: &mut Ui, icon: Icon, name: &str, is_on: bool) -> Response {
    icon_in(ui, icon, name, is_on)
}

pub fn ring(ui: &Ui, response: &Response, around: Rect) {
    if response.has_focus() {
        ui.painter().rect_stroke(
            around,
            ROUND,
            hairline(ui.ctx(), ACCENT),
            StrokeKind::Inside,
        );
    }
}

fn boxed(ui: &mut Ui, current: &mut bool, name: &str, said: Option<Arc<Galley>>) -> Response {
    let wide = BOX + said.as_ref().map_or(0.0, |said| GAP + said.size().x);

    let (rect, mut response) = ui.allocate_exact_size(vec2(wide, CONTROL), Sense::click());

    if response.clicked() {
        *current = !*current;
        response.mark_changed();
    }

    let is_on = *current;

    response.widget_info(|| WidgetInfo::selected(Role::CheckBox, ui.is_enabled(), is_on, name));

    let boxed = Rect::from_center_size(rect.left_center() + vec2(BOX * 0.5, 0.0), vec2(BOX, BOX));
    let painter = ui.painter();
    let lifted = response.hovered() || response.is_pointer_button_down_on();

    if is_on {
        let fill = if lifted { BRIGHT } else { TEXT };

        painter.rect_filled(boxed, ROUND, fill);
        Icon::Check.paint(painter, boxed.center(), UNDER_ALL);
    } else {
        let edge = if lifted { TEXT } else { DIM };

        painter.rect(
            boxed,
            ROUND,
            INPUT,
            hairline(ui.ctx(), edge),
            StrokeKind::Inside,
        );
    }

    ring(ui, &response, boxed.expand(TIGHT));

    if let Some(said) = said {
        let start = Align2::LEFT_CENTER
            .align_size_within_rect(said.size(), rect.with_min_x(boxed.right() + GAP))
            .min;

        painter.galley(start, said, TEXT);
    }

    response
}

pub fn checkbox(ui: &mut Ui, current: &mut bool, text: &str) -> Response {
    let said = WidgetText::from(text).into_galley(
        ui,
        Some(TextWrapMode::Extend),
        f32::INFINITY,
        TextStyle::Body,
    );

    boxed(ui, current, text, Some(said))
}

pub fn tick(ui: &mut Ui, current: &mut bool, name: &str) -> Response {
    boxed(ui, current, name, None)
}

pub fn head<Shown>(ui: &mut Ui, shows: impl FnOnce(&mut Ui) -> Shown) -> Shown {
    Frame::new()
        .inner_margin(Margin::symmetric(PAD as i8, SMALL as i8))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.set_height(CONTROL);
                ui.spacing_mut().item_spacing.x = GAP;
                shows(ui)
            })
            .inner
        })
        .inner
}

pub fn icon_menu<Shown>(
    ui: &mut Ui,
    icon: Icon,
    name: &str,
    shows: impl FnOnce(&mut Ui) -> Shown,
) -> Response {
    ui.scope(|ui| {
        flatten(ui);
        ui.spacing_mut().button_padding = Vec2::splat(TIGHT);

        let response = ui.menu_button(icon.atom(), shows).response;

        named(ui, &response, name);
        response
    })
    .inner
}

pub fn submenu<Shown>(ui: &mut Ui, text: &str, shows: impl FnOnce(&mut Ui) -> Shown) {
    let button = Button::new(text).right_text(Icon::Closed.toned(DIM));

    SubMenuButton::from_button(button).ui(ui, shows);
}

pub fn icon_submenu<Shown>(
    ui: &mut Ui,
    icon: Icon,
    text: &str,
    shows: impl FnOnce(&mut Ui) -> Shown,
) {
    let button = Button::new((icon.atom(), text)).right_text(Icon::Closed.toned(DIM));

    SubMenuButton::from_button(button).ui(ui, shows);
}

pub fn long_menu<Shown>(ui: &mut Ui, shows: impl FnOnce(&mut Ui) -> Shown) -> Shown {
    let room = ui.ctx().content_rect().height() - BAR - TAB - STATUS;

    ScrollArea::vertical()
        .max_height(room.clamp(CONTROL, MENU))
        .show(ui, |ui| {
            ui.style_mut().wrap_mode = Some(TextWrapMode::Extend);
            ui.set_min_width(MENU * 0.5);
            shows(ui)
        })
        .inner
}

pub fn ends_short(
    font: FontId,
    colour: Color32,
) -> impl FnMut(&Ui, &dyn TextBuffer, f32) -> Arc<Galley> {
    move |ui, text, room| {
        let mut job = LayoutJob::simple_singleline(text.as_str().to_owned(), font.clone(), colour);

        job.wrap = TextWrapping::truncate_at_width(room);
        ui.fonts_mut(|fonts| fonts.layout_job(job))
    }
}

pub fn is_typed_in(ui: &Ui, field: egui::Id) -> bool {
    ui.memory(|memory| memory.has_focus(field))
}

pub fn field(text: &mut dyn TextBuffer) -> TextEdit<'_> {
    TextEdit::singleline(text).align(Align2::LEFT_CENTER)
}

pub fn begins_a_line(ui: &Ui, field: egui::Id, typed: &mut String) {
    let asks = is_typed_in(ui, field)
        && ui.input_mut(|input| input.consume_key(Modifiers::SHIFT, Key::Enter));

    if !asks {
        return;
    }

    let mut state = TextEditState::load(ui.ctx(), field).unwrap_or_default();

    let (from, to) = state.cursor.char_range().map_or_else(
        || (typed.chars().count(), typed.chars().count()),
        |range| {
            let [from, to] = [range.primary.index.0, range.secondary.index.0];

            (from.min(to), from.max(to))
        },
    );
    let before = typed.chars().take(from);
    let after = typed.chars().skip(to);

    *typed = before.chain(iter::once('\n')).chain(after).collect();
    state
        .cursor
        .set_char_range(Some(CCursorRange::one(CCursor::new(from + 1))));
    state.store(ui.ctx(), field);
}

pub fn lines(ui: &mut Ui, id: egui::Id, text: &mut String, width: f32) -> Response {
    let font = code(SMALL_TYPE);
    let shown = text.split('\n').count().min(LINES_SHOWN) as f32;
    let row = ui.fonts_mut(|fonts| fonts.row_height(&font));
    let within = Margin::symmetric(SMALL as i8, TIGHT as i8);

    let height = (shown * row).max(CONTROL - within.sum().y);

    let mut unwrapped = |ui: &Ui, text: &dyn TextBuffer, _: f32| {
        let job = LayoutJob::simple(text.as_str().to_owned(), font.clone(), TEXT, f32::INFINITY);

        ui.fonts_mut(|fonts| fonts.layout_job(job))
    };

    let framed = Frame::new()
        .fill(INPUT)
        .corner_radius(ROUND)
        .inner_margin(within)
        .show(ui, |ui| {
            ui.set_width(width - within.sum().x);

            ScrollArea::both()
                .id_salt(id)
                .max_height(height)
                .min_scrolled_height(height)
                .auto_shrink(false)
                .show(ui, |ui| {
                    ui.add(
                        TextEdit::multiline(text)
                            .id(id)
                            .frame(Frame::NONE)
                            .margin(Margin::ZERO)
                            .desired_rows(1)
                            .desired_width(f32::INFINITY)
                            .layouter(&mut unwrapped),
                    )
                })
                .inner
        });

    ring(ui, &framed.inner, framed.response.rect);
    framed.inner
}

pub fn search(ui: &mut Ui, sought: &mut String, width: f32) -> Response {
    named_search(ui, sought, "Search", width)
}

pub fn named_search(ui: &mut Ui, sought: &mut String, named: &str, width: f32) -> Response {
    let within = Margin::symmetric(SMALL as i8, TIGHT as i8);

    ui.add(
        field(sought)
            .prefix(Icon::Search.toned(DIM))
            .hint_text(named)
            .margin(within)
            .desired_width((width - within.sum().x).max(0.0)),
    )
}

pub fn band(ui: &Ui, response: &Response, marked: Marked) {
    let is_chosen = marked != Marked::Not;
    let fill = match (is_chosen, response.hovered()) {
        (true, true) => CHOSEN.lerp_to_gamma(BORDER, 0.5),
        (true, false) => CHOSEN,
        (false, true) => RAISED,
        (false, false) => Color32::TRANSPARENT,
    };
    let rect = response
        .rect
        .shrink2(vec2(SMALL, hair(ui.ctx()).min(TIGHT)));

    ui.painter().rect_filled(rect, ROUND, fill);
    ring(ui, response, rect);

    if marked == Marked::Foremost {
        foremost(ui, rect);
    }

    if response.has_focus() {
        ui.painter()
            .rect_stroke(rect, ROUND, hairline(ui.ctx(), ACCENT), StrokeKind::Inside);
    }
}

pub fn foremost(ui: &Ui, rect: Rect) {
    let bar = rect
        .with_max_x(rect.left() + RULE)
        .shrink2(vec2(0.0, (rect.height() * 0.22).round()));

    ui.painter().rect_filled(bar, RULE, ACCENT);
}

pub fn name(ui: &Ui, rect: Rect, text: &str, colour: Color32) -> bool {
    named_in(ui, rect, text, colour, FontFamily::Proportional)
}

pub fn named_in(ui: &Ui, rect: Rect, text: &str, colour: Color32, family: FontFamily) -> bool {
    said_in(ui, rect, text, colour, FontId::new(BODY, family))
}

pub fn said_in(ui: &Ui, rect: Rect, text: &str, colour: Color32, font: FontId) -> bool {
    let galley = WidgetText::from(RichText::new(text).font(font)).into_galley(
        ui,
        Some(TextWrapMode::Truncate),
        rect.width().max(0.0),
        TextStyle::Body,
    );
    let start = Align2::LEFT_CENTER
        .align_size_within_rect(galley.size(), rect)
        .min;
    let is_cut_short = galley.elided;

    ui.painter_at(rect).galley(start, galley, colour);
    is_cut_short
}

pub fn figure(ui: &Ui, within: Rect, said: &str, colour: Color32) {
    ui.painter_at(within).text(
        within.right_center(),
        Align2::RIGHT_CENTER,
        said,
        FontId::proportional(BODY),
        colour,
    );
}

pub fn share(ui: &Ui, track: Rect, share: f32) {
    if track.is_positive() {
        let filled = track.with_max_x(track.left() + track.width() * share.clamp(0.0, 1.0));
        let round = track.height() * 0.5;

        ui.painter().rect_filled(track, round, INPUT);
        ui.painter().rect_filled(filled, round, DIM);
    }
}

pub fn quiet(ui: &mut Ui, said: &str) {
    ui.horizontal(|ui| {
        ui.add_space(PAD);
        ui.add_sized(
            vec2(0.0, ROW),
            egui::Label::new(RichText::new(said).color(DIM)),
        );
    });
}

pub fn rule_under(ui: &Ui, bar: Rect) {
    let hair = hair(ui.ctx());

    ui.painter()
        .rect_filled(bar.with_min_y(bar.bottom() - hair), 0.0, UNDER_ALL);
}

pub fn rule_over(ui: &Ui, bar: Rect) {
    let hair = hair(ui.ctx());

    ui.painter()
        .rect_filled(bar.with_max_y(bar.top() + hair), 0.0, UNDER_ALL);
}

pub fn parted_at(ui: &Ui, beside: Rect) {
    ui.painter().vline(
        beside.min.x,
        beside.y_range(),
        hairline(ui.ctx(), UNDER_ALL),
    );
}

pub fn rule(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 0.0), Sense::hover());

    ui.painter()
        .hline(rect.x_range(), rect.top(), hairline(ui.ctx(), LINE));
}

pub fn grabs(response: Response) -> Response {
    response.on_hover_cursor(CursorIcon::Grab)
}

pub fn spoken(name: &str) -> String {
    let mut letters = name.replace(['_', '-'], " ").chars().collect::<Vec<_>>();

    if let Some(first) = letters.first_mut() {
        first.make_ascii_uppercase();
    }

    letters.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use std::ops::Range;

    use egui::Color32;
    use laurus_color::{Primaries, Transfer};

    use super::{
        ACCENT, AXES, BAR, BORDER, BRIGHT, CHOSEN, CONTROL, DIM, DOWN, HANDLE, HIGHLIGHT, HOOK,
        HOVERED, INPUT, KEYWORD, LINE, NUMBER, PANEL, PART, PRESSED, QUIET, QUOTED, RAISED, ROW,
        SECTION, STATUS, SUCCESS, TAB, TEXT, UNDER_ALL, VERB, WARNING, WINDOW, WRONG,
    };

    const SCALES: [f32; 4] = [1.0, 1.25, 1.5, 2.0];
    const MOST_CHROMA_OF_A_SURFACE: f64 = 0.002;
    const LEAST_CHROMA_OF_A_SIGNAL: f64 = 0.04;
    const VIOLETS: Range<f64> = 285.0..315.0;
    const LEAST_APART_FROM_THE_AXIS: f64 = 30.0;
    const LEAST_APART_FROM_A_SIGNAL: f64 = 20.0;

    struct Cast {
        lightness: f64,
        chroma: f64,
        hue: f64,
    }

    fn cast(colour: Color32) -> Cast {
        let [red, green, blue] = [colour.r(), colour.g(), colour.b()]
            .map(|c| Transfer::Srgb.decoded(f64::from(c) / 255.0));

        let cones = [
            0.4122214708 * red + 0.5363325363 * green + 0.0514459929 * blue,
            0.2119034982 * red + 0.6806995451 * green + 0.1073969566 * blue,
            0.0883024619 * red + 0.2817188376 * green + 0.6299787005 * blue,
        ]
        .map(f64::cbrt);

        let lightness = 0.2104542553 * cones[0] + 0.793617785 * cones[1] - 0.0040720468 * cones[2];
        let green_red = 1.9779984951 * cones[0] - 2.428592205 * cones[1] + 0.4505937099 * cones[2];
        let blue_yellow =
            0.0259040371 * cones[0] + 0.7827717662 * cones[1] - 0.808675766 * cones[2];

        Cast {
            lightness,
            chroma: green_red.hypot(blue_yellow),
            hue: blue_yellow.atan2(green_red).to_degrees().rem_euclid(360.0),
        }
    }

    fn hues_apart(one: Color32, other: Color32) -> f64 {
        let apart = (cast(one).hue - cast(other).hue).rem_euclid(360.0);

        apart.min(360.0 - apart)
    }

    fn luminance(colour: Color32) -> f64 {
        let weights = Primaries::BT709.luminance_weights().unwrap();

        [colour.r(), colour.g(), colour.b()]
            .into_iter()
            .zip(weights)
            .map(|(channel, weight)| weight * Transfer::Srgb.decoded(f64::from(channel) / 255.0))
            .sum()
    }

    fn legible(light: Color32, dark: Color32) -> bool {
        (luminance(light) + 0.05) / (luminance(dark) + 0.05) >= 4.5
    }

    #[test]
    fn text_has_enough_contrast_on_every_surface_it_is_drawn_on() {
        for surface in [
            UNDER_ALL, WINDOW, INPUT, PANEL, RAISED, HOVERED, PRESSED, CHOSEN,
        ] {
            for text in [
                TEXT, BRIGHT, QUIET, ACCENT, HIGHLIGHT, WARNING, WRONG, SUCCESS,
            ] {
                assert!(legible(text, surface), "{text:?} on {surface:?}");
            }
        }

        for surface in [WINDOW, INPUT, PANEL, RAISED] {
            assert!(legible(DIM, surface), "{surface:?}");
        }

        for button in [ACCENT, HIGHLIGHT, DOWN].into_iter().chain(AXES) {
            assert!(legible(button, UNDER_ALL));
        }

        for axis in AXES {
            assert!(legible(axis, INPUT), "{axis:?}");
        }

        assert!(!legible(PANEL, INPUT));
    }

    #[test]
    fn code_is_coloured_by_its_kind_and_every_colour_reads_where_code_is_shown() {
        let colours = [KEYWORD, VERB, HOOK, HANDLE, PART, QUOTED, NUMBER];
        let signals = [ACCENT, HIGHLIGHT, DOWN].into_iter().chain(AXES);

        for surface in [INPUT, WINDOW, PANEL, RAISED, CHOSEN] {
            for colour in colours {
                assert!(legible(colour, surface), "{colour:?} on {surface:?}");
            }
        }

        for colour in colours {
            assert!(cast(colour).chroma > LEAST_CHROMA_OF_A_SIGNAL, "{colour:?}");
        }

        for signal in signals {
            for colour in colours {
                assert!(
                    hues_apart(colour, signal) >= LEAST_APART_FROM_A_SIGNAL,
                    "{colour:?} beside {signal:?}"
                );
            }
        }

        for (at, colour) in colours.iter().enumerate() {
            for other in &colours[at + 1..] {
                assert!(
                    hues_apart(*colour, *other) >= LEAST_APART_FROM_A_SIGNAL,
                    "{colour:?} beside {other:?}"
                );
            }
        }
    }

    #[test]
    fn the_surfaces_and_their_words_are_neutral_greys_with_no_cast_and_stand_in_one_order() {
        let surfaces = [
            UNDER_ALL, INPUT, WINDOW, PANEL, PRESSED, RAISED, HOVERED, CHOSEN,
        ];

        for grey in surfaces.iter().chain([&LINE, &BORDER, &TEXT, &QUIET, &DIM]) {
            assert!(cast(*grey).chroma <= MOST_CHROMA_OF_A_SURFACE, "{grey:?}");
        }

        assert!(
            surfaces
                .windows(2)
                .all(|pair| cast(pair[0]).lightness < cast(pair[1]).lightness)
        );
    }

    #[test]
    fn the_accent_is_a_violet_apart_from_the_blue_of_the_z_axis() {
        for accent in [ACCENT, HIGHLIGHT, DOWN] {
            assert!(VIOLETS.contains(&cast(accent).hue), "{accent:?}");
            assert!(cast(accent).chroma > LEAST_CHROMA_OF_A_SIGNAL, "{accent:?}");
            assert!(cast(AXES[2]).hue + LEAST_APART_FROM_THE_AXIS < cast(accent).hue);
        }
    }

    #[test]
    fn every_height_is_a_whole_number_of_pixels_at_every_scale() {
        for scale in SCALES {
            for height in [CONTROL, ROW, SECTION, TAB, BAR, STATUS] {
                let pixels = height * scale;

                assert_eq!(pixels, pixels.round(), "{height} at {scale}");
            }
        }
    }
}
