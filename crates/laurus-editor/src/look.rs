use egui::{
    Color32, Context, CornerRadius, FontFamily, FontId, Stroke, Style, TextStyle, Theme, Visuals,
    style::{Selection, WidgetVisuals},
    vec2,
};

pub const UNDER_ALL: Color32 = Color32::from_rgb(16, 17, 19);
pub const PANEL: Color32 = Color32::from_rgb(27, 28, 31);
pub const RAISED: Color32 = Color32::from_rgb(35, 37, 41);
pub const SUNKEN: Color32 = Color32::from_rgb(19, 20, 22);
pub const BOX: Color32 = Color32::from_rgb(64, 67, 74);
pub const LINE: Color32 = Color32::from_rgb(48, 50, 55);
pub const TEXT: Color32 = Color32::from_rgb(205, 208, 213);
pub const QUIET: Color32 = Color32::from_rgb(132, 137, 145);
pub const ACCENT: Color32 = Color32::from_rgb(112, 192, 142);
pub const CHOSEN: Color32 = Color32::from_rgb(43, 71, 56);
pub const PLAYING: Color32 = Color32::from_rgb(214, 150, 72);
pub const WARNING: Color32 = Color32::from_rgb(226, 178, 88);
pub const WRONG: Color32 = Color32::from_rgb(229, 104, 96);
pub const RIGHTWARD: Color32 = Color32::from_rgb(226, 84, 84);
pub const UPWARD: Color32 = Color32::from_rgb(122, 196, 84);
pub const BACKWARD: Color32 = Color32::from_rgb(84, 142, 236);

pub const AXES: [Color32; 3] = [RIGHTWARD, UPWARD, BACKWARD];

const ROUNDED: CornerRadius = CornerRadius::same(3);

fn widget(fill: Color32, line: Color32, text: Color32) -> WidgetVisuals {
    WidgetVisuals {
        bg_fill: fill,
        weak_bg_fill: fill,
        bg_stroke: Stroke::new(1.0, line),
        corner_radius: ROUNDED,
        fg_stroke: Stroke::new(1.0, text),
        expansion: 0.0,
    }
}

fn visuals() -> Visuals {
    let mut visuals = Visuals::dark();

    visuals.panel_fill = PANEL;
    visuals.window_fill = PANEL;
    visuals.window_stroke = Stroke::new(1.0, LINE);
    visuals.window_corner_radius = CornerRadius::same(5);
    visuals.menu_corner_radius = CornerRadius::same(4);
    visuals.extreme_bg_color = SUNKEN;
    visuals.faint_bg_color = RAISED;
    visuals.hyperlink_color = ACCENT;
    visuals.warn_fg_color = WARNING;
    visuals.error_fg_color = WRONG;
    visuals.weak_text_color = Some(QUIET);
    visuals.slider_trailing_fill = true;
    visuals.selection = Selection {
        bg_fill: CHOSEN,
        stroke: Stroke::new(1.0, ACCENT),
    };

    visuals.widgets.noninteractive = widget(PANEL, LINE, TEXT);
    visuals.widgets.inactive = WidgetVisuals {
        bg_fill: BOX,
        ..widget(RAISED, Color32::TRANSPARENT, TEXT)
    };
    visuals.widgets.hovered = widget(Color32::from_rgb(46, 49, 54), LINE, Color32::WHITE);
    visuals.widgets.active = widget(CHOSEN, ACCENT, Color32::WHITE);
    visuals.widgets.open = widget(RAISED, LINE, Color32::WHITE);

    visuals
}

fn style(style: &mut Style) {
    let text = |size| FontId::new(size, FontFamily::Proportional);

    style.text_styles = [
        (TextStyle::Small, text(11.0)),
        (TextStyle::Body, text(13.0)),
        (TextStyle::Button, text(13.0)),
        (TextStyle::Heading, text(16.0)),
        (
            TextStyle::Monospace,
            FontId::new(12.0, FontFamily::Monospace),
        ),
    ]
    .into();

    style.visuals = visuals();
    style.spacing.item_spacing = vec2(6.0, 4.0);
    style.spacing.button_padding = vec2(7.0, 3.0);
    style.spacing.interact_size.y = 21.0;
    style.spacing.indent = 14.0;
    style.spacing.combo_width = 80.0;
    style.interaction.selectable_labels = false;
    style.animation_time = 0.08;
}

pub fn dressed(context: &Context) {
    context.set_theme(Theme::Dark);
    context.all_styles_mut(style);
}

pub fn spoken(name: &str) -> String {
    let mut letters = name.replace(['_', '-'], " ").chars().collect::<Vec<_>>();

    if let Some(first) = letters.first_mut() {
        first.make_ascii_uppercase();
    }

    letters.into_iter().collect()
}
