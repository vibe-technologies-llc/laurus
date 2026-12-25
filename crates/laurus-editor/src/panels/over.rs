use egui::{Rect, Ui};
use laurus_render::{Aspect, View};

use super::spoken;
use crate::{
    bench::{Ask, Bench},
    commands::ADDS_A_VIEW,
    glyph::Icon,
    handles::{DEGREES_OFFERED, METRES_OFFERED, SCALES_OFFERED, Steps, Tool},
    in_the_plane::{Flatness, flatness_of},
    look,
    views::{Facing, Split},
};

const ROOM_FOR_EVERY_CONTROL: f32 = 480.0;
const FOLLOWS_ITS_OWN_AXES: &str = "Axes the handles follow (X)";
const MOVES_ALONG_SURFACES: &str = "Lie on what is under the pointer and catch at others (Ctrl+G)";
const TURNS_WHAT_IS_MOVED: &str = "Turn what is moved to what it lies on";
const MARKS_WHAT_IS_NOT_SEEN: &str = "Marks of lamps, views, sounds and people";
const DIVIDER: egui::Vec2 = egui::vec2(look::PAD, look::INDENT);

pub fn bars(ui: &mut Ui, bench: &mut Bench, within: Rect, standing: &[(String, View)]) -> f32 {
    let is_folded = within.width() < ROOM_FOR_EVERY_CONTROL;
    let mut took = 0.0_f32;

    let shown = look::over_the_view(ui, "tools", within, false, |ui| {
        ui.horizontal(|ui| tools(ui, bench, is_folded));
    });

    took = took.max(shown.response.rect.height());

    let shown = look::over_the_view(ui, "menus of the view", within, true, |ui| {
        ui.horizontal(|ui| menus(ui, bench, standing, is_folded));
    });

    took.max(shown.response.rect.height())
}

fn divides(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(DIVIDER, egui::Sense::hover());

    ui.painter().vline(
        rect.center().x,
        rect.y_range(),
        look::hairline(ui.ctx(), look::BORDER),
    );
}

fn tools(ui: &mut Ui, bench: &mut Bench, is_folded: bool) {
    ui.spacing_mut().item_spacing.x = look::TIGHT;

    let plays = bench.plays;
    let is_flat = bench.edits_a_flat_scene();

    let offered = crate::settings::TOOLS
        .into_iter()
        .zip(bench.tool_keys)
        .filter(|((_, tool, ..), _)| match tool {
            Tool::Shape => !plays,
            Tool::Rooms => !plays && !is_flat,
            Tool::Select | Tool::Move | Tool::Turn | Tool::Scale => true,
        });

    for ((setting, tool, icon, more), key) in offered {
        let named = setting.label;

        if look::icon_toggle(ui, icon, named, bench.tool == tool)
            .on_hover_ui(|ui| {
                ui.label(format!("{named} ({}){more}", key.name()));
            })
            .clicked()
        {
            bench.tool = tool;
        }
    }

    if is_folded {
        return;
    }

    divides(ui);

    let own = if bench.in_its_own_axes {
        "Local"
    } else {
        "World"
    };

    if look::flat(ui, |ui| ui.button(own))
        .on_hover_text(FOLLOWS_ITS_OWN_AXES)
        .clicked()
    {
        bench.in_its_own_axes = !bench.in_its_own_axes;
    }

    let named = format!("Snap steps: {}", said_of(bench.steps));

    look::icon_menu(ui, Icon::Grid, &named, |ui| {
        look::long_menu(ui, |ui| steps(ui, &mut bench.steps));
    })
    .on_hover_text(&named);

    if plays {
        return;
    }

    if has_surfaces(bench) {
        if look::icon_toggle(ui, Icon::Fetch, "Along surfaces", bench.follows_surfaces)
            .on_hover_text(MOVES_ALONG_SURFACES)
            .clicked()
        {
            bench.follows_surfaces = !bench.follows_surfaces;
        }

        if look::icon_toggle(ui, Icon::Turn, "Turn to surfaces", bench.turns_to_surfaces)
            .on_hover_text(TURNS_WHAT_IS_MOVED)
            .clicked()
        {
            bench.turns_to_surfaces = !bench.turns_to_surfaces;
        }
    }

    if look::icon_toggle(ui, Icon::Marks, "Marks", bench.shows.what_is_not_seen)
        .on_hover_text(MARKS_WHAT_IS_NOT_SEEN)
        .clicked()
    {
        bench.shows.what_is_not_seen = !bench.shows.what_is_not_seen;
    }
}

fn has_surfaces(bench: &Bench) -> bool {
    bench
        .document
        .as_ref()
        .is_some_and(|document| flatness_of(document) != Flatness::FromAbove)
}

fn said_of(
    Steps {
        metres,
        degrees,
        scale,
    }: Steps,
) -> String {
    format!("{metres} metres, {degrees} degrees, scale {scale}")
}

fn steps(ui: &mut Ui, steps: &mut Steps) {
    look::quiet(ui, "Metres");

    for metres in METRES_OFFERED {
        look::choice(ui, &mut steps.metres, metres, format!("{metres} metres"));
    }

    ui.separator();
    look::quiet(ui, "Degrees");

    for degrees in DEGREES_OFFERED {
        look::choice(
            ui,
            &mut steps.degrees,
            degrees,
            format!("{degrees} degrees"),
        );
    }

    ui.separator();
    look::quiet(ui, "Scale");

    for scale in SCALES_OFFERED {
        look::choice(ui, &mut steps.scale, scale, format!("Scale by {scale}"));
    }
}

fn aspects(ui: &mut Ui, bench: &mut Bench) {
    look::choice(ui, &mut bench.shows.reveals, None, "Picture");
    ui.separator();

    look::long_menu(ui, |ui| {
        for aspect in Aspect::ALL {
            look::choice(
                ui,
                &mut bench.shows.reveals,
                Some(aspect),
                look::spoken(aspect.name()),
            )
            .on_hover_text(aspect.said());
        }
    });

    ui.separator();
    look::checkbox(ui, &mut bench.shows.what_is_felt, "Solids and joints").on_hover_text(
        "The shapes things are solid in and what their joints allow, of all that is near",
    );
    look::checkbox(ui, &mut bench.shows.where_one_walks, "Navigation").on_hover_text(
        "Where walkers sent somewhere can stand around the view, and the ladders, drops and leaps they are led over",
    );
    look::checkbox(ui, &mut bench.shows.what_scripts_draw, "Drawn by scripts").on_hover_text(
        "The lines, words and watched values scripts show while the game plays; an exported game shows none",
    );
    look::checkbox(ui, &mut bench.shows.reveals_beside, "Side by side")
        .on_hover_text("The picture on the left, what is shown of it on the right");
    look::checkbox(ui, &mut bench.hides_the_interface, "Hide game interface")
        .on_hover_text("Leaves out the panels, words and buttons of the game");
    look::submenu(ui, "Language", |ui| {
        spoken::languages(ui, &mut bench.speaking)
    });
    look::submenu(ui, "Voices", |ui| spoken::voices(ui, &mut bench.speaking));
}

fn views(ui: &mut Ui, bench: &mut Bench, views: &[(String, View)]) {
    if !bench.plays && !bench.edits_a_flat_scene() {
        let mut seen = bench.shows.seen;

        for facing in Facing::ALL {
            look::choice(ui, &mut seen, facing, facing.title());
        }

        if seen != bench.shows.seen {
            bench.asks.push(Ask::SeesFrom(seen));
        }

        ui.separator();
    }

    let mut split = bench.divided.split;

    for into in Split::ALL {
        look::choice(ui, &mut split, into, (into.icon().atom(), into.title()));
    }

    if split != bench.divided.split {
        bench.asks.push(Ask::Splits(split));
    }

    ui.separator();

    for (name, view) in views {
        if ui.button(name).clicked() {
            bench.asks.push(Ask::StandAt(*view));
        }
    }

    if views.is_empty() {
        look::quiet(ui, "No views in the scene");
    }

    ui.separator();

    ADDS_A_VIEW.offered(ui, bench);
}

fn menus(ui: &mut Ui, bench: &mut Bench, standing: &[(String, View)], is_folded: bool) {
    ui.spacing_mut().item_spacing.x = look::TIGHT;

    if is_folded {
        look::icon_menu(ui, Icon::More, "Display, views and axes", |ui| {
            look::submenu(ui, "Display", |ui| aspects(ui, bench));
            look::submenu(ui, "Views", |ui| views(ui, bench, standing));
            ui.separator();
            look::checkbox(ui, &mut bench.in_its_own_axes, "Local axes")
                .on_hover_text(FOLLOWS_ITS_OWN_AXES);
            look::submenu(ui, "Snap steps", |ui| {
                look::long_menu(ui, |ui| steps(ui, &mut bench.steps));
            });

            if has_surfaces(bench) {
                look::checkbox(ui, &mut bench.follows_surfaces, "Along surfaces")
                    .on_hover_text(MOVES_ALONG_SURFACES);
                look::checkbox(ui, &mut bench.turns_to_surfaces, "Turn to surfaces")
                    .on_hover_text(TURNS_WHAT_IS_MOVED);
            }

            look::checkbox(ui, &mut bench.shows.what_is_not_seen, "Marks")
                .on_hover_text(MARKS_WHAT_IS_NOT_SEEN);
        });

        return;
    }

    let seen = match bench.shows.seen {
        Facing::Freely => "Views",
        facing => facing.title(),
    };

    look::flat(ui, |ui| {
        ui.menu_button((seen, Icon::Open.atom()), |ui| {
            views(ui, bench, standing);
        });
    });

    let shown = bench
        .shows
        .reveals
        .map(|aspect| look::spoken(aspect.name()));
    let said = shown.as_deref().unwrap_or("Display");
    let shows_the_picture = shown.is_none();

    ui.scope(|ui| {
        if shows_the_picture {
            look::flatten(ui);
        } else {
            look::lift(ui);
        }

        ui.menu_button((said, Icon::Open.atom()), |ui| aspects(ui, bench));
    });
}
