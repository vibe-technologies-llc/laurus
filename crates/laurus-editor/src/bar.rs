use egui::{
    Align2, Button, Color32, FontId, Frame, Margin, Panel, Rect, Response, Sense, Slider, Ui,
    UiBuilder, pos2, vec2,
};
use laurus_platform::{Framing, Steer};
use laurus_runtime::{Volumes, settings::Page};

use crate::{
    bench::{Ask, Bench},
    commands::{
        CHECK, CLOSE_PROJECT, CLOSE_SCENE, CUT_INTO_REGIONS, Command, EXPORT, GOES_BACK,
        GOES_TO_A_PLACE, HOLD_STILL, KEEPS_A_PLACE, LEADS_ON_BY_A_STEP, LISTS_DEEDS, NEW_MATERIAL,
        NEW_MOD, NEW_PROJECT, NEW_SCENE, NEW_TOOL, ONE_MORE_JOINS, OPEN, OPENS_FIRST,
        PROJECT_SETTINGS, QUIT, REDO, RESET_LAYOUT, RUN_TESTS, SAVE, SAVE_AS, SETTINGS,
        SHARED_VALUES, TRIES_THE_MOD, UNDO,
    },
    decorations,
    dock::{
        Pane,
        workspaces::{Docks, Workspace},
    },
    document::Document,
    glyph::Icon,
    look,
    panels::{git::letter_of, tree::chosen_menu},
};

pub const THE_SCRIPTS_BESIDE: &str = "Scripts beside the view";
pub const PACKS_THE_MOD: &str = "Pack the mod…";
pub const FINDS_ANYTHING: &str = "Search everything";
const PLAY: egui::Vec2 = vec2(76.0, look::CONTROL);
const WIDEST_FIELD: f32 = 360.0;
const NARROWEST_FIELD: f32 = 96.0;
const ROOM_FOR_ITS_KEYS: f32 = 176.0;
const ROOM_FOR_EVERY_WORKSPACE: f32 = 1040.0;
const ITS_KEYS: &str = "Ctrl+P";
const DOT: f32 = 3.0;

pub fn bar(ui: &mut Ui, bench: &mut Bench, docks: &Docks, framing: Framing) -> Option<Steer> {
    let draws_its_own = framing.draws_its_own();
    let mut steers = None;

    Panel::top("menu")
        .exact_size(look::BAR)
        .frame(
            Frame::new()
                .fill(look::UNDER_ALL)
                .inner_margin(Margin::symmetric(look::PAD as i8, 0)),
        )
        .show_separator_line(false)
        .show(ui, |ui| {
            let whole = ui.max_rect();
            let bar = whole.expand2(vec2(look::PAD, 0.0));

            let ends = if draws_its_own {
                bar.right() - framing.width_of_the_controls() - look::PAD
            } else {
                whole.right()
            };

            if draws_its_own {
                steers = decorations::moved_by(ui, bar, framing);
            }

            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = look::TIGHT;

                look::flat(ui, |ui| {
                    scene_menu(ui, bench);
                    edit_menu(ui, bench);
                    view_menu(ui, bench, docks);
                    ui.menu_button("Sound", |ui| sound_menu(ui, bench));
                });

                if bench.document.is_some() {
                    ui.add_space(look::PAD);
                    workspaces(
                        ui,
                        bench,
                        docks.now(),
                        whole.width() >= ROOM_FOR_EVERY_WORKSPACE,
                    );
                }

                let play =
                    Rect::from_center_size(pos2(ends - PLAY.x * 0.5, whole.center().y), PLAY);
                let joins = play
                    .with_max_x(play.left() - look::SMALL)
                    .with_min_x(play.left() - look::SMALL - look::CONTROL);
                let steps = joins.translate(vec2(-(look::SMALL + look::CONTROL), 0.0));
                let holds = steps.translate(vec2(-(look::SMALL + look::CONTROL), 0.0));

                let leftmost = if bench.plays { holds } else { joins };
                let free = whole
                    .with_min_x(ui.cursor().left() + look::PAD)
                    .with_max_x(leftmost.left() - look::PAD);

                finds_anything(ui, bench, field_within(whole, free));

                if bench.plays {
                    command_button(ui, bench, held_or_not(bench), holds);
                    command_button(ui, bench, LEADS_ON_BY_A_STEP, steps);
                }

                join_button(ui, bench, joins);
                play_button(ui, bench, play);
            });

            if draws_its_own {
                steers =
                    decorations::controls(ui, bar.right_top(), framing, &mut bench.asks).or(steers);
            }
        });

    steers
}

fn field_within(whole: Rect, free: Rect) -> Rect {
    let width = free.width().clamp(NARROWEST_FIELD, WIDEST_FIELD);
    let half = width * 0.5;
    let middle = whole
        .center()
        .x
        .min(free.right() - half)
        .max(free.left() + half);

    Rect::from_center_size(pos2(middle, whole.center().y), vec2(width, look::CONTROL))
}

fn workspaces(ui: &mut Ui, bench: &mut Bench, now: Workspace, has_room: bool) {
    let hint = |at: usize, workspace: Workspace| format!("{} (Ctrl+{})", workspace.says(), at + 1);
    let mut turns_to = now;

    if has_room {
        look::segments(ui, |ui| {
            for (at, workspace) in Workspace::ALL.into_iter().enumerate() {
                look::choice(ui, &mut turns_to, workspace, workspace.title())
                    .on_hover_text(hint(at, workspace));
            }
        });
    } else {
        look::flat(ui, |ui| {
            ui.menu_button((now.title(), Icon::Open.atom()), |ui| {
                for (at, workspace) in Workspace::ALL.into_iter().enumerate() {
                    look::choice(
                        ui,
                        &mut turns_to,
                        workspace,
                        (workspace.icon().atom(), workspace.title()),
                    )
                    .on_hover_text(hint(at, workspace));
                }
            })
            .response
            .on_hover_text("The workspace: which panes are here, and where");
        });
    }

    if turns_to != now {
        bench.asks.push(Ask::TurnTo(turns_to));
    }
}

fn finds_anything(ui: &mut Ui, bench: &mut Bench, field: Rect) {
    let response = ui.interact(field, ui.scope_id().with("finds anything"), Sense::click());
    let lifted = response.hovered() || response.is_pointer_button_down_on();
    let fill = if lifted { look::RAISED } else { look::WINDOW };

    look::named(ui, &response, FINDS_ANYTHING);
    ui.painter().rect(
        field,
        look::ROUND,
        fill,
        look::hairline(ui.ctx(), look::LINE),
        egui::StrokeKind::Inside,
    );
    look::ring(ui, &response, field);

    let mut within = field.shrink2(vec2(look::PAD, 0.0));

    Icon::Search.paint(
        ui.painter(),
        within.left_center() + vec2(look::ICON * 0.5, 0.0),
        look::DIM,
    );
    within.min.x += look::ICON + look::GAP;

    if field.width() >= ROOM_FOR_ITS_KEYS {
        let keys = ui.painter().text(
            within.right_center(),
            Align2::RIGHT_CENTER,
            ITS_KEYS,
            FontId::proportional(look::SMALL_TYPE),
            look::DIM,
        );

        within.max.x = keys.left() - look::PAD;
    }

    let hint = names_the_scene(ui, bench, within);

    if response.on_hover_text(hint).clicked() {
        bench.asks.push(Ask::Palette);
    }
}

fn names_the_scene(ui: &Ui, bench: &Bench, within: Rect) -> String {
    let Some(document) = &bench.document else {
        look::name(ui, within, "Search", look::DIM);

        return format!("{FINDS_ANYTHING} ({ITS_KEYS})");
    };
    let is_unsaved = document.is_unsaved();
    let changed = bench.versions.kind_of(document.path()).map(letter_of);
    let said = bench.called(document);
    let name = ui.painter().layout_no_wrap(
        said.clone(),
        FontId::proportional(look::BODY),
        Color32::PLACEHOLDER,
    );

    let beside = look::GAP + 2.0 * DOT;
    let mut asides = 0.0;

    if is_unsaved {
        asides += beside;
    }

    if changed.is_some() {
        asides += look::ICON;
    }

    let width = name.size().x.min(within.width() - asides).max(0.0);
    let left = within.left() + ((within.width() - width - asides) * 0.5).max(0.0);

    let words = within.with_min_x(left).with_max_x(left + width + 0.5);
    let mut next = words.right() + look::GAP;

    look::name(
        ui,
        words,
        &said,
        if is_unsaved { look::TEXT } else { look::QUIET },
    );

    if is_unsaved {
        ui.painter()
            .circle_filled(pos2(next + DOT, within.center().y), DOT, look::TEXT);
        next += 2.0 * DOT + look::GAP;
    }

    if let Some((letter, tone, _)) = changed {
        ui.painter().text(
            pos2(next, within.center().y),
            Align2::LEFT_CENTER,
            letter,
            FontId::new(look::SMALL_TYPE, look::medium()),
            tone,
        );
    }

    let state = if is_unsaved { "\nUnsaved changes" } else { "" };
    let in_git = changed.map_or_else(String::new, |(.., means)| format!("\n{means}"));

    format!(
        "{}{state}{in_git}\n{FINDS_ANYTHING} ({ITS_KEYS})",
        document.path().display()
    )
}

fn scene_menu(ui: &mut Ui, bench: &mut Bench) {
    ui.menu_button("Scene", |ui| {
        for command in [
            NEW_PROJECT,
            NEW_MOD,
            NEW_SCENE,
            NEW_MATERIAL,
            OPEN,
            GOES_BACK,
        ] {
            command.offered(ui, bench);
        }

        ui.separator();

        for command in [SAVE, SAVE_AS] {
            command.offered(ui, bench);
        }

        if bench.project.is_some() {
            ui.separator();

            for command in [
                OPENS_FIRST,
                SHARED_VALUES,
                PROJECT_SETTINGS,
                CHECK,
                RUN_TESTS,
            ] {
                command.offered(ui, bench);
            }

            if bench.is_of_a_mod() {
                EXPORT.offered_as(ui, bench, PACKS_THE_MOD);
                TRIES_THE_MOD.offered(ui, bench);
            } else {
                EXPORT.offered(ui, bench);
            }
        }

        ui.separator();

        let closes = if bench.project.is_some() {
            CLOSE_PROJECT
        } else {
            CLOSE_SCENE
        };

        closes.offered(ui, bench);
        QUIT.offered(ui, bench);
    });
}

fn edit_menu(ui: &mut Ui, bench: &mut Bench) {
    ui.menu_button("Edit", |ui| {
        let document = bench.document.as_ref();
        let said = |does: &str, what: Option<&str>| match what {
            Some(what) => format!("{does} {what}"),
            None => does.to_owned(),
        };

        let undo = said("Undo", document.and_then(Document::can_undo));
        let redo = said("Redo", document.and_then(Document::can_redo));

        UNDO.offered_as(ui, bench, &undo);
        REDO.offered_as(ui, bench, &redo);
        LISTS_DEEDS.offered(ui, bench);
        ui.separator();
        chosen_menu(ui, bench);
        ui.separator();
        CUT_INTO_REGIONS.offered(ui, bench);

        if bench.project.is_some() && bench.document.is_some() {
            look::icon_submenu(ui, Icon::Hammer, "Tools of the project", |ui| {
                tools_of_its_own(ui, bench);
            });
        }

        ui.separator();
        SETTINGS.offered(ui, bench);
    });
}

fn tools_of_its_own(ui: &mut Ui, bench: &mut Bench) {
    look::long_menu(ui, |ui| {
        let tools = bench.tooling.tools();

        for (_, tool) in tools.usable() {
            let about = &tool.about;
            let said = if about.asks_for_anything() {
                format!("{}…", about.name)
            } else {
                about.name.clone()
            };
            let mut button = Button::new((Icon::Hammer.atom(), said));

            if let Some(keys) = bench.tooling.key_text(&about.name) {
                button = button.shortcut_text(keys);
            }

            let response = ui.add(button);

            if response.clicked() {
                bench.asks_for_a_tool(&about.name);
            }

            if !about.says.is_empty() {
                response.on_hover_text(&about.says);
            }
        }

        if tools.usable().next().is_some() {
            ui.separator();
        }

        NEW_TOOL.offered(ui, bench);
    });
}

fn view_menu(ui: &mut Ui, bench: &mut Bench, docks: &Docks) {
    ui.menu_button("View", |ui| {
        let button = Button::new((Icon::Search.atom(), "Command palette…")).shortcut_text(ITS_KEYS);

        if ui.add(button).clicked() {
            bench.asks.push(Ask::Palette);
        }

        ui.separator();

        for command in [KEEPS_A_PLACE, GOES_TO_A_PLACE] {
            command.offered(ui, bench);
        }

        ui.separator();

        ui.add_enabled_ui(bench.document.is_some(), |ui| {
            look::icon_submenu(ui, Icon::Panel, "Panes", |ui| panes(ui, bench, docks));
            look::checkbox(ui, &mut bench.scripts.is_open, THE_SCRIPTS_BESIDE)
                .on_hover_text("Shows the scripts open, and what a script can reach");
            RESET_LAYOUT.offered(ui, bench);
        });
    });
}

fn panes(ui: &mut Ui, bench: &mut Bench, docks: &Docks) {
    look::long_menu(ui, |ui| {
        for pane in Pane::ALL {
            if matches!(pane, Pane::View | Pane::Scripts) {
                continue;
            }

            let mut is_here = docks.has(pane);

            if look::checkbox(ui, &mut is_here, pane.title()).changed() {
                bench.asks.push(if is_here {
                    Ask::ShowHere(pane)
                } else {
                    Ask::Hide(pane)
                });
            }
        }
    });
}

fn sound_menu(ui: &mut Ui, bench: &mut Bench) {
    const NAME: egui::Vec2 = vec2(72.0, look::CONTROL);

    for (named, setting) in Volumes::named().zip(Page::Audio.settings()) {
        let Some(mut volume) = bench.volumes.of(named) else {
            continue;
        };
        let slider = Slider::new(&mut volume, 0.0..=1.0)
            .custom_formatter(|volume, _| format!("{:.0}%", volume * 100.0))
            .custom_parser(|text| {
                let percent = text.trim_end_matches('%').trim().parse::<f64>().ok()?;

                Some(percent / 100.0)
            });

        let is_changed = ui
            .horizontal(|ui| {
                let name = ui
                    .allocate_ui_with_layout(
                        NAME,
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.set_min_size(NAME);
                            ui.label(setting.title())
                        },
                    )
                    .inner;

                look::slider(ui, slider).labelled_by(name.id).changed()
            })
            .inner;

        if is_changed {
            bench.volumes.set(named, volume);
        }
    }
}

fn join_button(ui: &mut Ui, bench: &mut Bench, within: Rect) {
    let has_room = ONE_MORE_JOINS.is_possible(bench);

    let response = ui
        .scope_builder(UiBuilder::new().max_rect(within), |ui| {
            ui.add_enabled_ui(has_room, |ui| {
                look::icon_button(ui, ONE_MORE_JOINS.icon, ONE_MORE_JOINS.said)
            })
            .inner
        })
        .inner
        .on_hover_text(format!(
            "{} ({})\n{}",
            ONE_MORE_JOINS.said, ONE_MORE_JOINS.keys, ONE_MORE_JOINS.says
        ));

    if response.clicked() {
        bench.asks.push(Ask::OneMoreJoins);
    }
}

fn held_or_not(bench: &Bench) -> Command {
    if bench.is_held {
        Command {
            icon: Icon::Play,
            ..HOLD_STILL
        }
    } else {
        HOLD_STILL
    }
}

fn command_button(ui: &mut Ui, bench: &mut Bench, command: Command, within: Rect) {
    let is_possible = command.is_possible(bench);

    let response = ui
        .scope_builder(UiBuilder::new().max_rect(within), |ui| {
            ui.add_enabled_ui(is_possible, |ui| {
                look::icon_button(ui, command.icon, command.said)
            })
            .inner
        })
        .inner
        .on_hover_text(format!(
            "{} ({})\n{}",
            command.said, command.keys, command.says
        ));

    if response.clicked() {
        (command.does)(bench, ui.ctx());
    }
}

fn play_button(ui: &mut Ui, bench: &mut Bench, within: Rect) -> Response {
    let (icon, tone, said, ask) = if bench.plays {
        (Icon::Stop, look::WRONG, "Stop", Ask::Stop)
    } else {
        (Icon::Play, look::SUCCESS, "Play", Ask::Play)
    };

    let button = Button::new((icon.toned(tone), said)).min_size(within.size());

    let response = ui
        .scope_builder(UiBuilder::new().max_rect(within), |ui| {
            ui.add_enabled(bench.document.is_some(), button)
        })
        .inner
        .on_hover_text("F5\nWhile playing, Esc releases the pointer, then stops");

    if response.clicked() {
        bench.asks.push(ask);
    }

    response
}
