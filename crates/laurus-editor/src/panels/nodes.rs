pub mod adding;
mod pictured;
pub mod side;

use std::collections::{BTreeMap, BTreeSet};

use egui::{Button, Color32, Id as Salt, RichText, ScrollArea, Sense, Ui, UiBuilder};
use laurus_runtime::Severity;
use laurus_scene::{
    Id, MaterialFile, Value,
    nodes::{As, Carries, Nodes as Graph, Said, Sort, Unwired, Wire},
};

use self::pictured::Pictures;
use crate::{
    aloud,
    bench::{Ask, Bench},
    dragging::{Does, Load, Mark, Would},
    files::Kind,
    glyph::Icon,
    look::{self, Blank},
    panels::{
        canvas::{
            Canvas, FITS,
            side::drawn_and_its_side,
            wired::{self, Asked, Boxed, Deed, End, Held, Port, Seen},
        },
        inspector::material::name_of,
        scripts::coloured,
    },
    pictured::Pictured,
    scripts::slang,
};

pub const ADDS_A_NODE: &str = "Add a node";
pub const MAKES_IT_OF_NODES: &str = "Make it of nodes";
pub const MAKES_ONE_OF_NODES: &str = "Make a material of nodes";
pub const SHOWS_THE_SLANG: &str = "See it as Slang";
pub const TAKES_IT_OVER: &str = "Go on in Slang…";
pub const TAKES_IT_OVER_NOW: &str = "Go on in Slang";
pub const LEAVES_IT_OF_NODES: &str = "Leave it of nodes";
pub const GOES_BACK: &str = "Go back to the nodes";
pub const OPENS_THE_CODE: &str = "Open the code";
pub const GOES_OUT: &str = "Go out of the group";
const WHAT_TAKING_OVER_DOES: &str = "It is written beside the material as a .slang of its own, and \
                                     that is what counts from then on. The nodes stay kept in the \
                                     material as they are now, and what is written in Slang never \
                                     comes back into them. Undo takes it back, and so does going \
                                     back to the nodes.";
const STRIP: f32 = 26.0;
const MOST_FAULTS_SHOWN: usize = 3;
const LEAST_WIDE_FOR_A_SIDE: f32 = 300.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Wrong {
    pub at: Option<Id>,
    pub says: String,
    pub is_only_a_warning: bool,
}

#[derive(Default)]
pub struct Nodes {
    pub is_shown: bool,
    canvases: BTreeMap<(String, Vec<Id>), Canvas>,
    held: Option<Held>,
    pictures: Pictures,
    stop: Option<Salt>,
    returns_to_the_canvas: bool,
}

fn number_said(number: f64) -> String {
    egui::emath::format_with_decimals_in_range(number, 0..=3)
}

pub fn said_of_a_value(said: &Said) -> String {
    let all = |numbers: &[f64]| {
        numbers
            .iter()
            .map(|number| number_said(*number))
            .collect::<Vec<_>>()
            .join(" ")
    };

    match said {
        Said::Value(Value::Number(number)) => number_said(*number),
        Said::Value(Value::Three(three)) => all(three),
        Said::Two(two) => all(two),
        Said::Wire(wire) => format!("from {wire}"),
        _ => String::new(),
    }
}

pub fn said_of_nothing_wired(unwired: Unwired, takes: Carries) -> String {
    match unwired {
        Unwired::Own { usual, .. } => match takes.numbers() {
            Some(many) => usual[..many]
                .iter()
                .map(|number| number_said(*number))
                .collect::<Vec<_>>()
                .join(" "),
            None if usual[0] > 0.5 => "on".to_owned(),
            None => "off".to_owned(),
        },

        Unwired::Spot => "as laid".to_owned(),
        Unwired::OwnPlace => "on the thing".to_owned(),
        Unwired::Normal => "as it is".to_owned(),
        Unwired::PlainSurface => "a plain one".to_owned(),
        Unwired::ItsOwnPicture => "its own".to_owned(),
        Unwired::Plain(said) => said.to_owned(),
    }
}

fn shown_of_a_value(said: &Said, takes: Carries) -> String {
    match (said, takes.numbers()) {
        (Said::Value(Value::Number(number)), Some(many)) if many > 1 => {
            vec![number_said(*number); many].join(" ")
        }

        _ => said_of_a_value(said),
    }
}

pub const fn colour_among(sort: Sort) -> Color32 {
    match sort {
        Sort::Number | Sort::Colour | Sort::Switch | Sort::Picture => look::NUMBER,

        Sort::Spot
        | Sort::Tiled
        | Sort::Sides
        | Sort::Place
        | Sort::Facing
        | Sort::Tint
        | Sort::Seconds => look::HOOK,

        Sort::Noise | Sort::Cells => look::HANDLE,

        Sort::Relief | Sort::Surface | Sort::Layer | Sort::End | Sort::Emitter | Sort::Effect => {
            look::ACCENT
        }

        Sort::Code | Sort::Group | Sort::Takes | Sort::Gives => look::QUOTED,
        _ => look::VERB,
    }
}

pub const fn icon_of(sort: Sort) -> Icon {
    match sort {
        Sort::Number | Sort::Reckon | Sort::Shaped | Sort::Remap | Sort::Mix => Icon::Adjust,
        Sort::Colour | Sort::Ramp | Sort::Tint => Icon::Paint,
        Sort::Switch => Icon::Check,
        Sort::Shared => Icon::List,
        Sort::Picture => Icon::Picture,
        Sort::Spot | Sort::Place => Icon::Place,
        Sort::Tiled | Sort::Cells => Icon::Tiles,
        Sort::Sides => Icon::Model,
        Sort::Facing => Icon::Camera,
        Sort::Seconds => Icon::Timeline,
        Sort::Curve => Icon::Lanes,
        Sort::Apart | Sort::Together => Icon::Hierarchy,
        Sort::Noise => Icon::Cloud,
        Sort::Relief => Icon::Terrain,
        Sort::Surface | Sort::End => Icon::Ball,
        Sort::Layer => Icon::Duplicate,
        Sort::Code => Icon::Script,
        Sort::Group => Icon::Folder,
        Sort::Takes => Icon::Open,
        Sort::Gives => Icon::Closed,
        Sort::Chance => Icon::Cloud,
        Sort::Life | Sort::LifeCurve => Icon::Lanes,
        Sort::LifeColours | Sort::Looks => Icon::Paint,
        Sort::Born | Sort::Handed | Sort::LetGo => Icon::Hierarchy,
        Sort::Births | Sort::Emitter | Sort::Effect => Icon::Ball,
        Sort::Moves => Icon::Place,
        Sort::Strikes => Icon::Terrain,
    }
}

fn read_by_what_ends_it(here: &Graph) -> Vec<Id> {
    here.each
        .iter()
        .filter(|(_, node)| matches!(node.is, Sort::End | Sort::Gives))
        .map(|(id, _)| id.clone())
        .collect()
}

fn unread(here: &Graph) -> impl Fn(&Id) -> bool {
    let ends = read_by_what_ends_it(here);
    let mut read = BTreeSet::new();
    let mut left: Vec<&Id> = ends.iter().collect();

    while let Some(id) = left.pop() {
        if read.insert(id.clone())
            && let Some(node) = here.get(id)
        {
            left.extend(node.wires().map(|(_, wire)| &wire.from));
        }
    }

    move |id| !read.contains(id)
}

fn full(within: &[Id], id: &Id) -> String {
    within
        .iter()
        .chain([id])
        .map(Id::as_str)
        .collect::<Vec<_>>()
        .join("/")
}

fn wrong_at(wrong: &[Wrong], within: &[Id], id: &Id) -> Option<String> {
    let full = full(within, id);
    let is_here = |at: &Id| {
        at.as_str() == full
            || at
                .as_str()
                .strip_prefix(&full)
                .is_some_and(|rest| rest.starts_with('/'))
    };
    let said: Vec<&str> = wrong
        .iter()
        .filter(|wrong| !wrong.is_only_a_warning && wrong.at.as_ref().is_some_and(is_here))
        .map(|wrong| wrong.says.as_str())
        .collect();

    (!said.is_empty()).then(|| said.join("\n"))
}

pub fn what_is_wrong(bench: &mut Bench, file: &str, graph: &Graph) -> Vec<Wrong> {
    let faults: Vec<Wrong> = graph
        .faults()
        .into_iter()
        .map(|fault| Wrong {
            at: fault.at,
            says: fault.what.to_string(),
            is_only_a_warning: false,
        })
        .collect();

    if !faults.is_empty() {
        return faults;
    }

    let told = graph.told(As::Worn);

    if let Err(fault) = &told {
        return vec![Wrong {
            at: fault.at.clone(),
            says: fault.what.to_string(),
            is_only_a_warning: false,
        }];
    }

    let messages = bench
        .code_of(file)
        .map(|known| known.says.clone())
        .unwrap_or_default();

    messages
        .into_iter()
        .map(|message| Wrong {
            at: message
                .at
                .as_ref()
                .and_then(|at| told.as_ref().ok()?.node_at(at.line).cloned()),
            says: message.says,
            is_only_a_warning: message.severity == Severity::Warning,
        })
        .collect()
}

fn wire_of(here: &Graph, end: &End, (node, port): (&Id, &str)) -> (Wire, (Id, String)) {
    if end.is_given {
        let wire = here.wire_from(&end.node, &end.port);

        (wire, (node.clone(), port.to_owned()))
    } else {
        let wire = here.wire_from(node, port);

        (wire, (end.node.clone(), end.port.clone()))
    }
}

impl Nodes {
    pub fn is_picturing(&self) -> bool {
        self.is_shown && self.pictures.are_awaited()
    }

    pub fn show(&mut self, ui: &mut Ui, bench: &mut Bench, pictured: &mut Pictured) {
        self.is_shown = true;
        self.pictures.hears(ui.ctx());
        ui.spacing_mut().item_spacing.y = 0.0;

        let Some((file, material)) = bench.material_of_nodes() else {
            offers_a_material(ui, bench);

            return;
        };

        match material.nodes() {
            None => offers_nodes(ui, bench, &file, &material),
            Some(_) if !material.is_of_its_nodes() => is_kept_aside(ui, bench, &file),
            Some(graph) => self.graph(ui, (bench, pictured), (&file, graph)),
        }

        asks_whether_to_take_over(ui, bench, &file);
    }

    fn graph(
        &mut self,
        ui: &mut Ui,
        (bench, pictured): (&mut Bench, &mut Pictured),
        (file, graph): (&str, &Graph),
    ) {
        let within = bench.noding.within.clone();
        let Some(here) = graph.at(&within) else {
            return;
        };
        let wrong = what_is_wrong(bench, file, graph);

        if let Some(roots) = bench.where_scripts_are() {
            self.pictures
                .follows(file, (graph, &within), (&roots, &bench.shared));
        }

        self.head(ui, bench, file);
        look::rule(ui);

        let whole = ui.available_rect_before_wrap();
        let above = whole.with_max_y((whole.max.y - STRIP).max(whole.min.y));

        let strip = whole.with_min_y(above.max.y);

        ui.allocate_rect(whole, Sense::hover());
        says_how_it_stands(
            &mut ui.new_child(UiBuilder::new().max_rect(strip)),
            bench,
            (file, graph),
            &wrong,
        );

        let mut above = ui.new_child(UiBuilder::new().max_rect(above));

        if bench.noding.reads_it {
            is_read_as_slang(&mut above, bench, graph);

            return;
        }

        let has_no_side = above.max_rect().width() < LEAST_WIDE_FOR_A_SIDE
            && above.max_rect().height() < LEAST_WIDE_FOR_A_SIDE;

        if has_no_side {
            self.canvas(&mut above, bench, (file, here), &wrong);
        } else {
            let [mut drawn, mut beside] = drawn_and_its_side(&mut above);

            self.canvas(&mut drawn, bench, (file, here), &wrong);
            side::show(&mut beside, (bench, pictured), (file, here), &wrong);
        }
    }

    fn head(&mut self, ui: &mut Ui, bench: &mut Bench, file: &str) {
        let reads_it = bench.noding.reads_it;

        look::head(ui, |ui| {
            ui.spacing_mut().item_spacing.x = look::TIGHT;

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if look::icon_toggle(ui, Icon::Script, SHOWS_THE_SLANG, reads_it)
                    .on_hover_text(SHOWS_THE_SLANG)
                    .clicked()
                {
                    bench.noding.reads_it = !reads_it;
                }

                if !reads_it {
                    if look::icon_button(ui, Icon::Region, FITS)
                        .on_hover_text(FITS)
                        .clicked()
                    {
                        bench.noding.fits = true;
                    }

                    if look::icon_button(ui, Icon::Add, ADDS_A_NODE)
                        .on_hover_text(format!("{ADDS_A_NODE}, with A on the canvas"))
                        .clicked()
                    {
                        bench.noding.asks_to_add(None, None);
                    }
                }

                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.add_space(look::SMALL);
                    goes_out_of_groups(ui, bench, file);
                });
            });
        });
    }

    fn canvas(
        &mut self,
        ui: &mut Ui,
        bench: &mut Bench,
        (file, here): (&str, &Graph),
        wrong: &[Wrong],
    ) {
        let within = bench.noding.within.clone();
        let key = (file.to_owned(), within.clone());

        if std::mem::take(&mut bench.noding.fits) {
            self.canvases.remove(&key);
        }

        let mut canvas = self.canvases.get(&key).copied().unwrap_or_default();
        let mut held = self.held.take();
        let rect = ui.max_rect();
        let pixels_across = wired::PICTURED * canvas.zoom() * ui.ctx().pixels_per_point();

        let (stop, asked) = wired::graph(
            ui,
            &Seen {
                boxes: self.boxes(file, here, (&within, wrong), pixels_across),
                wires: wires(here, &wrong_wires(here)),
                chosen: &bench.noding.chosen,
                foremost: bench.noding.foremost.as_ref(),
                fits: &|end, id, port| {
                    let (wire, (to, socket)) = wire_of(here, end, (id, port));

                    here.why_not_joined(&wire, (&to, &socket)).is_none()
                },
            },
            &mut canvas,
            &mut held,
        );

        if ui.input(|input| input.pointer.any_pressed()) {
            bench.noding.pastes_at = None;
        }

        if std::mem::take(&mut self.returns_to_the_canvas) {
            stop.request_focus();
        }

        bench.noding.middle = canvas.middle();
        bench.noding.is_worked_in = stop.has_focus() || bench.noding.pastes_at.is_some();
        self.held = held;
        self.stop = Some(stop.id);

        takes_what_is_dropped(ui, rect, &canvas, bench);

        for ask in asked {
            does(ui, ask, bench);
        }

        if let Some(adding) = bench.noding.adding.take() {
            let went = adding::show(ui, (bench, &mut self.pictures), here, &canvas, adding);

            self.returns_to_the_canvas = went.is_closed();
            bench.noding.adding = went.goes_on();
        }

        self.canvases.insert(key, canvas);
    }

    fn boxes<'a>(
        &self,
        file: &str,
        here: &'a Graph,
        (within, wrong): (&[Id], &[Wrong]),
        pixels_across: f32,
    ) -> Vec<Boxed<'a>> {
        let laid = here.laid();
        let is_unread = unread(here);

        here.each
            .iter()
            .map(|(id, node)| {
                let takes = node
                    .sockets()
                    .into_iter()
                    .map(|socket| {
                        let said = node.says.get(socket.name.as_ref());

                        Port {
                            said: look::spoken(&socket.name),
                            carries: socket.takes,
                            says: said.map_or_else(
                                || said_of_nothing_wired(socket.unwired, socket.takes),
                                |said| shown_of_a_value(said, socket.takes),
                            ),
                            is_wired: node.wire(&socket.name).is_some(),
                            name: socket.name.into_owned(),
                        }
                    })
                    .collect();
                let gives = node
                    .outputs()
                    .into_iter()
                    .map(|output| Port {
                        said: look::spoken(&output.name),
                        carries: output.gives,
                        says: output.says.into_owned(),
                        is_wired: false,
                        name: output.name.into_owned(),
                    })
                    .collect();

                Boxed {
                    id,
                    title: node.is.about().title,
                    lies: laid
                        .get(id)
                        .map_or([0.0; 2], |lies| lies.map(|part| part as f32)),
                    colour: colour_among(node.is),
                    icon: icon_of(node.is),
                    picture: self.pictures.of(file, (within, id), pixels_across),
                    takes,
                    gives,
                    wrong: wrong_at(wrong, within, id),
                    opens: node.is == Sort::Group,
                    is_unread: is_unread(id),
                }
            })
            .collect()
    }
}

fn wrong_wires(here: &Graph) -> impl Fn(&Id, &str, &Wire) -> bool + '_ {
    let has_faults = !here.faults().is_empty();

    move |id, socket, wire| has_faults && here.why_not_joined(wire, (id, socket)).is_some()
}

fn wires<'a>(
    here: &'a Graph,
    is_wrong: &impl Fn(&Id, &str, &Wire) -> bool,
) -> Vec<wired::Wire<'a>> {
    here.each
        .iter()
        .flat_map(|(id, node)| {
            node.wires().filter_map(move |(socket, wire)| {
                let (from, _) = here.each.get_key_value(&wire.from)?;
                let output = here.get(from)?.output(wire.gives.as_deref())?;

                Some((from, output, (id, socket), wire))
            })
        })
        .map(|(from, output, to, wire)| wired::Wire {
            from: (from, output.name.into_owned()),
            to,
            carries: output.gives,
            is_wrong: is_wrong(to.0, to.1, wire),
        })
        .collect()
}

fn offers_a_material(ui: &mut Ui, bench: &mut Bench) {
    if bench.document.is_none() {
        look::nothing(
            ui,
            Icon::Ball,
            "No scene open",
            "A material made of nodes is laid out here",
        );

        return;
    }

    let told = Blank {
        icon: Some(Icon::Ball),
        title: "No material open",
        line: "A material can be made of nodes joined by wires, with no line written",
    };

    look::blank(ui, told, |ui| {
        if look::primary(ui, true, Button::new(MAKES_ONE_OF_NODES)).clicked() {
            bench.makes_a_material_of_nodes(None);
        }
    });
}

fn offers_nodes(ui: &mut Ui, bench: &mut Bench, file: &str, material: &MaterialFile) {
    let by = bench
        .in_whole_is(file)
        .and_then(|known| known.is.as_ref().ok())
        .map(|resolved| (resolved.material.code.clone(), resolved.by_nodes.is_some()));
    let name = name_of(file);
    let owns_its_code = material.table().contains_key(crate::bench::CODE);

    match by {
        Some((of, true)) => {
            let told = Blank {
                icon: Some(Icon::Ball),
                title: &format!("{name} goes by the nodes of another"),
                line: &format!("It is made after {of}, whose nodes it wears with its own values"),
            };

            look::blank(ui, told, |ui| {
                if look::primary(ui, true, Button::new(format!("Open {}", name_of(&of)))).clicked()
                {
                    bench.asks.push(Ask::OpenNodes(of.clone()));
                }
            });
        }

        Some((code, false)) if !code.is_empty() => {
            let told = Blank {
                icon: Some(Icon::Script),
                title: &format!("{name} is written in Slang"),
                line: "What is written in Slang is not turned into nodes; one node of code can \
                       hold lines of it",
            };

            look::blank(ui, told, |ui| {
                if look::primary(ui, true, Button::new(OPENS_THE_CODE)).clicked() {
                    bench.asks.push(Ask::OpenScript(code.clone()));
                }
            });
        }

        _ if owns_its_code => look::nothing(
            ui,
            Icon::Script,
            &format!("{name} is written in Slang"),
            "Its code is not read yet",
        ),

        _ => {
            let told = Blank {
                icon: Some(Icon::Ball),
                title: &format!("{name} is not made of nodes"),
                line: "What it says now becomes the first of its nodes",
            };

            look::blank(ui, told, |ui| {
                if look::primary(ui, true, Button::new(MAKES_IT_OF_NODES)).clicked() {
                    bench.makes_it_of_nodes(file);
                }
            });
        }
    }
}

fn is_kept_aside(ui: &mut Ui, bench: &mut Bench, file: &str) {
    let code = bench
        .in_whole_is(file)
        .and_then(|known| known.is.as_ref().ok())
        .map(|resolved| resolved.material.code.clone())
        .unwrap_or_default();
    let told = Blank {
        icon: Some(Icon::Script),
        title: &format!("{} goes on in Slang", name_of(file)),
        line: &format!("{code} is what counts. Its nodes are kept as they were when it took over"),
    };

    look::blank(ui, told, |ui| {
        if look::primary(ui, true, Button::new(OPENS_THE_CODE)).clicked() {
            bench.asks.push(Ask::OpenScript(code.clone()));
        }

        if ui.button(GOES_BACK).clicked() {
            bench.goes_back_to_its_nodes(file);
        }
    });
}

fn asks_whether_to_take_over(ui: &Ui, bench: &mut Bench, file: &str) {
    if !bench.noding.asks_whether_to_take_over {
        return;
    }

    let shown = egui::Modal::new(Salt::unique("take a material over as slang"))
        .backdrop_color(look::UNDER_ALL.gamma_multiply(0.68))
        .show(ui.ctx(), |ui| {
            ui.set_width(look::DIALOG.min(ui.ctx().content_rect().width() - look::SECTION));
            ui.spacing_mut().item_spacing.y = look::GAP;
            ui.add(
                egui::Label::new(
                    look::title(format!("Go on with {} in Slang?", name_of(file)))
                        .size(look::TITLE),
                )
                .wrap(),
            );
            ui.add(
                egui::Label::new(RichText::new(WHAT_TAKING_OVER_DOES).color(look::QUIET)).wrap(),
            );
            ui.add_space(look::SPACE);

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let goes_on = look::primary(ui, true, Button::new(TAKES_IT_OVER_NOW)).clicked();
                let leaves = look::flat(ui, |ui| ui.button(LEAVES_IT_OF_NODES)).clicked();

                (goes_on, leaves)
            })
            .inner
        });
    let (goes_on, leaves) = shown.inner;

    if goes_on {
        bench.takes_it_over_as_slang(file);
    }

    bench.noding.asks_whether_to_take_over = !goes_on && !leaves && !shown.should_close();
}

fn is_read_as_slang(ui: &mut Ui, bench: &mut Bench, graph: &Graph) {
    let told = match graph.told(As::Read) {
        Ok(told) => told.text,

        Err(fault) => {
            look::nothing(
                ui,
                Icon::Script,
                "It is no Slang yet",
                &format!("{fault}. Once it is right, what it says in Slang is read here"),
            );

            return;
        }
    };

    egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(look::PAD as i8, look::SMALL as i8))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .button(TAKES_IT_OVER)
                        .on_hover_text("Make it a .slang of its own, and write on there")
                        .clicked()
                    {
                        bench.noding.asks_whether_to_take_over = true;
                    }

                    if ui.button("Copy").clicked() {
                        ui.ctx().copy_text(told.clone());
                    }

                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new("As the nodes stand now, to be read")
                                    .color(look::QUIET),
                            )
                            .truncate(),
                        );
                    });
                });
            });
        });
    look::rule(ui);

    let tokens = slang::tokens_in(&told);
    let hair = look::hair(ui.ctx());

    let job = coloured(&told, &tokens, &[], &[], (f32::INFINITY, hair));

    ScrollArea::both()
        .id_salt("the nodes as slang")
        .auto_shrink(false)
        .show(ui, |ui| {
            egui::Frame::new().inner_margin(look::PAD).show(ui, |ui| {
                ui.add(egui::Label::new(job).selectable(true).extend())
            });
        });
}

fn goes_out_of_groups(ui: &mut Ui, bench: &mut Bench, file: &str) {
    let within = bench.noding.within.clone();
    let mut goes_to = None;

    if within.is_empty() {
        ui.add(egui::Label::new(name_of(file)).truncate())
            .on_hover_text(file);

        return;
    }

    look::flat(ui, |ui| {
        ui.spacing_mut().button_padding.x = look::SMALL;

        if look::icon_button(ui, Icon::Undo, GOES_OUT)
            .on_hover_text(format!("{GOES_OUT}, with Backspace on the canvas"))
            .clicked()
        {
            goes_to = Some(within.len() - 1);
        }

        if ui.button(name_of(file)).clicked() {
            goes_to = Some(0);
        }

        for (depth, group) in within.iter().enumerate() {
            ui.label(RichText::new("/").color(look::DIM));

            if depth + 1 == within.len() {
                ui.add(egui::Label::new(group.as_str()).truncate());
            } else if ui.button(group.as_str()).clicked() {
                goes_to = Some(depth + 1);
            }
        }
    });

    if let Some(depth) = goes_to {
        bench.noding.goes_out_to(depth);
    }
}

fn says_how_it_stands(
    ui: &mut Ui,
    bench: &mut Bench,
    (file, graph): (&str, &Graph),
    wrong: &[Wrong],
) {
    let count = graph.count();
    let took = bench.code_of(file).and_then(|known| known.took);
    let is_looking = bench.is_looking_at_code();

    let mut said = format!("{count} {}", if count == 1 { "node" } else { "nodes" });

    if let Some(took) = took {
        said += &format!(" · compiled in {:.2} s", took.as_secs_f32());
    } else if wrong.is_empty() && !is_looking {
        said += " · kept from before, nothing to compile";
    }

    look::rule_over(ui, ui.max_rect());

    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = look::PAD;
        ui.add_space(look::PAD);
        ui.add(egui::Label::new(RichText::new(&said).small().color(look::QUIET)).truncate());

        for wrong in wrong.iter().take(MOST_FAULTS_SHOWN) {
            let colour = if wrong.is_only_a_warning {
                look::WARNING
            } else {
                look::WRONG
            };
            let told = match &wrong.at {
                Some(at) => format!("{at}: {}", wrong.says),
                None => wrong.says.clone(),
            };

            let shown = ui
                .add(
                    egui::Label::new(RichText::new(&told).small().color(colour))
                        .truncate()
                        .sense(Sense::click()),
                )
                .on_hover_text(&told);

            if shown.clicked()
                && let Some(at) = &wrong.at
            {
                goes_to(bench, at);
            }
        }
    });

    let faults = wrong
        .iter()
        .map(|wrong| wrong.says.as_str())
        .collect::<Vec<_>>()
        .join(", ");

    aloud::says(ui, "what is wrong with the nodes", &faults);
}

fn goes_to(bench: &mut Bench, at: &Id) {
    let mut path: Vec<Id> = at.as_str().split('/').filter_map(Id::new).collect();

    if let Some(id) = path.pop() {
        if bench.noding.within != path {
            bench.noding.within = path;
            bench.noding.fits = true;
        }

        bench.noding.chooses(&id, false);
    }
}

fn takes_what_is_dropped(ui: &Ui, rect: egui::Rect, canvas: &Canvas, bench: &mut Bench) {
    let Some(refused) = bench
        .dragging
        .over(ui, rect)
        .filter(|load| !matches!(load, Load::Entities(_)))
        .map(|load| load.refused_by_a_field_of(Kind::Picture))
    else {
        return;
    };
    let at = bench
        .dragging
        .at()
        .map_or_else(|| canvas.middle(), |at| canvas.meant(at));
    let would = refused.map_or(Would::Do(Does::BecomesANode), Would::Not);

    match bench.dragging.aims(ui, Mark::Around(rect), would) {
        Some(Load::File(found)) => bench.adds_pictures_by_their_names(&[found], at),
        Some(Load::Outside(files)) => bench.brings_among_the_nodes(files, at),
        _ => {}
    }
}

fn copies(ui: &Ui, bench: &Bench) {
    if let Some(text) = bench.copies_the_chosen_nodes() {
        ui.ctx().copy_text(text);
    }
}

fn does(ui: &Ui, asked: Asked, bench: &mut Bench) {
    match asked {
        Asked::Choose { id, adds } => bench.noding.chooses(&id, adds),
        Asked::ChooseAll { ids, adds } => bench.noding.chooses_all(ids, adds),
        Asked::ChooseNothing => bench.noding.chooses_nothing(),
        Asked::Open(id) => bench.noding.goes_into(&id),
        Asked::GoesOut => bench.noding.goes_out_of_its_group(),

        Asked::Moves { id, to } => {
            let hand = bench.hand();

            bench.moves_a_node(&id, to, hand);
        }

        Asked::Joins { from, to } => bench.joins_nodes(from, (&to.0, Some(&to.1))),
        Asked::JoinsWhereItFits { from, to } => bench.joins_nodes(from, (&to, None)),
        Asked::Cuts { to } => bench.cuts_a_wire(&to.0, &to.1),
        Asked::Adds { at, end } => bench.noding.asks_to_add(Some(at), end),

        Asked::Pastes(at) => {
            bench.noding.pastes_at = Some(at);
            bench.asks.push(Ask::Paste);
        }

        Asked::Does(deed) => match deed {
            Deed::Copies => copies(ui, bench),
            Deed::Duplicates => bench.duplicates_the_chosen_nodes(),
            Deed::Groups => bench.groups_the_chosen_nodes(),
            Deed::Ungroups => bench.takes_the_chosen_groups_apart(),
            Deed::Removes => bench.deletes_the_chosen_nodes(),
        },

        Asked::GivesUp => {
            let hand = bench.hand();

            if let Some(document) = &mut bench.document {
                document.takes_back(hand);
            }
        }
    }
}
