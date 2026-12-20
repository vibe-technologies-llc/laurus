use std::sync::Arc;

use egui::{
    Button, Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin,
    Response, RichText, Stroke, Style, TextEdit, TextStyle, Theme, Ui, Visuals,
    style::{Selection, WidgetVisuals},
    vec2,
};
use laurus_runtime::INTER;

use crate::glyph::Icon;

const JETBRAINS_MONO: &[u8] = include_bytes!("../fonts/JetBrainsMono-Regular.ttf");

pub const UNDER_ALL: Color32 = Color32::from_rgb(14, 16, 20);
pub const WINDOW: Color32 = Color32::from_rgb(22, 24, 29);
pub const PANEL: Color32 = Color32::from_rgb(29, 32, 38);
pub const RAISED: Color32 = Color32::from_rgb(40, 44, 52);
pub const HOVERED: Color32 = Color32::from_rgb(49, 55, 66);
pub const PRESSED: Color32 = Color32::from_rgb(26, 47, 68);
pub const INPUT: Color32 = Color32::from_rgb(19, 22, 27);
pub const BORDER: Color32 = Color32::from_rgb(63, 69, 81);
pub const LINE: Color32 = Color32::from_rgb(48, 53, 63);
pub const TEXT: Color32 = Color32::from_rgb(233, 237, 244);
pub const QUIET: Color32 = Color32::from_rgb(179, 189, 205);
pub const DIM: Color32 = Color32::from_rgb(145, 155, 172);
pub const BRIGHT: Color32 = Color32::WHITE;
pub const ACCENT: Color32 = Color32::from_rgb(101, 190, 255);
pub const HIGHLIGHT: Color32 = Color32::from_rgb(144, 209, 255);
pub const DOWN: Color32 = Color32::from_rgb(66, 161, 239);
pub const CHOSEN: Color32 = Color32::from_rgb(25, 59, 91);
pub const FOCUS: Color32 = Color32::from_rgb(86, 175, 255);
pub const SUCCESS: Color32 = Color32::from_rgb(101, 216, 166);
pub const WARNING: Color32 = Color32::from_rgb(255, 194, 104);
pub const WRONG: Color32 = Color32::from_rgb(255, 139, 137);
pub const AXES: [Color32; 3] = [
    Color32::from_rgb(255, 102, 110),
    Color32::from_rgb(116, 218, 112),
    Color32::from_rgb(119, 139, 255),
];

pub const TIGHT: f32 = 2.0;
pub const SMALL: f32 = 4.0;
pub const GAP: f32 = 6.0;
pub const PAD: f32 = 8.0;
pub const INSET: i8 = 10;
pub const SPACE: f32 = 12.0;
pub const INDENT: f32 = 16.0;
pub const CONTROL: f32 = 25.0;
pub const ROW: f32 = 26.0;
pub const SECTION: f32 = 30.0;
pub const TAB: f32 = 34.0;
pub const SPLIT: f32 = 4.0;
pub const BAR: f32 = 44.0;
pub const STATUS: f32 = 26.0;
pub const PICKER: f32 = 232.0;
pub const MENU: f32 = 360.0;
pub const DIALOG: f32 = 424.0;
pub const WIDE_DIALOG: f32 = 680.0;
pub const ICON: f32 = 16.0;
pub const SMALL_TYPE: f32 = 12.0;
pub const BODY: f32 = 14.0;
pub const HEADING: f32 = 17.0;
pub const THIN: f32 = 1.0;
pub const RULE: f32 = 2.0;
pub const HANDLE: f32 = 2.5;
pub const PEN: f32 = 1.4;
pub const ROUND: CornerRadius = CornerRadius::same(4);
const CORNER: CornerRadius = CornerRadius::same(7);

pub fn stroke(colour: Color32) -> Stroke {
    Stroke::new(THIN, colour)
}

fn widget(fill: Color32, line: Color32, text: Color32) -> WidgetVisuals {
    WidgetVisuals {
        bg_fill: fill,
        weak_bg_fill: fill,
        bg_stroke: stroke(line),
        corner_radius: ROUND,
        fg_stroke: Stroke::new(PEN, text),
        expansion: 0.0,
    }
}

fn visuals() -> Visuals {
    let mut visuals = Visuals::dark();

    visuals.panel_fill = PANEL;
    visuals.window_fill = PANEL;
    visuals.window_stroke = stroke(BORDER);
    visuals.window_corner_radius = CORNER;
    visuals.menu_corner_radius = CORNER;
    visuals.extreme_bg_color = INPUT;
    visuals.faint_bg_color = RAISED;
    visuals.hyperlink_color = ACCENT;
    visuals.warn_fg_color = WARNING;
    visuals.error_fg_color = WRONG;
    visuals.weak_text_color = Some(DIM);
    visuals.disabled_alpha = 0.6;
    visuals.slider_trailing_fill = true;
    visuals.text_cursor.stroke = Stroke::new(RULE, ACCENT);
    visuals.selection = Selection {
        bg_fill: CHOSEN,
        stroke: stroke(FOCUS),
    };

    visuals.widgets.noninteractive = widget(PANEL, LINE, TEXT);
    visuals.widgets.inactive = widget(RAISED, BORDER, TEXT);
    visuals.widgets.hovered = widget(HOVERED, DIM, BRIGHT);
    visuals.widgets.active = widget(PRESSED, FOCUS, BRIGHT);
    visuals.widgets.open = widget(CHOSEN, FOCUS, HIGHLIGHT);

    visuals
}

fn style(style: &mut Style) {
    style.text_styles = [
        (TextStyle::Small, FontId::proportional(SMALL_TYPE)),
        (TextStyle::Body, FontId::proportional(BODY)),
        (TextStyle::Button, FontId::proportional(BODY)),
        (TextStyle::Heading, FontId::proportional(HEADING)),
        (TextStyle::Monospace, FontId::monospace(SMALL_TYPE)),
    ]
    .into();

    style.visuals = visuals();
    style.spacing.item_spacing = vec2(GAP, SMALL);
    style.spacing.button_padding = vec2(PAD, SMALL);
    style.spacing.interact_size = vec2(CONTROL, CONTROL);
    style.spacing.indent = INDENT;
    style.spacing.icon_spacing = GAP;
    style.spacing.icon_width = ICON;
    style.spacing.icon_width_inner = PAD;
    style.spacing.menu_margin = Margin::same(6);
    style.spacing.window_margin = Margin::same(18);
    style.spacing.combo_width = CONTROL;
    style.spacing.scroll.floating_allocated_width = PAD;
    style.spacing.scroll.floating_width = SMALL;
    style.spacing.scroll.bar_width = GAP;
    style.spacing.scroll.dormant_handle_opacity = 0.32;
    style.spacing.scroll.fade.strength = 0.0;
    style.interaction.selectable_labels = false;
    style.animation_time = 0.1;
}

fn fonts() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();

    for (family, name, font) in [
        (FontFamily::Proportional, "Inter", INTER),
        (FontFamily::Monospace, "JetBrains Mono", JETBRAINS_MONO),
    ] {
        fonts
            .font_data
            .insert(name.to_owned(), Arc::new(FontData::from_static(font)));
        fonts
            .families
            .entry(family)
            .or_default()
            .insert(0, name.to_owned());
    }

    fonts
}

pub fn dressed(context: &Context) {
    context.set_fonts(fonts());
    context.set_theme(Theme::Dark);
    context.all_styles_mut(style);
}

pub fn primary(ui: &mut Ui, enabled: bool, button: Button<'_>) -> Response {
    ui.scope(|ui| {
        let widgets = &mut ui.visuals_mut().widgets;

        widgets.inactive = if enabled {
            widget(ACCENT, ACCENT, UNDER_ALL)
        } else {
            widget(RAISED, BORDER, DIM)
        };
        widgets.hovered = widget(HIGHLIGHT, HIGHLIGHT, UNDER_ALL);
        widgets.active = widget(DOWN, HIGHLIGHT, UNDER_ALL);

        ui.visuals_mut().disabled_alpha = 1.0;
        ui.add_enabled(enabled, button)
    })
    .inner
}

pub fn checkbox(ui: &mut Ui, current: &mut bool, text: &str) -> Response {
    ui.scope(|ui| {
        let widgets = &mut ui.visuals_mut().widgets;

        if *current {
            widgets.inactive.bg_fill = ACCENT;
            widgets.inactive.bg_stroke = Stroke::NONE;
            widgets.inactive.fg_stroke = Stroke::new(RULE, UNDER_ALL);
            widgets.hovered.bg_fill = HIGHLIGHT;
            widgets.hovered.fg_stroke = widgets.inactive.fg_stroke;
            ui.visuals_mut().override_text_color = Some(TEXT);
        } else {
            widgets.inactive.bg_stroke = stroke(DIM);
        }

        if text.is_empty() {
            ui.add(egui::Checkbox::without_text(current))
        } else {
            ui.checkbox(current, text)
        }
    })
    .inner
}

pub fn search(ui: &mut Ui, sought: &mut String, width: f32) -> Response {
    ui.add(
        TextEdit::singleline(sought)
            .prefix(Icon::Search.atom())
            .hint_text("Search")
            .desired_width(width),
    )
}

pub fn row(ui: &Ui, response: &Response, chosen: bool) {
    let fill = if response.is_pointer_button_down_on() {
        PRESSED
    } else if chosen {
        CHOSEN
    } else if response.hovered() {
        HOVERED
    } else {
        Color32::TRANSPARENT
    };

    ui.painter().rect_filled(response.rect, ROUND, fill);

    if response.has_focus() || (chosen && response.hovered()) {
        ui.painter().rect_stroke(
            response.rect,
            ROUND,
            stroke(FOCUS),
            egui::StrokeKind::Inside,
        );
    }
}

pub fn name(ui: &Ui, rect: egui::Rect, text: &str, colour: Color32) {
    let galley = egui::WidgetText::from(text).into_galley(
        ui,
        Some(egui::TextWrapMode::Truncate),
        rect.width().max(0.0),
        TextStyle::Body,
    );
    let start = egui::Align2::LEFT_CENTER
        .align_size_within_rect(galley.size(), rect)
        .min;

    ui.painter_at(rect).galley(start, galley, colour);
}

pub fn share(ui: &Ui, track: egui::Rect, share: f32) {
    if track.is_positive() {
        let filled = track.with_max_x(track.left() + track.width() * share.clamp(0.0, 1.0));

        ui.painter().rect_filled(track, TIGHT, INPUT);
        ui.painter().rect_filled(filled, TIGHT, DOWN);
    }
}

pub fn empty(ui: &mut Ui, title: &str, hint: &str) {
    ui.vertical_centered(|ui| {
        ui.add_space(PAD);
        ui.label(RichText::new(title).color(TEXT));
        ui.label(RichText::new(hint).small().color(QUIET));
    });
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
    use egui::Color32;
    use laurus_color::{Primaries, Transfer};

    use super::{
        ACCENT, AXES, BRIGHT, CHOSEN, DIM, DOWN, FOCUS, HIGHLIGHT, HOVERED, INPUT, PANEL, PRESSED,
        QUIET, RAISED, SUCCESS, TEXT, UNDER_ALL, WARNING, WINDOW, WRONG,
    };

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
                TEXT, BRIGHT, QUIET, ACCENT, HIGHLIGHT, FOCUS, WARNING, WRONG, SUCCESS,
            ] {
                assert!(legible(text, surface), "{text:?} on {surface:?}");
            }
        }

        for surface in [WINDOW, INPUT, PANEL, RAISED] {
            assert!(legible(DIM, surface));
        }

        for button in [ACCENT, HIGHLIGHT, DOWN].into_iter().chain(AXES) {
            assert!(legible(button, UNDER_ALL));
        }

        assert!(!legible(PANEL, INPUT));
    }
}
