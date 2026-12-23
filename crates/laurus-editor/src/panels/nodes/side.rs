use egui::{Button, DragValue, Id as Salt, Label, RichText, Sense, Ui, vec2};
use laurus_scene::{
    Id, Kind, Value,
    nodes::{
        Carries, FARTHEST, FILE, HOLDS, Holds, MOST_STOPS, MOST_TAKEN, Making, Node,
        Nodes as Graph, OF, OFFERED, Output, READS, STOPS, Said, Setting, Socket, Sort, TAKES,
        TEXT, USUAL, Unwired, may_name_what_is_taken,
    },
};

use super::{Wrong, icon_of, said_of_nothing_wired, wrong_at};
use crate::{
    bench::{Ask, Bench},
    glyph::Icon,
    look,
    noding::outputs_that_fit,
    panels::{
        canvas::{
            side::{aside, choose, name_row, row, scrolled, title, titled},
            wired::colour_of,
        },
        inspector::{
            material::{picture, seen_on},
            noded::{Row, take_what_was_dropped},
            three,
        },
        picker,
    },
    pictured::Pictured,
};

const NOTHING: &str = "Nothing";
const ITS_USUAL: &str = "Its usual value";
pub const READS_ONE: &str = "Reads";
pub const CHANGES_WHAT_IS_SHARED: &str = "Change the shared values";
const NONE_IS_CHOSEN: &str = "None chosen";
const IS_NOT_SHARED: &str = "The project shares no value of this name";
const LETTERS: [&str; 2] = ["X", "Y"];
pub const DELETES: &str = "Delete the node";
pub const GOES_IN: &str = "Open the group";
pub const ADDS_A_STOP: &str = "Add a stop";
pub const ADDS_WHAT_IS_TAKEN: &str = "Take one more";
const CHANGES_EVERY_OF: [&str; 2] = [OF, HOLDS];

struct Change {
    name: String,
    said: Option<Said>,
    is_of_a_hand: bool,
}

enum Asks {
    Says(Change),
    Joins { from: (Id, String), socket: String },
    Cuts { socket: String },
    Reads(String),
}

pub fn wires_to(socket: &str) -> String {
    format!("What is wired to {socket}")
}

fn says(name: &str, said: impl Into<Said>) -> Asks {
    Asks::Says(Change {
        name: name.to_owned(),
        said: Some(said.into()),
        is_of_a_hand: true,
    })
}

pub fn show(
    ui: &mut Ui,
    (bench, pictured): (&mut Bench, &mut Pictured),
    (file, here): (&str, &Graph),
    wrong: &[Wrong],
) {
    scrolled(ui, "nodes beside", |ui, wide| {
        picture(ui, bench, file, pictured);
        seen_on(ui, bench);
        look::rule(ui);

        match bench.noding.chosen.len() {
            0 => {
                aside(ui, "Choose a node, or press A to add one");
            }

            1 => {
                let foremost = bench.noding.foremost.clone();

                if let Some((id, node)) = foremost.as_ref().and_then(|id| Some((id, here.get(id)?)))
                {
                    of_a_node(ui, bench, here, (id, node), (wide, wrong));
                }
            }

            many => of_many(ui, bench, many),
        }
    });

    if let Some((into, files)) = take_what_was_dropped(ui) {
        bench.brings_into_a_field(files, into);
    }

    if picker::is_given_up(ui.ctx()) {
        let hand = bench.hand();

        if let Some(document) = &mut bench.document {
            document.takes_back(hand);
        }
    }
}

fn of_many(ui: &mut Ui, bench: &mut Bench, many: usize) {
    title(ui, &format!("{many} nodes"));

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = look::SMALL;

        if ui.button("Group").clicked() {
            bench.groups_the_chosen_nodes();
        }

        if ui.button("Duplicate").clicked() {
            bench.duplicates_the_chosen_nodes();
        }

        if ui.button("Delete").clicked() {
            bench.deletes_the_chosen_nodes();
        }
    });
}

fn small(ui: &mut Ui, said: &str, colour: egui::Color32) {
    ui.add(Label::new(RichText::new(said).small().color(colour)).wrap());
}

fn of_a_node(
    ui: &mut Ui,
    bench: &mut Bench,
    here: &Graph,
    (id, node): (&Id, &Node),
    (wide, wrong): (f32, &[Wrong]),
) {
    let about = node.is.about();
    let deletes = if node.is == Sort::End {
        title(ui, about.title);
        false
    } else {
        titled(ui, (icon_of(node.is), about.title), DELETES)
    };

    small(ui, about.says, look::QUIET);

    if let Some(wrong) = wrong_at(wrong, &bench.noding.within, id) {
        small(ui, &wrong, look::WRONG);
    }

    let named = name_row(
        ui,
        Salt::unique("name of a node").with(id),
        wide,
        id.as_str(),
        |typed| here.why_not_called(id, typed).map(|why| why.to_string()),
    );
    let mut asks = Vec::new();

    for setting in about.settings {
        asks.extend(of_a_setting(ui, bench, (id, node), setting, wide));
    }

    let sockets = node.sockets();

    if !sockets.is_empty() {
        ui.add_space(look::TIGHT);
        title(ui, "Takes");
    }

    for socket in &sockets {
        asks.extend(of_a_socket(ui, bench, here, (id, node), socket, wide));
    }

    let outputs = node.outputs();

    if !outputs.is_empty() {
        ui.add_space(look::TIGHT);
        title(ui, "Gives");
    }

    for output in &outputs {
        of_an_output(ui, output, wide);
    }

    if node.is == Sort::Group {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = look::SMALL;

            if ui.button(GOES_IN).clicked() {
                bench.noding.goes_into(id);
            }

            if ui.button("Take it apart").clicked() {
                bench.takes_the_chosen_groups_apart();
            }
        });
    }

    let hand = bench.hand();

    for ask in asks {
        match ask {
            Asks::Says(Change {
                name,
                said,
                is_of_a_hand,
            }) => bench.has_a_node_say(id, &name, said, is_of_a_hand.then_some(hand)),

            Asks::Reads(name) => bench.has_a_node_read(id, &name),
            Asks::Joins { from, socket } => bench.joins_nodes(from, (id, Some(&socket))),
            Asks::Cuts { socket } => bench.cuts_a_wire(id, &socket),
        }
    }

    if let Some(anew) = named {
        bench.calls_a_node(id, &anew);
    }

    if deletes {
        bench.deletes_the_chosen_nodes();
    }
}

fn of_an_output(ui: &mut Ui, output: &Output, wide: f32) {
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), look::ROW * 0.75), Sense::hover());
    let said = look::spoken(&output.name);

    look::name(ui, rect.with_max_x(rect.min.x + wide), &said, look::QUIET);
    look::name(
        ui,
        rect.with_min_x(rect.min.x + wide + look::GAP),
        &output.gives.to_string(),
        look::DIM,
    );
    response.on_hover_text(output.says.as_ref());
}

const fn number(least: f64, most: f64) -> Kind {
    Kind::number(least, most, "")
}

fn of_a_setting(
    ui: &mut Ui,
    bench: &mut Bench,
    (id, node): (&Id, &Node),
    setting: &Setting,
    wide: f32,
) -> Option<Asks> {
    let said = look::spoken(setting.name);
    let name = setting.name;

    match setting.holds {
        Holds::Stops { are_colours } => return of_stops(ui, bench, node, are_colours),
        Holds::Named => return of_what_is_taken(ui, id, node),
        Holds::Text(_) => return of_lines(ui, id, node, &said),
        Holds::Shared => return of_what_it_reads(ui, bench, (id, node), wide),
        Holds::OneOf(_) if node.is == Sort::Shared && reads_as_it_is(bench, node) => return None,
        _ => {}
    }

    let held = node.setting(name)?;
    let Said::Value(value) = held.as_ref() else {
        return None;
    };

    let (kind, usual, is_whole) = match setting.holds {
        Holds::Number { least, most, .. } if node.is == Sort::Number && name == USUAL => {
            let range = [node.number("least"), node.number("most")];

            (
                number(least, most),
                (range[0] < range[1]).then_some(range),
                false,
            )
        }

        Holds::Number { least, most, .. } => (number(least, most), None, false),
        Holds::Whole { least, most, .. } => (number(least, most), Some([least, most]), true),
        Holds::Colour(_) => (Kind::Colour, None, false),
        Holds::Flag(_) => (Kind::Flag, None, false),
        Holds::OneOf(choices) => (Kind::OneOf(choices), None, false),
        _ => (Kind::Text, None, false),
    };

    let changed = row(ui, &said, wide, |ui| {
        let shown = Row {
            name,
            said: &said,
            kind,
            usual,
            is_whole,
        };

        ui.push_id(id, |ui| shown.show(ui, value, bench)).inner
    });

    changed.map(|value| {
        let is_of_a_hand = ![FILE, OFFERED].contains(&name) && !CHANGES_EVERY_OF.contains(&name);

        Asks::Says(Change {
            name: name.to_owned(),
            said: Some(value.into()),
            is_of_a_hand,
        })
    })
}

fn reads_as_it_is(bench: &Bench, node: &Node) -> bool {
    let of = node.text(OF);

    bench
        .shared
        .get(&node.text(READS))
        .is_some_and(|shared| shared.is.kind().name() == of)
}

fn of_what_it_reads(
    ui: &mut Ui,
    bench: &mut Bench,
    (id, node): (&Id, &Node),
    wide: f32,
) -> Option<Asks> {
    let held = node.text(READS);
    let mut chosen = held.clone();
    let shared = bench.shared.clone();
    let choices: Vec<&str> = shared.each().map(|(name, _)| name).collect();

    row(ui, READS_ONE, wide, |ui| {
        let response = ui
            .push_id(id, |ui| {
                choose(ui, READS, &mut chosen, &choices, NONE_IS_CHOSEN)
            })
            .inner;

        look::named_as(ui, &response, egui::Role::ComboBox, READS_ONE);
    });

    match shared.get(&held) {
        Some(value) if !value.hint.is_empty() => small(ui, &value.hint, look::QUIET),
        None if !held.is_empty() => small(ui, IS_NOT_SHARED, look::WRONG),
        _ => {}
    }

    if ui
        .button((Icon::Edit.atom(), CHANGES_WHAT_IS_SHARED))
        .clicked()
    {
        bench.asks.push(Ask::OpenShared(None));
    }

    (chosen != held).then_some(Asks::Reads(chosen))
}

fn of_lines(ui: &mut Ui, id: &Id, node: &Node, said: &str) -> Option<Asks> {
    let held = node.text(TEXT);
    let mut typed = held.clone();

    title(ui, said);

    let field = Salt::unique("lines of a node").with(id);
    let response = look::lines(ui, field, &mut typed, ui.available_width());

    look::named_as(ui, &response, egui::Role::MultilineTextInput, said);

    (typed != held).then(|| says(TEXT, typed.as_str()))
}

fn of_what_is_taken(ui: &mut Ui, id: &Id, node: &Node) -> Option<Asks> {
    let held = node.taken();
    let mut taken = held.clone();
    let mut goes = None;

    title(ui, "What the lines call");

    for (at, (name, carries)) in taken.iter_mut().enumerate() {
        ui.push_id(("taken", at), |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = look::SMALL;

                let wide = (ui.available_width() - look::CONTROL - 2.0 * look::SMALL) * 0.5;
                let salt = Salt::unique("what is taken").with((id, at));
                let mut typed = ui
                    .data(|data| data.get_temp::<String>(salt))
                    .unwrap_or_else(|| name.clone());

                let is_taken = held
                    .iter()
                    .enumerate()
                    .any(|(other, (named, _))| other != at && *named == typed);
                let may_be = may_name_what_is_taken(&typed) && !is_taken;
                let field = ui.add(
                    look::field(&mut typed)
                        .text_color_opt((!may_be).then_some(look::WRONG))
                        .desired_width(wide - 2.0 * look::SMALL),
                );

                look::named_as(
                    ui,
                    &field,
                    egui::Role::TextInput,
                    &format!("Name of what is taken, {}", at + 1),
                );

                if field.has_focus() {
                    ui.data_mut(|data| data.insert_temp(salt, typed.clone()));
                } else {
                    ui.data_mut(|data| data.remove_temp::<String>(salt));

                    if field.lost_focus() && may_be {
                        *name = typed;
                    }
                }

                ui.scope(|ui| {
                    ui.set_max_width(wide);

                    let mut chosen = carries.name().to_owned();
                    let choices: Vec<&str> = Carries::ALL
                        .into_iter()
                        .filter(|carries| {
                            *carries != Carries::Picture && carries.is_of(Making::Material)
                        })
                        .map(Carries::name)
                        .collect();

                    if choose(ui, "carries", &mut chosen, &choices, "").changed()
                        && let Some(anew) = Carries::named(&chosen)
                    {
                        *carries = anew;
                    }
                });

                if look::icon_button(ui, Icon::Remove, &format!("Take {name} no more")).clicked() {
                    goes = Some(at);
                }
            });
        });
    }

    if let Some(at) = goes {
        taken.remove(at);
    }

    if taken.len() < MOST_TAKEN && ui.button(ADDS_WHAT_IS_TAKEN).clicked() {
        let free = ('a'..='z')
            .map(String::from)
            .find(|name| taken.iter().all(|(other, _)| other != name));

        taken.extend(free.map(|name| (name, Carries::Number)));
    }

    (taken != held).then(|| {
        Asks::Says(Change {
            name: TAKES.to_owned(),
            said: Some(Said::Named(taken)),
            is_of_a_hand: false,
        })
    })
}

fn of_stops(ui: &mut Ui, bench: &Bench, node: &Node, are_colours: bool) -> Option<Asks> {
    let held = node.stops();
    let mut stops = held.clone();
    let mut goes = None;

    title(ui, "Stops");

    for (at, stop) in stops.iter_mut().enumerate() {
        ui.push_id(("stop", at), |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = look::SMALL;

                let wide = (ui.available_width() - look::CONTROL - 2.0 * look::SMALL) * 0.5;
                let named = format!("Stop {}", at + 1);

                look::number(
                    ui,
                    wide,
                    DragValue::new(&mut stop[0]).speed(0.005).max_decimals(3),
                )
                .accessible_name(format!("{named} lies at"))
                .on_hover_text("Where it lies");

                ui.scope(|ui| {
                    ui.set_max_width(wide);

                    if are_colours {
                        let row = Row {
                            name: STOPS,
                            said: &format!("{named} colour"),
                            kind: Kind::Colour,
                            usual: None,
                            is_whole: false,
                        };
                        let colour = Value::Three([stop[1], stop[2], stop[3]]);

                        if let Some(Value::Three([red, green, blue])) = row.show(ui, &colour, bench)
                        {
                            *stop = [stop[0], red, green, blue];
                        }
                    } else {
                        look::number(
                            ui,
                            wide,
                            DragValue::new(&mut stop[1]).speed(0.005).max_decimals(3),
                        )
                        .accessible_name(format!("{named} is as high as"))
                        .on_hover_text("How high it is there");
                    }
                });

                if held.len() > 1
                    && look::icon_button(ui, Icon::Remove, &format!("Remove stop {}", at + 1))
                        .clicked()
                {
                    goes = Some(at);
                }
            });
        });
    }

    if let Some(at) = goes {
        stops.remove(at);
    }

    if stops.len() < MOST_STOPS && ui.button(ADDS_A_STOP).clicked() {
        let last = stops.last().copied().unwrap_or_default();

        stops.push([last[0] + 0.1, last[1], last[2], last[3]]);
    }

    (stops != held).then(|| says(STOPS, Said::Stops(stops)))
}

fn as_wide(said: &Said, takes: Carries) -> Option<[f64; 3]> {
    match (said, takes.numbers()) {
        (Said::Value(Value::Number(number)), Some(1)) => Some([*number, 0.0, 0.0]),
        (Said::Value(Value::Number(number)), Some(_)) => Some([*number; 3]),
        (Said::Value(Value::Three(three)), _) => Some(*three),
        (Said::Two([one, other]), _) => Some([*one, *other, 0.0]),
        _ => None,
    }
}

fn its_own_value(
    ui: &mut Ui,
    bench: &Bench,
    (node, socket): (&Node, &Socket),
    said: &str,
) -> Option<Option<Said>> {
    let Unwired::Own { usual, least, most } = socket.unwired else {
        aside(ui, &said_of_nothing_wired(socket.unwired, socket.takes));

        return None;
    };
    let held = node
        .says
        .get(socket.name.as_ref())
        .and_then(|held| as_wide(held, socket.takes))
        .unwrap_or(usual);
    let shown = |kind, usual| Row {
        name: &socket.name,
        said,
        kind,
        usual,
        is_whole: false,
    };

    let changed = match socket.takes {
        Carries::Number => shown(number(-FARTHEST, FARTHEST), Some([least, most]))
            .show(ui, &Value::Number(held[0]), bench)
            .map(Said::Value),

        Carries::Colour if held.iter().all(|part| (0.0..=1.0).contains(part)) => {
            shown(Kind::Colour, None)
                .show(ui, &Value::Three(held), bench)
                .map(Said::Value)
        }

        Carries::Three | Carries::Colour => {
            three(ui, held, [-FARTHEST, FARTHEST], (said, ["X", "Y", "Z"])).map(Said::from)
        }

        Carries::Two => two(ui, [held[0], held[1]], said).map(Said::Two),

        Carries::Switch => shown(Kind::Flag, None)
            .show(ui, &Value::Flag(held[0] > 0.5), bench)
            .map(|value| Said::from(f64::from(u8::from(value == Value::Flag(true))))),

        _ => None,
    };

    changed.map(Some)
}

fn two(ui: &mut Ui, held: [f64; 2], said: &str) -> Option<[f64; 2]> {
    let mut two = held;
    let wide = (ui.available_width() - look::SMALL) * 0.5;

    ui.spacing_mut().item_spacing.x = look::SMALL;

    for (part, letter) in two.iter_mut().zip(LETTERS) {
        look::number(
            ui,
            wide,
            DragValue::new(part)
                .speed(0.01)
                .range(-FARTHEST..=FARTHEST)
                .max_decimals(3),
        )
        .accessible_name(format!("{said} {letter}"));
    }

    (two != held).then_some(two)
}

fn of_a_socket(
    ui: &mut Ui,
    bench: &Bench,
    here: &Graph,
    (id, node): (&Id, &Node),
    socket: &Socket,
    wide: f32,
) -> Option<Asks> {
    let said = look::spoken(&socket.name);
    let name = socket.name.as_ref();
    let wire = node.wire(name);
    let mut asked = None;

    let own = ui
        .push_id(("socket", id, name), |ui| {
            row(ui, &said, wide, |ui| {
                ui.spacing_mut().item_spacing.x = look::SMALL;

                let room = ui.available_width() - look::CONTROL - look::SMALL;

                let own = ui
                    .allocate_ui_with_layout(
                        vec2(room, look::CONTROL),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.set_min_width(room);

                            match wire {
                                Some(wire) => {
                                    let colour = colour_of(socket.takes);

                                    ui.add(
                                        Label::new(RichText::new(wire.to_string()).color(colour))
                                            .truncate(),
                                    );

                                    None
                                }

                                None => its_own_value(ui, bench, (node, socket), &said),
                            }
                        },
                    )
                    .inner;

                look::icon_menu(ui, Icon::Joint, &wires_to(&said), |ui| {
                    asked = wired_from(ui, here, (id, node), name);
                })
                .on_hover_text(format!("{} It takes {}.", socket.says, socket.takes));

                own
            })
        })
        .inner;

    asked.or_else(|| {
        own.map(|said| {
            Asks::Says(Change {
                name: name.to_owned(),
                said,
                is_of_a_hand: true,
            })
        })
    })
}

fn wired_from(ui: &mut Ui, here: &Graph, (id, node): (&Id, &Node), socket: &str) -> Option<Asks> {
    let wire = node.wire(socket);
    let mut asked = None;

    look::long_menu(ui, |ui| {
        if ui.selectable_label(wire.is_none(), NOTHING).clicked() && wire.is_some() {
            asked = Some(Asks::Cuts {
                socket: socket.to_owned(),
            });
        }

        if wire.is_none()
            && node.says.contains_key(socket)
            && ui.add(Button::selectable(false, ITS_USUAL)).clicked()
        {
            asked = Some(Asks::Says(Change {
                name: socket.to_owned(),
                said: None,
                is_of_a_hand: false,
            }));
        }

        ui.separator();

        for (from, carries) in outputs_that_fit(here, (id, socket)) {
            let is_this = wire == Some(&from);
            let gives = here
                .get(&from.from)
                .and_then(|node| node.output(from.gives.as_deref()))
                .map(|output| output.name.into_owned())
                .unwrap_or_default();

            if ui
                .selectable_label(is_this, format!("{from}, {carries}"))
                .clicked()
                && !is_this
            {
                asked = Some(Asks::Joins {
                    from: (from.from.clone(), gives),
                    socket: socket.to_owned(),
                });
            }
        }

        if asked.is_some() {
            ui.close();
        }
    });

    asked
}
